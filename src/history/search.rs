//! Full-repository Git history search (beyond the 10,000-commit loaded window).
use super::parse::parse;
use crate::{
    git::{self, GitContext},
    models::Commit,
};
use std::{
    collections::HashSet,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

const SEARCH_LIMIT: usize = 500;
const LOG_FORMAT: &str = "--format=%H%x00%P%x00%an%x00%ae%x00%aI%x00%B";

pub fn search_commits(
    git: &GitContext,
    root: &Path,
    query: &str,
    all_branches: bool,
    cancel: &AtomicBool,
) -> Result<Vec<Commit>, String> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let mut results = Vec::new();
    let mut seen = HashSet::new();

    // 1. Exact/prefix commit hash lookup when query looks like a hex object ID.
    if query.len() >= 4 && query.len() <= 40 && query.bytes().all(|b| b.is_ascii_hexdigit()) {
        let rev = format!("{query}^{{commit}}");
        if let Ok(bytes) = git::run_controlled(
            git,
            root,
            &["log", "-n", "1", "-z", LOG_FORMAT, "--end-of-options", &rev],
            Duration::from_secs(15),
            Some(cancel),
        ) {
            if let Ok(commits) = parse(&bytes) {
                for commit in commits {
                    if seen.insert(commit.hash.clone()) {
                        results.push(commit);
                    }
                }
            }
        }
    }

    if cancel.load(Ordering::Relaxed) {
        return Err("History search cancelled".into());
    }

    // 2. Search commit messages across full history.
    let grep_arg = format!("--grep={query}");
    let limit_arg = format!("--max-count={SEARCH_LIMIT}");
    let mut grep_args = vec![
        "log",
        "-z",
        "--fixed-strings",
        "--regexp-ignore-case",
        &limit_arg,
        LOG_FORMAT,
        &grep_arg,
    ];
    if all_branches {
        grep_args.push("--all");
    }
    let grep_bytes =
        git::run_controlled(git, root, &grep_args, Duration::from_secs(20), Some(cancel))?;
    for commit in parse(&grep_bytes)? {
        if results.len() >= SEARCH_LIMIT {
            break;
        }
        if seen.insert(commit.hash.clone()) {
            results.push(commit);
        }
    }

    if cancel.load(Ordering::Relaxed) {
        return Err("History search cancelled".into());
    }

    // 3. Also match authors if there is still room in the result cap.
    if results.len() < SEARCH_LIMIT {
        let remaining = format!("--max-count={}", SEARCH_LIMIT - results.len());
        let author_arg = format!("--author={query}");
        let mut author_args = vec![
            "log",
            "-z",
            "--fixed-strings",
            "--regexp-ignore-case",
            &remaining,
            LOG_FORMAT,
            &author_arg,
        ];
        if all_branches {
            author_args.push("--all");
        }
        let author_bytes = git::run_controlled(
            git,
            root,
            &author_args,
            Duration::from_secs(20),
            Some(cancel),
        )?;
        for commit in parse(&author_bytes)? {
            if results.len() >= SEARCH_LIMIT {
                break;
            }
            if seen.insert(commit.hash.clone()) {
                results.push(commit);
            }
        }
    }

    Ok(results)
}
