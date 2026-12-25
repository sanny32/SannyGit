//! Shared command arguments and preflight policies for repository operations.
use super::*;

pub(crate) fn is_object_id(value: &str) -> bool {
    matches!(value.len(), 40 | 64) && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub(crate) fn head_oid(git: &GitContext, root: &Path) -> Result<String, String> {
    text(run(git, root, &["rev-parse", "--verify", "HEAD^{commit}"])?)
        .map(|value| value.trim().to_owned())
}

/// A branch name when HEAD is attached; detached HEAD is an expected result.
pub(crate) fn head_branch_name(git: &GitContext, root: &Path) -> Result<Option<String>, String> {
    match run_checked(
        git,
        root,
        &["symbolic-ref", "--quiet", "HEAD"],
        None,
        git.timeout(),
        None,
    ) {
        Ok(output) => text(output).and_then(|name| {
            name.trim_end_matches('\n')
                .strip_prefix("refs/heads/")
                .map(|name| Some(name.to_owned()))
                .ok_or_else(|| "Unexpected HEAD reference".into())
        }),
        Err(error) if error.kind == FailureKind::Exit && error.exit_code == Some(1) => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

pub(crate) fn status_args() -> Vec<&'static str> {
    vec![
        "status",
        "--porcelain=v1",
        "-z",
        "--untracked-files=all",
        "--ignore-submodules=none",
    ]
}

pub(crate) fn diff_args() -> Vec<&'static str> {
    vec!["diff", "--no-ext-diff", "--no-textconv"]
}

pub(crate) const UPSTREAM_REF_FORMAT: &str =
    "--format=%(upstream:remotename)%00%(upstream:remoteref)%00%(upstream)";

pub(crate) fn stopped_on_conflicts(
    sequencing: Sequencing,
    changes: &[ChangeFile],
    expected: Sequencing,
) -> bool {
    sequencing == expected
        && changes
            .iter()
            .any(|change| change.kind == ChangeKind::Conflicted)
}

/// Callers retain their existing messages and their policy for unrelated new files.
pub(crate) struct PreflightOptions {
    pub allow_untracked: bool,
    pub check_untracked_collisions: bool,
    pub head_changed: &'static str,
    pub branch_changed: &'static str,
    pub local_changes: &'static str,
}

pub(crate) fn preflight_target(
    git: &GitContext,
    root: &Path,
    expected_head: &str,
    expected_branch: &str,
    target: &str,
    options: PreflightOptions,
) -> Result<(), String> {
    require_no_operation(git, root)?;
    if head_oid(git, root)? != expected_head {
        return Err(options.head_changed.into());
    }
    let branch = head_branch(git, root)?;
    if branch != expected_branch {
        return Err(options.branch_changed.into());
    }
    let changes = load_changes(git, root)?;
    if options.check_untracked_collisions {
        let untracked = changes
            .iter()
            .filter(|change| change.kind == ChangeKind::Untracked)
            .map(|change| change.path.as_str())
            .collect::<Vec<_>>()
            .join("\0");
        require_no_path_collisions(git, root, target, &untracked, "Untracked files")?;
    }
    if changes
        .iter()
        .any(|change| !options.allow_untracked || change.kind != ChangeKind::Untracked)
    {
        return Err(options.local_changes.into());
    }
    require_no_ignored_collisions(git, root, target)
}

pub(crate) const PUSHED_COMMIT: &str = "This commit has already been pushed. To edit it, enable Allow modifying pushed commits in Preferences → Remote.";

pub(crate) fn check_published(
    git: &GitContext,
    root: &Path,
    target: &str,
    allow_pushed: bool,
) -> Result<(), String> {
    if !is_object_id(target) {
        return Err("Select a valid commit before editing its message.".into());
    }
    if !allow_pushed && is_published(git, root, target)? {
        return Err(PUSHED_COMMIT.into());
    }
    Ok(())
}

pub(crate) fn is_published(git: &GitContext, root: &Path, target: &str) -> Result<bool, String> {
    Ok(!run(
        git,
        root,
        &[
            "--no-replace-objects",
            "for-each-ref",
            "--contains",
            target,
            "--count=1",
            "--format=%(refname)",
            "refs/remotes/",
        ],
    )?
    .is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn object_ids_accept_both_git_hash_formats_and_reject_abbreviations_or_non_ascii() {
        for valid in [
            "0123456789abcdef".repeat(2) + "01234567",
            "ABCDEF0123456789".repeat(4),
        ] {
            assert!(is_object_id(&valid));
        }
        for invalid in [
            "",
            "abcdef",
            "HEAD",
            &"a".repeat(39),
            &"a".repeat(41),
            &"g".repeat(40),
            &"é".repeat(20),
        ] {
            assert!(!is_object_id(invalid), "{invalid}");
        }
    }
}
