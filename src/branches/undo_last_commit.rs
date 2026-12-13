use std::path::Path;

use super::{reset_delete::reset_to_commit, ResetStrategy};
use crate::git::{self, GitContext};

#[derive(Clone, Debug)]
pub(crate) struct UndoPreview {
    pub branch: String,
    pub head: String,
    pub target: String,
    pub has_staged_changes: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum UndoRetention {
    Staged,
    Unstaged,
}

pub(crate) fn preview_undo_last_commit(
    git: &GitContext,
    root: &Path,
) -> Result<UndoPreview, String> {
    git::require_no_operation(git, root)?;
    let branch = git::head_branch_name(git, root)?
        .ok_or("Check out a local branch to undo its last commit.")?;
    let head = git::head_oid(git, root)?;
    let ancestry = git::text(git::run(
        git,
        root,
        &["rev-list", "--parents", "--max-count=1", &head, "--"],
    )?)?;
    let commits: Vec<_> = ancestry.split_whitespace().collect();
    let target = match commits.as_slice() {
        [_] => return Err("The last commit has no available parent to reset to.".into()),
        [commit, parent] if *commit == head && git::is_object_id(parent) => parent.to_string(),
        [_, _, _, ..] => return Err("Undo Last Commit is unavailable for merge commits.".into()),
        _ => return Err("Git returned an invalid commit object ID.".into()),
    };
    if git::is_published(git, root, &head)? {
        return Err(
            "Undo Last Commit is unavailable for commits contained in a remote-tracking branch."
                .into(),
        );
    }
    let has_staged_changes = !git::run(
        git,
        root,
        &[
            "diff",
            "--cached",
            "--name-only",
            "-z",
            "--no-ext-diff",
            "--ignore-submodules=none",
            &head,
            "--",
        ],
    )?
    .is_empty();
    Ok(UndoPreview {
        branch,
        head,
        target,
        has_staged_changes,
    })
}

pub(crate) fn undo_last_commit(
    git: &GitContext,
    root: &Path,
    expected: &UndoPreview,
    retention: UndoRetention,
) -> Result<(), String> {
    let current = preview_undo_last_commit(git, root)?;
    if current.head != expected.head
        || current.branch != expected.branch
        || current.target != expected.target
    {
        return Err(
            "HEAD or the current branch changed. Open Undo Last Commit to review it again.".into(),
        );
    }
    let strategy = match retention {
        UndoRetention::Staged => ResetStrategy::Soft,
        UndoRetention::Unstaged if !expected.has_staged_changes && !current.has_staged_changes => {
            ResetStrategy::Mixed
        }
        UndoRetention::Unstaged => {
            return Err(
                "The index contains staged changes. Choose Keep Staged to preserve them.".into(),
            );
        }
    };
    reset_to_commit(git, root, &expected.target, strategy)
}

#[cfg(test)]
mod tests;
