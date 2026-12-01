//! conflict parse implementation.
use super::*;

pub(super) fn stages(index: &[u8], path: &str) -> Result<[bool; 4], String> {
    let mut stages = [false; 4];
    for record in index
        .split(|byte| *byte == 0)
        .filter(|record| !record.is_empty())
    {
        let entry = record
            .iter()
            .position(|byte| *byte == b'\t')
            .ok_or("Invalid conflict index entry.")?;
        let (header, name) = record.split_at(entry);
        if &name[1..] != path.as_bytes() {
            return Err("Select one file, not a directory.".into());
        }
        let mut fields = header.split(|byte| *byte == b' ');
        if !matches!(fields.next(), Some(b"100644" | b"100755" | b"120000")) {
            return Err("Conflict Solver supports regular files and symbolic links.".into());
        }
        let stage = match fields.nth(1) {
            Some(b"0") => 0,
            Some(b"1") => 1,
            Some(b"2") => 2,
            Some(b"3") => 3,
            _ => return Err("Invalid conflict index stage.".into()),
        };
        stages[stage] = true;
    }
    Ok(stages)
}

pub fn prepare(
    git: &GitContext,
    root: &Path,
    path: &str,
    action: Action,
) -> Result<Review, String> {
    let target = discard::safe_path(root, path)?;
    let index = discard::index_entry(git, root, path)?;
    let current = stages(&index, path)?;
    let unmerged = current[1..].contains(&true);
    let undo = if action == Action::Recreate && !unmerged {
        git::run(git, root, &["ls-files", "--resolve-undo", "-z", "--", path])?
    } else {
        Vec::new()
    };
    let stages = if undo.is_empty() {
        current
    } else {
        stages(&undo, path)?
    };
    if action == Action::Recreate {
        if !stages[2] || !stages[3] {
            return Err("Git has no pair of conflict versions to recreate for this file.".into());
        }
    } else if !unmerged {
        return Err("This file is no longer conflicted. Refresh the working tree.".into());
    }
    let file = discard::file_state(&target)?;
    let mut review = Review {
        index,
        undo,
        file,
        stages,
        marker_size: 7,
        text: None,
        versions: Default::default(),
        conflicts: Vec::new(),
        merge_snapshot: None,
        recovered_conflicts: Vec::new(),
    };
    if action == Action::Edit {
        let attr = git::run(
            git,
            root,
            &["check-attr", "-z", "conflict-marker-size", "--", path],
        )?;
        review.marker_size = attr
            .split(|byte| *byte == 0)
            .nth(2)
            .and_then(|value| std::str::from_utf8(value).ok())
            .and_then(|value| value.parse::<usize>().ok())
            .filter(|size| *size > 0)
            .unwrap_or(7);
        if let discard::Contents::File(bytes) = &review.file.contents {
            if let Ok(text) = std::str::from_utf8(bytes) {
                if !text.contains('\0') {
                    review.conflicts = parse(text, review.marker_size)?;
                    review.text = Some(text.to_owned());
                }
            }
        }
        if review.text.is_some() {
            let mut objects = Vec::new();
            let mut slots = Vec::new();
            for (stage, present) in review.stages.iter().enumerate().skip(1) {
                if !present {
                    continue;
                }
                objects.push(format!(":{stage}:{path}"));
                slots.push(stage - 1);
            }
            let recover_markers = review.conflicts.is_empty();
            if recover_markers {
                objects.push(format!("AUTO_MERGE:{path}"));
            }
            let mut texts = read_text_blobs(git, root, &objects);
            let snapshot = if recover_markers { texts.pop() } else { None };
            for (slot, text) in slots.into_iter().zip(texts) {
                review.versions[slot] = text?;
            }
            if let Some(text) = review
                .text
                .as_deref()
                .filter(|_| review.conflicts.is_empty())
            {
                // The ort merge strategy saves the initial working tree, including
                // conflict markers, while the index still contains unmerged entries.
                if let Some(snapshot) = snapshot.and_then(Result::ok).flatten() {
                    if let Ok(conflicts) = parse(&snapshot, review.marker_size) {
                        review.recovered_conflicts = project_conflicts(&snapshot, &conflicts, text);
                        if !review.recovered_conflicts.is_empty() {
                            review.merge_snapshot = Some(snapshot);
                        }
                    }
                }
            }
        }
    }
    Ok(review)
}

