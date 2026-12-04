//! repository worktrees implementation.
use super::*;

#[derive(Clone, Debug)]
pub struct Worktree {
    pub path: String,
    pub branch: Option<String>,
    pub main: bool,
    pub locked: bool,
    pub prunable: bool,
    pub bare: bool,
}

pub fn worktrees(git: &GitContext, root: &Path) -> Result<Vec<Worktree>, String> {
    // -z is available since Git 2.36; paths can contain newlines.
    match git::run_checked(
        git,
        root,
        &["worktree", "list", "--porcelain", "-z"],
        None,
        Duration::from_secs(15),
        None,
    ) {
        Ok(bytes) => parse_worktrees(&bytes),
        Err(error) if error.kind == git::FailureKind::Exit && error.exit_code == Some(129) => {
            let mut trees =
                parse_worktree_lines(&git::run(git, root, &["worktree", "list", "--porcelain"])?)?;
            for tree in trees.iter_mut().filter(|tree| {
                !tree.main && !tree.bare && !tree.locked && Path::new(&tree.path).is_dir()
            }) {
                // Git 2.30 omits lock annotations from porcelain output.
                let path = Path::new(&tree.path);
                tree.locked = git::run(git, path, &["rev-parse", "--git-path", "locked"])
                    .and_then(git::text)
                    .ok()
                    .is_some_and(|lock| {
                        path.join(lock.strip_suffix('\n').unwrap_or(&lock))
                            .is_file()
                    });
            }
            Ok(trees)
        }
        Err(error) => Err(error.to_string()),
    }
}

pub fn available_worktree_branches(git: &GitContext, root: &Path) -> Result<Vec<String>, String> {
    let trees = worktrees(git, root)?;
    Ok(crate::branches::load(git, root)?
        .refs
        .into_iter()
        .filter(|branch| {
            branch.kind == crate::models::RefKind::Local
                && !trees
                    .iter()
                    .any(|tree| tree.branch.as_deref() == Some(&branch.name))
        })
        .map(|branch| branch.name)
        .collect())
}

pub fn worktree_availability(git: &GitContext, root: &Path) -> Result<(bool, bool), String> {
    let active = root
        .canonicalize()
        .map_err(|error| format!("Cannot resolve active worktree: {error}"))?;
    let removable = worktrees(git, root)?.iter().any(|tree| {
        !tree.main
            && !tree.bare
            && !tree.locked
            && !tree.prunable
            && !same_path(&tree.path, &root.to_string_lossy())
            && Path::new(&tree.path)
                .canonicalize()
                .is_ok_and(|path| path != active)
    });
    Ok((removable, !prune_preview(git, root)?.trim().is_empty()))
}

pub(super) fn parse_worktrees(bytes: &[u8]) -> Result<Vec<Worktree>, String> {
    parse_worktree_records(bytes, 0)
}

pub(super) fn parse_worktree_lines(bytes: &[u8]) -> Result<Vec<Worktree>, String> {
    parse_worktree_records(bytes, b'\n')
}

