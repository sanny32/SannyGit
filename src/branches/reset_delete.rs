use super::{is_commit_id, load, name_hint};
use crate::{
    git::{self, GitContext},
    models::RefKind,
};
use std::path::Path;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletePreview {
    pub full_name: String,
    pub name: String,
    pub oid: String,
    pub head: String,
    /// False when the tip is not contained in the current HEAD. Deletion then
    /// uses `branch -D` and still requires the reviewed preview.
    pub merged: bool,
}

pub fn preview_delete(
    git: &GitContext,
    root: &Path,
    full_name: &str,
) -> Result<DeletePreview, String> {
    git::require_no_operation(git, root)?;
    let refs = load(git, root)?;
    let target = refs
        .refs
        .iter()
        .find(|entry| entry.kind == RefKind::Local && entry.full_name == full_name)
        .ok_or("Select an existing local branch, then reload details.")?;
    if target.current {
        return Err("The current branch cannot be deleted.".into());
    }
    if let Some(reason) = name_hint(&target.name) {
        return Err(reason.into());
    }
    if crate::repository::worktrees(git, root)?
        .iter()
        .any(|tree| tree.branch.as_deref() == Some(&target.name))
    {
        return Err("This branch is checked out in a worktree and cannot be deleted.".into());
    }
    let head = git::head_oid(git, root)?;
    let merged = git::is_ancestor(git, root, &target.hash, &head)?;
    Ok(DeletePreview {
        full_name: target.full_name.clone(),
        name: target.name.clone(),
        oid: target.hash.clone(),
        head,
        merged,
    })
}

pub fn delete(git: &GitContext, root: &Path, expected: &DeletePreview) -> Result<(), String> {
    if preview_delete(git, root, &expected.full_name)? != *expected {
        return Err(
            "The branch or HEAD changed after review. Reload details and confirm again.".into(),
        );
    }
    let flag = if expected.merged { "-d" } else { "-D" };
    git::run(git, root, &["branch", flag, "--", &expected.name])
        .map_err(|error| format!("Branch deletion did not complete: {error}"))?;
    Ok(())
}

