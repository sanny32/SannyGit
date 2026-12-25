//! remotes network implementation.
use super::*;

fn require_pull_ready(
    git: &GitContext,
    root: &Path,
    operation: Operation,
    strategy: PullStrategy,
) -> Result<(), String> {
    // Merge pull follows `git merge --ff --overwrite-ignore`. Unrelated local
    // edits stay. Untracked non-ignored files that the incoming commit would
    // replace are moved aside first; ignored collisions are overwritten by Git
    // (matching `git pull` and SmartGit). Tracked edits that overlap still
    // abort. Rebase and Sync still need a clean worktree.
    let fast_forward_pull = operation == Operation::Pull && strategy == PullStrategy::FastForward;
    if !fast_forward_pull && !git::load_changes(git, root)?.is_empty() {
        return Err("Commit or move aside local changes before pulling.".into());
    }
    git::require_no_operation(git, root)
}

#[cfg(test)]
pub fn run(
    git: &GitContext,
    root: &Path,
    operation: Operation,
    remote: &str,
    target: &str,
    expected_branch: Option<&str>,
    cancel: &AtomicBool,
) -> Result<(), String> {
    run_with_options(
        git,
        root,
        operation,
        remote,
        target,
        cancel,
        RunOptions {
            expected_branch,
            ..Default::default()
        },
    )
}