fn parse_worktree_records(bytes: &[u8], separator: u8) -> Result<Vec<Worktree>, String> {
    if !bytes.is_empty() && !bytes.ends_with(&[separator, separator]) {
        return Err("Truncated worktree output".into());
    }
    let mut result = Vec::new();
    let mut current: Option<Worktree> = None;
    for field in bytes.split(|b| *b == separator) {
        if field.is_empty() {
            if let Some(tree) = current.take() {
                result.push(tree);
            }
            continue;
        }
        let value =
            std::str::from_utf8(field).map_err(|_| "Non-UTF-8 worktree paths are not supported")?;
        if let Some(path) = value.strip_prefix("worktree ") {
            if current.is_some() || path.is_empty() {
                return Err("Malformed worktree output".into());
            }
            current = Some(Worktree {
                path: path.into(),
                branch: None,
                main: result.is_empty(),
                locked: false,
                prunable: false,
                bare: false,
            });
        } else {
            let tree = current.as_mut().ok_or("Missing worktree path")?;
            if let Some(branch) = value.strip_prefix("branch ") {
                tree.branch = Some(branch.trim_start_matches("refs/heads/").into());
            } else if value == "locked" || value.starts_with("locked ") {
                tree.locked = true;
            } else if value == "prunable" || value.starts_with("prunable ") {
                tree.prunable = true;
            } else if value == "bare" {
                tree.bare = true;
            } else if value != "detached" && !value.starts_with("HEAD ") {
                return Err("Unexpected worktree field".into());
            }
        }
        if result.len() >= 500 {
            return Err("Worktree list exceeds the 500-entry limit".into());
        }
    }
    if current.is_some() {
        return Err("Truncated worktree record".into());
    }
    Ok(result)
}

pub fn add_worktree(
    git: &GitContext,
    root: &Path,
    destination: &Path,
    branch: &str,
    new_branch: bool,
    cancel: &AtomicBool,
) -> Result<Vec<Worktree>, String> {
    let path = new_destination(destination)?;
    if let Some(reason) = crate::branches::name_hint(branch) {
        return Err(reason.into());
    }
    git::run(git, root, &["check-ref-format", "--branch", branch])?;
    let refs = crate::branches::load(git, root)?;
    let existing = refs
        .refs
        .iter()
        .any(|r| r.full_name == format!("refs/heads/{branch}"));
    if existing == new_branch {
        return Err(if new_branch {
            "Branch already exists"
        } else {
            "Select an existing local branch"
        }
        .into());
    }
    let path = path.to_str().ok_or("Non-UTF-8 destination")?;
    let args = if new_branch {
        vec!["worktree", "add", "-b", branch, "--", path, "HEAD"]
    } else {
        vec!["worktree", "add", "--", path, branch]
    };
    git::run_controlled(git, root, &args, Duration::from_secs(120), Some(cancel))?;
    worktrees(git, root)
}

pub fn remove_worktree(
    git: &GitContext,
    root: &Path,
    path: &Path,
) -> Result<Vec<Worktree>, String> {
    let trees = worktrees(git, root)?;
    let target = trees
        .iter()
        .find(|t| {
            path.to_str().is_some_and(|text| same_path(&t.path, text))
                || path.canonicalize().ok().is_some_and(|canonical| {
                    Path::new(&t.path).canonicalize().ok().as_ref() == Some(&canonical)
                })
        })
        .ok_or("Select a registered worktree")?;
    let path = Path::new(&target.path);
    if target.main
        || target.bare
        || target.locked
        || path.canonicalize().ok() == root.canonicalize().ok()
    {
        return Err("The main, active or locked worktree cannot be removed.".into());
    }
    if !git::load_changes(git, path)?.is_empty() {
        return Err("The worktree contains local changes; removal was refused.".into());
    }
    // Include ignored files: Git's normal remove would allow losing those.
    if !git::run(git, path, &["ls-files", "--others", "-z"])?.is_empty() {
        return Err(
            "The worktree contains untracked or ignored files; removal was refused.".into(),
        );
    }
    git::run(
        git,
        root,
        &[
            "worktree",
            "remove",
            "--",
            path.to_str().ok_or("Non-UTF-8 worktree path")?,
        ],
    )?;
    worktrees(git, root)
}

pub fn prune_preview(git: &GitContext, root: &Path) -> Result<String, String> {
    git::text(git::run_diagnostic(
        git,
        root,
        &[
            "worktree",
            "prune",
            "--dry-run",
            "--verbose",
            "--expire=now",
        ],
    )?)
}

pub fn prune(git: &GitContext, root: &Path) -> Result<Vec<Worktree>, String> {
    git::run(git, root, &["worktree", "prune", "--expire=now"])?;
    worktrees(git, root)
}
