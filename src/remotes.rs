//! Explicit remote operations. Authentication stays with Git; diagnostics omit credentials.
use crate::git::GitContext;
use crate::{branches, git, models::RefKind};
use std::{path::Path, sync::atomic::AtomicBool, time::Duration};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Fetch,
    Sync,
    Pull,
    Push,
}
impl Operation {
    pub fn label(self) -> &'static str {
        match self {
            Self::Fetch => "Fetch",
            Self::Sync => "Sync",
            Self::Pull => "Pull",
            Self::Push => "Push",
        }
    }
    pub fn success(self) -> &'static str {
        match self {
            Self::Fetch => "Fetch complete",
            Self::Sync => "Sync complete",
            Self::Pull => "Pull complete",
            Self::Push => "Push complete",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteTip {
    pub oid: String,
    pub merged_into_source: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForcePushLease {
    pub expected_remote_oid: String,
    pub tracking_ref: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewedForcePush {
    pub lease: ForcePushLease,
    pub expected_local_oid: String,
}

#[derive(Clone, Default)]
pub struct State {
    pub remotes: Vec<String>,
    pub remote_urls: std::collections::BTreeMap<String, String>,
    pub branch: Option<String>,
    pub branch_oid: Option<String>,
    pub upstream_remote: Option<String>,
    pub upstream_ref: Option<String>,
    pub upstream_tracking_ref: Option<String>,
    pub remote_tips: std::collections::BTreeMap<String, RemoteTip>,
    pub standard_fetch_remotes: std::collections::BTreeSet<String>,
}

impl State {
    pub fn upstream_or_origin(&self) -> Option<&str> {
        self.upstream_remote
            .as_ref()
            .filter(|remote| self.remotes.contains(remote))
            .map(String::as_str)
            .or_else(|| {
                self.remotes
                    .iter()
                    .find(|remote| *remote == "origin")
                    .map(String::as_str)
            })
    }

    pub fn force_push_lease(&self, remote: &str, target: &str) -> Option<ForcePushLease> {
        self.branch_oid.as_ref()?;
        let tracking_ref = if self.upstream_remote.as_deref() == Some(remote)
            && self.upstream_ref.as_deref() == Some(target)
        {
            self.upstream_tracking_ref.clone()
        } else if self.standard_fetch_remotes.contains(remote) {
            Some(format!("refs/remotes/{remote}/{target}"))
        } else {
            None
        }?;
        let tip = self.remote_tips.get(&tracking_ref)?;
        (!tip.merged_into_source).then(|| ForcePushLease {
            expected_remote_oid: tip.oid.clone(),
            tracking_ref,
        })
    }
}

fn collect_remote_tips(
    git: &GitContext,
    root: &Path,
    refs: &[crate::models::BranchRef],
    source_oid: Option<&str>,
) -> Result<std::collections::BTreeMap<String, RemoteTip>, String> {
    let merged = if let Some(oid) = source_oid.filter(|oid| branches::is_commit_id(oid)) {
        git::text(git::run(
            git,
            root,
            &[
                "for-each-ref",
                "--merged",
                oid,
                "--format=%(refname)",
                "refs/remotes",
            ],
        )?)?
        .lines()
        .map(str::to_owned)
        .collect::<std::collections::BTreeSet<_>>()
    } else {
        std::collections::BTreeSet::new()
    };
    Ok(refs
        .iter()
        .filter(|entry| entry.kind == RefKind::Remote && branches::is_commit_id(&entry.hash))
        .map(|entry| {
            (
                entry.full_name.clone(),
                RemoteTip {
                    oid: entry.hash.to_ascii_lowercase(),
                    merged_into_source: merged.contains(&entry.full_name),
                },
            )
        })
        .collect())
}

pub fn load(git: &GitContext, root: &Path) -> Result<State, String> {
    // `remote` lists only names, never URLs or credentials.
    let names = git::text(git::run(git, root, &["remote"])?)?;
    let remotes = names.lines().map(str::to_owned).collect::<Vec<_>>();
    if remotes
        .iter()
        .any(|name| name.is_empty() || name.starts_with('-') || name.chars().any(char::is_control))
    {
        return Err("Unsupported remote name".into());
    }
    let refs = branches::load(git, root)?;
    let current_local = refs
        .refs
        .iter()
        .find(|r| r.kind == RefKind::Local && r.current);
    let branch = current_local.map(|r| r.name.clone());
    let branch_oid = current_local
        .filter(|r| branches::is_commit_id(&r.hash))
        .map(|r| r.hash.to_ascii_lowercase());
    let config = crate::remote_config::load(git, root)?;
    let standard_fetch_remotes = remotes
        .iter()
        .filter(|remote| config.has_standard_branch_fetch(remote))
        .cloned()
        .collect();
    let remote_tips = collect_remote_tips(git, root, &refs.refs, branch_oid.as_deref())?;
    let mut state = State {
        remotes,
        remote_urls: config
            .entries
            .into_iter()
            .map(|entry| (entry.name, entry.fetch_display))
            .collect(),
        branch,
        branch_oid,
        remote_tips,
        standard_fetch_remotes,
        ..Default::default()
    };
    if let Some(branch) = &state.branch {
        let output = git::text(git::run(
            git,
            root,
            &[
                "for-each-ref",
                "--format=%(refname)%00%(upstream:remotename)%00%(upstream:remoteref)%00%(upstream)%00",
                &format!("refs/heads/{branch}"),
            ],
        )?)?;
        for line in output.lines() {
            let parts = line.split('\0').collect::<Vec<_>>();
            if parts.len() != 5 {
                return Err("Invalid upstream metadata".into());
            }
            if parts[0] == format!("refs/heads/{branch}")
                && !parts[1].is_empty()
                && !parts[2].is_empty()
            {
                state.upstream_remote = Some(parts[1].into());
                state.upstream_ref = parts[2].strip_prefix("refs/heads/").map(str::to_owned);
                state.upstream_tracking_ref = (!parts[3].is_empty()).then(|| parts[3].into());
            }
        }
    }
    Ok(state)
}

fn head(git: &GitContext, root: &Path) -> Result<String, String> {
    let oid = git::text(git::run(
        git,
        root,
        &["rev-parse", "--verify", "HEAD^{commit}"],
    )?)?;
    Ok(oid.trim().into())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PullStrategy {
    #[default]
    FastForward,
    Rebase,
}

fn require_pull_ready(
    git: &GitContext,
    root: &Path,
    operation: Operation,
    strategy: PullStrategy,
) -> Result<(), String> {
    // Merge pull follows `git merge --ff`. Uncommitted changes stay when the
    // incoming commits do not touch them; Git aborts when they would be
    // overwritten. Rebase and Sync still need a clean worktree.
    let fast_forward_pull = operation == Operation::Pull && strategy == PullStrategy::FastForward;
    if !fast_forward_pull && !git::load(git, root)?.changes.is_empty() {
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
    run_with_tags(
        git,
        root,
        operation,
        remote,
        target,
        expected_branch,
        cancel,
        None,
        None,
    )
}

/// `None` preserves normal Fetch behavior; Pull supplies an explicit tag choice.
#[cfg(test)]
#[expect(
    clippy::too_many_arguments,
    reason = "pass the worker Git context explicitly"
)]
pub fn run_with_tags(
    git: &GitContext,
    root: &Path,
    operation: Operation,
    remote: &str,
    target: &str,
    expected_branch: Option<&str>,
    cancel: &AtomicBool,
    update_tags: Option<bool>,
    pull_strategy: Option<PullStrategy>,
) -> Result<(), String> {
    run_with_options(
        git,
        root,
        operation,
        remote,
        target,
        expected_branch,
        cancel,
        update_tags,
        pull_strategy,
        None,
    )
}

/// `None` preserves normal Fetch behavior; Pull supplies an explicit tag choice.
/// `force_push` enables `--force-with-lease` only for a reviewed non-fast-forward Push.
#[expect(
    clippy::too_many_arguments,
    reason = "pass the worker Git context explicitly"
)]
pub fn run_with_options(
    git: &GitContext,
    root: &Path,
    operation: Operation,
    remote: &str,
    target: &str,
    expected_branch: Option<&str>,
    cancel: &AtomicBool,
    update_tags: Option<bool>,
    pull_strategy: Option<PullStrategy>,
    force_push: Option<&ReviewedForcePush>,
) -> Result<(), String> {
    if force_push.is_some() && operation != Operation::Push {
        return Err("Force push is only supported for Push operations.".into());
    }
    let state = load(git, root)?;
    if !state.remotes.iter().any(|name| name == remote) {
        return Err("Choose a configured remote, then refresh before retrying.".into());
    }
    let timeout = Duration::from_secs(600);
    if operation == Operation::Fetch {
        if update_tags == Some(true) {
            fetch_tags(git, root, remote, cancel)?;
        }
        let mut args = vec!["fetch", "--no-recurse-submodules"];
        if update_tags.is_some() {
            args.push("--no-tags");
        }
        args.extend(["--", remote]);
        git::run_controlled(git, root, &args, timeout, Some(cancel))?;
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
    if operation == Operation::Sync {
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
    }
    match operation {
        Operation::Fetch => unreachable!(),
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
                fetch_tags(git, root, remote, cancel)?;
            }
            git::run_controlled(
                git,
                root,
                &[
                    "fetch",
                    "--no-recurse-submodules",
                    "--no-tags",
                    "--",
                    remote,
                    &destination,
                ],
                timeout,
                Some(cancel),
            )?;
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
            let remote_is_ahead = git::run(
                git,
                root,
                &["merge-base", "--is-ancestor", &original, fetched.trim()],
            )
            .is_ok();
            let local_is_ahead = operation == Operation::Sync
                && git::run(
                    git,
                    root,
                    &["merge-base", "--is-ancestor", fetched.trim(), &original],
                )
                .is_ok();
            let diverged = !remote_is_ahead && !local_is_ahead;
            if operation == Operation::Pull && strategy == PullStrategy::FastForward {
                // Fast-forward when the remote is ahead. Create a merge commit when
                // the branches diverged, matching a normal `git pull` merge.
                merge_fetched(git, root, remote, target, fetched.trim(), cancel)?;
            } else if diverged && strategy == PullStrategy::FastForward {
                return Err(format!(
                    "{} requires a fast-forward. The branches diverged; merge or rebase them separately.",
                    operation.label()
                ));
            } else if remote_is_ahead || (diverged && strategy == PullStrategy::Rebase) {
                let fetched = fetched.trim();
                match strategy {
                    PullStrategy::FastForward => {
                        git::run_controlled(
                            git,
                            root,
                            &[
                                "-c",
                                "submodule.recurse=false",
                                "merge",
                                "--ff-only",
                                "--no-edit",
                                "--no-autostash",
                                "--no-overwrite-ignore",
                                "--",
                                fetched,
                            ],
                            timeout,
                            Some(cancel),
                        )
                        .map_err(|error| format!(
                            "Could not fast-forward: {error} Check ignored-file conflicts, Git hooks, repository locks and permissions; refresh before retrying."
                        ))?;
                    }
                    PullStrategy::Rebase => {
                        git::run_controlled(
                            git,
                            root,
                            &[
                                "-c",
                                "submodule.recurse=false",
                                "rebase",
                                "--no-autostash",
                                "--no-autosquash",
                                "--no-rebase-merges",
                                "--no-update-refs",
                                "--no-fork-point",
                                fetched,
                            ],
                            timeout,
                            Some(cancel),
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

fn merge_fetched(
    git: &GitContext,
    root: &Path,
    remote: &str,
    target: &str,
    fetched: &str,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let message = format!("Merge remote-tracking branch '{remote}/{target}'");
    let error = match git::run_controlled(
        git,
        root,
        &[
            "-c",
            "submodule.recurse=false",
            "merge",
            "--ff",
            "--no-edit",
            "--no-autostash",
            "--no-overwrite-ignore",
            "-m",
            &message,
            "--",
            fetched,
        ],
        Duration::from_secs(600),
        Some(cancel),
    ) {
        Ok(_) => return Ok(()),
        Err(error) => error,
    };
    let snapshot = git::load(git, root)?;
    if snapshot.sequencing == git::Sequencing::Merge
        && snapshot
            .changes
            .iter()
            .any(|change| change.kind == crate::models::ChangeKind::Conflicted)
    {
        return Ok(());
    }
    if snapshot.sequencing == git::Sequencing::Merge {
        git::run(git, root, &["merge", "--abort"]).map_err(|abort| {
            format!("Could not merge fetched changes: {error} Cleanup also failed: {abort}")
        })?;
    }
    Err(format!(
        "Could not merge fetched changes: {error} Check local changes, ignored-file conflicts, Git hooks, repository locks and permissions; refresh before retrying."
    ))
}

fn fetch_tags(
    git: &GitContext,
    root: &Path,
    remote: &str,
    cancel: &AtomicBool,
) -> Result<(), String> {
    git::run_controlled(
        git,
        root,
        &[
            "fetch",
            "--no-recurse-submodules",
            "--no-tags",
            "--",
            remote,
            "+refs/tags/*:refs/tags/*",
        ],
        Duration::from_secs(600),
        Some(cancel),
    )
    .map(|_| ())
}

fn push_tip(
    git: &GitContext,
    root: &Path,
    remote: &str,
    destination: &str,
    original: &str,
    force_lease: Option<&ForcePushLease>,
    cancel: &AtomicBool,
) -> Result<(), String> {
    git::run_controlled(
        git,
        root,
        &push_arguments(remote, destination, original, force_lease)
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        Duration::from_secs(600),
        Some(cancel),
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

fn update_tracking_ref(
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

/// A reviewed operation on one remote-tracking ref.
#[derive(Clone, PartialEq, Eq)]
pub struct BranchPreview {
    full_name: String,
    pub oid: String,
    pub owner: String,
    pub branch: String,
    pub has_owner: bool,
    pub destinations: Vec<String>,
    pub tracking_refs: Vec<String>,
    upstream: Option<String>,
    upstream_tracking_ref: Option<String>,
    remote_tips: std::collections::BTreeMap<String, RemoteTip>,
    pub can_delete_remote: bool,
    config: crate::remote_config::Snapshot,
}

impl BranchPreview {
    fn push_destination(&self, remote: &str, custom_ref: Option<&str>) -> String {
        match custom_ref {
            Some(name) if name.starts_with("refs/") => name.to_owned(),
            Some(name) => format!("refs/heads/{name}"),
            None if remote == self.owner => format!("refs/heads/{}", self.branch),
            None => self.full_name.clone(),
        }
    }

    pub fn force_push_lease(
        &self,
        remote: &str,
        custom_ref: Option<&str>,
    ) -> Option<ForcePushLease> {
        let destination = self.push_destination(remote, custom_ref);
        let tracking_ref = if custom_ref.is_none() && remote == self.owner {
            self.upstream_tracking_ref.clone().or_else(|| {
                self.config
                    .has_standard_branch_fetch(remote)
                    .then(|| format!("refs/remotes/{remote}/{}", self.branch))
            })
        } else if let Some(dest_branch) = destination.strip_prefix("refs/heads/") {
            self.config
                .has_standard_branch_fetch(remote)
                .then(|| format!("refs/remotes/{remote}/{dest_branch}"))
        } else {
            None
        }?;
        let tip = self.remote_tips.get(&tracking_ref)?;
        (!tip.merged_into_source).then(|| ForcePushLease {
            expected_remote_oid: tip.oid.clone(),
            tracking_ref,
        })
    }
}

pub fn preview_branch(
    git: &GitContext,
    root: &Path,
    full_name: &str,
) -> Result<BranchPreview, String> {
    let refs = branches::load(git, root)?;
    let source = refs
        .refs
        .iter()
        .find(|entry| entry.kind != RefKind::Tag && entry.full_name == full_name)
        .ok_or("The selected branch no longer exists. Refresh branches and tags.")?;
    let config = crate::remote_config::load(git, root)?;
    let split_remote = |name: &str| {
        config
            .entries
            .iter()
            .filter_map(|entry| {
                let branch = name.strip_prefix(&entry.name)?.strip_prefix('/')?;
                Some((entry.name.as_str(), branch))
            })
            .max_by_key(|(owner, _)| owner.len())
            .map(|(owner, branch)| (owner.to_owned(), branch.to_owned()))
    };
    let (owner, branch, upstream_tracking_ref) = if source.kind == RefKind::Local {
        let output = git::text(git::run(
            git,
            root,
            &[
                "for-each-ref",
                "--count=1",
                "--format=%(upstream:remotename)%00%(upstream:remoteref)%00%(upstream)",
                "--",
                full_name,
            ],
        )?)?;
        let mut fields = output.trim_end_matches('\n').split('\0');
        let remote = fields.next().unwrap_or_default();
        let reference = fields.next().unwrap_or_default();
        let tracking = fields.next().unwrap_or_default();
        reference
            .strip_prefix("refs/heads/")
            .filter(|_| config.entries.iter().any(|entry| entry.name == remote))
            .map(|name| {
                (
                    remote.to_owned(),
                    name.to_owned(),
                    (!tracking.is_empty()).then(|| tracking.to_owned()),
                )
            })
            .unwrap_or_else(|| {
                let owner = config
                    .entries
                    .iter()
                    .find(|entry| entry.name == "origin")
                    .or_else(|| config.entries.first())
                    .map_or_else(String::new, |entry| entry.name.clone());
                (owner, source.name.clone(), None)
            })
    } else {
        let (owner, branch) = split_remote(&source.name)
            .or_else(|| {
                source
                    .name
                    .split_once('/')
                    .map(|(owner, branch)| (owner.into(), branch.into()))
            })
            .ok_or("The remote-tracking branch has no remote name.")?;
        (owner, branch, None)
    };
    let has_owner = config.entries.iter().any(|entry| entry.name == owner);
    let can_delete_remote = source.kind == RefKind::Remote
        && config.has_standard_branch_fetch(&owner)
        && !config.entries.iter().any(|entry| {
            entry.name != owner
                && source
                    .name
                    .strip_prefix(&entry.name)
                    .is_some_and(|suffix| suffix.starts_with('/'))
                && config.has_standard_branch_fetch(&entry.name)
        });
    let (destinations, tracking_refs) = if source.kind == RefKind::Local {
        (
            config
                .entries
                .iter()
                .map(|entry| entry.name.clone())
                .collect(),
            refs.refs
                .iter()
                .filter(|entry| entry.kind == RefKind::Remote)
                .map(|entry| entry.full_name.clone())
                .collect(),
        )
    } else {
        (Vec::new(), Vec::new())
    };
    let remote_tips = collect_remote_tips(git, root, &refs.refs, Some(&source.hash))?;
    Ok(BranchPreview {
        full_name: full_name.into(),
        oid: source.hash.clone(),
        owner,
        branch,
        has_owner,
        destinations,
        tracking_refs,
        upstream: source.upstream.clone(),
        upstream_tracking_ref,
        remote_tips,
        can_delete_remote,
        config,
    })
}

pub fn push_branch(
    git: &GitContext,
    root: &Path,
    expected: &BranchPreview,
    custom_ref: Option<&str>,
    force_lease: Option<&ForcePushLease>,
    cancel: &AtomicBool,
) -> Result<(), String> {
    push_branch_to(
        git,
        root,
        expected,
        &expected.owner,
        custom_ref,
        force_lease,
        cancel,
    )
}

pub fn push_branch_to(
    git: &GitContext,
    root: &Path,
    expected: &BranchPreview,
    remote: &str,
    custom_ref: Option<&str>,
    force_lease: Option<&ForcePushLease>,
    cancel: &AtomicBool,
) -> Result<(), String> {
    if preview_branch(git, root, &expected.full_name)? != *expected {
        return Err(
            "The branch or remote configuration changed. Reload details and review the push again."
                .into(),
        );
    }
    let (endpoint, config) = crate::remote_config::push_endpoint(git, root, remote)?;
    if config != expected.config {
        return Err(
            "The remote configuration changed. Reload details and review the push again.".into(),
        );
    }
    let destination = expected.push_destination(remote, custom_ref);
    git::run(git, root, &["check-ref-format", &destination])
        .map_err(|_| "Enter a valid Git ref for the push destination.".to_owned())?;
    if let Some(lease) = force_lease {
        if !branches::is_commit_id(&lease.expected_remote_oid) {
            return Err("Invalid commit id for force push lease.".into());
        }
        if expected.force_push_lease(remote, custom_ref).as_ref() != Some(lease) {
            return Err(
                "The destination branch or remote tip changed. Reload details and review the push again."
                    .into(),
            );
        }
    }
    push_tip(
        git,
        root,
        &endpoint,
        &destination,
        &expected.oid,
        force_lease,
        cancel,
    )?;
    if let Some(lease) = force_lease {
        update_tracking_ref(git, root, &lease.tracking_ref, &expected.oid)?;
    }
    Ok(())
}

/// Reviewed push of the current branch's tracked remote ref up to one commit.
#[derive(Clone, PartialEq, Eq)]
pub struct PushUpToPreview {
    pub commit: String,
    pub head: String,
    pub branch: String,
    pub branch_name: String,
    pub remote: String,
    pub destination: String,
    pub upstream_ref: String,
    pub upstream_oid: String,
    pub on_branch: bool,
    pub already_pushed: bool,
    pub fast_forward: bool,
    config: crate::remote_config::Snapshot,
}

impl PushUpToPreview {
    pub fn can_force_push(&self) -> bool {
        self.on_branch && !self.fast_forward && self.commit != self.upstream_oid
    }

    pub fn force_push_lease(&self) -> Option<ForcePushLease> {
        self.can_force_push().then(|| ForcePushLease {
            expected_remote_oid: self.upstream_oid.clone(),
            tracking_ref: self.upstream_ref.clone(),
        })
    }
}

pub fn preview_push_up_to(
    git: &GitContext,
    root: &Path,
    commit: &str,
) -> Result<PushUpToPreview, String> {
    if !branches::is_commit_id(commit) {
        return Err("The selected object is not a commit.".into());
    }
    let peeled = one_line(git::run(
        git,
        root,
        &[
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!("{commit}^{{commit}}"),
        ],
    )?)?;
    if !peeled.eq_ignore_ascii_case(commit) {
        return Err("The selected object is not a commit.".into());
    }
    let commit = peeled.to_ascii_lowercase();
    let branch_name = one_line(git::run(git, root, &["rev-parse", "--abbrev-ref", "HEAD"])?)?;
    if branch_name.is_empty() || branch_name == "HEAD" {
        return Err("Push requires the current branch.".into());
    }
    let branch = format!("refs/heads/{branch_name}");
    let upstream = one_line(git::run(
        git,
        root,
        &[
            "for-each-ref",
            "--format=%(upstream:remotename)%00%(upstream:remoteref)%00%(upstream)",
            "--",
            &branch,
        ],
    )?)?;
    if upstream.is_empty() {
        return Err("The current branch no longer exists. Refresh and try again.".into());
    }
    let mut fields = upstream.split('\0');
    let remote = fields.next().unwrap_or_default();
    let destination = fields.next().unwrap_or_default();
    let upstream_ref = fields.next().unwrap_or_default();
    if remote.is_empty() || destination.is_empty() || upstream_ref.is_empty() {
        return Err("The current branch does not track a remote branch.".into());
    }
    let upstream_oid = match git::run(
        git,
        root,
        &["rev-parse", "--verify", "--end-of-options", upstream_ref],
    ) {
        Ok(bytes) => one_line(bytes)?.to_ascii_lowercase(),
        Err(_) => {
            return Err(
                "The tracked remote branch is not available locally. Fetch and try again.".into(),
            );
        }
    };
    let head = one_line(git::run(
        git,
        root,
        &["rev-parse", "--verify", "--end-of-options", "HEAD^{commit}"],
    )?)?
    .to_ascii_lowercase();
    let on_branch = git::is_ancestor(git, root, &commit, &head)?;
    let remote_contains = git::is_ancestor(git, root, &commit, &upstream_oid)?;
    let remote_is_ancestor = git::is_ancestor(git, root, &upstream_oid, &commit)?;
    let config = crate::remote_config::load(git, root)?;
    if !config.entries.iter().any(|entry| entry.name == remote) {
        return Err("The tracked remote is no longer configured.".into());
    }
    Ok(PushUpToPreview {
        already_pushed: on_branch && remote_contains,
        fast_forward: on_branch && remote_is_ancestor && commit != upstream_oid,
        on_branch,
        commit,
        head,
        branch,
        branch_name,
        remote: remote.to_owned(),
        destination: destination.to_owned(),
        upstream_ref: upstream_ref.to_owned(),
        upstream_oid,
        config,
    })
}

pub fn push_up_to(
    git: &GitContext,
    root: &Path,
    expected: &PushUpToPreview,
    force_with_lease: bool,
    cancel: &AtomicBool,
) -> Result<(), String> {
    if preview_push_up_to(git, root, &expected.commit)? != *expected {
        return Err("The branch or selected commit changed. Close and reopen Push.".into());
    }
    let force_lease = if force_with_lease {
        let Some(lease) = expected.force_push_lease() else {
            return Err(
                "Force push is only available for a reviewed non-fast-forward update.".into(),
            );
        };
        Some(lease)
    } else {
        if !expected.fast_forward {
            return Err("This commit cannot be pushed without rewriting the remote branch.".into());
        }
        None
    };
    let (endpoint, config) = crate::remote_config::push_endpoint(git, root, &expected.remote)?;
    if config != expected.config {
        return Err("The remote configuration changed. Close and reopen Push.".into());
    }
    git::run(git, root, &["check-ref-format", &expected.destination])
        .map_err(|_| "The tracked remote branch is not a valid Git ref.".to_owned())?;
    // Push the reviewed commit, never the branch tip or a configured force refspec.
    push_tip(
        git,
        root,
        &endpoint,
        &expected.destination,
        &expected.commit,
        force_lease.as_ref(),
        cancel,
    )?;
    // An explicit commit refspec does not move the remote-tracking ref. Record
    // the accepted commit so the next review sees the remote tip.
    update_tracking_ref(git, root, &expected.upstream_ref, &expected.commit)?;
    Ok(())
}

fn one_line(bytes: Vec<u8>) -> Result<String, String> {
    Ok(git::text(bytes)?.trim_end_matches(['\r', '\n']).to_owned())
}

pub fn update_branch_tracking(
    git: &GitContext,
    root: &Path,
    expected: &BranchPreview,
    upstream: Option<&str>,
) -> Result<(), String> {
    let branch = expected
        .full_name
        .strip_prefix("refs/heads/")
        .ok_or("Select a local branch to change tracking.")?;
    if preview_branch(git, root, &expected.full_name)? != *expected {
        return Err(
            "Branches or remote configuration changed. Reload details and review again.".into(),
        );
    }
    let option = if let Some(upstream) = upstream {
        if !expected
            .tracking_refs
            .iter()
            .any(|reference| reference == upstream)
        {
            return Err("Select a remote-tracking branch.".into());
        }
        format!("--set-upstream-to={upstream}")
    } else {
        "--unset-upstream".into()
    };
    git::run(git, root, &["branch", &option, "--", branch]).map(|_| ())
}

pub fn delete_branch(
    git: &GitContext,
    root: &Path,
    expected: &BranchPreview,
    also_remote: bool,
    cancel: &AtomicBool,
) -> Result<(), String> {
    if !expected.full_name.starts_with("refs/remotes/") {
        return Err("Select a remote-tracking branch to delete.".into());
    }
    if preview_branch(git, root, &expected.full_name)? != *expected {
        return Err("The branch or remote configuration changed. Reload details and review the deletion again.".into());
    }
    if also_remote {
        if !expected.can_delete_remote {
            return Err("The remote does not use the standard branch fetch mapping.".into());
        }
        let (endpoint, config) = crate::remote_config::push_endpoint(git, root, &expected.owner)?;
        if config != expected.config {
            return Err(
                "The remote configuration changed. Reload details and review the deletion again."
                    .into(),
            );
        }
        let destination = format!("refs/heads/{}", expected.branch);
        git::run_controlled(
            git,
            root,
            &[
                "push",
                "--porcelain",
                "--no-mirror",
                "--no-follow-tags",
                "--recurse-submodules=no",
                &format!("--force-with-lease={destination}:{}", expected.oid),
                "--",
                &endpoint,
                &format!(":{destination}"),
            ],
            Duration::from_secs(600),
            Some(cancel),
        )?;
    }
    git::run(
        git,
        root,
        &[
            "update-ref",
            "--no-deref",
            "-d",
            &expected.full_name,
            &expected.oid,
        ],
    )
    .map(|_| ())
    .or_else(|error| {
        if also_remote
            && git::run(
                git,
                root,
                &["for-each-ref", "--format=%(refname)", &expected.full_name],
            )
            .is_ok_and(|output| output.is_empty())
        {
            return Ok(());
        }
        if also_remote {
            Err(format!(
                "The branch was deleted from '{}', but local deletion did not complete.\n{error}",
                expected.owner
            ))
        } else {
            Err(error)
        }
    })
}

#[derive(Clone, PartialEq, Eq)]
pub struct TagPushPreview {
    pub full_name: String,
    pub oid: String,
    pub remote: String,
    pub endpoint_display: String,
    endpoint: String,
    config: crate::remote_config::Snapshot,
}

pub fn preview_tag_push(
    git: &GitContext,
    root: &Path,
    full_name: &str,
    remote: &str,
) -> Result<TagPushPreview, String> {
    let refs = branches::load(git, root)?;
    let tag = refs
        .refs
        .iter()
        .find(|entry| entry.kind == RefKind::Tag && entry.full_name == full_name)
        .ok_or("Select an existing tag and reload details.")?;
    if let Some(reason) = branches::tag_hint(&tag.name, "") {
        return Err(reason.into());
    }
    let (endpoint, config) = crate::remote_config::push_endpoint(git, root, remote)?;
    Ok(TagPushPreview {
        full_name: tag.full_name.clone(),
        oid: tag.hash.clone(),
        remote: remote.into(),
        endpoint_display: crate::remote_config::redact_url(&endpoint),
        endpoint,
        config,
    })
}

pub fn create_and_push_tag(
    git: &GitContext,
    root: &Path,
    name: &str,
    message: &str,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let state = load(git, root)?;
    let remote = state
        .upstream_or_origin()
        .ok_or("Cannot push the tag. Configure an upstream for the current branch or add a remote named origin.")?;
    let (_, config) = crate::remote_config::push_endpoint(git, root, remote)?;
    branches::create_tag(git, root, name, message)?;
    (|| {
        let tag = preview_tag_push(git, root, &format!("refs/tags/{name}"), remote)?;
        if tag.config != config {
            return Err("Remote configuration changed during tag creation.".into());
        }
        push_tag(git, root, &tag, cancel)
    })()
    .map_err(|error| format!("Tag {name} was created locally, but push to {remote} failed. To retry, use Push Selected Tag.\n{error}"))
}

pub fn push_tag(
    git: &GitContext,
    root: &Path,
    expected: &TagPushPreview,
    cancel: &AtomicBool,
) -> Result<(), String> {
    if preview_tag_push(git, root, &expected.full_name, &expected.remote)? != *expected {
        return Err(
            "The tag or remote configuration changed after review. Reload and confirm again."
                .into(),
        );
    }
    git::run_controlled(
        git,
        root,
        &[
            "push",
            "--porcelain",
            "--no-force",
            "--no-mirror",
            "--no-follow-tags",
            "--recurse-submodules=no",
            "--",
            &expected.endpoint,
            &format!("{}:{}", expected.oid, expected.full_name),
        ],
        Duration::from_secs(600),
        Some(cancel),
    )
    .map(|_| ())
}

#[derive(Clone)]
pub struct TagDeletePreview {
    full_name: String,
    oid: String,
    pub remotes: Vec<String>,
    config: crate::remote_config::Snapshot,
}

pub fn preview_tag_delete(
    git: &GitContext,
    root: &Path,
    full_name: &str,
) -> Result<TagDeletePreview, String> {
    let refs = branches::load(git, root)?;
    let tag = refs
        .refs
        .iter()
        .find(|entry| entry.kind == RefKind::Tag && entry.full_name == full_name)
        .ok_or("The selected tag no longer exists. Refresh branches and tags.")?;
    let config = crate::remote_config::load(git, root)?;
    Ok(TagDeletePreview {
        full_name: tag.full_name.clone(),
        oid: tag.hash.clone(),
        remotes: config
            .entries
            .iter()
            .map(|remote| remote.name.clone())
            .collect(),
        config,
    })
}

fn check_tag_delete(
    git: &GitContext,
    root: &Path,
    expected: &TagDeletePreview,
) -> Result<(), String> {
    if !branches::load(git, root)?.refs.iter().any(|tag| {
        tag.kind == RefKind::Tag && tag.full_name == expected.full_name && tag.hash == expected.oid
    }) {
        return Err("The local tag changed after review. Reload details and confirm again.".into());
    }
    Ok(())
}

pub fn delete_tag(
    git: &GitContext,
    root: &Path,
    expected: &TagDeletePreview,
    also_remote: bool,
    cancel: &AtomicBool,
) -> Result<(), String> {
    check_tag_delete(git, root, expected)?;
    let mut removed = 0;
    let result = (|| {
        if also_remote {
            let mut destinations = Vec::new();
            for remote in &expected.remotes {
                let (endpoint, config) = crate::remote_config::push_endpoint(git, root, remote)?;
                if config != expected.config {
                    return Err("The remote configuration changed after review. Reload details and confirm again.".into());
                }
                let listed = git::text(git::run_controlled(
                    git,
                    root,
                    &["ls-remote", "--refs", "--", &endpoint, &expected.full_name],
                    Duration::from_secs(60),
                    Some(cancel),
                )?)?;
                let advertised = listed
                    .lines()
                    .filter_map(|line| line.split_once('\t'))
                    .find(|(_, reference)| *reference == expected.full_name);
                let Some((oid, _)) = advertised else {
                    continue;
                };
                if oid != expected.oid {
                    return Err(format!(
                        "Remote '{remote}' has a different object for this tag. Its tag was kept."
                    ));
                }
                if !destinations
                    .iter()
                    .any(|(_, existing)| existing == &endpoint)
                {
                    destinations.push((remote, endpoint));
                }
            }
            for (remote, endpoint) in destinations {
                check_tag_delete(git, root, expected)?;
                if crate::remote_config::load(git, root)? != expected.config {
                    return Err("The remote configuration changed after review. Reload details and confirm again.".into());
                }
                git::run_controlled(
                    git,
                    root,
                    &[
                        "push",
                        "--porcelain",
                        "--no-mirror",
                        "--no-follow-tags",
                        "--recurse-submodules=no",
                        &format!("--force-with-lease={}:{}", expected.full_name, expected.oid),
                        "--",
                        &endpoint,
                        &format!(":{}", expected.full_name),
                    ],
                    Duration::from_secs(600),
                    Some(cancel),
                )
                .map_err(|error| {
                    format!("Could not delete the tag from remote '{remote}'.\n{error}")
                })?;
                removed += 1;
            }
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                return Err("Tag deletion cancelled.".into());
            }
        }
        git::run(
            git,
            root,
            &[
                "update-ref",
                "--no-deref",
                "-d",
                &expected.full_name,
                &expected.oid,
            ],
        )
        .map(|_| ())
    })();
    result.map_err(|error| {
        if removed == 0 {
            error
        } else {
            format!("The tag was deleted from {removed} remote destination(s). Local deletion did not complete.\n{error}")
        }
    })
}

#[cfg(test)]
mod tests;
