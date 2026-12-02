//! Stash commands and bounded, machine-readable output. Background workers only.
use crate::git::GitContext;
use crate::{git, models::ChangeKind};
use std::path::{Component, Path};

const LIMIT: usize = 1_000;
const PATCH_LIMIT: usize = 2 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub oid: String,
    pub date: String,
    pub message: String,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SavePreview {
    pub include_untracked: bool,
    /// Empty saves the whole working tree. Otherwise only these repository-relative paths.
    pub paths: Vec<String>,
    /// Ignored paths need `git stash push --all`. Untracked paths use `--include-untracked`.
    include_ignored: bool,
    pub patch: String,
    head: String,
    status: Vec<u8>,
    index: Vec<u8>,
    untracked: Vec<(String, Vec<u8>)>,
}

use crate::git::is_object_id as valid_oid;

pub fn list(git: &GitContext, root: &Path) -> Result<Vec<Entry>, String> {
    parse_list(&git::run(
        git,
        root,
        &[
            "stash",
            "list",
            "-z",
            "-n",
            "1001",
            "--format=%H%x00%aI%x00%gs",
        ],
    )?)
}

fn parse_list(bytes: &[u8]) -> Result<Vec<Entry>, String> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    let bytes = bytes.strip_suffix(&[0]).ok_or("Truncated stash list")?;
    let fields: Vec<_> = bytes.split(|byte| *byte == 0).collect();
    if fields.len() % 3 != 0 {
        return Err("Malformed stash list".into());
    }
    if fields.len() / 3 > LIMIT {
        return Err("Stash list exceeds the 1,000 entry limit".into());
    }
    fields
        .as_chunks::<3>()
        .0
        .iter()
        .map(|fields| {
            let oid = git::text(fields[0].to_vec())?;
            if !valid_oid(&oid) {
                return Err("Invalid stash object ID".into());
            }
            Ok(Entry {
                oid,
                date: git::text(fields[1].to_vec())?,
                message: git::text(fields[2].to_vec())?,
            })
        })
        .collect()
}

fn diff(git: &GitContext, root: &Path, args: &[&str]) -> Result<String, String> {
    let mut command = git::diff_args();
    command.extend_from_slice(&["--binary", "--full-index"]);
    command.extend_from_slice(args);
    git::text(git::run(git, root, &command)?)
}

pub fn preview_save(
    git: &GitContext,
    root: &Path,
    include_untracked: bool,
) -> Result<SavePreview, String> {
    preview_save_paths(git, root, include_untracked, &[])
}

pub fn preview_save_paths(
    git: &GitContext,
    root: &Path,
    include_untracked: bool,
    paths: &[String],
) -> Result<SavePreview, String> {
    git::require_no_operation(git, root)?;
    let changes = git::load_changes(git, root)?;
    if changes
        .iter()
        .any(|change| change.kind == ChangeKind::Conflicted)
    {
        return Err("Resolve conflicts outside SannyGit before saving a stash.".into());
    }
    for path in paths {
        crate::discard::safe_path(root, path)?;
    }
    let selected = |change: &crate::models::ChangeFile| {
        paths.is_empty() || paths.iter().any(|path| path == &change.path)
    };
    let mut include_ignored = false;
    let mut new_files = Vec::new();
    if include_untracked {
        for change in changes
            .iter()
            .filter(|change| change.kind == ChangeKind::Untracked && selected(change))
        {
            new_files.push((change.path.clone(), change.kind));
        }
        let missing = paths
            .iter()
            .any(|path| !changes.iter().any(|change| &change.path == path));
        if !paths.is_empty() && missing {
            for change in git::ignored_changes(git, root)? {
                if selected(&change) {
                    include_ignored = true;
                    new_files.push((change.path, change.kind));
                }
            }
        }
    }
    if !changes.iter().any(|change| {
        selected(change) && (include_untracked || change.kind != ChangeKind::Untracked)
    }) && !include_ignored
    {
        return Err("There are no selected changes to stash.".into());
    }
    let head = git::head_oid(git, root)
        .map_err(|_| "Create the first commit before using stash.".to_owned())?;
    let status = git::run(git, root, &git::status_args())?;
    let path_args: Vec<&str> = paths.iter().map(String::as_str).collect();
    let mut cached = vec!["--cached", head.trim(), "--"];
    cached.extend(path_args.iter().copied());
    let mut worktree = vec!["--"];
    worktree.extend(path_args.iter().copied());
    let index = diff(git, root, &cached)?.into_bytes();
    let mut patch = format!(
        "Staged changes\n{}\nUnstaged changes\n{}",
        String::from_utf8_lossy(&index),
        diff(git, root, &worktree)?
    );
    let mut untracked = Vec::new();
    for (path, kind) in &new_files {
        append_new_file(git, root, path, *kind, &mut patch, &mut untracked)?;
    }
    if patch.len() > PATCH_LIMIT {
        return Err("Stash preview exceeds the 2 MiB limit".into());
    }
    Ok(SavePreview {
        include_untracked,
        paths: paths.to_vec(),
        include_ignored,
        patch,
        head,
        status,
        index,
        untracked,
    })
}

