//! Apply a reviewed hunk or line edit without touching the rest of the file.
use crate::diff_edit::{self, DiffEdit, PatchPlan};
use crate::git::GitContext;
use crate::models::ChangeKind;
use std::path::Path;

#[derive(Clone, Debug)]
pub struct Request {
    pub path: String,
    pub kind: ChangeKind,
    pub original_path: Option<String>,
    pub expected_diff: String,
    pub selected: Vec<usize>,
    pub fragment: Option<diff_edit::Fragment>,
    pub edit: DiffEdit,
    pub summary: String,
}

pub fn prepare(
    path: &str,
    kind: ChangeKind,
    original_path: Option<String>,
    expected_diff: &str,
    selected: &[usize],
    edit: DiffEdit,
) -> Result<Request, String> {
    let lines = crate::diff::parse_unified_diff(expected_diff);
    let selection = selected.iter().copied().collect();
    // Reject a selection that cannot be applied before opening a confirmation.
    diff_edit::partial_patch(&lines, &selection, edit)?;
    Ok(Request {
        path: path.to_owned(),
        kind,
        original_path,
        expected_diff: expected_diff.to_owned(),
        selected: selected.to_vec(),
        fragment: None,
        edit,
        summary: diff_edit::edit_summary(path, selected.len(), edit),
    })
}

pub fn prepare_fragment(
    path: &str,
    kind: ChangeKind,
    expected_diff: &str,
    fragment: &diff_edit::Fragment,
    edit: DiffEdit,
) -> Result<Request, String> {
    if untracked_fragment_discard(kind, edit) {
        diff_edit::untracked_replacement(expected_diff, fragment)?;
    } else {
        diff_edit::fragment_patch(path, expected_diff, fragment, edit)?;
    }
    Ok(Request {
        path: path.to_owned(),
        kind,
        original_path: None,
        expected_diff: expected_diff.to_owned(),
        selected: Vec::new(),
        fragment: Some(fragment.clone()),
        edit,
        summary: crate::i18n::tr_args(
            "Discard the selected fragment in %{path}?",
            &[("path", path)],
        ),
    })
}

pub fn apply(git: &GitContext, root: &Path, request: &Request) -> Result<(), String> {
    let merging = crate::git::check_operation(git, root, true)?;
    if request.kind == ChangeKind::Conflicted || request.original_path.is_some() {
        return Err(
            "Stage, unstage, or discard this file as a whole. Line edits do not apply to conflicts or renames.".into(),
        );
    }
    if merging && request.edit != DiffEdit::Stage {
        return Err(
            "During a merge, stage individual lines or discard the whole file from the review dialog.".into(),
        );
    }
    let current = crate::git::file_diff(
        git,
        root,
        &request.path,
        request.kind,
        request.original_path.as_deref(),
        false,
    )?;
    if current != request.expected_diff {
        return Err("The diff changed. Refresh and select the lines again.".into());
    }
    if let Some(fragment) = &request.fragment {
        if untracked_fragment_discard(request.kind, request.edit) {
            let (expected, replacement) = diff_edit::untracked_replacement(&current, fragment)?;
            let target = crate::discard::safe_path(root, &request.path)?;
            let bytes = std::fs::read(&target).map_err(|error| error.to_string())?;
            if bytes != expected.as_bytes() {
                return Err("The diff changed. Refresh and select the fragment again.".into());
            }
            return crate::git::atomic_write(&target, replacement.as_bytes())
                .map_err(|error| error.to_string());
        }
        let patch = diff_edit::fragment_patch(&request.path, &current, fragment, request.edit)?;
        return apply_patch(git, root, &request.path, request.edit, &patch, true);
    }
    let lines = crate::diff::parse_unified_diff(&current);
    let selected = request.selected.iter().copied().collect();
    match diff_edit::partial_patch(&lines, &selected, request.edit)? {
        PatchPlan::Apply(patch) => {
            apply_patch(git, root, &request.path, request.edit, &patch, false)
        }
        PatchPlan::RewriteUntracked { path, kept_lines } => {
            rewrite_untracked(root, &path, &lines, &kept_lines)
        }
    }
}

