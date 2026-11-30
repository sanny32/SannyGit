//! Native Git-Flow workflow built on standard Git commands and local `gitflow.*` config.
//! Supports SmartGit's Light (feature-only) and Full (feature, release, hotfix, support) schemes.
//! No external `git-flow` CLI is required; no UI rendering.
use std::{collections::HashMap, path::Path};

use crate::{
    branches,
    git::{self, GitContext},
    models::{ChangeKind, RefKind},
};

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

pub fn configure(
    git: &GitContext,
    root: &Path,
    raw: &GitFlowConfig,
) -> Result<GitFlowState, String> {
    let config = validate_config(git, root, raw)?;
    git::require_no_operation(git, root)?;
    ensure_head_commit(git, root)?;

    let refs = branches::load(git, root)?;
    let has_local = |name: &str| {
        refs.refs
            .iter()
            .any(|entry| entry.kind == RefKind::Local && entry.name == name)
    };

    match config.mode {
        GitFlowMode::Light => {
            if !has_local(&config.develop) {
                git::run(git, root, &["branch", "--", &config.develop, "HEAD"])?;
            }
            for (key, value) in [
                (KEY_DEVELOP, config.develop.as_str()),
                (KEY_FEATURE, config.feature_prefix.as_str()),
            ] {
                set_local_config(git, root, key, value)?;
            }
            set_or_unset_local_config(git, root, KEY_ORIGIN, &config.remote)?;
            for key in [
                KEY_MASTER,
                KEY_RELEASE,
                KEY_HOTFIX,
                KEY_SUPPORT,
                KEY_VERSION_TAG,
            ] {
                unset_local_config(git, root, key)?;
            }
        }
        GitFlowMode::Full => {
            if !has_local(&config.master) {
                git::run(git, root, &["branch", "--", &config.master, "HEAD"])?;
            }
            if !has_local(&config.develop) {
                let base = format!("refs/heads/{}", config.master);
                git::run(git, root, &["branch", "--", &config.develop, &base])?;
            }
            for (key, value) in [
                (KEY_MASTER, config.master.as_str()),
                (KEY_DEVELOP, config.develop.as_str()),
                (KEY_FEATURE, config.feature_prefix.as_str()),
                (KEY_RELEASE, config.release_prefix.as_str()),
                (KEY_HOTFIX, config.hotfix_prefix.as_str()),
                (KEY_SUPPORT, config.support_prefix.as_str()),
                (KEY_VERSION_TAG, config.version_tag_prefix.as_str()),
            ] {
                set_local_config(git, root, key, value)?;
            }
            set_or_unset_local_config(git, root, KEY_ORIGIN, &config.remote)?;
        }
    }

    inspect(git, root)
}

pub fn start(
    git: &GitContext,
    root: &Path,
    kind: FlowKind,
    short_name: &str,
) -> Result<GitFlowState, String> {
    if kind == FlowKind::Support {
        return start_support(git, root, short_name, None);
    }
    let state = inspect(git, root)?;
    if !state.initialized {
        return Err("Configure Git-Flow in this repository first.".into());
    }
    if state.config.mode == GitFlowMode::Light && kind != FlowKind::Feature {
        return Err("Switch Git-Flow to Full mode in Configure… to use release, hotfix, or support branches.".into());
    }
    git::require_no_operation(git, root)?;

    let short_name = validate_short_name(short_name)?;
    let full_branch = format!("{}{}", kind.prefix(&state.config), short_name);
    validate_branch_ref(git, root, &full_branch, "Invalid Git-Flow branch name.")?;

    let refs = branches::load(git, root)?;
    if refs
        .refs
        .iter()
        .any(|entry| entry.kind == RefKind::Local && entry.name == full_branch)
    {
        return Err(format!("Branch '{full_branch}' already exists."));
    }

    let base_branch = kind.base_branch(&state.config);
    if !refs
        .refs
        .iter()
        .any(|entry| entry.kind == RefKind::Local && entry.name == base_branch)
    {
        return Err(format!(
            "Base branch '{base_branch}' does not exist locally. Reconfigure Git-Flow first."
        ));
    }

    let base_ref = format!("refs/heads/{base_branch}");
    git::run(
        git,
        root,
        &[
            "switch",
            "--no-guess",
            "--no-recurse-submodules",
            "--no-overwrite-ignore",
            "-c",
            &full_branch,
            "--",
            &base_ref,
        ],
    )?;

    inspect(git, root)
}