pub fn save(
    git: &GitContext,
    root: &Path,
    message: &str,
    expected: &SavePreview,
) -> Result<(), String> {
    if message.contains('\0') || message.len() > 4_096 {
        return Err("Use a stash message without NUL characters and no larger than 4 KiB.".into());
    }
    if preview_save_paths(git, root, expected.include_untracked, &expected.paths)? != *expected {
        return Err("Changes have changed since the preview. Preview again before saving.".into());
    }
    let before = list(git, root)?;
    let message = if message.trim().is_empty() {
        "SannyGit stash"
    } else {
        message
    };
    let mut args = vec!["push", "--message", message];
    if expected.include_ignored {
        args.push("--all");
    } else if expected.include_untracked {
        args.push("--include-untracked");
    }
    args.push("--");
    let specs: Vec<String> = expected
        .paths
        .iter()
        .map(|path| format!(":(literal){path}"))
        .collect();
    for spec in &specs {
        args.push(spec);
    }
    git::run_stash(git, root, &args).map_err(|error| format!("Stash save did not complete: {error}. Inspect the stash list and working tree before retrying; some changes may already be stored."))?;
    let after = list(git, root).map_err(|error| format!("Stash save completed, but its entry could not be verified: {error}. Reload before retrying."))?;
    if after.len() != before.len() + 1 || after.get(1..) != Some(before.as_slice()) {
        return Err("Stash save completed, but the stash list changed unexpectedly. Inspect the list and working tree before retrying.".into());
    }
    let remaining = git::load_changes(git, root).map_err(|error| format!("Stash saved, but the working tree could not be checked: {error}. Inspect it before retrying."))?;
    let selected =
        |path: &str| expected.paths.is_empty() || expected.paths.iter().any(|item| item == path);
    if remaining.iter().any(|change| {
        selected(&change.path)
            && (expected.include_untracked || change.kind != ChangeKind::Untracked)
    }) {
        return Err("Stash saved, but some selected changes remain in the working tree. Inspect the stash and local files before retrying.".into());
    }
    if expected.include_ignored {
        let ignored = git::ignored_changes(git, root).map_err(|error| {
            format!("Stash saved, but ignored files could not be checked: {error}. Inspect the working tree before retrying.")
        })?;
        if expected
            .paths
            .iter()
            .any(|path| ignored.iter().any(|change| &change.path == path))
        {
            return Err("Stash saved, but some selected changes remain in the working tree. Inspect the stash and local files before retrying.".into());
        }
    }
    Ok(())
}

