use super::{is_commit_id, load, name_hint};
use crate::{
    git::{self, GitContext},
    models::{BranchRef, RefKind},
};
use std::path::Path;
pub fn switch(git: &GitContext, root: &Path, full_name: &str) -> Result<(), String> {
    let refs = load(git, root)?;
    let target = refs
        .refs
        .iter()
        .find(|r| r.full_name == full_name)
        .ok_or("Select an existing branch or tag.")?;
    if target.current {
        return Err("This branch is already checked out.".into());
    }
    if target.kind == RefKind::Local {
        if let Some(path) = &target.worktree_path {
            return Err(format!(
                "Branch '{}' is already checked out in another worktree ({path}). Open that worktree instead.",
                target.name
            ));
        }
        if let Some(reason) = name_hint(&target.name) {
            return Err(reason.into());
        }
    }
    git::require_no_operation(git, root)?;
    if target.kind != RefKind::Local {
        // Resolve the exact ref to a commit, including annotated tags. Never guess
        // a local branch or create tracking branches as a side effect.
        let commit = git::text(git::run(
            git,
            root,
            &[
                "rev-parse",
                "--verify",
                "--end-of-options",
                &format!("{}^{{commit}}", target.full_name),
            ],
        )?)?;
        return git::run(
            git,
            root,
            &[
                "switch",
                "--detach",
                "--no-recurse-submodules",
                "--no-overwrite-ignore",
                "--",
                commit.trim(),
            ],
        )
        .map(|_| ());
    }
    // No force, auto-stash, remote guessing, submodule recursion or overwriting ignored files.
    git::run(
        git,
        root,
        &[
            "switch",
            "--no-guess",
            "--no-recurse-submodules",
            "--no-overwrite-ignore",
            "--",
            &target.name,
        ],
    )
    .map(|_| ())
}

#[derive(Clone)]
pub enum RemoteChoice {
    Local(String),
    Create(String),
    Detached,
}

/// Prefer an unambiguous tracking branch, then an untracked same-name branch.
pub fn local_for_remote<'a>(refs: &'a [BranchRef], remote: &BranchRef) -> Option<&'a BranchRef> {
    let mut tracking = refs.iter().filter(|r| {
        r.kind == RefKind::Local && r.upstream.as_deref() == Some(remote.name.as_str())
    });
    if let Some(first) = tracking.next() {
        return tracking.next().is_none().then_some(first);
    }
    let (_, name) = remote.name.split_once('/')?;
    refs.iter()
        .find(|r| r.kind == RefKind::Local && r.name == name && r.upstream.is_none())
}

pub fn checkout_remote(
    git: &GitContext,
    root: &Path,
    remote: &str,
    choice: &RemoteChoice,
) -> Result<(), String> {
    let refs = load(git, root)?;
    let target = refs
        .refs
        .iter()
        .find(|r| r.full_name == remote && r.kind == RefKind::Remote)
        .ok_or("The selected remote branch no longer exists. Refresh the repository.")?;
    match choice {
        RemoteChoice::Local(local) => {
            if !refs
                .refs
                .iter()
                .any(|r| r.kind == RefKind::Local && r.full_name == *local)
            {
                return Err("Select an existing local branch.".into());
            }
            switch(git, root, local)
        }
        RemoteChoice::Detached => switch(git, root, remote),
        RemoteChoice::Create(name) => {
            if let Some(reason) = name_hint(name) {
                return Err(reason.into());
            }
            git::run(git, root, &["check-ref-format", "--branch", name])?;
            if refs
                .refs
                .iter()
                .any(|r| r.full_name == format!("refs/heads/{name}"))
            {
                return Err("A local branch with this name already exists.".into());
            }
            git::require_no_operation(git, root)?;
            git::run(
                git,
                root,
                &[
                    "switch",
                    "--no-guess",
                    "--no-recurse-submodules",
                    "--no-overwrite-ignore",
                    "--track=direct",
                    "-c",
                    name,
                    &target.full_name,
                    "--",
                ],
            )
            .map(|_| ())
        }
    }
}

pub fn checkout_commit(git: &GitContext, root: &Path, commit: &str) -> Result<(), String> {
    if !is_commit_id(commit) {
        return Err("Select a valid commit before checking out.".into());
    }
    git::require_no_operation(git, root)?;
    git::run(
        git,
        root,
        &[
            "switch",
            "--detach",
            "--no-recurse-submodules",
            "--no-guess",
            commit,
        ],
    )
    .map(|_| ())
}

pub fn create(
    git: &GitContext,
    root: &Path,
    name: &str,
    switch_to: bool,
    start: Option<&str>,
) -> Result<(), String> {
    if let Some(reason) = name_hint(name) {
        return Err(reason.into());
    }
    let checked = git::text(
        git::run(git, root, &["check-ref-format", "--branch", name])
            .map_err(|_| "Invalid branch name. Check Git branch naming rules.")?,
    )?;
    if checked.strip_suffix('\n').unwrap_or(&checked) != name {
        return Err("Branch name must be literal, not a revision expression.".into());
    }
    let refs = load(git, root)?;
    if !refs.has_head {
        return Err("Create the first commit before creating another branch.".into());
    }
    if refs
        .refs
        .iter()
        .any(|r| r.full_name == format!("refs/heads/{name}"))
    {
        return Err("A local branch with this name already exists.".into());
    }
    let start = start.unwrap_or("HEAD");
    if switch_to {
        git::require_no_operation(git, root)?;
        git::run(
            git,
            root,
            &[
                "switch",
                "--no-guess",
                "--no-track",
                "--no-recurse-submodules",
                "--no-overwrite-ignore",
                "-c",
                name,
                start,
                "--",
            ],
        )
        .map(|_| ())
    } else {
        git::run(git, root, &["branch", "--no-track", "--", name, start]).map(|_| ())
    }
}

/// Renames one exact local ref without overwriting another branch or touching files.
pub fn rename(git: &GitContext, root: &Path, full_name: &str, name: &str) -> Result<(), String> {
    if let Some(reason) = name_hint(name) {
        return Err(reason.into());
    }
    let checked = git::text(
        git::run(git, root, &["check-ref-format", "--branch", name])
            .map_err(|_| "Invalid branch name. Check Git branch naming rules.")?,
    )?;
    if checked.strip_suffix('\n').unwrap_or(&checked) != name {
        return Err("Branch name must be literal, not a revision expression.".into());
    }
    let refs = load(git, root)?;
    let target = refs
        .refs
        .iter()
        .find(|r| r.full_name == full_name && r.kind == RefKind::Local)
        .ok_or("The selected local branch no longer exists. Refresh the repository.")?;
    if let Some(reason) = name_hint(&target.name) {
        return Err(reason.into());
    }
    if refs
        .refs
        .iter()
        .any(|r| r.full_name == format!("refs/heads/{name}"))
    {
        return Err("A local branch with this name already exists.".into());
    }
    // Lowercase -m refuses an existing destination; Git retains upstream config
    // and reflogs, and updates HEAD if the renamed branch is checked out.
    git::run(git, root, &["branch", "-m", "--", &target.name, name]).map(|_| ())
}