pub fn start_support(
    git: &GitContext,
    root: &Path,
    short_name: &str,
    base_ref: Option<&str>,
) -> Result<GitFlowState, String> {
    let state = inspect(git, root)?;
    if !state.initialized {
        return Err("Configure Git-Flow in this repository first.".into());
    }
    if state.config.mode != GitFlowMode::Full {
        return Err("Switch Git-Flow to Full mode in Configure… to start a support branch.".into());
    }
    git::require_no_operation(git, root)?;

    let short_name = validate_short_name(short_name)?;
    let full_branch = format!("{}{}", state.config.support_prefix, short_name);
    validate_branch_ref(git, root, &full_branch, "Invalid Git-Flow branch name.")?;

    let refs = branches::load(git, root)?;
    if refs
        .refs
        .iter()
        .any(|entry| entry.kind == RefKind::Local && entry.name == full_branch)
    {
        return Err(format!("Branch '{full_branch}' already exists."));
    }

    let start_point = base_ref
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(&state.config.master);
    if start_point.starts_with('-')
        || start_point
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return Err("Enter a valid base branch, tag, or commit.".into());
    }
    let commit_spec = format!("{start_point}^{{commit}}");
    git::run(git, root, &["rev-parse", "--verify", &commit_spec])
        .map_err(|_| format!("Base revision '{start_point}' was not found."))?;

    git::run(
        git,
        root,
        &[
            "switch",
            "--no-guess",
            "--no-recurse-submodules",
            "--no-overwrite-ignore",
            "-c",
            &full_branch,
            "--",
            start_point,
        ],
    )?;

    inspect(git, root)
}

pub fn integrate_develop(git: &GitContext, root: &Path) -> Result<FinishOutcome, String> {
    let state = inspect(git, root)?;
    if !state.initialized {
        return Err("Configure Git-Flow in this repository first.".into());
    }
    git::require_no_operation(git, root)?;

    let Some(current_feature) = state
        .current_flow_branch()
        .filter(|branch| branch.kind == FlowKind::Feature)
        .cloned()
    else {
        return Err("Check out a feature branch before integrating develop.".into());
    };

    let refs = branches::load(git, root)?;
    let develop = state.config.develop.clone();
    if !refs
        .refs
        .iter()
        .any(|entry| entry.kind == RefKind::Local && entry.name == develop)
    {
        return Err(format!("Branch '{develop}' does not exist locally."));
    }

    let snapshot = git::load(git, root)?;
    if snapshot
        .changes
        .iter()
        .any(|change| change.kind != ChangeKind::Untracked)
    {
        return Err("Commit or stash local changes before integrating develop.".into());
    }
    let untracked = untracked_paths(&snapshot);

    if merge_branch(git, root, &develop, &untracked, false)? {
        let updated = inspect(git, root)?;
        return Ok(FinishOutcome::Conflicts {
            state: updated,
            target_branch: current_feature.full_branch.clone(),
            message: format!(
                "Merge conflicts while integrating '{develop}' into '{}'. Resolve conflicts and commit.",
                current_feature.full_branch
            ),
        });
    }

    let updated = inspect(git, root)?;
    Ok(FinishOutcome::Completed {
        state: updated,
        message: format!("Integrated {develop} into {}", current_feature.full_branch),
    })
}

