//! remotes state implementation.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Fetch,
    FetchMore,
    SetDepth,
    Sync,
    Pull,
    Push,
}

impl Operation {
    pub fn label(self) -> &'static str {
        match self {
            Self::Fetch => "Fetch",
            Self::FetchMore => "Fetch More",
            Self::SetDepth => "Set Depth",
            Self::Sync => "Sync",
            Self::Pull => "Pull",
            Self::Push => "Push",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PullStrategy {
    #[default]
    FastForward,
    Rebase,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SyncOrder {
    #[default]
    PushThenPull,
    PullThenPush,
}

impl SyncOrder {
    pub fn label(self) -> &'static str {
        match self {
            Self::PushThenPull => "Push, then Pull",
            Self::PullThenPush => "Pull, then Push",
        }
    }
}

/// Optional parameters for [`run_with_options`].
#[derive(Default)]
pub struct RunOptions<'a> {
    pub expected_branch: Option<&'a str>,
    /// Pull and Sync with saved Pull settings supply an explicit tag choice.
    pub update_tags: Option<bool>,
    /// When `update_tags` is `Some(true)`, deletes local tags missing on the remote.
    pub prune_tags: bool,
    pub pull_strategy: Option<PullStrategy>,
    pub sync_order: SyncOrder,
    /// Enables `--force-with-lease` only for a reviewed non-fast-forward Push.
    pub force_push: Option<&'a ReviewedForcePush>,
    /// Enables `--recurse-submodules=on-demand` (Fetch) and `submodule.recurse=true` (Pull).
    pub recurse_submodules: bool,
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
    pub remote_fetch_refspecs: std::collections::BTreeMap<String, Vec<String>>,
    pub is_shallow: bool,
    pub head_commit_count: Option<usize>,
    pub prune_branches: bool,
    pub prune_tags: bool,
}

impl State {
    pub(super) fn branch_prune_arg(&self) -> &'static str {
        if self.prune_branches {
            "--prune"
        } else {
            "--no-prune"
        }
    }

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

    pub(super) fn fetch_refspecs(&self, remote: &str) -> impl Iterator<Item = &str> {
        self.remote_fetch_refspecs
            .get(remote)
            .into_iter()
            .flat_map(|specs| specs.iter().map(String::as_str))
    }
}

pub(super) fn collect_remote_tips(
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
    let remote_fetch_refspecs = remotes
        .iter()
        .map(|remote| (remote.clone(), config.fetch_refspecs(remote)))
        .collect();
    let remote_tips = collect_remote_tips(git, root, &refs.refs, branch_oid.as_deref())?;
    let is_shallow = git::text(git::run(
        git,
        root,
        &["rev-parse", "--is-shallow-repository"],
    )?)?
    .trim()
        == "true";
    let head_commit_count = if is_shallow {
        git::run(git, root, &["rev-list", "--count", "HEAD"])
            .ok()
            .and_then(|raw| git::text(raw).ok())
            .and_then(|text| text.trim().parse::<usize>().ok())
    } else {
        None
    };
    let prune_branches = git_config_bool(git, root, "fetch.prune").unwrap_or(true);
    let prune_tags = git_config_bool(git, root, "fetch.pruneTags").unwrap_or(false);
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
        remote_fetch_refspecs,
        is_shallow,
        head_commit_count,
        prune_branches,
        prune_tags,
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

fn git_config_bool(git: &GitContext, root: &Path, key: &str) -> Option<bool> {
    let raw = git::run_checked(
        git,
        root,
        &["config", "--type=bool", "--get", key],
        None,
        Duration::from_secs(15),
        None,
    )
    .ok()?;
    Some(git::text(raw).ok()?.trim() == "true")
}

pub(super) fn head(git: &GitContext, root: &Path) -> Result<String, String> {
    git::head_oid(git, root)
}
