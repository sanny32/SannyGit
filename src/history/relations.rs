use crate::git::{self, is_object_id as valid_hash, GitContext};
use crate::models::CommitRelation;
use std::{
    collections::HashMap,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

const RELATION_LIMIT: &str = "--max-count=500";
const REWRITTEN_LIMIT: &str = "--max-count=30";
const RECYCLABLE_LIMIT: &str = "--max-count=50";

pub(super) struct WalkHints {
    pub(super) extras: Vec<String>,
    pub(super) selected_tips: Vec<String>,
    pub(super) relations: HashMap<String, CommitRelation>,
}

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

fn fatal_git(error: &str) -> bool {
    error.contains("Operation cancelled")
        || error.contains("Cannot start Git")
        || error.contains("Git operation timed out")
}

pub(super) fn optional_commit(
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

pub(super) fn revision_name(name: &str) -> Option<String> {
    let suffix = name
        .strip_prefix("refs/heads/")
        .or_else(|| name.strip_prefix("refs/remotes/"))
        .or_else(|| name.strip_prefix("refs/tags/"))?;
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

pub(super) fn commit_ids(text: &str) -> Result<Vec<String>, String> {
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

fn rev_list_optional(
    git: &GitContext,
    root: &Path,
    args: &[&str],
    cancel: &AtomicBool,
) -> Result<Vec<String>, String> {
    check_cancel(cancel)?;
    match run(git, root, args, cancel) {
        Ok(bytes) => commit_ids(&git::text(bytes)?),
        Err(error) if fatal_git(&error) => Err(error),
        Err(_) => Ok(Vec::new()),
    }
}

pub(super) fn recyclable_tips(
    git: &GitContext,
    root: &Path,
    cancel: &AtomicBool,
) -> Result<Vec<String>, String> {
    rev_list_optional(
        git,
        root,
        &[
            "rev-list",
            "--reflog",
            RECYCLABLE_LIMIT,
            "--not",
            "--branches",
            "--tags",
            "--remotes",
        ],
        cancel,
    )
}

pub(super) fn collect_walk_hints(
    git: &GitContext,
    root: &Path,
    head: &str,
    walk: Option<&super::JournalWalk>,
    include_recyclable: bool,
    cancel: &AtomicBool,
) -> Result<WalkHints, String> {
    let mut extras = Vec::new();
    let mut selected_tips = Vec::new();
    let mut relations = HashMap::new();

    let upstream = if !head.is_empty() {
        optional_commit(git, root, "@{upstream}", cancel)?
    } else {
        None
    };

    if let Some(up) = upstream.as_deref() {
        if up != head {
            let outgoing_range = format!("{up}..{head}");
            for hash in rev_list_optional(
                git,
                root,
                &["rev-list", RELATION_LIMIT, &outgoing_range],
                cancel,
            )? {
                relations.insert(hash, CommitRelation::Outgoing);
            }
            let incoming_range = format!("{head}..{up}");
            for hash in rev_list_optional(
                git,
                root,
                &["rev-list", RELATION_LIMIT, &incoming_range],
                cancel,
            )? {
                relations.entry(hash).or_insert(CommitRelation::Incoming);
            }
        }
    }

    if let Some(walk) = walk {
        for reference in &walk.selected_refs {
            if let Some(rev) = revision_name(reference) {
                if let Some(hash) = optional_commit(git, root, &rev, cancel)? {
                    selected_tips.push(hash);
                }
            }
        }
        selected_tips.sort();
        selected_tips.dedup();

        if walk.incoming {
            if let Some(up) = &upstream {
                extras.push(up.clone());
            }
        }
        if walk.rewritten {
            let reflog = rev_list_optional(
                git,
                root,
                &["rev-list", "-g", REWRITTEN_LIMIT, "HEAD"],
                cancel,
            )?;
            if !reflog.is_empty() && !head.is_empty() {
                let mut args = vec!["rev-list", "--max-count=200"];
                args.extend(reflog.iter().map(String::as_str));
                args.push("--not");
                args.push(head);
                if let Some(up) = upstream.as_deref() {
                    args.push(up);
                }
                for hash in rev_list_optional(git, root, &args, cancel)? {
                    relations.entry(hash).or_insert(CommitRelation::Rewritten);
                }
            }
            extras.extend(reflog);
        }
        if let Some(name) = walk.auxiliary.as_deref().and_then(revision_name) {
            if let Some(hash) = optional_commit(git, root, &name, cancel)? {
                if !head.is_empty() && hash != head {
                    let aux_range = format!("{head}..{hash}");
                    for commit_hash in rev_list_optional(
                        git,
                        root,
                        &["rev-list", RELATION_LIMIT, &aux_range],
                        cancel,
                    )? {
                        relations
                            .entry(commit_hash)
                            .or_insert(CommitRelation::Incoming);
                    }
                }
                extras.push(hash);
            }
        }
    }

    if include_recyclable || walk.is_some_and(|w| w.recyclable) {
        let recyclable = recyclable_tips(git, root, cancel)?;
        for hash in &recyclable {
            relations
                .entry(hash.clone())
                .or_insert(CommitRelation::Recyclable);
        }
        extras.extend(recyclable);
    }

    extras.retain(|hash| hash != head);
    extras.sort();
    extras.dedup();

    Ok(WalkHints {
        extras,
        selected_tips,
        relations,
    })
}

pub fn resolve_commit(git: &GitContext, root: &Path, revision: &str) -> Result<String, String> {
    let rev = revision.trim();
    if rev.is_empty() {
        return Err("Enter a commit ID, branch, or tag to reveal.".into());
    }
    if rev.starts_with('-') || rev.contains('\0') {
        return Err("Invalid commit or reference name.".into());
    }
    let spec = format!("{rev}^{{commit}}");
    let output = git::run(
        git,
        root,
        &["rev-parse", "--verify", "--end-of-options", &spec],
    )
    .map_err(|_| format!("Commit or reference '{rev}' was not found."))?;
    let hash = git::text(output)?.trim().to_owned();
    if !valid_hash(&hash) {
        return Err(format!("'{rev}' did not resolve to a valid commit ID."));
    }
    Ok(hash)
}