pub fn finish(
    git: &GitContext,
    root: &Path,
    kind: FlowKind,
    full_branch: &str,
    options: &FinishOptions,
) -> Result<FinishOutcome, String> {
    let state = inspect(git, root)?;
    if !state.initialized {
        return Err("Configure Git-Flow in this repository first.".into());
    }
    if !kind.supports_finish() {
        return Err("Support branches cannot be finished through Git-Flow.".into());
    }
    if state.config.mode == GitFlowMode::Light && kind != FlowKind::Feature {
        return Err(
            "Switch Git-Flow to Full mode in Configure… to finish release or hotfix branches."
                .into(),
        );
    }
    git::require_no_operation(git, root)?;

    let full_branch = full_branch.trim();
    let prefix = kind.prefix(&state.config);
    let Some(short_name) = full_branch
        .strip_prefix(prefix)
        .filter(|name| !name.is_empty())
    else {
        return Err("Select an active Git-Flow branch to finish.".into());
    };

    let refs = branches::load(git, root)?;
    let source = refs
        .refs
        .iter()
        .find(|entry| entry.kind == RefKind::Local && entry.name == full_branch)
        .ok_or_else(|| format!("Branch '{full_branch}' does not exist locally."))?;
    if let Some(worktree) = &source.worktree_path {
        return Err(format!(
            "Branch '{full_branch}' is checked out in another worktree ({worktree})."
        ));
    }

    let require_target = |name: &str| -> Result<(), String> {
        let target = refs
            .refs
            .iter()
            .find(|entry| entry.kind == RefKind::Local && entry.name == name)
            .ok_or_else(|| format!("Target branch '{name}' does not exist locally."))?;
        if let Some(worktree) = &target.worktree_path {
            return Err(format!(
                "Target branch '{name}' is checked out in another worktree ({worktree})."
            ));
        }
        Ok(())
    };
    require_target(&state.config.develop)?;
    if matches!(kind, FlowKind::Release | FlowKind::Hotfix) {
        require_target(&state.config.master)?;
    }

    let tag_to_create = if kind.supports_tag() && options.create_tag {
        let candidate = options
            .tag_name
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("{}{}", state.config.version_tag_prefix, short_name));
        validate_tag_ref(git, root, &candidate)?;
        if refs
            .refs
            .iter()
            .any(|entry| entry.kind == RefKind::Tag && entry.name == candidate)
        {
            return Err(format!("Tag '{candidate}' already exists."));
        }
        Some(candidate)
    } else {
        None
    };

    let snapshot = git::load(git, root)?;
    if snapshot
        .changes
        .iter()
        .any(|change| change.kind != ChangeKind::Untracked)
    {
        return Err("Commit or stash local changes before finishing a Git-Flow branch.".into());
    }
    let untracked = untracked_paths(&snapshot);

    match kind {
        FlowKind::Feature => {
            let develop = state.config.develop.clone();
            switch_local_if_needed(git, root, &develop, &snapshot.branch)?;
            if merge_branch(git, root, full_branch, &untracked, true)? {
                let updated = inspect(git, root)?;
                return Ok(FinishOutcome::Conflicts {
                    state: updated,
                    target_branch: develop.clone(),
                    message: format!(
                        "Merge conflicts while merging '{full_branch}' into '{develop}'. Resolve conflicts and commit."
                    ),
                });
            }
            if options.delete_branch {
                git::run(git, root, &["branch", "-d", "--", full_branch])?;
            }
            let updated = inspect(git, root)?;
            Ok(FinishOutcome::Completed {
                state: updated,
                message: format!("Finished {full_branch} into {develop}"),
            })
        }
        FlowKind::Release | FlowKind::Hotfix => {
            let master = state.config.master.clone();
            let develop = state.config.develop.clone();
            switch_local_if_needed(git, root, &master, &snapshot.branch)?;
            if merge_branch(git, root, full_branch, &untracked, true)? {
                let updated = inspect(git, root)?;
                return Ok(FinishOutcome::Conflicts {
                    state: updated,
                    target_branch: master.clone(),
                    message: format!(
                        "Merge conflicts while merging '{full_branch}' into '{master}'. Resolve conflicts and commit."
                    ),
                });
            }
            if let Some(tag) = &tag_to_create {
                git::run(
                    git,
                    root,
                    &["-c", "tag.gpgSign=false", "tag", "--", tag, "HEAD"],
                )?;
            }
            switch_local_if_needed(git, root, &develop, &master)?;
            if merge_branch(git, root, &master, &untracked, true)? {
                let updated = inspect(git, root)?;
                return Ok(FinishOutcome::Conflicts {
                    state: updated,
                    target_branch: develop.clone(),
                    message: format!(
                        "Merged '{full_branch}' into '{master}', but merging back into '{develop}' has conflicts. Resolve conflicts and commit."
                    ),
                });
            }
            if options.delete_branch {
                git::run(git, root, &["branch", "-d", "--", full_branch])?;
            }
            let updated = inspect(git, root)?;
            let message = match tag_to_create {
                Some(tag) => {
                    format!("Finished {full_branch} into {master} and {develop} (tag {tag})")
                }
                None => format!("Finished {full_branch} into {master} and {develop}"),
            };
            Ok(FinishOutcome::Completed {
                state: updated,
                message,
            })
        }
        FlowKind::Support => Err("Support branches cannot be finished through Git-Flow.".into()),
    }
}

