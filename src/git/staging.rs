//! git staging implementation.
use super::*;

#[cfg(test)]
pub fn set_staged(git: &GitContext, root: &Path, path: &str, staged: bool) -> Result<(), String> {
    set_staged_paths(git, root, &[path.to_owned()], staged)
}

/// Stages or unstages the selected paths while preserving working-tree bytes.
pub fn set_staged_paths(
    git: &GitContext,
    root: &Path,
    paths: &[String],
    staged: bool,
) -> Result<(), String> {
    if paths.is_empty() {
        return Err("Select files first.".into());
    }
    let merging = check_operation(git, root, staged)?;
    let mut status = load_path_changes(git, root, paths)?;
    // A scoped status can split a rename into a deletion or an addition.
    // Resolve those cases globally before allowing either side to change.
    if status.iter().any(|change| {
        matches!(change.kind, ChangeKind::Deleted | ChangeKind::Renamed)
            || (!staged && change.staged && change.kind == ChangeKind::Added)
    }) {
        status = load_changes(git, root)?;
    }
    let by_path: BTreeMap<_, _> = status.iter().map(|c| (c.path.as_str(), c)).collect();
    let mut changes = Vec::new();
    let mut ignored = Vec::new();
    for path in paths {
        if let Some(change) = by_path.get(path.as_str()).copied() {
            changes.push(change);
        } else {
            ignored.push(path.as_str());
        }
    }
    if !ignored.is_empty()
        && (!staged || {
            let ignored_now = ignored_paths(git, root, &ignored)?;
            ignored.iter().any(|path| !ignored_now.contains(*path))
        })
    {
        return Err(
            "A selected file changed since the last refresh. Refresh and select it again.".into(),
        );
    }
    if changes
        .iter()
        .any(|change| change.kind == ChangeKind::Conflicted && !merging)
    {
        return Err("Resolve conflicts outside SannyGit before staging this file.".into());
    }
    if !changes.is_empty()
        && changes.iter().any(|change| {
            (staged && !change.unstaged && change.kind != ChangeKind::Conflicted)
                || (!staged && !change.staged)
        })
    {
        return Err("The file's staging state has changed. Refresh before retrying.".into());
    }
    if changes.is_empty() {
        return force_add_ignored(git, root, &ignored);
    }
    // --revs-only succeeds with empty output for an unborn HEAD; other command
    // failures must propagate rather than being mistaken for a new repository.
    let has_head = !staged && !run(git, root, &["rev-parse", "--revs-only", "HEAD"])?.is_empty();
    let mut args = if staged {
        vec!["add", "--all", "--"]
    } else if has_head {
        vec!["restore", "--source=HEAD", "--staged", "--"]
    } else {
        // Before the first commit there is no HEAD to restore. Remove only index entries.
        vec!["update-index", "--force-remove", "--"]
    };
    for change in changes {
        args.push(&change.path);
        if let Some(source) = &change.original_path {
            // A copy must not stage or unstage its source; porcelain R is the only
            // status currently displayed as Renamed.
            if !staged && change.kind == ChangeKind::Renamed {
                args.push(source);
            }
        }
    }
    run(git, root, &args)?;
    if !ignored.is_empty() {
        force_add_ignored(git, root, &ignored)?;
    }
    Ok(())
}

/// Unstage paths the way SmartGit does: one Git command and no status read.
/// `has_head` comes from the snapshot already shown in the file list.
pub(crate) fn unstage_paths(
    git: &GitContext,
    root: &Path,
    paths: &[String],
    has_head: bool,
) -> Result<(), String> {
    if paths.is_empty() {
        return Err("Select files first.".into());
    }
    let mut args = if has_head {
        vec!["reset", "-q", "HEAD", "--"]
    } else {
        vec!["rm", "--cached", "--force", "--"]
    };
    for path in paths {
        args.push(path);
    }
    run(git, root, &args).map(|_| ())
}

fn ignored_paths(
    git: &GitContext,
    root: &Path,
    paths: &[&str],
) -> Result<BTreeSet<String>, String> {
    let mut args = vec![
        "ls-files",
        "-z",
        "--others",
        "--ignored",
        "--exclude-standard",
        // A wholly ignored directory (target/, node_modules/) is one row.
        // Listing every file inside it overflows the display limit.
        "--directory",
    ];
    if !paths.is_empty() {
        args.push("--");
        args.extend_from_slice(paths);
    }
    let bytes = run(git, root, &args)?;
    if bytes.is_empty() {
        return Ok(BTreeSet::new());
    }
    let bytes = bytes
        .strip_suffix(&[0])
        .ok_or("Truncated ignored-file list")?;
    bytes
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
        .map(|path| {
            std::str::from_utf8(path)
                .map(str::to_owned)
                .map_err(|_| "Non-UTF-8 file names are not supported yet".to_owned())
        })
        .collect()
}

pub fn ignored_changes(git: &GitContext, root: &Path) -> Result<Vec<ChangeFile>, String> {
    let mut changes = Vec::new();
    for path in ignored_paths(git, root, &[])? {
        changes.push(ChangeFile {
            path,
            original_path: None,
            kind: ChangeKind::Ignored,
            conflict_status: None,
            staged: false,
            unstaged: true,
            diff: String::new(),
        });
        if changes.len() > FILE_LIMIT {
            return Err("Repository exceeds the 5,000 changed-file display limit".into());
        }
    }
    Ok(changes)
}

fn force_add_ignored(git: &GitContext, root: &Path, paths: &[&str]) -> Result<(), String> {
    if paths.is_empty() {
        return Ok(());
    }
    let mut args = vec!["add", "--force", "--"];
    args.extend_from_slice(paths);
    run(git, root, &args).map(|_| ())
}

/// Move or rename one file inside the repository. Tracked files stay tracked.
pub fn move_path(git: &GitContext, root: &Path, from: &str, to: &str) -> Result<(), String> {
    if from == to {
        return Err("Choose a different path.".into());
    }
    require_no_operation(git, root)?;
    let source = crate::discard::safe_path(root, from)?;
    let destination = crate::discard::safe_path(root, to)?;
    if destination.symlink_metadata().is_ok() {
        return Err("The destination already exists.".into());
    }
    if let Some(parent) = destination.parent() {
        match parent.symlink_metadata() {
            Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {}
            Ok(_) => return Err("The destination directory is not a normal directory.".into()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err("Create the destination directory before moving the file.".into());
            }
            Err(error) => return Err(format!("Cannot inspect the destination directory: {error}")),
        }
    }
    let status = load_changes(git, root)?;
    let change = status.iter().find(|change| change.path == from);
    let ignored = change.is_none() && ignored_paths(git, root, &[])?.contains(from);
    match change {
        Some(change) if change.kind == ChangeKind::Conflicted => {
            Err("Resolve the conflict before renaming this file.".into())
        }
        Some(change) if change.kind == ChangeKind::Deleted => {
            Err("A deleted file has no working copy to rename.".into())
        }
        Some(change) if change.kind == ChangeKind::Untracked || ignored => {
            std::fs::rename(&source, &destination)
                .map_err(|error| format!("Could not rename {from}: {error}"))
        }
        Some(_) => run(git, root, &["mv", "--", from, to]).map(|_| ()),
        None if ignored => std::fs::rename(&source, &destination)
            .map_err(|error| format!("Could not rename {from}: {error}")),
        None => Err(
            "The selected file changed since the last refresh. Refresh and select it again.".into(),
        ),
    }
}
