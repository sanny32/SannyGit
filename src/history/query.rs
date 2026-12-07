use super::{
    parse::{parse, prepare},
    Basis, Cursor, JournalWalk, Page, Scope, HISTORY_LIMIT, PAGE_SIZE, REF_LIMIT,
};
use crate::git::{self, is_object_id as valid_hash, GitContext};
use crate::models::Commit;
use std::{
    collections::HashSet,
    io::Read,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
fn check_cancel(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        Err("History loading cancelled".into())
    } else {
        Ok(())
    }
}

fn run(
    git: &GitContext,
    root: &Path,
    args: &[&str],
    cancel: &AtomicBool,
) -> Result<Vec<u8>, String> {
    git::run_controlled(git, root, args, Duration::from_secs(15), Some(cancel))
}

fn boundary(
    git: &GitContext,
    root: &Path,
    name: &str,
    cancel: &AtomicBool,
) -> Result<Vec<u8>, String> {
    let path = git::text(run(git, root, &["rev-parse", "--git-path", name], cancel)?)?;
    let file = match std::fs::File::open(root.join(path.strip_suffix('\n').unwrap_or(&path))) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("Cannot inspect history boundaries: {error}")),
    };
    let mut bytes = Vec::new();
    file.take(2 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Cannot read history boundaries: {error}"))?;
    if bytes.len() > 2 * 1024 * 1024 {
        return Err("History boundary metadata exceeds the 2 MiB limit".into());
    }
    check_cancel(cancel)?;
    Ok(bytes)
}

fn basis(
    git: &GitContext,
    root: &Path,
    all: bool,
    tag: Option<&str>,
    cancel: &AtomicBool,
) -> Result<Basis, String> {
    let head = git::text(run(
        git,
        root,
        &["rev-parse", "--revs-only", "HEAD"],
        cancel,
    )?)?
    .trim()
    .to_owned();
    if !head.is_empty() && !valid_hash(&head) {
        return Err("Invalid history HEAD".into());
    }
    let refs = list_refs(git, root, all, tag, cancel)?;
    Ok(Basis {
        head,
        refs,
        shallow: boundary(git, root, "shallow", cancel)?,
        grafts: boundary(git, root, "info/grafts", cancel)?,
    })
}

fn list_refs(
    git: &GitContext,
    root: &Path,
    all: bool,
    tag: Option<&str>,
    cancel: &AtomicBool,
) -> Result<Vec<u8>, String> {
    let mut args = vec![
        "for-each-ref",
        "--sort=refname",
        "--count=5001",
        "--format=%(refname)%00%(objectname)%00%(symref)%00",
    ];
    if !all {
        args.push("refs/replace/");
        args.extend(tag);
    }
    let refs = run(git, root, &args, cancel)?;
    if refs
        .split(|byte| *byte == b'\n')
        .filter(|row| !row.is_empty())
        .count()
        > REF_LIMIT
    {
        return Err("History exceeds the 5,000-ref snapshot limit".into());
    }
    Ok(refs)
}

/// Identity of every ref. Automatic refresh compares it with the last history read.
pub(crate) fn ref_identity(git: &GitContext, root: &Path) -> Result<Vec<u8>, String> {
    list_refs(git, root, true, None, &AtomicBool::new(false))
}

fn verify(
    git: &GitContext,
    root: &Path,
    cursor: &Cursor,
    cancel: &AtomicBool,
) -> Result<(), String> {
    if basis(
        git,
        root,
        cursor.all_branches,
        cursor.tag.as_deref(),
        cancel,
    )? != cursor.basis
    {
        return Err("History changed (HEAD, refs or history boundaries). Reload before loading more; existing rows are retained.".into());
    }
    Ok(())
}

const REWRITTEN_LIMIT: &str = "--max-count=30";

fn fatal_git(error: &str) -> bool {
    error.contains("Operation cancelled")
        || error.contains("Cannot start Git")
        || error.contains("Git operation timed out")
}

fn optional_commit(
    git: &GitContext,
    root: &Path,
    revision: &str,
    cancel: &AtomicBool,
) -> Result<Option<String>, String> {
    check_cancel(cancel)?;
    match run(
        git,
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            revision,
        ],
        cancel,
    ) {
        Ok(bytes) => {
            let text = git::text(bytes)?.trim().to_owned();
            Ok(valid_hash(&text).then_some(text))
        }
        Err(error) if fatal_git(&error) => Err(error),
        Err(_) => Ok(None),
    }
}