fn untracked_paths(snapshot: &git::Snapshot) -> String {
    snapshot
        .changes
        .iter()
        .filter(|change| change.kind == ChangeKind::Untracked)
        .map(|change| change.path.as_str())
        .collect::<Vec<_>>()
        .join("\0")
}

fn load_remotes(git: &GitContext, root: &Path) -> Vec<String> {
    let Ok(bytes) = git::run(git, root, &["remote"]) else {
        return Vec::new();
    };
    let mut remotes: Vec<String> = String::from_utf8_lossy(&bytes)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(ToOwned::to_owned)
        .collect();
    remotes.sort();
    remotes.dedup();
    remotes
}

fn set_local_config(git: &GitContext, root: &Path, key: &str, value: &str) -> Result<(), String> {
    git::run(
        git,
        root,
        &["config", "--local", "--replace-all", key, value],
    )
    .map(|_| ())
}

fn unset_local_config(git: &GitContext, root: &Path, key: &str) -> Result<(), String> {
    let _ = git::run(git, root, &["config", "--local", "--unset-all", key]);
    Ok(())
}

fn set_or_unset_local_config(
    git: &GitContext,
    root: &Path,
    key: &str,
    value: &str,
) -> Result<(), String> {
    if value.trim().is_empty() {
        unset_local_config(git, root, key)
    } else {
        set_local_config(git, root, key, value.trim())
    }
}

fn switch_local_if_needed(
    git: &GitContext,
    root: &Path,
    target: &str,
    current_branch: &str,
) -> Result<(), String> {
    if current_branch == target {
        return Ok(());
    }
    git::run(
        git,
        root,
        &[
            "switch",
            "--no-guess",
            "--no-recurse-submodules",
            "--no-overwrite-ignore",
            "--",
            target,
        ],
    )
    .map(|_| ())
}

fn merge_branch(
    git: &GitContext,
    root: &Path,
    source_branch: &str,
    untracked: &str,
    no_ff: bool,
) -> Result<bool, String> {
    let source_ref = format!("refs/heads/{source_branch}");
    if !untracked.is_empty() {
        git::require_no_path_collisions(git, root, &source_ref, untracked, "Untracked files")?;
    }
    git::require_no_ignored_collisions(git, root, &source_ref)?;
    let mut args = vec!["merge"];
    if no_ff {
        args.push("--no-ff");
    }
    args.extend([
        "--no-edit",
        "--no-autostash",
        "--no-overwrite-ignore",
        "--",
        source_branch,
    ]);
    match git::run(git, root, &args) {
        Ok(_) => Ok(false),
        Err(error) => {
            let snapshot = git::load(git, root)?;
            if snapshot.sequencing == git::Sequencing::Merge
                && snapshot
                    .changes
                    .iter()
                    .any(|change| change.kind == ChangeKind::Conflicted)
            {
                Ok(true)
            } else {
                Err(error)
            }
        }
    }
}

fn ensure_head_commit(git: &GitContext, root: &Path) -> Result<(), String> {
    git::run(git, root, &["rev-parse", "--verify", "HEAD^{commit}"])
        .map(|_| ())
        .map_err(|_| {
            "Create an initial commit before configuring Git-Flow in this repository.".into()
        })
}

