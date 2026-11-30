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
            for (version, stage) in review.versions.iter_mut().zip(1..=3) {
                if !review.stages[stage] {
                    continue;
                }
                let object = format!(":{stage}:{path}");
                *version = read_text_blob(git, root, &object)?;
            }
            if let Some(text) = review
                .text
                .as_deref()
                .filter(|_| review.conflicts.is_empty())
            {
                // The ort merge strategy saves the initial working tree, including
                // conflict markers, while the index still contains unmerged entries.
                let object = format!("AUTO_MERGE:{path}");
                if let Some(snapshot) = read_text_blob(git, root, &object).ok().flatten() {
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
        return Ok(
            String::from_utf8(git::run(git, root, &["cat-file", "blob", object])?)
                .ok()
                .filter(|text| !text.contains('\0')),
        );
    }
    Ok(None)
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