fn append_new_file(
    git: &GitContext,
    root: &Path,
    path: &str,
    kind: ChangeKind,
    patch: &mut String,
    untracked: &mut Vec<(String, Vec<u8>)>,
) -> Result<(), String> {
    let file = root.join(path);
    let metadata = file
        .symlink_metadata()
        .map_err(|error| format!("Cannot inspect {path}: {error}"))?;
    let identity = if metadata.file_type().is_symlink() {
        let target = std::fs::read_link(&file)
            .map_err(|error| format!("Cannot read symbolic link {path}: {error}"))?;
        let target = target
            .to_str()
            .ok_or("Non-UTF-8 symbolic link targets are not supported")?;
        [b"link\0".as_slice(), target.as_bytes()].concat()
    } else if metadata.is_file() {
        let oid = git::run(git, root, &["hash-object", "--no-filters", "--", path])?;
        [b"file\0".as_slice(), &oid].concat()
    } else {
        return Err(format!("Unsupported untracked file type: {path}"));
    };
    #[cfg(unix)]
    let identity = {
        use std::os::unix::fs::PermissionsExt;
        let mut identity = identity;
        identity.extend_from_slice(&(metadata.permissions().mode() & 0o111).to_le_bytes());
        identity
    };
    patch.push_str(&format!("\nNew file: {path}\n"));
    patch.push_str(&git::diff(git, root, path, kind, None)?);
    untracked.push((path.to_owned(), identity));
    if patch.len() > PATCH_LIMIT {
        return Err("Stash preview exceeds the 2 MiB limit".into());
    }
    Ok(())
}

pub fn rename_entry(
    git: &GitContext,
    root: &Path,
    expected: &[Entry],
    index: usize,
    message: &str,
) -> Result<(), String> {
    if message.contains('\0') || message.len() > 4_096 || message.trim().is_empty() {
        return Err("Use a stash message without NUL characters and no larger than 4 KiB.".into());
    }
    git::require_no_operation(git, root)?;
    let entry = check_list(git, root, expected, index)?.clone();
    if entry.message == message {
        return Ok(());
    }
    git::run(
        git,
        root,
        &["stash", "store", "--message", message, &entry.oid],
    )
    .map_err(|error| format!("Could not rename the stash entry: {error}"))?;
    let stored = list(git, root).map_err(|error| {
        format!("The stash was copied, but the list could not be read: {error}. Inspect it before retrying.")
    })?;
    if stored.first().is_none_or(|item| item.oid != entry.oid) || stored.get(1..) != Some(expected)
    {
        return Err(
            "The stash list changed while renaming. Inspect the list before retrying; a duplicate entry may exist.".into(),
        );
    }
    git::run(
        git,
        root,
        &["stash", "drop", &format!("stash@{{{}}}", index + 1)],
    )
    .map_err(|error| {
        format!("The renamed stash was stored, but the previous entry could not be removed: {error}. Inspect the list before retrying.")
    })?;
    let after = list(git, root).map_err(|error| {
        format!("The stash was renamed, but the list could not be verified: {error}")
    })?;
    let mut expected_after = expected.to_vec();
    expected_after.remove(index);
    expected_after.insert(
        0,
        Entry {
            oid: entry.oid,
            date: entry.date,
            message: message.to_owned(),
        },
    );
    if after.len() != expected_after.len()
        || after.iter().zip(&expected_after).any(|(actual, expected)| {
            actual.oid != expected.oid
                || (expected.message == message && !actual.message.contains(message))
        })
    {
        return Err(
            "The stash was renamed, but the list does not match the review. Inspect it before retrying.".into(),
        );
    }
    Ok(())
}

fn parents(git: &GitContext, root: &Path, entry: &Entry) -> Result<Vec<String>, String> {
    if !valid_oid(&entry.oid) {
        return Err("Invalid stash object ID".into());
    }
    let output = git::text(git::run(
        git,
        root,
        &["rev-list", "--parents", "-n", "1", &entry.oid, "--"],
    )?)?;
    let fields: Vec<_> = output.split_whitespace().map(str::to_owned).collect();
    if !(fields.len() == 3 || fields.len() == 4)
        || fields.first() != Some(&entry.oid)
        || fields.iter().any(|oid| !valid_oid(oid))
    {
        return Err(
            "The selected object is not a supported stash entry. Reload the stash list.".into(),
        );
    }
    Ok(fields)
}