fn validate_config(
    git: &GitContext,
    root: &Path,
    raw: &GitFlowConfig,
) -> Result<GitFlowConfig, String> {
    let mode = raw.mode;
    let develop = raw.develop.trim().to_owned();
    let master = raw.master.trim().to_owned();
    let remote = raw.remote.trim().to_owned();
    let feature_prefix = raw.feature_prefix.trim().to_owned();
    let release_prefix = raw.release_prefix.trim().to_owned();
    let hotfix_prefix = raw.hotfix_prefix.trim().to_owned();
    let support_prefix = raw.support_prefix.trim().to_owned();
    let version_tag_prefix = raw.version_tag_prefix.trim().to_owned();

    if !remote.is_empty()
        && (remote.starts_with('-')
            || remote
                .chars()
                .any(|ch| ch.is_control() || ch.is_whitespace()))
    {
        return Err("Invalid remote name.".into());
    }

    match mode {
        GitFlowMode::Light => {
            if develop.is_empty() {
                return Err("Enter a main development branch name.".into());
            }
            validate_branch_ref(git, root, &develop, "Invalid main development branch name.")?;
            validate_prefix(git, root, &feature_prefix, "feature")?;
            Ok(GitFlowConfig {
                mode,
                master: develop.clone(),
                develop,
                remote,
                feature_prefix,
                release_prefix: if release_prefix.is_empty() {
                    "release/".into()
                } else {
                    release_prefix
                },
                hotfix_prefix: if hotfix_prefix.is_empty() {
                    "hotfix/".into()
                } else {
                    hotfix_prefix
                },
                support_prefix: if support_prefix.is_empty() {
                    "support/".into()
                } else {
                    support_prefix
                },
                version_tag_prefix,
            })
        }
        GitFlowMode::Full => {
            if master.is_empty() || develop.is_empty() {
                return Err("Enter names for both Master and Develop branches.".into());
            }
            if master == develop {
                return Err("Master and Develop branch names must be different.".into());
            }
            validate_branch_ref(git, root, &master, "Invalid master branch name.")?;
            validate_branch_ref(git, root, &develop, "Invalid develop branch name.")?;

            for (prefix, label) in [
                (&feature_prefix, "feature"),
                (&release_prefix, "release"),
                (&hotfix_prefix, "hotfix"),
                (&support_prefix, "support"),
            ] {
                validate_prefix(git, root, prefix, label)?;
            }
            let prefixes = [
                &feature_prefix,
                &release_prefix,
                &hotfix_prefix,
                &support_prefix,
            ];
            for (index, left) in prefixes.iter().enumerate() {
                for right in prefixes.iter().skip(index + 1) {
                    if left == right {
                        return Err(
                            "Feature, release, hotfix, and support prefixes must be distinct."
                                .into(),
                        );
                    }
                }
            }
            if !version_tag_prefix.is_empty() {
                if version_tag_prefix.starts_with('-')
                    || version_tag_prefix
                        .chars()
                        .any(|ch| ch.is_control() || ch.is_whitespace())
                {
                    return Err("Invalid version tag prefix.".into());
                }
                let sample_tag = format!("{version_tag_prefix}1.0.0");
                validate_tag_ref(git, root, &sample_tag)?;
            }

            Ok(GitFlowConfig {
                mode,
                master,
                develop,
                remote,
                feature_prefix,
                release_prefix,
                hotfix_prefix,
                support_prefix,
                version_tag_prefix,
            })
        }
    }
}

fn validate_prefix(git: &GitContext, root: &Path, prefix: &str, label: &str) -> Result<(), String> {
    if prefix.is_empty()
        || prefix.starts_with('-')
        || prefix
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return Err(format!("Enter a valid {label} branch prefix."));
    }
    let sample = format!("{prefix}sample");
    validate_branch_ref(
        git,
        root,
        &sample,
        &format!("Invalid {label} branch prefix."),
    )
}

fn validate_short_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Enter a branch name.".into());
    }
    if name.starts_with('-') || name.chars().any(|ch| ch.is_control() || ch.is_whitespace()) {
        return Err("Invalid Git-Flow branch name.".into());
    }
    Ok(name)
}

fn validate_branch_ref(
    git: &GitContext,
    root: &Path,
    branch: &str,
    message: &str,
) -> Result<(), String> {
    if branch.starts_with('-')
        || branch
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return Err(message.into());
    }
    let ref_name = format!("refs/heads/{branch}");
    git::run(git, root, &["check-ref-format", &ref_name])
        .map(|_| ())
        .map_err(|_| message.into())
}

fn validate_tag_ref(git: &GitContext, root: &Path, tag: &str) -> Result<(), String> {
    if tag.is_empty()
        || tag.starts_with('-')
        || tag.chars().any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return Err("Invalid version tag name.".into());
    }
    let ref_name = format!("refs/tags/{tag}");
    git::run(git, root, &["check-ref-format", &ref_name])
        .map(|_| ())
        .map_err(|_| "Invalid version tag name.".into())
}

