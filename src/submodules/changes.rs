use std::path::{Component, Path};

use crate::{
    git::{self, GitContext},
    models::ChangeFile,
};

use super::gitlink_paths;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Key {
    pub module: String,
    pub path: String,
}

pub(crate) struct Entry {
    pub key: Key,
    pub change: ChangeFile,
    pub display_path: String,
}

pub(crate) fn read(
    git: &GitContext,
    root: &Path,
    show_ignored: bool,
) -> Result<Vec<Entry>, String> {
    let root = root.canonicalize().map_err(|error| error.to_string())?;
    let mut pending = vec![(String::new(), root.clone())];
    let mut rows = Vec::new();
    let mut visited = std::collections::HashSet::from([root]);
    while let Some((prefix, parent)) = pending.pop() {
        for relative in gitlink_paths(git, &parent)? {
            let Some(actual) = initialized_root(git, &parent, &relative)? else {
                continue;
            };
            if !visited.insert(actual.clone()) {
                continue;
            }
            if visited.len() > 129 {
                return Err("Submodule file view exceeds the 128 submodule limit.".into());
            }
            let module = if prefix.is_empty() {
                relative
            } else {
                format!("{prefix}/{relative}")
            };
            let mut changes = git::load_changes(git, &actual)?;
            if show_ignored {
                changes.extend(git::ignored_changes(git, &actual)?);
            }
            for change in changes {
                let display_path = format!("{module}/{}", change.path);
                rows.push(Entry {
                    key: Key {
                        module: module.clone(),
                        path: change.path.clone(),
                    },
                    display_path,
                    change,
                });
                if rows.len() > 5_000 {
                    return Err("Submodule file view exceeds the 5,000 changed-file limit.".into());
                }
            }
            pending.push((module, actual));
        }
    }
    rows.sort_by(|left, right| left.display_path.cmp(&right.display_path));
    Ok(rows)
}

fn initialized_root(
    git: &GitContext,
    parent: &Path,
    relative: &str,
) -> Result<Option<std::path::PathBuf>, String> {
    let relative = Path::new(relative);
    if relative.as_os_str().is_empty()
        || !relative
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
    {
        return Ok(None);
    }
    let child = parent.join(relative);
    if !child
        .join(".git")
        .try_exists()
        .map_err(|error| error.to_string())?
    {
        return Ok(None);
    }
    let actual = child.canonicalize().map_err(|error| error.to_string())?;
    if !actual.starts_with(parent) || actual == parent {
        return Ok(None);
    }
    // Git otherwise walks up to a containing worktree if this checkout is gone.
    let prefix = git::text(git::run(git, &actual, &["rev-parse", "--show-prefix"])?)?;
    Ok(prefix
        .trim_end_matches(['\r', '\n'])
        .is_empty()
        .then_some(actual))
}

pub(crate) fn diff(
    git: &GitContext,
    parent: &Path,
    entry: &Entry,
    ignore_whitespace: bool,
) -> Result<crate::models::DiffPreview, String> {
    let parent = parent.canonicalize().map_err(|error| error.to_string())?;
    let root = initialized_root(git, &parent, &entry.key.module)?
        .ok_or("The submodule is no longer initialized.")?;
    let change = &entry.change;
    git::file_diff_preview(
        git,
        &root,
        &entry.key.path,
        change.kind,
        change.original_path.as_deref(),
        ignore_whitespace,
    )
    .map(|patch| crate::models::DiffPreview::new(&patch))
}

pub(crate) fn set_staged(
    git: &GitContext,
    parent: &Path,
    key: &Key,
    staged: bool,
) -> Result<(), String> {
    let root = registered_root(git, parent, &key.module)?;
    git::set_staged_paths(git, &root, std::slice::from_ref(&key.path), staged)
}

pub(crate) fn registered_root(
    git: &GitContext,
    parent: &Path,
    module: &str,
) -> Result<std::path::PathBuf, String> {
    let mut root = parent.canonicalize().map_err(|error| error.to_string())?;
    let mut remaining = module;
    // Verify that each checkout is still registered before opening its index.
    loop {
        let gitlinks = gitlink_paths(git, &root)?;
        let link = gitlinks
            .iter()
            .find(|link| {
                remaining == link.as_str()
                    || remaining
                        .strip_prefix(link.as_str())
                        .is_some_and(|rest| rest.starts_with('/'))
            })
            .ok_or("The submodule is no longer registered.")?;
        let child = initialized_root(git, &root, link)?
            .filter(|child| child == &root.join(link))
            .ok_or("The submodule is no longer initialized at its registered path.")?;
        root = child;
        if remaining == link {
            break;
        }
        remaining = &remaining[link.len() + 1..];
    }
    Ok(root)
}
