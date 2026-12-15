use std::{
    collections::HashSet,
    path::{Component, Path},
    sync::atomic::AtomicBool,
    time::Duration,
};

use crate::git::{self, GitContext};

#[cfg(test)]
mod tests;

const SUBTREE_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubtreeInfo {
    pub prefix: String,
    pub last_split: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubtreeContext {
    pub subtrees: Vec<SubtreeInfo>,
    pub remotes: Vec<String>,
    pub branches: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AddOptions {
    pub prefix: String,
    pub repository: String,
    pub target_ref: String,
    pub squash: bool,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MergeOptions {
    pub prefix: String,
    pub repository: String,
    pub target_ref: String,
    pub squash: bool,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PushOptions {
    pub prefix: String,
    pub repository: String,
    pub refspec: String,
    pub rejoin: bool,
    pub ignore_joins: bool,
    pub annotate: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResetOptions {
    pub prefix: String,
    pub repository: String,
    pub target_ref: String,
    pub commit: bool,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SplitOptions {
    pub prefix: String,
    pub branch: String,
    pub source_ref: String,
    pub onto: String,
    pub rejoin: bool,
    pub ignore_joins: bool,
    pub annotate: String,
    pub message: String,
}

pub fn normalize_prefix(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().replace('\\', "/");
    let stripped = trimmed.trim_matches('/');
    if stripped.is_empty() {
        return Err("Enter a subtree prefix path.".into());
    }
    if stripped.starts_with('-') {
        return Err("Subtree prefix cannot start with '-'.".into());
    }
    let mut parts = Vec::new();
    for component in Path::new(stripped).components() {
        match component {
            Component::Normal(part) => {
                let text = part.to_string_lossy();
                if text.is_empty() {
                    continue;
                }
                parts.push(text.into_owned());
            }
            Component::CurDir => continue,
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err("Subtree prefix must be a relative path inside the repository.".into());
            }
        }
    }
    if parts.is_empty() {
        return Err("Enter a subtree prefix path.".into());
    }
    Ok(parts.join("/"))
}

pub fn inspect(git: &GitContext, root: &Path) -> Result<SubtreeContext, String> {
    let subtrees = list_subtrees(git, root)?;
    let remotes = list_remotes(git, root)?;
    let branches = list_branches(git, root)?;
    Ok(SubtreeContext {
        subtrees,
        remotes,
        branches,
    })
}

pub fn list_subtrees(git: &GitContext, root: &Path) -> Result<Vec<SubtreeInfo>, String> {
    let output = match git::run(
        git,
        root,
        &[
            "log",
            "--no-notes",
            "--grep=^git-subtree-dir:",
            "--format=%B%x00",
        ],
    ) {
        Ok(bytes) => git::text(bytes)?,
        Err(_) => return Ok(Vec::new()),
    };
    let mut seen = HashSet::new();
    let mut entries = Vec::new();
    for record in output.split('\0') {
        let mut dir: Option<String> = None;
        let mut split: Option<String> = None;
        for line in record.lines() {
            let trimmed = line.trim();
            if let Some(value) = trimmed.strip_prefix("git-subtree-dir:") {
                if let Ok(normalized) = normalize_prefix(value) {
                    dir = Some(normalized);
                }
            } else if let Some(value) = trimmed.strip_prefix("git-subtree-split:") {
                let sha = value.trim();
                if !sha.is_empty() {
                    split = Some(sha.to_owned());
                }
            }
        }
        if let Some(prefix) = dir {
            if seen.insert(prefix.clone()) && root.join(&prefix).is_dir() {
                entries.push(SubtreeInfo {
                    prefix,
                    last_split: split,
                });
            }
        }
    }
    entries.sort_by(|a, b| a.prefix.cmp(&b.prefix));
    Ok(entries)
}

fn list_remotes(git: &GitContext, root: &Path) -> Result<Vec<String>, String> {
    let output = git::text(git::run(git, root, &["remote"])?)?;
    Ok(output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect())
}

fn list_branches(git: &GitContext, root: &Path) -> Result<Vec<String>, String> {
    let output = git::text(git::run(
        git,
        root,
        &["for-each-ref", "--format=%(refname:short)", "refs/heads"],
    )?)?;
    Ok(output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect())
}

fn ensure_clean_working_tree(git: &GitContext, root: &Path) -> Result<(), String> {
    let status = git::run(
        git,
        root,
        &["status", "--porcelain=v1", "-z", "--untracked-files=no"],
    )?;
    if !status.is_empty() {
        return Err(
            "Working tree has uncommitted changes. Commit or stash them before running this subtree operation."
                .into(),
        );
    }
    Ok(())
}

fn resolve_commit(git: &GitContext, root: &Path, spec: &str) -> Result<String, String> {
    let query = format!("{spec}^{{commit}}");
    let oid = git::text(git::run(git, root, &["rev-parse", "--verify", &query])?)?;
    Ok(oid.trim().to_owned())
}

fn validate_non_empty<'a>(value: &'a str, label: &str) -> Result<&'a str, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(format!("Enter {label}."));
    }
    Ok(trimmed)
}

pub fn add(
    git: &GitContext,
    root: &Path,
    options: &AddOptions,
    cancel: &AtomicBool,
) -> Result<String, String> {
    let prefix = normalize_prefix(&options.prefix)?;
    if root.join(&prefix).exists() {
        return Err(format!(
            "Prefix '{prefix}' already exists in the repository."
        ));
    }
    let target_ref = validate_non_empty(&options.target_ref, "a branch, tag, or commit")?;
    ensure_clean_working_tree(git, root)?;

    let prefix_arg = format!("--prefix={prefix}");
    let mut args = vec!["subtree", "add", &prefix_arg];
    if options.squash {
        args.push("--squash");
    }
    let message = options.message.trim();
    if !message.is_empty() {
        args.push("-m");
        args.push(message);
    }
    let repo = options.repository.trim();
    if !repo.is_empty() {
        args.push(repo);
    }
    args.push(target_ref);

    git::run_controlled(git, root, &args, SUBTREE_TIMEOUT, Some(cancel))?;
    Ok(format!("Subtree added at '{prefix}'"))
}

pub fn merge(
    git: &GitContext,
    root: &Path,
    options: &MergeOptions,
    cancel: &AtomicBool,
) -> Result<String, String> {
    let prefix = normalize_prefix(&options.prefix)?;
    if !root.join(&prefix).is_dir() {
        return Err(format!("Subtree prefix '{prefix}' does not exist."));
    }
    let target_ref = validate_non_empty(&options.target_ref, "a branch, tag, or commit")?;
    ensure_clean_working_tree(git, root)?;

    let prefix_arg = format!("--prefix={prefix}");
    let repo = options.repository.trim();
    let subcommand = if repo.is_empty() { "merge" } else { "pull" };
    let mut args = vec!["subtree", subcommand, &prefix_arg];
    if options.squash {
        args.push("--squash");
    }
    let message = options.message.trim();
    if !message.is_empty() {
        args.push("-m");
        args.push(message);
    }
    if !repo.is_empty() {
        args.push(repo);
    }
    args.push(target_ref);

    git::run_controlled(git, root, &args, SUBTREE_TIMEOUT, Some(cancel))?;
    Ok(format!("Subtree merged into '{prefix}'"))
}

pub fn push(
    git: &GitContext,
    root: &Path,
    options: &PushOptions,
    cancel: &AtomicBool,
) -> Result<String, String> {
    let prefix = normalize_prefix(&options.prefix)?;
    if !root.join(&prefix).is_dir() {
        return Err(format!("Subtree prefix '{prefix}' does not exist."));
    }
    let repo = validate_non_empty(&options.repository, "a remote or repository URL")?;
    let refspec = validate_non_empty(&options.refspec, "a target branch or refspec")?;
    if options.rejoin {
        ensure_clean_working_tree(git, root)?;
    }

    let prefix_arg = format!("--prefix={prefix}");
    let annotate_arg = format!("--annotate={}", options.annotate.trim());
    let mut args = vec!["subtree", "push", &prefix_arg];
    if options.rejoin {
        args.push("--rejoin");
    }
    if options.ignore_joins {
        args.push("--ignore-joins");
    }
    if !options.annotate.trim().is_empty() {
        args.push(&annotate_arg);
    }
    args.push(repo);
    args.push(refspec);

    git::run_controlled(git, root, &args, SUBTREE_TIMEOUT, Some(cancel))?;
    Ok(format!("Subtree '{prefix}' pushed to {repo} ({refspec})"))
}

pub fn reset(
    git: &GitContext,
    root: &Path,
    options: &ResetOptions,
    cancel: &AtomicBool,
) -> Result<String, String> {
    let prefix = normalize_prefix(&options.prefix)?;
    let target_ref = validate_non_empty(&options.target_ref, "a branch, tag, or commit")?;
    ensure_clean_working_tree(git, root)?;

    let repo = options.repository.trim();
    let commit_oid = if !repo.is_empty() {
        git::run_controlled(
            git,
            root,
            &["fetch", "--", repo, target_ref],
            SUBTREE_TIMEOUT,
            Some(cancel),
        )?;
        resolve_commit(git, root, "FETCH_HEAD")?
    } else {
        resolve_commit(git, root, target_ref)?
    };
    let short_oid = &commit_oid[..commit_oid.len().min(7)];

    let head_oid = git::head_oid(git, root).ok();

    git::run_controlled(
        git,
        root,
        &["rm", "-rf", "--ignore-unmatch", "--", &prefix],
        SUBTREE_TIMEOUT,
        Some(cancel),
    )?;
    let read_prefix = format!("--prefix={prefix}/");
    git::run_controlled(
        git,
        root,
        &["read-tree", &read_prefix, "-u", &commit_oid],
        SUBTREE_TIMEOUT,
        Some(cancel),
    )?;

    if !options.commit {
        return Ok(format!("Subtree '{prefix}' reset to {short_oid} (staged)"));
    }

    let staged = git::run(git, root, &["diff", "--cached", "--name-only"])?;
    if staged.is_empty() {
        return Ok(format!("Subtree '{prefix}' is already at {short_oid}"));
    }

    let subject = if options.message.trim().is_empty() {
        format!("Reset '{prefix}/' to {short_oid}")
    } else {
        options.message.trim().to_owned()
    };
    let mut full_message = format!("{subject}\n\ngit-subtree-dir: {prefix}\n");
    if let Some(mainline) = head_oid {
        full_message.push_str(&format!("git-subtree-mainline: {mainline}\n"));
    }
    full_message.push_str(&format!("git-subtree-split: {commit_oid}\n"));

    git::run_controlled(
        git,
        root,
        &["commit", "-m", &full_message],
        SUBTREE_TIMEOUT,
        Some(cancel),
    )?;
    Ok(format!("Subtree '{prefix}' reset to {short_oid}"))
}

pub fn split(
    git: &GitContext,
    root: &Path,
    options: &SplitOptions,
    cancel: &AtomicBool,
) -> Result<String, String> {
    let prefix = normalize_prefix(&options.prefix)?;
    if !root.join(&prefix).is_dir() {
        return Err(format!("Subtree prefix '{prefix}' does not exist."));
    }
    if options.rejoin {
        ensure_clean_working_tree(git, root)?;
    }

    let prefix_arg = format!("--prefix={prefix}");
    let annotate_arg = format!("--annotate={}", options.annotate.trim());
    let mut args = vec!["subtree", "split", &prefix_arg];
    let branch = options.branch.trim();
    if !branch.is_empty() {
        args.push("-b");
        args.push(branch);
    }
    let onto = options.onto.trim();
    if !onto.is_empty() {
        args.push("--onto");
        args.push(onto);
    }
    if options.rejoin {
        args.push("--rejoin");
        let message = options.message.trim();
        if !message.is_empty() {
            args.push("-m");
            args.push(message);
        }
    }
    if options.ignore_joins {
        args.push("--ignore-joins");
    }
    if !options.annotate.trim().is_empty() {
        args.push(&annotate_arg);
    }
    let source = options.source_ref.trim();
    if !source.is_empty() {
        args.push(source);
    }

    let output = git::text(git::run_controlled(
        git,
        root,
        &args,
        SUBTREE_TIMEOUT,
        Some(cancel),
    )?)?;
    let sha = output
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("");
    let short_sha = &sha[..sha.len().min(7)];
    if !branch.is_empty() {
        Ok(format!(
            "Subtree '{prefix}' split into branch '{branch}' ({short_sha})"
        ))
    } else if !short_sha.is_empty() {
        Ok(format!("Subtree '{prefix}' split at {short_sha}"))
    } else {
        Ok(format!("Subtree '{prefix}' split completed"))
    }
}
