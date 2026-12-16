//! Git bisect session detection and start/good/bad/reset commands.
use crate::git::{self, GitContext};
use crate::models::ChangeKind;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BisectState {
    /// Original branch or commit recorded in `BISECT_START`.
    pub start: String,
    /// Short current HEAD commit id for display.
    pub current_short: String,
    /// Whether at least one bad revision has been recorded.
    pub has_bad: bool,
    /// Number of good revisions recorded in `BISECT_LOG`.
    pub good_count: usize,
}

pub(crate) fn is_active(directory: &Path) -> Result<bool, String> {
    directory
        .join("BISECT_START")
        .try_exists()
        .map_err(|error| format!("Could not check bisect state: {error}"))
}

pub(crate) fn detect(directory: &Path, head: &str) -> Result<Option<BisectState>, String> {
    if !is_active(directory)? {
        return Ok(None);
    }
    let start = std::fs::read_to_string(directory.join("BISECT_START"))
        .map(|text| text.trim().to_owned())
        .unwrap_or_default();
    let log = std::fs::read_to_string(directory.join("BISECT_LOG")).unwrap_or_default();
    let mut has_bad = false;
    let mut good_count = 0usize;
    for line in log.lines().map(str::trim) {
        if line.starts_with("# bad:") {
            has_bad = true;
        } else if line.starts_with("# good:") {
            good_count += 1;
        }
    }
    let short_len = head.len().min(7);
    Ok(Some(BisectState {
        start,
        current_short: head[..short_len].to_owned(),
        has_bad,
        good_count,
    }))
}

pub fn start(
    git: &GitContext,
    root: &Path,
    bad: Option<&str>,
    good: Option<&str>,
) -> Result<String, String> {
    git::require_no_operation(git, root)?;
    let changes = git::load_changes(git, root)?;
    if changes
        .iter()
        .any(|change| change.kind != ChangeKind::Untracked)
    {
        return Err("Commit or stash local changes before starting bisect.".into());
    }
    let bad = bad.map(str::trim).filter(|value| !value.is_empty());
    let good = good.map(str::trim).filter(|value| !value.is_empty());
    validate_rev_opt(bad, "bad")?;
    validate_rev_opt(good, "good")?;

    let mut args = vec!["bisect", "start"];
    match (bad, good) {
        (Some(bad), Some(good)) => {
            args.push(bad);
            args.push(good);
        }
        (Some(bad), None) => {
            args.push(bad);
        }
        (None, Some(good)) => {
            args.push("HEAD");
            args.push(good);
        }
        (None, None) => {}
    }
    let output = git::text(git::run(git, root, &args)?)?;
    Ok(summarize_output(&output, "Bisect started"))
}

pub fn mark(git: &GitContext, root: &Path, good: bool) -> Result<String, String> {
    let directory = git::operation_directory(git, root)?;
    if !is_active(&directory)? {
        return Err("No bisect session is in progress.".into());
    }
    let verb = if good { "good" } else { "bad" };
    let output = git::text(git::run(git, root, &["bisect", verb])?)?;
    let fallback = if good {
        "Marked commit as good"
    } else {
        "Marked commit as bad"
    };
    Ok(summarize_output(&output, fallback))
}

pub fn reset(git: &GitContext, root: &Path) -> Result<(), String> {
    let directory = git::operation_directory(git, root)?;
    if !is_active(&directory)? {
        return Err("No bisect session is in progress.".into());
    }
    git::run(git, root, &["bisect", "reset"]).map(|_| ())
}

fn validate_rev_opt(rev: Option<&str>, label: &str) -> Result<(), String> {
    if let Some(value) = rev {
        if value.starts_with('-') || value.chars().any(char::is_whitespace) {
            return Err(format!(
                "Enter a valid {label} revision before starting bisect."
            ));
        }
    }
    Ok(())
}

/// Git 2.56 quotes the term: `is the first 'bad' commit`. Older Git does not.
fn reports_first_bad_commit(line: &str) -> bool {
    line.contains("is the first bad commit") || line.contains("is the first 'bad' commit")
}

fn summarize_output(output: &str, fallback: &str) -> String {
    for line in output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        if reports_first_bad_commit(line) {
            return line.to_owned();
        }
    }
    for line in output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        if line.starts_with("Bisecting:") || line.starts_with("status:") {
            return line.to_owned();
        }
    }
    output
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| fallback.to_owned())
}

#[cfg(test)]
mod tests;