pub fn run_with_options(
    git: &GitContext,
    root: &Path,
    operation: Operation,
    remote: &str,
    target: &str,
    cancel: &AtomicBool,
    options: RunOptions<'_>,
) -> Result<(), String> {
    let RunOptions {
        expected_branch,
        update_tags,
        prune_tags,
        pull_strategy,
        sync_order,
        force_push,
        recurse_submodules,
    } = options;
    let fetch_recurse_arg = if recurse_submodules {
        "--recurse-submodules=on-demand"
    } else {
        "--no-recurse-submodules"
    };
    let sub_recurse_cfg = if recurse_submodules {
        "submodule.recurse=true"
    } else {
        "submodule.recurse=false"
    };
    if force_push.is_some() && operation != Operation::Push {
        return Err("Force push is only supported for Push operations.".into());
    }
    let state = load(git, root)?;
    if !state.remotes.iter().any(|name| name == remote) {
        return Err("Choose a configured remote, then refresh before retrying.".into());
    }
    let branch_prune_arg = if state.prune_branches {
        "--prune"
    } else {
        "--no-prune"
    };
    if operation == Operation::Fetch {
        if update_tags == Some(true) {
            fetch_tags(git, root, remote, prune_tags, cancel)?;
        }
        let mut args = vec!["fetch", fetch_recurse_arg, branch_prune_arg];
        if update_tags.is_some() {
            args.extend(["--no-tags", "--no-prune-tags"]);
        }
        args.extend(["--", remote]);
        git::run_without_timeout(git, root, &args, Some(cancel), None)?;
        return Ok(());
    }
    let branch = state
        .branch
        .as_deref()
        .ok_or("Check out a local branch with commits first.")?;
    if Some(branch) != expected_branch {
        return Err("The current branch changed. Reopen the operation dialog.".into());
    }
    if let Some(reason) = branches::name_hint(target) {
        return Err(reason.into());
    }
    let destination = format!("refs/heads/{target}");
    git::run(git, root, &["check-ref-format", &destination])?;
    let original = head(git, root)?;
    let strategy = if operation == Operation::Pull {
        pull_strategy.unwrap_or_default()
    } else {
        PullStrategy::FastForward
    };
    let push_rejected = if operation == Operation::Sync && sync_order == SyncOrder::PushThenPull {
        require_pull_ready(git, root, operation, strategy)?;
        // Only a non-fast-forward rejection permits continuing after a failed push.
        let rejected = git::run_sync_push(
            git,
            root,
            &push_arguments(remote, &destination, &original, None)
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            cancel,
        )?;
        if rejected {
            // Pulling from a different endpoint cannot resolve a rejected push.
            // Compare URLs internally; never expose credentials in diagnostics.
            let fetch_urls = git::run(git, root, &["remote", "get-url", "--all", remote])?;
            let push_urls = git::run(git, root, &["remote", "get-url", "--push", "--all", remote])?;
            if fetch_urls != push_urls {
                return Err("Sync push was rejected and the fetch and push URLs differ. Pull and push separately.".into());
            }
        }
        rejected
    } else {
        false
    };
    match operation {
        Operation::Fetch | Operation::FetchMore | Operation::SetDepth => {
            return Err("Fetch already completed before the branch update.".into());
        }
        Operation::Push => {
            let force_lease = if let Some(reviewed) = force_push {
                if !branches::is_commit_id(&reviewed.expected_local_oid)
                    || !branches::is_commit_id(&reviewed.lease.expected_remote_oid)
                {
                    return Err("Invalid commit id for force push lease.".into());
                }
                if !reviewed.expected_local_oid.eq_ignore_ascii_case(&original) {
                    return Err(
                        "The local branch changed. Reopen Push and review the force push again."
                            .into(),
                    );
                }
                let current_lease = state.force_push_lease(remote, target);
                if current_lease.as_ref() != Some(&reviewed.lease) {
                    return Err(
                        "The reviewed remote branch changed. Refresh and review the force push again."
                            .into(),
                    );
                }
                Some(&reviewed.lease)
            } else {
                None
            };
            push_tip(
                git,
                root,
                remote,
                &destination,
                &original,
                force_lease,
                cancel,
            )?;
        }
        Operation::Pull | Operation::Sync => {
            require_pull_ready(git, root, operation, strategy)?;
            if update_tags == Some(true) {
                // Update tag refs separately so FETCH_HEAD still identifies only
                // the reviewed branch in the following fetch.
                fetch_tags(git, root, remote, prune_tags, cancel)?;
            }
            let mut fetch_args = vec!["fetch", fetch_recurse_arg, "--no-tags"];
            if operation == Operation::Pull {
                fetch_args.extend([branch_prune_arg, "--no-prune-tags"]);
            }
            fetch_args.extend(["--", remote, &destination]);
            if operation == Operation::Pull {
                fetch_args.extend(state.fetch_refspecs(remote));
            }
            git::run_without_timeout(git, root, &fetch_args, Some(cancel), None)?;
            let fetched = git::text(git::run(
                git,
                root,
                &["rev-parse", "--verify", "FETCH_HEAD^{commit}"],
            )?)?;
            let current = load(git, root)?;
            if current.branch.as_deref() != Some(branch) || head(git, root)? != original {
                return Err(
                    "The local branch changed while fetching. Refresh before retrying.".into(),
                );
            }
            require_pull_ready(git, root, operation, strategy)?;
            let remote_is_ahead = git::is_ancestor(git, root, &original, fetched.trim())?;
            let local_is_ahead = operation == Operation::Sync
                && git::is_ancestor(git, root, fetched.trim(), &original)?;
            let diverged = !remote_is_ahead && !local_is_ahead;
            if operation == Operation::Pull && strategy == PullStrategy::FastForward {
                // Fast-forward when the remote is ahead. Create a merge commit when
                // the branches diverged, matching a normal `git pull` merge.
                merge_fetched(
                    git,
                    root,
                    remote,
                    target,
                    fetched.trim(),
                    sub_recurse_cfg,
                    cancel,
                )?;
            } else if diverged && strategy == PullStrategy::FastForward {
                if sync_order == SyncOrder::PushThenPull && !push_rejected {
                    return Err("The fetched branch diverged after the initial push. Refresh before retrying Sync.".into());
                }
                if !merge_fetched(
                    git,
                    root,
                    remote,
                    target,
                    fetched.trim(),
                    sub_recurse_cfg,
                    cancel,
                )? {
                    return Ok(());
                }
                let merged = head(git, root)?;
                return push_tip(git, root, remote, &destination, &merged, None, cancel);
            } else if operation == Operation::Sync
                && sync_order == SyncOrder::PullThenPush
                && local_is_ahead
                && !remote_is_ahead
            {
                return push_tip(git, root, remote, &destination, &original, None, cancel);
            } else if remote_is_ahead || (diverged && strategy == PullStrategy::Rebase) {
                let fetched = fetched.trim();
                match strategy {
                    PullStrategy::FastForward => {
                        git::run_without_timeout(
                            git,
                            root,
                            &[
                                "-c",
                                sub_recurse_cfg,
                                "merge",
                                "--ff-only",
                                "--no-edit",
                                "--no-autostash",
                                "--overwrite-ignore",
                                "--",
                                fetched,
                            ],
                            Some(cancel),
                            None,
                        )
                        .map_err(|error| format!(
                            "Could not fast-forward: {error} Check Git hooks, repository locks and permissions; refresh before retrying."
                        ))?;
                    }
                    PullStrategy::Rebase => {
                        git::run_without_timeout(
                            git,
                            root,
                            &[
                                "-c",
                                sub_recurse_cfg,
                                "rebase",
                                "--merge",
                                "--no-autostash",
                                "--no-autosquash",
                                "--no-rebase-merges",
                                "--no-update-refs",
                                "--no-fork-point",
                                fetched,
                            ],
                            Some(cancel),
                            None,
                        )
                        .map_err(|error| format!(
                            "{error}\nIf conflicts occurred, resolve them in the working tree, then use Continue or Abort."
                        ))?;
                    }
                }
            }
        }
    }
    Ok(())
}