fn classify_branch<'a>(name: &'a str, config: &GitFlowConfig) -> Option<(FlowKind, &'a str)> {
    let candidates: &[(FlowKind, &str)] = match config.mode {
        GitFlowMode::Light => &[(FlowKind::Feature, config.feature_prefix.as_str())],
        GitFlowMode::Full => &[
            (FlowKind::Feature, config.feature_prefix.as_str()),
            (FlowKind::Release, config.release_prefix.as_str()),
            (FlowKind::Hotfix, config.hotfix_prefix.as_str()),
            (FlowKind::Support, config.support_prefix.as_str()),
        ],
    };
    let mut best: Option<(FlowKind, &'a str, usize)> = None;
    for &(kind, prefix) in candidates {
        if prefix.is_empty() {
            continue;
        }
        if let Some(short_name) = name.strip_prefix(prefix) {
            if !short_name.is_empty() && best.is_none_or(|(_, _, len)| prefix.len() > len) {
                best = Some((kind, short_name, prefix.len()));
            }
        }
    }
    best.map(|(kind, short_name, _)| (kind, short_name))
}

fn non_empty_config(map: &HashMap<String, String>, key: &str) -> Option<String> {
    map.get(key)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
}

fn parse_local_config(bytes: &[u8]) -> HashMap<String, String> {
    let mut values = HashMap::new();
    for entry in bytes.split(|byte| *byte == 0) {
        if entry.is_empty() {
            continue;
        }
        let text = String::from_utf8_lossy(entry);
        let (key, value) = match text.split_once('\n') {
            Some((key, value)) => (key, value),
            None => (text.as_ref(), ""),
        };
        values.insert(key.to_ascii_lowercase(), value.to_owned());
    }
    values
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempRepo;

    fn git() -> GitContext {
        GitContext::new(String::new())
    }

    fn commit_file(repo: &TempRepo, name: &str, content: &str, message: &str) {
        repo.write(name, content);
        repo.git(&["add", name]);
        repo.git(&["commit", "-m", message]);
    }

    #[test]
    fn parses_local_gitflow_config_and_classifies_light_and_full_branches() {
        let bytes = b"gitflow.branch.master\nmain\0gitflow.branch.develop\ndev\0gitflow.prefix.feature\nfeat/\0gitflow.prefix.release\nrel/\0gitflow.prefix.hotfix\nhot/\0gitflow.prefix.support\nsup/\0gitflow.prefix.versiontag\nv\0";
        let map = parse_local_config(bytes);
        assert_eq!(map.get(KEY_MASTER).map(String::as_str), Some("main"));
        assert_eq!(map.get(KEY_DEVELOP).map(String::as_str), Some("dev"));
        assert_eq!(map.get(KEY_SUPPORT).map(String::as_str), Some("sup/"));
        assert_eq!(map.get(KEY_VERSION_TAG).map(String::as_str), Some("v"));

        let full = GitFlowConfig {
            mode: GitFlowMode::Full,
            master: "main".into(),
            develop: "dev".into(),
            remote: "origin".into(),
            feature_prefix: "feat/".into(),
            release_prefix: "rel/".into(),
            hotfix_prefix: "hot/".into(),
            support_prefix: "sup/".into(),
            version_tag_prefix: "v".into(),
        };
        assert_eq!(
            classify_branch("feat/login", &full),
            Some((FlowKind::Feature, "login"))
        );
        assert_eq!(
            classify_branch("rel/1.2.0", &full),
            Some((FlowKind::Release, "1.2.0"))
        );
        assert_eq!(
            classify_branch("hot/crash", &full),
            Some((FlowKind::Hotfix, "crash"))
        );
        assert_eq!(
            classify_branch("sup/1.x", &full),
            Some((FlowKind::Support, "1.x"))
        );
        assert_eq!(classify_branch("feat/", &full), None);

        let light = GitFlowConfig {
            mode: GitFlowMode::Light,
            ..full
        };
        assert_eq!(
            classify_branch("feat/login", &light),
            Some((FlowKind::Feature, "login"))
        );
        assert_eq!(classify_branch("rel/1.2.0", &light), None);
        assert_eq!(classify_branch("sup/1.x", &light), None);
    }

    #[test]
    fn configure_light_mode_supports_feature_integrate_and_finish_and_blocks_full_actions() {
        let repo = TempRepo::new();
        commit_file(&repo, "README.md", "init\n", "Initial commit");
        repo.git(&["remote", "add", "origin", "https://example.com/demo.git"]);
        let root = &repo.0;
        let initial_branch = repo.git(&["branch", "--show-current"]).trim().to_owned();

        let light = GitFlowConfig::defaults(GitFlowMode::Light, &initial_branch, "origin");
        let state = configure(&git(), root, &light).expect("configure light");
        assert!(state.initialized);
        assert_eq!(state.config.mode, GitFlowMode::Light);
        assert_eq!(state.config.develop, initial_branch);
        assert_eq!(state.config.remote, "origin");
        assert_eq!(state.remotes, vec!["origin".to_owned()]);

        let started = start(&git(), root, FlowKind::Feature, "search").expect("start feature");
        assert_eq!(started.current_branch.as_deref(), Some("feature/search"));
        assert!(started.on_feature_branch());
        commit_file(&repo, "search.txt", "feature work\n", "Feature work");

        // Advance main development branch and integrate it into the feature branch.
        repo.git(&["switch", &initial_branch]);
        commit_file(&repo, "main.txt", "upstream work\n", "Main branch work");
        repo.git(&["switch", "feature/search"]);

        let integrated = integrate_develop(&git(), root).expect("integrate develop");
        match integrated {
            FinishOutcome::Completed { state, .. } => {
                assert_eq!(state.current_branch.as_deref(), Some("feature/search"));
            }
            FinishOutcome::Conflicts { .. } => panic!("unexpected conflicts"),
        }
        assert!(root.join("main.txt").exists());
        assert!(root.join("search.txt").exists());

        // Full-only branches are rejected in Light mode.
        let err = start(&git(), root, FlowKind::Release, "1.0.0").unwrap_err();
        assert!(err.contains("Full mode"));
        let err = start_support(&git(), root, "1.x", None).unwrap_err();
        assert!(err.contains("Full mode"));

        // Finish feature merges into Main Development Branch and removes feature/search.
        let finished = finish(
            &git(),
            root,
            FlowKind::Feature,
            "feature/search",
            &FinishOptions::default(),
        )
        .expect("finish feature in light mode");
        match finished {
            FinishOutcome::Completed { state, .. } => {
                assert_eq!(
                    state.current_branch.as_deref(),
                    Some(initial_branch.as_str())
                );
                assert!(state.active_branches.is_empty());
            }
            FinishOutcome::Conflicts { .. } => panic!("unexpected conflicts"),
        }
    }

    #[test]
    fn configure_full_mode_creates_develop_writes_local_config_and_starts_support_branch() {
        let repo = TempRepo::new();
        commit_file(&repo, "README.md", "hello\n", "Initial commit");
        repo.git(&["tag", "v1.0.0"]);
        let root = &repo.0;
        let initial_branch = repo.git(&["branch", "--show-current"]).trim().to_owned();

        let before = inspect(&git(), root).expect("inspect before configure");
        assert!(!before.initialized);
        assert_eq!(before.config.master, initial_branch);

        let config = GitFlowConfig {
            mode: GitFlowMode::Full,
            master: initial_branch.clone(),
            develop: "develop".into(),
            remote: String::new(),
            feature_prefix: "feature/".into(),
            release_prefix: "release/".into(),
            hotfix_prefix: "hotfix/".into(),
            support_prefix: "support/".into(),
            version_tag_prefix: "v".into(),
        };
        let after = configure(&git(), root, &config).expect("configure full git-flow");
        assert!(after.initialized);
        assert_eq!(after.config.mode, GitFlowMode::Full);
        assert!(after.has_master);
        assert!(after.has_develop);
        assert_eq!(after.config.support_prefix, "support/");
        assert!(after.support_bases.contains(&"v1.0.0".to_owned()));

        let with_support =
            start_support(&git(), root, "1.x", Some("v1.0.0")).expect("start support branch");
        assert_eq!(with_support.current_branch.as_deref(), Some("support/1.x"));
        assert!(with_support.has_active(FlowKind::Support));
    }

    #[test]
    fn release_and_hotfix_merge_to_master_and_develop_with_tags() {
        let repo = TempRepo::new();
        commit_file(&repo, "app.txt", "v1\n", "Initial commit");
        let root = &repo.0;
        let master = repo.git(&["branch", "--show-current"]).trim().to_owned();

        configure(
            &git(),
            root,
            &GitFlowConfig {
                mode: GitFlowMode::Full,
                master: master.clone(),
                develop: "develop".into(),
                remote: String::new(),
                version_tag_prefix: "v".into(),
                ..GitFlowConfig::default()
            },
        )
        .expect("configure");

        start(&git(), root, FlowKind::Release, "1.0.0").expect("start release");
        commit_file(&repo, "release.txt", "1.0.0\n", "Prepare 1.0.0");
        let release_done = finish(
            &git(),
            root,
            FlowKind::Release,
            "release/1.0.0",
            &FinishOptions {
                delete_branch: true,
                create_tag: true,
                tag_name: None,
            },
        )
        .expect("finish release");
        assert!(matches!(release_done, FinishOutcome::Completed { .. }));
        let tags = repo.git(&["tag", "--list"]);
        assert!(tags.lines().any(|tag| tag == "v1.0.0"));

        start(&git(), root, FlowKind::Hotfix, "1.0.1").expect("start hotfix");
        commit_file(&repo, "hotfix.txt", "fix\n", "Fix critical bug");
        let hotfix_done = finish(
            &git(),
            root,
            FlowKind::Hotfix,
            "hotfix/1.0.1",
            &FinishOptions {
                delete_branch: false,
                create_tag: true,
                tag_name: Some("v1.0.1-hotfix".into()),
            },
        )
        .expect("finish hotfix");
        match hotfix_done {
            FinishOutcome::Completed { state, .. } => {
                assert_eq!(state.current_branch.as_deref(), Some("develop"));
                assert!(state
                    .active_branches
                    .iter()
                    .any(|branch| branch.full_branch == "hotfix/1.0.1"));
            }
            FinishOutcome::Conflicts { .. } => panic!("unexpected conflicts"),
        }
        assert!(repo
            .git(&["tag", "--list"])
            .lines()
            .any(|tag| tag == "v1.0.1-hotfix"));
        repo.git(&["switch", &master]);
        assert!(root.join("release.txt").exists());
        assert!(root.join("hotfix.txt").exists());
    }

    #[test]
    fn finish_reports_conflicts_and_leaves_merge_open_for_solver() {
        let repo = TempRepo::new();
        commit_file(&repo, "shared.txt", "base\n", "Initial commit");
        let root = &repo.0;
        let master = repo.git(&["branch", "--show-current"]).trim().to_owned();

        configure(
            &git(),
            root,
            &GitFlowConfig {
                mode: GitFlowMode::Full,
                master,
                develop: "develop".into(),
                ..GitFlowConfig::default()
            },
        )
        .expect("configure");

        start(&git(), root, FlowKind::Feature, "conflict").expect("start feature");
        commit_file(&repo, "shared.txt", "from feature\n", "Feature change");

        repo.git(&["switch", "develop"]);
        commit_file(&repo, "shared.txt", "from develop\n", "Develop change");

        let outcome = finish(
            &git(),
            root,
            FlowKind::Feature,
            "feature/conflict",
            &FinishOptions::default(),
        )
        .expect("finish should surface conflicts cleanly");
        match outcome {
            FinishOutcome::Conflicts { target_branch, .. } => {
                assert_eq!(target_branch, "develop");
            }
            FinishOutcome::Completed { .. } => panic!("expected merge conflicts"),
        }
        let snapshot = git::load(&git(), root).expect("load snapshot");
        assert_eq!(snapshot.sequencing, git::Sequencing::Merge);
        assert!(snapshot
            .changes
            .iter()
            .any(|change| change.kind == ChangeKind::Conflicted));
    }

    #[test]
    fn finish_refuses_dirty_working_tree_and_existing_tag() {
        let repo = TempRepo::new();
        commit_file(&repo, "file.txt", "one\n", "Initial commit");
        let root = &repo.0;
        let master = repo.git(&["branch", "--show-current"]).trim().to_owned();

        configure(
            &git(),
            root,
            &GitFlowConfig {
                mode: GitFlowMode::Full,
                master,
                develop: "develop".into(),
                ..GitFlowConfig::default()
            },
        )
        .expect("configure");

        start(&git(), root, FlowKind::Release, "2.0.0").expect("start release");
        commit_file(&repo, "file.txt", "two\n", "Release commit");
        repo.git(&["tag", "2.0.0"]);

        let tag_err = finish(
            &git(),
            root,
            FlowKind::Release,
            "release/2.0.0",
            &FinishOptions::default(),
        )
        .unwrap_err();
        assert!(tag_err.contains("already exists"));

        repo.write("file.txt", "dirty\n");
        let dirty_err = finish(
            &git(),
            root,
            FlowKind::Release,
            "release/2.0.0",
            &FinishOptions {
                delete_branch: true,
                create_tag: false,
                tag_name: None,
            },
        )
        .unwrap_err();
        assert!(dirty_err.contains("Commit or stash"));
    }
}