pub fn preview_entry(git: &GitContext, root: &Path, entry: &Entry) -> Result<String, String> {
    let parents = parents(git, root, entry)?;
    let mut patch = format!(
        "Staged changes\n{}\nUnstaged changes\n{}",
        diff(git, root, &[&parents[1], &parents[2], "--"])?,
        diff(git, root, &[&parents[2], &entry.oid, "--"])?
    );
    if let Some(untracked) = parents.get(3) {
        let empty = git::text(git::run_with_input(
            git,
            root,
            &["hash-object", "-t", "tree", "--stdin"],
            Some(b""),
        )?)?;
        patch.push_str(&format!(
            "\nUntracked files\n{}",
            diff(git, root, &[empty.trim(), untracked, "--"])?
        ));
    }
    if patch.len() > PATCH_LIMIT {
        return Err("Stash preview exceeds the 2 MiB limit".into());
    }
    Ok(patch)
}

fn check_list<'a>(
    git: &GitContext,
    root: &Path,
    expected: &'a [Entry],
    index: usize,
) -> Result<&'a Entry, String> {
    let entry = expected.get(index).ok_or("Select a stash entry first.")?;
    if list(git, root)? != expected {
        return Err("The stash list has changed. Reload and select the entry again.".into());
    }
    Ok(entry)
}

pub fn drop_entry(
    git: &GitContext,
    root: &Path,
    expected: &[Entry],
    index: usize,
) -> Result<(), String> {
    git::require_no_operation(git, root)?;
    check_list(git, root, expected, index)?;
    git::run(git, root, &["stash", "drop", &format!("stash@{{{index}}}")]).map(|_| ())
}

pub fn apply(
    git: &GitContext,
    root: &Path,
    expected: &[Entry],
    index: usize,
    restore_index: bool,
    pop: bool,
) -> Result<(), String> {
    git::require_no_operation(git, root)?;
    let entry = check_list(git, root, expected, index)?;
    if !git::load_changes(git, root)?.is_empty() {
        return Err("Commit or move aside local changes before applying a stash.".into());
    }
    // Git may overwrite ignored paths. Check every affected path absent from the
    // current index, including ignored files and symlink ancestors, before apply.
    let parents = parents(git, root, entry)?;
    let mut paths = git::run(
        git,
        root,
        &[
            "diff",
            "--name-only",
            "--no-renames",
            "-z",
            &parents[1],
            &entry.oid,
            "--",
        ],
    )?;
    if let Some(untracked) = parents.get(3) {
        paths.extend(git::run(
            git,
            root,
            &["ls-tree", "-r", "--name-only", "-z", untracked, "--"],
        )?);
    }
    let tracked = git::run(git, root, &["ls-files", "-z"])?;
    for path in paths
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
    {
        let name =
            std::str::from_utf8(path).map_err(|_| "Non-UTF-8 stash paths are not supported")?;
        if Path::new(name)
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
        {
            return Err("Unsupported path in stash entry".into());
        }
        if !tracked
            .split(|byte| *byte == 0)
            .any(|tracked| tracked == path)
        {
            let mut target = root.to_path_buf();
            for component in Path::new(name).components() {
                target.push(component);
                match target.symlink_metadata() {
                    Ok(metadata) if metadata.file_type().is_symlink() || target == root.join(name) => return Err(format!("Stash would overwrite an existing path: {name}. Move it aside before applying.")),
                    Ok(_) => {},
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
                    Err(error) => return Err(format!("Cannot check stash destination {name}: {error}")),
                }
            }
        }
    }
    let mut args = vec!["apply"];
    if restore_index {
        args.push("--index");
    }
    args.push(&entry.oid);
    git::run_stash(git, root, &args).map_err(|error| format!("Stash apply did not complete: {error}. The stash entry is retained. Inspect the working tree for conflicts or partially applied changes before retrying."))?;
    if pop {
        drop_entry(git, root, expected, index).map_err(|error| format!("Stash applied, but its entry was retained: {error}. Do not apply it again; inspect the working tree and list."))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