// Returns false when Git is waiting for conflict resolution.
fn merge_fetched(
    git: &GitContext,
    root: &Path,
    remote: &str,
    target: &str,
    fetched: &str,
    sub_recurse_cfg: &str,
    cancel: &AtomicBool,
) -> Result<bool, String> {
    let message = format!("Merge remote-tracking branch '{remote}/{target}'");
    // Replace untracked files the fetched commit already contains. Git would
    // abort the merge and leave those files untouched.
    let aside = untracked_pull::relocate_untracked_collisions(git, root, fetched, cancel)?;
    let error = match git::run_without_timeout(
        git,
        root,
        &[
            "-c",
            sub_recurse_cfg,
            "merge",
            "--ff",
            "--no-edit",
            "--no-autostash",
            "--overwrite-ignore",
            "-m",
            &message,
            "--",
            fetched,
        ],
        Some(cancel),
        None,
    ) {
        Ok(_) => {
            aside.keep_incoming();
            return Ok(true);
        }
        Err(error) => error,
    };
    let (changes, sequencing) = git::load_changes_and_sequencing(git, root)?;
    if git::stopped_on_conflicts(sequencing, &changes, git::Sequencing::Merge) {
        aside.keep_incoming();
        return Ok(false);
    }
    if sequencing == git::Sequencing::Merge {
        git::run(git, root, &["merge", "--abort"]).map_err(|abort| {
            format!("Could not merge fetched changes: {error} Cleanup also failed: {abort}")
        })?;
    }
    Err(format!(
        "Could not merge fetched changes: {error} Check local changes, Git hooks, repository locks and permissions; refresh before retrying."
    ))
}

fn fetch_tags(
    git: &GitContext,
    root: &Path,
    remote: &str,
    prune_tags: bool,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let prune_arg = if prune_tags { "--prune" } else { "--no-prune" };
    git::run_without_timeout(
        git,
        root,
        &[
            "fetch",
            "--no-recurse-submodules",
            prune_arg,
            "--no-tags",
            "--",
            remote,
            "+refs/tags/*:refs/tags/*",
        ],
        Some(cancel),
        None,
    )
    .map(|_| ())
}

pub(super) fn push_tip(
    git: &GitContext,
    root: &Path,
    remote: &str,
    destination: &str,
    original: &str,
    force_lease: Option<&ForcePushLease>,
    cancel: &AtomicBool,
) -> Result<(), String> {
    git::run_without_timeout(
        git,
        root,
        &push_arguments(remote, destination, original, force_lease)
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        Some(cancel),
        None,
    )?;
    Ok(())
}

fn push_arguments(
    remote: &str,
    destination: &str,
    original: &str,
    force_lease: Option<&ForcePushLease>,
) -> Vec<String> {
    // Push only the reviewed branch tip, never configured mirror/force/tag refspecs.
    let mut args = vec![
        "push".to_owned(),
        "--porcelain".to_owned(),
        "--no-mirror".to_owned(),
        "--no-follow-tags".to_owned(),
        "--recurse-submodules=no".to_owned(),
    ];
    if let Some(lease) = force_lease {
        args.push(format!(
            "--force-with-lease={destination}:{}",
            lease.expected_remote_oid
        ));
    } else {
        args.push("--no-force".to_owned());
    }
    args.push("--".to_owned());
    args.push(remote.to_owned());
    args.push(format!("{original}:{destination}"));
    args
}

pub(super) fn update_tracking_ref(
    git: &GitContext,
    root: &Path,
    tracking_ref: &str,
    commit: &str,
) -> Result<(), String> {
    if let Some(tracking) = tracking_ref
        .strip_prefix("refs/remotes/")
        .filter(|name| !name.is_empty() && !name.starts_with('/') && !name.contains("@{"))
    {
        let tracking = format!("refs/remotes/{tracking}");
        git::run(git, root, &["update-ref", "--", &tracking, commit]).map_err(|error| {
            format!(
                "The remote branch was updated, but its local remote-tracking ref could not be moved.\n{error}"
            )
        })?;
    }
    Ok(())
}

pub fn set_upstream(
    git: &GitContext,
    root: &Path,
    local: &str,
    remote: &str,
    target: &str,
) -> Result<(), String> {
    let state = load(git, root)?;
    if state.branch.as_deref() != Some(local) || !state.remotes.iter().any(|r| r == remote) {
        return Err("The branch or remote changed. Refresh before setting upstream.".into());
    }
    if let Some(reason) = branches::name_hint(target) {
        return Err(reason.into());
    }
    git::run(
        git,
        root,
        &[
            "branch",
            &format!("--set-upstream-to=refs/remotes/{remote}/{target}"),
            "--",
            local,
        ],
    )
    .map(|_| ())
}

pub fn fetch_all(git: &GitContext, root: &Path, cancel: &AtomicBool) -> Result<(), String> {
    let state = load(git, root)?;
    if state.remotes.is_empty() {
        return Err("No configured remotes.".into());
    }
    let prune_arg = if state.prune_branches {
        "--prune"
    } else {
        "--no-prune"
    };
    // `git fetch --all` prunes the shared tag namespace once per remote.
    // With `fetch.pruneTags`, that deletes a tag still published on another
    // remote, and a local-only tag. Explicit tag refspecs stay on `fetch_tags`.
    git::run_without_timeout(
        git,
        root,
        &[
            "fetch",
            "--all",
            prune_arg,
            "--no-prune-tags",
            "--no-recurse-submodules",
        ],
        Some(cancel),
        None,
    )?;
    Ok(())
}