fn untracked_fragment_discard(kind: ChangeKind, edit: DiffEdit) -> bool {
    matches!(kind, ChangeKind::Untracked | ChangeKind::Ignored) && edit == DiffEdit::Discard
}

fn apply_patch(
    git: &GitContext,
    root: &Path,
    path: &str,
    edit: DiffEdit,
    patch: &str,
    fragment: bool,
) -> Result<(), String> {
    // `git diff` reports a new file as mode 100644. Keep an executable worktree bit.
    let patch = if patch.contains("new file mode 100644") && executable(root, path) {
        patch.replacen("new file mode 100644", "new file mode 100755", 1)
    } else {
        patch.to_owned()
    };
    let mut args = vec!["apply", "--whitespace=nowarn"];
    if fragment {
        args.push("--unidiff-zero");
    }
    if edit != DiffEdit::Stage {
        args.push("--reverse");
    }
    if edit != DiffEdit::Discard {
        args.push("--cached");
    }
    let mut check = args.clone();
    check.extend_from_slice(&["--check", "-"]);
    crate::git::run_with_input(git, root, &check, Some(patch.as_bytes())).map_err(|error| {
        format!("The selected lines no longer apply cleanly. Refresh and try again. {error}")
    })?;
    args.push("-");
    crate::git::run_with_input(git, root, &args, Some(patch.as_bytes())).map(|_| ())
}

fn rewrite_untracked(
    root: &Path,
    path: &str,
    lines: &[crate::models::DiffLine],
    kept_lines: &[String],
) -> Result<(), String> {
    let target = crate::discard::safe_path(root, path)?;
    let bytes = std::fs::read(&target).map_err(|error| format!("Cannot read {path}: {error}"))?;
    if bytes.contains(&0) {
        return Err("Binary untracked files are discarded as a whole.".into());
    }
    let text = String::from_utf8(bytes).map_err(|_| format!("{path} is not UTF-8 text."))?;
    let trailing_newline = text.ends_with('\n');
    let current: Vec<_> = text.lines().map(str::to_owned).collect();
    if current != untracked_added_text(lines) || !is_subsequence(kept_lines, &current) {
        return Err("The untracked file changed. Refresh and select the lines again.".into());
    }
    if kept_lines.is_empty() {
        std::fs::remove_file(&target)
            .map_err(|error| format!("Could not delete {path}: {error}"))?;
        return Ok(());
    }
    let mut output = kept_lines.join("\n");
    if trailing_newline {
        output.push('\n');
    }
    crate::git::atomic_write(&target, output.as_bytes())
        .map_err(|error| format!("Could not update {path}: {error}"))
}

fn untracked_added_text(lines: &[crate::models::DiffLine]) -> Vec<String> {
    let mut untracked = false;
    lines
        .iter()
        .filter_map(|line| {
            if line.kind == crate::models::DiffLineKind::Header && line.text == "Untracked file" {
                untracked = true;
            } else if line.kind == crate::models::DiffLineKind::Header
                && (line.text.starts_with("Staged changes")
                    || line.text.starts_with("Working tree changes")
                    || line.text.starts_with("Conflict:"))
            {
                untracked = false;
            }
            (untracked && line.kind == crate::models::DiffLineKind::Added)
                .then(|| line.text.clone())
        })
        .collect()
}

fn is_subsequence(kept: &[String], current: &[String]) -> bool {
    let mut current = current.iter();
    kept.iter()
        .all(|line| current.any(|candidate| candidate == line))
}

fn executable(root: &Path, path: &str) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        crate::discard::safe_path(root, path)
            .ok()
            .and_then(|path| path.symlink_metadata().ok())
            .is_some_and(|metadata| metadata.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        let _ = (root, path);
        false
    }
}

#[cfg(test)]
mod tests;