fn read_text_blob(git: &GitContext, root: &Path, object: &str) -> Result<Option<String>, String> {
    let size = git::text(git::run(git, root, &["cat-file", "-s", object])?)?;
    if size.trim().parse::<usize>().is_ok_and(|size| size <= LIMIT) {
        return Ok(text_from_blob(git::run(
            git,
            root,
            &["cat-file", "blob", object],
        )?));
    }
    Ok(None)
}

fn text_from_blob(bytes: Vec<u8>) -> Option<String> {
    String::from_utf8(bytes)
        .ok()
        .filter(|text| !text.contains('\0'))
}

/// One `cat-file --batch-check` plus as few `--batch` calls as the 2 MiB Git
/// output cap allows. Oversized, missing, and non-blob objects keep the
/// single-object commands so their errors stay the same.
fn read_text_blobs(
    git: &GitContext,
    root: &Path,
    objects: &[String],
) -> Vec<Result<Option<String>, String>> {
    let fallback = || {
        objects
            .iter()
            .map(|object| read_text_blob(git, root, object))
            .collect()
    };
    if objects.is_empty()
        || objects.iter().any(|object| {
            object.is_empty() || object.bytes().any(|byte| byte == b'\n' || byte == 0)
        })
    {
        return fallback();
    }
    let mut stdin = Vec::new();
    for object in objects {
        stdin.extend(object.as_bytes());
        stdin.push(b'\n');
    }
    let Ok(checked) = git::run_with_input(git, root, &["cat-file", "--batch-check"], Some(&stdin))
    else {
        return fallback();
    };
    let Some(lines) = split_lines(&checked) else {
        return fallback();
    };
    if lines.len() != objects.len() {
        return fallback();
    }
    let mut results = Vec::with_capacity(objects.len());
    let mut pending = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        match batch_check(line) {
            Some(BatchCheck::Blob(size)) if size > LIMIT => results.push(Ok(None)),
            Some(BatchCheck::Blob(size)) if framed_len(size) <= LIMIT => {
                results.push(Ok(None));
                pending.push(PendingBlob {
                    index,
                    object: objects[index].clone(),
                    size,
                });
            }
            _ => results.push(read_text_blob(git, root, &objects[index])),
        }
    }
    let mut group = Vec::new();
    let mut framed = 0usize;
    for blob in pending {
        let frame = framed_len(blob.size);
        if !group.is_empty() && framed + frame > LIMIT {
            if !fill_batch(git, root, &mut results, &group) {
                return fallback();
            }
            group.clear();
            framed = 0;
        }
        framed += frame;
        group.push(blob);
    }
    if !group.is_empty() && !fill_batch(git, root, &mut results, &group) {
        return fallback();
    }
    results
}

struct PendingBlob {
    index: usize,
    object: String,
    size: usize,
}

enum BatchCheck {
    Blob(usize),
}

fn batch_check(line: &[u8]) -> Option<BatchCheck> {
    if line.ends_with(b" missing") {
        return None;
    }
    let line = std::str::from_utf8(line).ok()?;
    let (kind, size) = line.rsplit_once(' ')?;
    let kind = kind.rsplit_once(' ')?.1;
    (kind == "blob")
        .then(|| size.parse().ok())
        .flatten()
        .map(BatchCheck::Blob)
}

fn framed_len(size: usize) -> usize {
    // 64-hex object id, type, size, and the two framing newlines.
    96 + size.to_string().len() + size
}

