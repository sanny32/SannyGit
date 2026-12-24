//! Move untracked files aside when a pull would otherwise abort.
//!
//! `git merge` refuses to replace an untracked non-ignored worktree file with
//! the file from the fetched commit, even when that file was only generated
//! locally (for example `Cargo.lock` before it was added upstream). Ignored
//! files that collide with incoming tracked paths are overwritten directly by
//! `git merge --overwrite-ignore`.

use super::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static ASIDE_SEQ: AtomicU64 = AtomicU64::new(0);

/// Files moved out of the worktree. Drop puts them back unless the pull kept
/// the incoming versions.
pub(super) struct UntrackedAside {
    directory: PathBuf,
    moved: Vec<(PathBuf, PathBuf)>,
    armed: bool,
}

impl UntrackedAside {
    fn none() -> Self {
        Self {
            directory: PathBuf::new(),
            moved: Vec::new(),
            armed: false,
        }
    }

    /// Incoming files stay. Local copies in the aside directory are removed.
    pub(super) fn keep_incoming(mut self) {
        self.armed = false;
        if !self.directory.as_os_str().is_empty() {
            let _ = std::fs::remove_dir_all(&self.directory);
            if let Some(parent) = self.directory.parent() {
                let _ = std::fs::remove_dir(parent);
            }
        }
        self.moved.clear();
    }
}

impl Drop for UntrackedAside {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        let mut leftover = false;
        for (original, backup) in self.moved.iter().rev() {
            if original.symlink_metadata().is_ok() {
                leftover = true;
                continue;
            }
            if let Some(parent) = original.parent() {
                if std::fs::create_dir_all(parent).is_err() {
                    leftover = true;
                    continue;
                }
            }
            if std::fs::rename(backup, original).is_err() {
                leftover = true;
            }
        }
        if !leftover && !self.directory.as_os_str().is_empty() {
            let _ = std::fs::remove_dir_all(&self.directory);
            if let Some(parent) = self.directory.parent() {
                let _ = std::fs::remove_dir(parent);
            }
        }
    }
}

/// Move untracked, non-ignored files that exist in `fetched` out of the worktree.
/// Detection failure leaves the worktree unchanged so the merge can still run.
pub(super) fn relocate_untracked_collisions(
    git: &GitContext,
    root: &Path,
    fetched: &str,
    cancel: &AtomicBool,
) -> Result<UntrackedAside, String> {
    let paths = match colliding_untracked(git, root, fetched, cancel) {
        Ok(paths) => paths,
        Err(_) => return Ok(UntrackedAside::none()),
    };
    if paths.is_empty() {
        return Ok(UntrackedAside::none());
    }
    let git_dir = git::operation_directory(git, root)?;
    let parent = git_dir.join("sannygit-pull-aside");
    std::fs::create_dir_all(&parent).map_err(|error| {
        format!("Could not prepare a temporary directory for untracked files: {error}")
    })?;
    let directory = parent.join(format!(
        "{}-{}",
        std::process::id(),
        ASIDE_SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir(&directory).map_err(|error| {
        format!("Could not prepare a temporary directory for untracked files: {error}")
    })?;
    let mut aside = UntrackedAside {
        directory,
        moved: Vec::with_capacity(paths.len()),
        armed: true,
    };
    for (index, path) in paths.iter().enumerate() {
        let source = crate::discard::safe_path(root, path)?;
        let metadata = match std::fs::symlink_metadata(&source) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(format!(
                    "Could not inspect untracked file {path} before pulling: {error}"
                ));
            }
        };
        if metadata.is_dir() {
            return Err(format!(
                "Untracked directory {path} would be replaced by the incoming commit. Move it aside, then pull again."
            ));
        }
        let backup = aside.directory.join(index.to_string());
        std::fs::rename(&source, &backup).map_err(|error| {
            format!(
                "Could not move aside untracked file {path} so the pull can replace it: {error}"
            )
        })?;
        aside.moved.push((source, backup));
    }
    Ok(aside)
}

fn colliding_untracked(
    git: &GitContext,
    root: &Path,
    fetched: &str,
    cancel: &AtomicBool,
) -> Result<Vec<String>, String> {
    if !git::is_object_id(fetched) {
        return Err("The fetched commit id is invalid. Refresh before retrying.".into());
    }
    let listed = git::text(git::run(
        git,
        root,
        &["ls-files", "--others", "--exclude-standard", "-z"],
    )?)?;
    if listed.is_empty() {
        return Ok(Vec::new());
    }
    let mut paths = Vec::new();
    let mut input = Vec::new();
    for path in listed.split_terminator('\0') {
        if path.is_empty() {
            continue;
        }
        paths.push(path.to_owned());
        input.extend_from_slice(fetched.as_bytes());
        input.push(b':');
        input.extend_from_slice(path.as_bytes());
        input.push(0);
    }
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let output = git::text(git::run_with_input_controlled(
        git,
        root,
        &["cat-file", "--batch-check=%(objecttype)", "-Z"],
        &input,
        cancel,
    )?)?;
    let records: Vec<&str> = output.split_terminator('\0').collect();
    if records.len() != paths.len() {
        return Err("Git did not report every untracked path. Refresh before retrying.".into());
    }
    Ok(paths
        .into_iter()
        .zip(records)
        .filter_map(|(path, record)| {
            matches!(record, "blob" | "tree" | "commit" | "tag").then_some(path)
        })
        .collect())
}