fn revision_name(name: &str) -> Option<String> {
    let suffix = name
        .strip_prefix("refs/heads/")
        .or_else(|| name.strip_prefix("refs/remotes/"))?;
    if suffix.is_empty()
        || suffix.ends_with('/')
        || suffix.contains([' ', '\n', '\t', '\\', '^', '~', ':', '?', '*', '['])
        || suffix.contains("..")
        || suffix.contains("@{")
    {
        return None;
    }
    Some(format!("{name}^{{commit}}"))
}

fn reflog_tips(git: &GitContext, root: &Path, cancel: &AtomicBool) -> Result<Vec<String>, String> {
    check_cancel(cancel)?;
    match run(
        git,
        root,
        &["rev-list", "-g", REWRITTEN_LIMIT, "HEAD"],
        cancel,
    ) {
        Ok(bytes) => commit_ids(&git::text(bytes)?),
        Err(error) if fatal_git(&error) => Err(error),
        Err(_) => Ok(Vec::new()),
    }
}

fn commit_ids(text: &str) -> Result<Vec<String>, String> {
    let mut ids = Vec::new();
    for id in text.lines() {
        let id = id.trim();
        if id.is_empty() {
            continue;
        }
        if !valid_hash(id) {
            return Err("Invalid history commit".into());
        }
        ids.push(id.to_owned());
    }
    Ok(ids)
}

fn extra_tips(
    git: &GitContext,
    root: &Path,
    head: &str,
    walk: &JournalWalk,
    cancel: &AtomicBool,
) -> Result<Vec<String>, String> {
    let mut tips = Vec::new();
    if walk.incoming {
        if let Some(hash) = optional_commit(git, root, "@{upstream}", cancel)? {
            tips.push(hash);
        }
    }
    if walk.rewritten {
        tips.extend(reflog_tips(git, root, cancel)?);
    }
    if let Some(name) = walk.auxiliary.as_deref().and_then(revision_name) {
        if let Some(hash) = optional_commit(git, root, &name, cancel)? {
            tips.push(hash);
        }
    }
    tips.retain(|hash| hash != head);
    tips.sort();
    tips.dedup();
    Ok(tips)
}