fn split_lines(bytes: &[u8]) -> Option<Vec<&[u8]>> {
    if bytes.is_empty() {
        return Some(Vec::new());
    }
    if !bytes.ends_with(b"\n") {
        return None;
    }
    let mut lines = Vec::new();
    let mut rest = bytes;
    while !rest.is_empty() {
        let newline = rest.iter().position(|byte| *byte == b'\n')?;
        lines.push(&rest[..newline]);
        rest = &rest[newline + 1..];
    }
    Some(lines)
}

fn fill_batch(
    git: &GitContext,
    root: &Path,
    results: &mut [Result<Option<String>, String>],
    group: &[PendingBlob],
) -> bool {
    let mut stdin = Vec::new();
    for blob in group {
        stdin.extend(blob.object.as_bytes());
        stdin.push(b'\n');
    }
    let Ok(output) = git::run_with_input(git, root, &["cat-file", "--batch"], Some(&stdin)) else {
        return false;
    };
    let Some(bodies) = parse_batch(&output, group.iter().map(|blob| blob.size)) else {
        return false;
    };
    for (blob, body) in group.iter().zip(bodies) {
        results[blob.index] = Ok(text_from_blob(body));
    }
    true
}

fn parse_batch(mut bytes: &[u8], sizes: impl IntoIterator<Item = usize>) -> Option<Vec<Vec<u8>>> {
    let mut bodies = Vec::new();
    for size in sizes {
        let newline = bytes.iter().position(|byte| *byte == b'\n')?;
        if bytes[..newline].ends_with(b" missing") || bytes.len() < newline + 1 + size + 1 {
            return None;
        }
        let start = newline + 1;
        if bytes.get(start + size) != Some(&b'\n') {
            return None;
        }
        bodies.push(bytes[start..start + size].to_vec());
        bytes = &bytes[start + size + 1..];
    }
    bytes.is_empty().then_some(bodies)
}

pub(super) fn marker(line: &str, size: usize) -> Option<u8> {
    let line = line.trim_end_matches(['\r', '\n']).as_bytes();
    let &first = line.first()?;
    if !matches!(first, b'<' | b'|' | b'=' | b'>') {
        return None;
    }
    let count = line.iter().take_while(|&&byte| byte == first).count();
    (count == size && (count == line.len() || (first != b'=' && line[count] == b' ')))
        .then_some(first)
}

pub(super) fn parse(text: &str, size: usize) -> Result<Vec<Conflict>, String> {
    let mut conflicts = Vec::new();
    let mut offset = 0;
    let mut start = None;
    let mut base = None;
    let mut separator = None;
    for line in text.split_inclusive('\n') {
        let end = offset + line.len();
        match (marker(line, size), start, base, separator) {
            (Some(b'<'), None, _, _) => start = Some((offset, end)),
            (Some(b'|'), Some(_), None, None) => base = Some((offset, end)),
            (Some(b'='), Some(_), _, None) => separator = Some((offset, end)),
            (Some(b'>'), Some((begin, ours)), base_line, Some((middle, theirs))) => {
                conflicts.push(Conflict {
                    span: begin..end,
                    ours: ours..base_line.map_or(middle, |(offset, _)| offset),
                    base: base_line.map(|(_, base_start)| base_start..middle),
                    theirs: theirs..offset,
                });
                start = None;
                base = None;
                separator = None;
            }
            (Some(b'<'), Some(_), _, _) => return Err(marker_error()),
            _ => {}
        }
        offset = end;
    }
    if start.is_some() {
        return Err(marker_error());
    }
    Ok(conflicts)
}

fn marker_error() -> String {
    "The file contains incomplete or nested conflict markers. Use Take Ours or Take Theirs, or edit the file externally.".into()
}

#[cfg(test)]
pub(super) fn combine(
    text: &str,
    conflicts: &[Conflict],
    edits: &[Option<String>],
) -> Option<String> {
    if conflicts.len() != edits.len() {
        return None;
    }
    let mut result = String::new();
    let mut end = 0;
    for (conflict, edit) in conflicts.iter().zip(edits) {
        result.push_str(&text[end..conflict.span.start]);
        result.push_str(edit.as_deref()?);
        end = conflict.span.end;
    }
    result.push_str(&text[end..]);
    Some(result)
}
