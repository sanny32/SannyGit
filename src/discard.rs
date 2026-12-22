//! Destructive file operations on reviewed working copies and index entries.
mod fs_state;

use crate::git::GitContext;
use crate::{
    git,
    models::{ChangeFile, ChangeKind},
};
pub(crate) use fs_state::{file_state, safe_path, Contents, FileState};
use std::{collections::BTreeSet, path::Path};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Restore,
    DeleteUntracked,
    RestoreHead,
    Remove,
}

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::Restore => "Restore File",
            Self::DeleteUntracked => "Delete File",
            Self::RestoreHead => "Discard Merge Changes",
            Self::Remove => "Remove File",
        }
    }
    pub fn explanation(self) -> &'static str {
        match self {
            Self::Restore => "Replace this file's working copy with its index version. Unstaged edits are lost. Staged contents and other files are kept. Use Unstage separately to remove changes from the index.",
            Self::DeleteUntracked => "Delete this untracked file or symbolic link directly from disk, bypassing the Trash. The index does not protect its current contents. Staged contents and other paths are kept. A link's target is not deleted.",
            Self::RestoreHead => "Restore this path to its pre-merge version in HEAD. Its working copy, staged changes and conflict stages will be replaced. A path absent from HEAD will be removed.",
            Self::Remove => "Delete this tracked file from the working tree and stage its removal. Local edits and any conflict stages for this path will be lost.",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prepared {
    pub path: String,
    pub action: Action,
    head: Vec<u8>,
    index: Vec<u8>,
    status: Vec<u8>,
    file: FileState,
    merging: bool,
}

pub(crate) fn index_entry(git: &GitContext, root: &Path, path: &str) -> Result<Vec<u8>, String> {
    let entry = git::run(git, root, &["ls-files", "--stage", "-z", "--", path])?;
    if entry.is_empty() {
        return Ok(entry);
    }
    let records = entry.strip_suffix(&[0]).ok_or("Truncated index entry")?;
    for record in records.split(|byte| *byte == 0) {
        let tab = record
            .iter()
            .position(|byte| *byte == b'\t')
            .ok_or("Invalid index entry")?;
        let header = &record[..tab];
        let name = &record[tab + 1..];
        let fields: Vec<_> = header.split(|byte| *byte == b' ').collect();
        if name != path.as_bytes()
            || fields.len() != 3
            || !matches!(fields[2], b"0" | b"1" | b"2" | b"3")
        {
            return Err("Select one file, not a directory.".into());
        }
        if fields[0] == b"160000" {
            return Err("Use Remote → Submodule → Reset… to discard submodule changes.".into());
        }
        if !matches!(fields[0], b"100644" | b"100755" | b"120000") {
            return Err(
                "Discarding submodules or unsupported index modes is not supported.".into(),
            );
        }
    }
    Ok(entry)
}

pub fn prepare(git: &GitContext, root: &Path, path: &str) -> Result<Prepared, String> {
    prepare_action(git, root, path, false, false)
}

pub(crate) fn prepare_action(
    git: &GitContext,
    root: &Path,
    path: &str,
    remove: bool,
    merging: bool,
) -> Result<Prepared, String> {
    let mut review = Review::read(git, root, merging)?;
    review.prepare(git, root, path, remove)
}

struct Review {
    merging: bool,
    head: Vec<u8>,
    changes: Vec<ChangeFile>,
    ignored: Option<BTreeSet<String>>,
}

impl Review {
    fn read(git: &GitContext, root: &Path, merging: bool) -> Result<Self, String> {
        if git::check_operation(git, root, merging)? != merging {
            return Err(
                "The merge state changed. Refresh and review the selected files again.".into(),
            );
        }
        Ok(Self {
            merging,
            changes: git::load_changes(git, root)?,
            head: review_head(git, root)?,
            ignored: None,
        })
    }

    fn prepare(
        &mut self,
        git: &GitContext,
        root: &Path,
        path: &str,
        remove: bool,
    ) -> Result<Prepared, String> {
        let target = safe_path(root, path)?;
        let merging = self.merging;
        let changes: Vec<_> = self
            .changes
            .iter()
            .filter(|change| change.path == path)
            .collect();
        let ignored = if changes.is_empty() {
            if self.ignored.is_none() {
                self.ignored = Some(
                    git::ignored_changes(git, root)?
                        .into_iter()
                        .map(|change| change.path)
                        .collect(),
                );
            }
            self.ignored
                .as_ref()
                .is_some_and(|paths| paths.contains(path))
        } else {
            false
        };
        if changes.is_empty() && !ignored {
            return Err("This file no longer has changes. Refresh before retrying.".into());
        }
        if !merging
            && changes
                .iter()
                .any(|change| change.kind == ChangeKind::Conflicted)
        {
            return Err("Resolve conflicts outside SannyGit before discarding changes.".into());
        }
        let index = index_entry(git, root, path)?;
        let action = if remove {
            if index.is_empty()
                && !changes
                    .iter()
                    .any(|change| change.kind == ChangeKind::Deleted && change.staged)
            {
                return Err("Select a tracked file to remove.".into());
            }
            if index.is_empty() && file_state(&target)?.contents != Contents::Missing {
                return Err("The staged deletion has a new working copy. Review that untracked file separately.".into());
            }
            Action::Remove
        } else if merging
            && changes
                .iter()
                .any(|change| change.staged || change.kind == ChangeKind::Conflicted)
        {
            if changes.iter().any(|change| change.original_path.is_some()) {
                return Err(
                    "Review both paths of a merge rename before restoring them with Git.".into(),
                );
            }
            Action::RestoreHead
        } else if ignored
            || (index.is_empty()
                && changes
                    .iter()
                    .any(|change| change.kind == ChangeKind::Untracked))
        {
            Action::DeleteUntracked
        } else if !index.is_empty() && changes.iter().any(|change| change.unstaged) {
            Action::Restore
        } else {
            return Err("There are no supported unstaged changes for this path. Use Unstage separately for staged changes.".into());
        };
        let file = file_state(&target)?;
        if action == Action::DeleteUntracked && file.contents == Contents::Missing {
            return Err("The untracked file no longer exists. Refresh before retrying.".into());
        }
        Ok(Prepared {
            path: path.into(),
            action,
            file,
            merging,
            index,
            head: self.head.clone(),
            status: path_status(git, root, path)?,
        })
    }
}

fn review_head(git: &GitContext, root: &Path) -> Result<Vec<u8>, String> {
    git::run(
        git,
        root,
        &["rev-parse", "--revs-only", "HEAD", "MERGE_HEAD"],
    )
}

fn path_status(git: &GitContext, root: &Path, path: &str) -> Result<Vec<u8>, String> {
    let mut args = git::status_args();
    args.extend_from_slice(&["--", path]);
    git::run(git, root, &args)
}

#[cfg(test)]
pub fn execute(git: &GitContext, root: &Path, expected: &Prepared) -> Result<(), String> {
    execute_reviewed(git, root, expected, false)
}

fn execute_reviewed(
    git: &GitContext,
    root: &Path,
    expected: &Prepared,
    batch: bool,
) -> Result<(), String> {
    // For ordinary tracked restores, the batch preflight already classified
    // the action. Recheck the path and repository state just before writing.
    let unchanged = if batch && expected.action == Action::Restore && !expected.merging {
        let target = safe_path(root, &expected.path)?;
        !git::check_operation(git, root, false)?
            && review_head(git, root)? == expected.head
            && index_entry(git, root, &expected.path)? == expected.index
            && path_status(git, root, &expected.path)? == expected.status
            && file_state(&target)? == expected.file
    } else {
        prepare_action(
            git,
            root,
            &expected.path,
            expected.action == Action::Remove,
            expected.merging,
        )? == *expected
    };
    if !unchanged {
        return Err(
            "The file, index or HEAD changed after review. Reopen Discard and confirm again."
                .into(),
        );
    }
    let target = safe_path(root, &expected.path)?;
    match expected.action {
        Action::RestoreHead => {
            return git::run(
                git,
                root,
                &[
                    "restore",
                    "--source=HEAD",
                    "--staged",
                    "--worktree",
                    "--no-recurse-submodules",
                    "--",
                    &expected.path,
                ],
            )
            .map(|_| ());
        }
        Action::Remove => {
            return git::run(
                git,
                root,
                &["rm", "-f", "--ignore-unmatch", "--", &expected.path],
            )
            .map(|_| ());
        }
        Action::Restore => {
            git::run(git, root, &["restore", "--worktree", "--no-recurse-submodules", "--", &expected.path])
            .map_err(|error| format!("File restoration did not complete: {error}. Inspect the refreshed file before retrying."))?;
        }
        Action::DeleteUntracked => {
            let result = if matches!(expected.file.contents, Contents::Directory { .. }) {
                std::fs::remove_dir_all(&target)
            } else {
                #[cfg(windows)]
                {
                    use std::os::windows::fs::FileTypeExt;
                    let metadata = target
                        .symlink_metadata()
                        .map_err(|error| format!("Cannot inspect file before deletion: {error}"))?;
                    if metadata.file_type().is_symlink_dir() {
                        std::fs::remove_dir(&target)
                    } else {
                        std::fs::remove_file(&target)
                    }
                }
                #[cfg(not(windows))]
                {
                    std::fs::remove_file(&target)
                }
            };
            result.map_err(|error| format!("Could not delete the selected path: {error}"))?;
        }
    }
    if index_entry(git, root, &expected.path)? != expected.index {
        return Err("The file operation completed, but its index entry changed externally. Inspect the repository before retrying.".into());
    }
    Ok(())
}

pub(crate) fn prepare_many(
    git: &GitContext,
    root: &Path,
    paths: &[String],
    remove: bool,
    merging: bool,
) -> Result<Vec<Prepared>, String> {
    let mut review = Review::read(git, root, merging)?;
    paths
        .iter()
        .map(|path| review.prepare(git, root, path, remove))
        .collect()
}

/// Validate every reviewed path before starting; report partial completion on I/O failure.
pub fn execute_many(git: &GitContext, root: &Path, expected: &[Prepared]) -> Result<(), String> {
    let first = expected.first().ok_or("Select files first.")?;
    let mut review = Review::read(git, root, first.merging)?;
    for entry in expected {
        if review.prepare(git, root, &entry.path, entry.action == Action::Remove)? != *entry {
            return Err(format!("{} changed after review. Reopen Discard and confirm again. No files were discarded.", entry.path));
        }
    }
    for (completed, entry) in expected.iter().enumerate() {
        execute_reviewed(git, root, entry, expected.len() > 1).map_err(|error| {
            format!(
                "Discard stopped at {} after {completed} of {} files completed. {error}",
                entry.path,
                expected.len()
            )
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