fn merge_bases(
    git: &GitContext,
    root: &Path,
    head: &str,
    extras: &[String],
    cancel: &AtomicBool,
) -> Result<Vec<String>, String> {
    let mut args = vec!["merge-base", "--all", head];
    args.extend(extras.iter().map(String::as_str));
    match run(git, root, &args, cancel) {
        Ok(bytes) => commit_ids(&git::text(bytes)?),
        Err(error) if fatal_git(&error) => Err(error),
        Err(_) => Ok(Vec::new()),
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "pass the worker Git context explicitly"
)]
pub(super) fn first_with_limits(
    git: &GitContext,
    root: &Path,
    scope: Scope<'_>,
    requested: usize,
    keep: &[String],
    page_size: usize,
    limit: usize,
    cancel: &AtomicBool,
) -> Result<Page, String> {
    if page_size == 0 || page_size > PAGE_SIZE || limit == 0 || limit > HISTORY_LIMIT {
        return Err("Invalid history page limits".into());
    }
    let (all, tag, file, walk) = match scope {
        Scope::Branches(all) => (all, None, None, None),
        Scope::Tag(tag) => (false, Some(tag), None, None),
        Scope::File(file) => (false, None, Some(file), None),
        Scope::Walk(walk) => (false, None, None, Some(walk)),
    };
    let initial = basis(git, root, all, tag, cancel)?;
    let tag_commit = tag
        .map(|tag| -> Result<String, String> {
            tag.strip_prefix("refs/tags/")
                .or_else(|| tag.strip_prefix("refs/remotes/"))
                .or_else(|| tag.strip_prefix("refs/heads/"))
                .filter(|name| !name.is_empty())
                .ok_or("Select a branch or tag to open its history.")?;
            let revision = format!("{tag}^{{commit}}");
            let output = run(
                git,
                root,
                &["rev-parse", "--verify", "--end-of-options", &revision],
                cancel,
            )
            .map_err(|error| format!("Could not resolve '{tag}' to a commit.\n{error}"))?;
            let commit = git::text(output)?.trim().to_owned();
            if !valid_hash(&commit) {
                return Err("Git returned an invalid commit ID.".into());
            }
            Ok(commit)
        })
        .transpose()?;
    let count = format!("--max-count={}", limit + 1);
    let extras = match walk {
        Some(walk) => extra_tips(git, root, &initial.head, walk, cancel)?,
        None => Vec::new(),
    };
    let excluded = if walk.is_some_and(|walk| !walk.common)
        && !extras.is_empty()
        && !initial.head.is_empty()
    {
        merge_bases(git, root, &initial.head, &extras, cancel)?
    } else {
        Vec::new()
    };
    let output = if let Some(file) = file {
        if initial.head.is_empty() {
            String::new()
        } else {
            git::text(run(
                git,
                root,
                &[
                    "log",
                    "--format=%H",
                    "--no-patch",
                    "--no-decorate",
                    "--no-notes",
                    "--no-show-signature",
                    "--topo-order",
                    "--follow",
                    &count,
                    &initial.head,
                    "--",
                    file,
                ],
                cancel,
            )?)?
        }
    } else {
        let mut args = vec!["rev-list", "--topo-order", count.as_str()];
        if all {
            args.push("--all");
        }
        if !initial.head.is_empty() {
            args.push(&initial.head);
        }
        args.extend(extras.iter().map(String::as_str));
        args.extend(tag_commit.as_deref());
        if !excluded.is_empty() {
            args.push("--not");
            args.extend(excluded.iter().map(String::as_str));
        }
        args.push("--");
        if initial.head.is_empty() && !all && tag_commit.is_none() && extras.is_empty() {
            String::new()
        } else {
            git::text(run(git, root, &args, cancel)?)?
        }
    };
    let mut ids = Vec::new();
    let mut seen = HashSet::new();
    for id in output.lines() {
        if !valid_hash(id) || !seen.insert(id.to_owned()) {
            return Err("Invalid or duplicate history snapshot ID".into());
        }
        ids.push(id.to_owned());
    }
    let capped = ids.len() > limit;
    ids.truncate(limit);
    if let Some(target) = tag_commit.as_ref().filter(|target| !ids.contains(target)) {
        if !capped {
            return Err("The selected tag is missing from the history snapshot.".into());
        }
        // Keep the tag selectable even when the bounded topological walk ends before it.
        ids.pop();
        ids.push(target.clone());
    }
    let selected_end = keep
        .iter()
        .chain(std::iter::once(&initial.head))
        .chain(tag_commit.iter())
        .filter_map(|id| ids.iter().position(|hash| hash == id))
        .map(|index| index + 1)
        .max()
        .unwrap_or(0);
    let end = requested.max(page_size).max(selected_end).min(ids.len());
    let cursor = Cursor {
        basis: initial,
        all_branches: all,
        tag: tag.map(str::to_owned),
        tag_commit,
        ids,
        next: 0,
        capped,
        page_size,
        walk: walk.cloned().unwrap_or_default(),
        walk_applied: walk.is_some(),
    };
    read_to(git, root, cursor, Vec::new(), end, cancel)
}

pub(super) fn read_to(
    git: &GitContext,
    root: &Path,
    mut cursor: Cursor,
    mut commits: Vec<Commit>,
    end: usize,
    cancel: &AtomicBool,
) -> Result<Page, String> {
    // The first page already captured its basis; subsequent pages verify it before reading.
    if cursor.next > 0 {
        verify(git, root, &cursor, cancel)?;
    }
    while cursor.next < end {
        check_cancel(cancel)?;
        let next = (cursor.next + cursor.page_size).min(end);
        let ids = &cursor.ids[cursor.next..next];
        let input = format!("{}\n", ids.join("\n"));
        let mut batch = parse(&git::run_with_input_controlled(
            git,
            root,
            &[
                "log",
                "--no-walk=unsorted",
                "--no-patch",
                "--no-decorate",
                "--no-notes",
                "--no-show-signature",
                "--encoding=UTF-8",
                "-z",
                "--format=tformat:%H%x00%P%x00%an%x00%ae%x00%aI%x00%B",
                "--stdin",
            ],
            input.as_bytes(),
            cancel,
        )?)?;
        if batch.len() != ids.len() || !batch.iter().zip(ids).all(|(commit, id)| commit.hash == *id)
        {
            return Err("Git returned a different history page. Reload before retrying.".into());
        }
        commits.append(&mut batch);
        cursor.next = next;
    }
    verify(git, root, &cursor, cancel)?;
    check_cancel(cancel)?;
    let truncated = cursor.has_more() || cursor.capped;
    Ok(Page {
        history: prepare(commits, truncated),
        cursor,
    })
}
