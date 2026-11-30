//! remotes branch actions implementation.
use super::*;

/// A reviewed operation on one remote-tracking ref.
#[derive(Clone, PartialEq, Eq)]
pub struct BranchPreview {
    pub(super) full_name: String,
    pub oid: String,
    pub owner: String,
    pub branch: String,
    pub has_owner: bool,
    pub destinations: Vec<String>,
    pub tracking_refs: Vec<String>,
    pub(super) upstream: Option<String>,
    pub(super) upstream_tracking_ref: Option<String>,
    pub(super) remote_tips: std::collections::BTreeMap<String, RemoteTip>,
    pub can_delete_remote: bool,
    pub(super) config: crate::remote_config::Snapshot,
}

impl BranchPreview {
    pub(super) fn push_destination(&self, remote: &str, custom_ref: Option<&str>) -> String {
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
    pub(super) config: crate::remote_config::Snapshot,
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
