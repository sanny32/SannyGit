use super::{FlowKind, GitFlowConfig, GitFlowMode};
use crate::{
    git::{self, GitContext},
    models::ChangeKind,
};
use std::{collections::HashMap, path::Path};
pub(super) fn untracked_paths(changes: &[crate::models::ChangeFile]) -> String {
    changes
        .iter()
        .filter(|change| change.kind == ChangeKind::Untracked)
        .map(|change| change.path.as_str())
        .collect::<Vec<_>>()
        .join("\0")
}

pub(super) fn load_remotes(git: &GitContext, root: &Path) -> Vec<String> {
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

pub(super) fn set_local_config(
    git: &GitContext,
    root: &Path,
    key: &str,
    value: &str,
) -> Result<(), String> {
    git::run(
        git,
        root,
        &["config", "--local", "--replace-all", key, value],
    )
    .map(|_| ())
}

pub(super) fn unset_local_config(git: &GitContext, root: &Path, key: &str) -> Result<(), String> {
    let _ = git::run(git, root, &["config", "--local", "--unset-all", key]);
    Ok(())
}

pub(super) fn set_or_unset_local_config(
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

pub(super) fn switch_local_if_needed(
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

pub(super) fn merge_branch(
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
            let (changes, sequencing) = git::load_changes_and_sequencing(git, root)?;
            if git::stopped_on_conflicts(sequencing, &changes, git::Sequencing::Merge) {
                Ok(true)
            } else {
                Err(error)
            }
        }
    }
}

pub(super) fn ensure_head_commit(git: &GitContext, root: &Path) -> Result<(), String> {
    git::run(git, root, &["rev-parse", "--verify", "HEAD^{commit}"])
        .map(|_| ())
        .map_err(|_| {
            "Create an initial commit before configuring Git-Flow in this repository.".into()
        })
}

pub(super) fn validate_config(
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

pub(super) fn validate_short_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Enter a branch name.".into());
    }
    if name.starts_with('-') || name.chars().any(|ch| ch.is_control() || ch.is_whitespace()) {
        return Err("Invalid Git-Flow branch name.".into());
    }
    Ok(name)
}

pub(super) fn validate_branch_ref(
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

pub(super) fn validate_tag_ref(git: &GitContext, root: &Path, tag: &str) -> Result<(), String> {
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

pub(super) fn classify_branch<'a>(
    name: &'a str,
    config: &GitFlowConfig,
) -> Option<(FlowKind, &'a str)> {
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

pub(super) fn non_empty_config(map: &HashMap<String, String>, key: &str) -> Option<String> {
    map.get(key)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
}

pub(super) fn parse_local_config(bytes: &[u8]) -> HashMap<String, String> {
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
