//! Native Git-Flow workflow built on standard Git commands and local gitflow.* config.
//! Supports SmartGit's Light (feature-only) and Full (feature, release, hotfix, support) schemes.
//! No external git-flow CLI is required; no UI rendering.

mod operations;
mod validation;

pub use self::operations::{configure, finish, integrate_develop, start, start_support};
use self::validation::{classify_branch, load_remotes, non_empty_config, parse_local_config};
#[cfg(test)]
use crate::models::ChangeKind;
use crate::{
    branches,
    git::{self, GitContext},
    models::RefKind,
};
use std::path::Path;

const KEY_MASTER: &str = "gitflow.branch.master";
const KEY_DEVELOP: &str = "gitflow.branch.develop";
const KEY_ORIGIN: &str = "gitflow.origin";
const KEY_FEATURE: &str = "gitflow.prefix.feature";
const KEY_RELEASE: &str = "gitflow.prefix.release";
const KEY_HOTFIX: &str = "gitflow.prefix.hotfix";
const KEY_SUPPORT: &str = "gitflow.prefix.support";
const KEY_VERSION_TAG: &str = "gitflow.prefix.versiontag";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GitFlowMode {
    Light,
    #[default]
    Full,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitFlowConfig {
    pub mode: GitFlowMode,
    pub master: String,
    pub develop: String,
    pub remote: String,
    pub feature_prefix: String,
    pub release_prefix: String,
    pub hotfix_prefix: String,
    pub support_prefix: String,
    pub version_tag_prefix: String,
}

impl Default for GitFlowConfig {
    fn default() -> Self {
        Self {
            mode: GitFlowMode::Full,
            master: "main".into(),
            develop: "develop".into(),
            remote: String::new(),
            feature_prefix: "feature/".into(),
            release_prefix: "release/".into(),
            hotfix_prefix: "hotfix/".into(),
            support_prefix: "support/".into(),
            version_tag_prefix: String::new(),
        }
    }
}

impl GitFlowConfig {
    pub fn defaults(mode: GitFlowMode, default_master: &str, default_remote: &str) -> Self {
        let master = if default_master.is_empty() {
            "main"
        } else {
            default_master
        };
        Self {
            mode,
            master: master.to_owned(),
            develop: match mode {
                GitFlowMode::Light => master.to_owned(),
                GitFlowMode::Full => "develop".into(),
            },
            remote: default_remote.to_owned(),
            feature_prefix: "feature/".into(),
            release_prefix: "release/".into(),
            hotfix_prefix: "hotfix/".into(),
            support_prefix: "support/".into(),
            version_tag_prefix: String::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlowKind {
    Feature,
    Release,
    Hotfix,
    Support,
}

impl FlowKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Feature => "Feature",
            Self::Release => "Release",
            Self::Hotfix => "Hotfix",
            Self::Support => "Support",
        }
    }

    pub fn start_title(self) -> &'static str {
        match self {
            Self::Feature => "Start Feature",
            Self::Release => "Start Release",
            Self::Hotfix => "Start Hotfix",
            Self::Support => "Start Support Branch",
        }
    }

    pub fn finish_title(self) -> &'static str {
        match self {
            Self::Feature => "Finish Feature",
            Self::Release => "Finish Release",
            Self::Hotfix => "Finish Hotfix",
            Self::Support => "Finish Branch",
        }
    }

    pub fn prefix(self, config: &GitFlowConfig) -> &str {
        match self {
            Self::Feature => &config.feature_prefix,
            Self::Release => &config.release_prefix,
            Self::Hotfix => &config.hotfix_prefix,
            Self::Support => &config.support_prefix,
        }
    }

    pub fn base_branch(self, config: &GitFlowConfig) -> &str {
        match self {
            Self::Feature | Self::Release => &config.develop,
            Self::Hotfix | Self::Support => &config.master,
        }
    }

    pub fn supports_tag(self) -> bool {
        matches!(self, Self::Release | Self::Hotfix)
    }

    pub fn supports_finish(self) -> bool {
        !matches!(self, Self::Support)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlowBranch {
    pub kind: FlowKind,
    pub short_name: String,
    pub full_branch: String,
    pub current: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GitFlowState {
    pub initialized: bool,
    pub config: GitFlowConfig,
    pub remotes: Vec<String>,
    pub default_master: String,
    pub default_remote: String,
    pub current_branch: Option<String>,
    pub has_master: bool,
    pub has_develop: bool,
    pub active_branches: Vec<FlowBranch>,
    pub support_bases: Vec<String>,
}

impl GitFlowState {
    pub fn current_flow_branch(&self) -> Option<&FlowBranch> {
        self.active_branches.iter().find(|branch| branch.current)
    }

    pub fn has_active(&self, kind: FlowKind) -> bool {
        self.active_branches
            .iter()
            .any(|branch| branch.kind == kind)
    }

    pub fn is_full(&self) -> bool {
        self.initialized && self.config.mode == GitFlowMode::Full
    }

    pub fn on_feature_branch(&self) -> bool {
        self.initialized
            && self
                .current_flow_branch()
                .is_some_and(|branch| branch.kind == FlowKind::Feature)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FinishOptions {
    pub delete_branch: bool,
    pub create_tag: bool,
    pub tag_name: Option<String>,
}

impl Default for FinishOptions {
    fn default() -> Self {
        Self {
            delete_branch: true,
            create_tag: true,
            tag_name: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FinishOutcome {
    Completed {
        state: GitFlowState,
        message: String,
    },
    Conflicts {
        state: GitFlowState,
        target_branch: String,
        message: String,
    },
}

pub fn inspect(git: &GitContext, root: &Path) -> Result<GitFlowState, String> {
    let config_bytes = git::run(git, root, &["config", "--local", "--null", "--list"])?;
    let local_config = parse_local_config(&config_bytes);
    let ref_snapshot = branches::load(git, root)?;
    let remotes = load_remotes(git, root);

    let local_branches: Vec<_> = ref_snapshot
        .refs
        .iter()
        .filter(|entry| entry.kind == RefKind::Local)
        .collect();
    let current_branch = local_branches
        .iter()
        .find(|entry| entry.current)
        .map(|entry| entry.name.clone());

    let configured_master = non_empty_config(&local_config, KEY_MASTER);
    let configured_develop = non_empty_config(&local_config, KEY_DEVELOP);

    let (initialized, mode) = match (&configured_master, &configured_develop) {
        (Some(_), Some(_)) => (true, GitFlowMode::Full),
        (None, Some(_)) => (true, GitFlowMode::Light),
        _ => (false, GitFlowMode::Light),
    };

    let default_master = if local_branches.iter().any(|entry| entry.name == "main") {
        "main".to_owned()
    } else if local_branches.iter().any(|entry| entry.name == "master") {
        "master".to_owned()
    } else if let Some(current) = &current_branch {
        current.clone()
    } else {
        "master".to_owned()
    };

    let default_remote = if remotes.iter().any(|name| name == "origin") {
        "origin".to_owned()
    } else {
        remotes.first().cloned().unwrap_or_default()
    };

    let configured_remote = non_empty_config(&local_config, KEY_ORIGIN)
        .filter(|name| remotes.is_empty() || remotes.iter().any(|remote| remote == name));

    let develop_default = if !initialized || mode == GitFlowMode::Light {
        default_master.clone()
    } else {
        "develop".to_owned()
    };

    let config = GitFlowConfig {
        mode,
        master: configured_master.unwrap_or_else(|| default_master.clone()),
        develop: configured_develop.unwrap_or(develop_default),
        remote: configured_remote.unwrap_or_else(|| default_remote.clone()),
        feature_prefix: non_empty_config(&local_config, KEY_FEATURE)
            .unwrap_or_else(|| "feature/".into()),
        release_prefix: non_empty_config(&local_config, KEY_RELEASE)
            .unwrap_or_else(|| "release/".into()),
        hotfix_prefix: non_empty_config(&local_config, KEY_HOTFIX)
            .unwrap_or_else(|| "hotfix/".into()),
        support_prefix: non_empty_config(&local_config, KEY_SUPPORT)
            .unwrap_or_else(|| "support/".into()),
        version_tag_prefix: local_config
            .get(KEY_VERSION_TAG)
            .cloned()
            .unwrap_or_default(),
    };

    let has_master = local_branches
        .iter()
        .any(|entry| entry.name == config.master);
    let has_develop = local_branches
        .iter()
        .any(|entry| entry.name == config.develop);

    let mut active_branches = Vec::new();
    for entry in &local_branches {
        if entry.name == config.develop
            || (config.mode == GitFlowMode::Full && entry.name == config.master)
        {
            continue;
        }
        if let Some((kind, short_name)) = classify_branch(&entry.name, &config) {
            active_branches.push(FlowBranch {
                kind,
                short_name: short_name.to_owned(),
                full_branch: entry.name.clone(),
                current: entry.current,
            });
        }
    }

    let mut support_bases = Vec::new();
    if has_master {
        support_bases.push(config.master.clone());
    }
    for entry in &ref_snapshot.refs {
        if entry.kind == RefKind::Tag && !support_bases.contains(&entry.name) {
            support_bases.push(entry.name.clone());
        }
    }
    for entry in &local_branches {
        if !support_bases.contains(&entry.name) {
            support_bases.push(entry.name.clone());
        }
    }

    Ok(GitFlowState {
        initialized,
        config,
        remotes,
        default_master,
        default_remote,
        current_branch,
        has_master,
        has_develop,
        active_branches,
        support_bases,
    })
}

#[cfg(test)]
mod tests;
