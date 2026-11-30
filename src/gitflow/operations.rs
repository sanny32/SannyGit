use super::{
    inspect,
    validation::{
        ensure_head_commit, merge_branch, set_local_config, set_or_unset_local_config,
        switch_local_if_needed, unset_local_config, untracked_paths, validate_branch_ref,
        validate_config, validate_short_name, validate_tag_ref,
    },
    FinishOptions, FinishOutcome, FlowKind, GitFlowConfig, GitFlowMode, GitFlowState, KEY_DEVELOP,
    KEY_FEATURE, KEY_HOTFIX, KEY_MASTER, KEY_ORIGIN, KEY_RELEASE, KEY_SUPPORT, KEY_VERSION_TAG,
};
use crate::{
    branches,
    git::{self, GitContext},
    models::{ChangeKind, RefKind},
};
use std::path::Path;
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

    let changes = git::load_changes(git, root)?;
    if changes
        .iter()
        .any(|change| change.kind != ChangeKind::Untracked)
    {
        return Err("Commit or stash local changes before integrating develop.".into());
    }
    let untracked = untracked_paths(&changes);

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

    let branch = git::head_branch(git, root)?;
    let changes = git::load_changes(git, root)?;
    if changes
        .iter()
        .any(|change| change.kind != ChangeKind::Untracked)
    {
        return Err("Commit or stash local changes before finishing a Git-Flow branch.".into());
    }
    let untracked = untracked_paths(&changes);

    match kind {
        FlowKind::Feature => {
            let develop = state.config.develop.clone();
            switch_local_if_needed(git, root, &develop, &branch)?;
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
            switch_local_if_needed(git, root, &master, &branch)?;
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