#[derive(Clone)]
pub struct ResetPreview {
    pub tag: String,
    pub target: String,
    pub has_tracked_changes: bool,
    tag_oid: String,
    branch: String,
    head: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResetMode {
    Clean,
    SaveStash,
    Discard,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ResetStrategy {
    #[default]
    Mixed,
    Soft,
    Hard,
    Keep,
    Merge,
}

impl ResetStrategy {
    fn flag(self) -> &'static str {
        match self {
            Self::Mixed => "--mixed",
            Self::Soft => "--soft",
            Self::Hard => "--hard",
            Self::Keep => "--keep",
            Self::Merge => "--merge",
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct AdvancedReset {
    pub strategy: ResetStrategy,
    pub fix_line_endings: bool,
}

fn reset_head(git: &GitContext, root: &Path) -> Result<(String, String), String> {
    let head = git::head_oid(git, root)?;
    let reference = git::text(git::run(
        git,
        root,
        &["rev-parse", "--symbolic-full-name", "HEAD"],
    )?)?;
    Ok((head.trim().to_owned(), reference.trim().to_owned()))
}

pub fn preview_reset(git: &GitContext, root: &Path, tag: &str) -> Result<ResetPreview, String> {
    git::require_no_operation(git, root)?;
    let refs = load(git, root)?;
    let (label, object) = if let Some(source) =
        refs.refs.iter().find(|entry| entry.full_name == tag)
    {
        (source.name.clone(), source.hash.clone())
    } else if is_commit_id(tag) {
        (tag.to_owned(), tag.to_owned())
    } else {
        return Err("The selected reference no longer exists. Refresh branches and tags.".into());
    };
    let revision = format!("{object}^{{commit}}");
    let target = git::text(
        git::run(
            git,
            root,
            &["rev-parse", "--verify", "--end-of-options", &revision],
        )
        .map_err(|error| format!("Could not resolve '{label}' to a commit.\n{error}"))?,
    )?;
    let (head, branch) = reset_head(git, root)?;
    let target = target.trim();
    if is_commit_id(tag) && !target.eq_ignore_ascii_case(tag) {
        return Err("The selected object is not a commit.".into());
    }
    if [head.as_str(), target].iter().any(|oid| !is_commit_id(oid)) {
        return Err("Git returned an invalid commit object ID.".into());
    }
    let target = target.to_owned();
    // A commit is pinned by its own id. A ref keeps the reviewed object id, so moving an annotated tag is detected.
    let (stored_tag, tag_oid) = if is_commit_id(tag) {
        (target.clone(), target.clone())
    } else {
        (tag.to_owned(), object)
    };
    let changes = git::load_changes(git, root)?;
    Ok(ResetPreview {
        tag: stored_tag,
        target,
        tag_oid,
        branch,
        head,
        has_tracked_changes: reset_has_tracked_changes(&changes),
    })
}

fn check_reset(
    git: &GitContext,
    root: &Path,
    expected: &ResetPreview,
) -> Result<ResetPreview, String> {
    let current = preview_reset(git, root, &expected.tag)?;
    if current.tag_oid != expected.tag_oid
        || current.target != expected.target
        || current.branch != expected.branch
        || current.head != expected.head
    {
        let selected = if is_commit_id(&expected.tag) {
            "commit"
        } else {
            "reference"
        };
        return Err(format!(
            "The selected {selected}, HEAD or current branch changed. Reload details and confirm Reset again."
        ));
    }
    Ok(current)
}

fn reset_has_tracked_changes(changes: &[crate::models::ChangeFile]) -> bool {
    changes
        .iter()
        .any(|change| change.kind != crate::models::ChangeKind::Untracked)
}

pub fn reset_tag(
    git: &GitContext,
    root: &Path,
    expected: &ResetPreview,
    mode: ResetMode,
    advanced: Option<AdvancedReset>,
) -> Result<(), String> {
    let current = check_reset(git, root, expected)?;
    let strategy = advanced.map_or(ResetStrategy::Hard, |options| options.strategy);
    if strategy == ResetStrategy::Hard && mode == ResetMode::Clean && current.has_tracked_changes {
        return Err(
            "Tracked changes appeared before Reset. Reload details to review how to handle them."
                .into(),
        );
    }
    let stash_saved = strategy == ResetStrategy::Hard
        && mode == ResetMode::SaveStash
        && current.has_tracked_changes;
    if stash_saved {
        let prepared = crate::stash::preview_save(git, root, false)?;
        check_reset(git, root, expected)?;
        crate::stash::save(git, root, "SannyGit: automatic stash on Reset", &prepared)?;
    }
    let result = (|| {
        if stash_saved && check_reset(git, root, expected)?.has_tracked_changes {
            return Err(
                "Tracked changes appeared after saving the stash. Reload details before retrying."
                    .into(),
            );
        }
        if matches!(strategy, ResetStrategy::Keep | ResetStrategy::Merge) {
            // Refresh stat information for clean entries before Git checks for overwritten edits.
            git::run(git, root, &["update-index", "-q", "--refresh"])?;
        }
        reset_to_commit(git, root, &expected.target, strategy)
        .map_err(|error| match strategy {
            ResetStrategy::Keep => format!(
                "Keep reset did not complete. Git refuses to overwrite local changes in files it needs to update.\n{error}"
            ),
            ResetStrategy::Merge => format!(
                "Merge reset did not complete. Git refuses to overwrite unstaged changes in files it needs to update.\n{error}"
            ),
            _ => error,
        })
    })();
    if stash_saved {
        result.map_err(|error| format!("The stash was saved, but Reset did not complete.\n{error}"))
    } else {
        result
    }?;
    if strategy == ResetStrategy::Hard && advanced.is_some_and(|options| options.fix_line_endings) {
        refresh_reset_line_endings(git, root, expected).map_err(|error| {
            format!("Reset completed, but line endings could not be refreshed.\n{error}")
        })?;
    }
    Ok(())
}

pub(super) fn reset_to_commit(
    git: &GitContext,
    root: &Path,
    target: &str,
    strategy: ResetStrategy,
) -> Result<(), String> {
    git::run(
        git,
        root,
        &[
            "reset",
            strategy.flag(),
            "--no-recurse-submodules",
            target,
            "--",
        ],
    )
    .map(|_| ())
}

fn refresh_reset_line_endings(
    git: &GitContext,
    root: &Path,
    expected: &ResetPreview,
) -> Result<(), String> {
    git::require_no_operation(git, root)?;
    let (head, branch) = reset_head(git, root)?;
    if head != expected.target
        || branch != expected.branch
        || reset_has_tracked_changes(&git::load_changes(git, root)?)
    {
        return Err("HEAD, the current branch or tracked files changed after Reset.".into());
    }
    git::refresh_checkout_line_endings(git, root, &expected.target)
}
