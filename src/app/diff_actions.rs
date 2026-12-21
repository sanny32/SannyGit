//! Stage, unstage, and discard reviewed diff lines, and rename one file.
use super::{SannyGitApp, WorkerResult};
use crate::app::operation::OperationKind;
use crate::diff_edit::{self, DiffEdit};
use crate::models::{ChangeKind, DiffLineKind};
use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

#[derive(Clone)]
pub struct RenamePathDialog {
    pub root: String,
    pub from: String,
    pub to: String,
    pub error: Option<String>,
}

pub fn destination_error(to: &str) -> Option<&'static str> {
    if to.is_empty() || to.trim().is_empty() {
        return Some("Enter a destination path.");
    }
    if to.contains('\0') || to.len() > 4_096 {
        return Some("Use a path without NUL characters and no longer than 4,096 bytes.");
    }
    // `Path::components` drops `.`, so a raw segment check keeps `a/./b` out.
    let dot_or_empty = to
        .split(['/', '\\'])
        .any(|segment| segment.is_empty() || segment == "." || segment == "..");
    if dot_or_empty
        || Path::new(to)
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Some("Enter a relative path inside the repository.");
    }
    None
}

fn edit_success(edit: DiffEdit, hunk: bool) -> OperationKind {
    match (edit, hunk) {
        (DiffEdit::Stage, true) => OperationKind::HunkStaged,
        (DiffEdit::Stage, false) => OperationKind::LinesStaged,
        (DiffEdit::Unstage, true) => OperationKind::HunkUnstaged,
        (DiffEdit::Unstage, false) => OperationKind::LinesUnstaged,
        (DiffEdit::Discard, true) => OperationKind::HunkDiscarded,
        (DiffEdit::Discard, false) => OperationKind::LinesDiscarded,
    }
}

impl SannyGitApp {
    pub fn diff_selection_is_hunk(&self) -> bool {
        if self.workspace.diff_fragment.is_some() {
            return false;
        }
        let Some(preview) = self.selected_diff() else {
            return false;
        };
        selection_is_hunk(&preview.lines, &self.workspace.diff_line_selection)
    }

    pub fn diff_edit_blocker(&self, edit: DiffEdit) -> Option<String> {
        if self.busy() {
            return Some("Wait for the current operation to finish.".into());
        }
        if !self.view_is_current()
            || self
                .repository_list
                .repositories
                .get(self.repository_list.selected_repository)
                .is_none()
        {
            return Some("Refresh the working tree before editing lines.".into());
        }
        if self.settings.preferences.diff_ignore_whitespace {
            return Some("Turn off Ignore Whitespace to stage or discard individual lines.".into());
        }
        if self.workspace.merging && edit != DiffEdit::Stage {
            return Some(
                "During a merge, stage individual lines or discard the whole file from the review dialog.".into(),
            );
        }
        let Some(change) = self.workspace.changes.get(self.workspace.selection.active) else {
            return Some("Select a file.".into());
        };
        if change.kind == ChangeKind::Conflicted || change.original_path.is_some() {
            return Some(
                "Stage, unstage, or discard this file as a whole. Line edits do not apply to conflicts or renames.".into(),
            );
        }
        let Some(preview) = self.selected_diff() else {
            return Some("Wait for the diff to finish loading.".into());
        };
        if let Some(fragment) = &self.workspace.diff_fragment {
            return diff_edit::fragment_blocker(&preview.lines, fragment, edit)
                .err()
                .map(crate::i18n::tr_msg);
        }
        if self.workspace.diff_line_selection.is_empty() {
            return Some("Select one or more changed lines.".into());
        }
        diff_edit::partial_patch(&preview.lines, &self.workspace.diff_line_selection, edit).err()
    }

    pub fn open_diff_edit(&mut self, edit: DiffEdit) {
        let request = match self.prepare_diff_request(edit) {
            Ok(request) => request,
            Err(error) => {
                self.workspace.error = Some(error);
                return;
            }
        };
        if edit == DiffEdit::Discard {
            self.dialogs.diff_discard = Some(request);
            return;
        }
        self.run_diff_edit(request);
    }

    pub fn reload_selected_diff(&mut self) {
        self.workspace.clear_diff_selection();
        self.tasks.diff_refresh_pending = true;
        self.tasks.explicit_diff_pending = true;
    }

    #[cfg(test)]
    pub(crate) fn diff_reload_flags(&self) -> (bool, bool) {
        (
            self.tasks.diff_refresh_pending,
            self.tasks.explicit_diff_pending,
        )
    }

    #[cfg(test)]
    pub(crate) fn clear_diff_reload_flags(&mut self) {
        self.tasks.diff_refresh_pending = false;
        self.tasks.explicit_diff_pending = false;
    }

    pub fn confirm_diff_discard(&mut self) {
        let Some(request) = self.dialogs.diff_discard.take() else {
            return;
        };
        self.run_diff_edit(request);
    }

    fn prepare_diff_request(&self, edit: DiffEdit) -> Result<crate::hunk::Request, String> {
        if let Some(reason) = self.diff_edit_blocker(edit) {
            return Err(reason);
        }
        let change = &self.workspace.changes[self.workspace.selection.active];
        if let Some(fragment) = &self.workspace.diff_fragment {
            return crate::hunk::prepare_fragment(
                &change.path,
                change.kind,
                &change.diff,
                fragment,
                edit,
            );
        }
        let selected: Vec<_> = self.workspace.diff_line_selection.iter().copied().collect();
        crate::hunk::prepare(
            &change.path,
            change.kind,
            change.original_path.clone(),
            &change.diff,
            &selected,
            edit,
        )
    }

    fn run_diff_edit(&mut self, request: crate::hunk::Request) {
        let (success, progress) = if request.fragment.is_some() {
            let success = match request.edit {
                DiffEdit::Stage => OperationKind::FragmentStaged,
                DiffEdit::Unstage => OperationKind::FragmentUnstaged,
                DiffEdit::Discard => OperationKind::FragmentDiscarded,
            };
            (success, "Editing fragment…")
        } else {
            (
                edit_success(request.edit, self.request_is_hunk(&request)),
                "Editing lines…",
            )
        };
        let Some(launch) = self.begin_operation(progress, false) else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_worker(move |git| {
            let outcome = crate::hunk::apply(git, &root, &request);
            WorkerResult::Operation {
                committed: false,
                kind: success,
                outcome,
                snapshot: crate::git::load(git, &root),
            }
        });
        self.finish_operation_launch(launch, started);
    }

    fn request_is_hunk(&self, request: &crate::hunk::Request) -> bool {
        let Some(preview) = self.selected_diff() else {
            return false;
        };
        let selected: BTreeSet<_> = request.selected.iter().copied().collect();
        selection_is_hunk(&preview.lines, &selected)
    }

    pub fn rename_path_allowed(&self) -> bool {
        let selected = self.selected_change_indices();
        if selected.len() != 1
            || self.busy()
            || !self.view_is_current()
            || self
                .repository_list
                .repositories
                .get(self.repository_list.selected_repository)
                .is_none()
        {
            return false;
        }
        self.workspace
            .changes
            .get(selected[0])
            .is_some_and(|change| {
                !matches!(change.kind, ChangeKind::Deleted | ChangeKind::Conflicted)
            })
    }

    pub fn open_rename_dialog(&mut self) {
        if !self.rename_path_allowed() {
            return;
        }
        let index = self.selected_change_indices()[0];
        let from = self.workspace.changes[index].path.clone();
        let root = self.repository_list.repositories[self.repository_list.selected_repository]
            .path
            .clone();
        self.dialogs.rename_dialog = Some(RenamePathDialog {
            root,
            from: from.clone(),
            to: from,
            error: None,
        });
    }

    pub fn confirm_rename_path(&mut self) {
        let Some(dialog) = self.dialogs.rename_dialog.clone() else {
            return;
        };
        if let Some(error) = destination_error(&dialog.to) {
            if let Some(dialog) = &mut self.dialogs.rename_dialog {
                dialog.error = Some(error.to_owned());
            }
            return;
        }
        if dialog.to == dialog.from {
            if let Some(dialog) = &mut self.dialogs.rename_dialog {
                dialog.error = Some("Choose a different path.".into());
            }
            return;
        }
        let root = PathBuf::from(dialog.root);
        let from = dialog.from;
        let to = dialog.to;
        self.dialogs.rename_dialog = None;
        let launch = self.mark_operation("Renaming file…", false);
        let started = self.start_worker(move |git| {
            let outcome = crate::git::move_path(git, &root, &from, &to);
            WorkerResult::Operation {
                committed: false,
                kind: OperationKind::FileRenamed,
                outcome,
                snapshot: crate::git::load(git, &root),
            }
        });
        self.finish_operation_launch(launch, started);
    }
}

fn selection_is_hunk(lines: &[crate::models::DiffLine], selected: &BTreeSet<usize>) -> bool {
    !selected.is_empty()
        && lines.iter().enumerate().any(|(index, line)| {
            line.kind == DiffLineKind::Hunk && diff_edit::hunk_changes(lines, index) == *selected
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        models::{ChangeFile, DiffPreview, Repository},
        theme::ThemeChoice,
    };

    #[test]
    fn destination_rejects_empty_parent_and_absolute_paths() {
        assert!(destination_error("").is_some());
        assert!(destination_error("   ").is_some());
        assert!(destination_error("a/../b").is_some());
        assert!(destination_error("/tmp/file").is_some());
        assert!(destination_error("a/./b").is_some());
        assert!(destination_error(&"a".repeat(4_097)).is_some());
        assert!(destination_error("notes/new file.txt").is_none());

        for (edit, hunk) in [
            (DiffEdit::Stage, true),
            (DiffEdit::Stage, false),
            (DiffEdit::Unstage, true),
            (DiffEdit::Unstage, false),
            (DiffEdit::Discard, true),
            (DiffEdit::Discard, false),
        ] {
            let _ = edit_success(edit, hunk);
        }

        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        assert!(!app.diff_selection_is_hunk());
        assert!(app.diff_edit_blocker(DiffEdit::Stage).is_some());

        app.repository_list.repositories.push(Repository {
            name: "demo".into(),
            path: "/repo".into(),
        });
        app.repository_list.selected_repository = 0;
        app.set_view_current(true);

        // Ignore whitespace blocker
        app.settings.preferences.diff_ignore_whitespace = true;
        assert!(app.diff_edit_blocker(DiffEdit::Stage).is_some());
        app.settings.preferences.diff_ignore_whitespace = false;

        // Merging blocker
        app.workspace.merging = true;
        assert!(app.diff_edit_blocker(DiffEdit::Discard).is_some());
        app.workspace.merging = false;

        // No file selected
        assert!(app.diff_edit_blocker(DiffEdit::Stage).is_some());

        // Conflicted file blocker
        app.workspace.changes = vec![ChangeFile {
            path: "a.txt".into(),
            original_path: None,
            kind: ChangeKind::Conflicted,
            conflict_status: None,
            staged: false,
            unstaged: true,
            diff: String::new(),
        }];
        app.workspace.selection.active = 0;
        assert!(app.diff_edit_blocker(DiffEdit::Stage).is_some());

        // Modified file without loaded diff preview
        app.workspace.changes[0].kind = ChangeKind::Modified;
        assert!(app.diff_edit_blocker(DiffEdit::Stage).is_some());

        // Loaded diff preview without selected lines
        let diff = "Working tree changes\ndiff --git a/a.txt b/a.txt\nindex 1111111..2222222 100644\n--- a/a.txt\n+++ b/a.txt\n@@ -1,1 +1,1 @@\n-old\n+new\n";
        app.workspace.changes[0].diff = diff.into();
        app.show_diff_preview_for_test(DiffPreview::new(diff));
        assert!(app.diff_edit_blocker(DiffEdit::Stage).is_some());
        app.open_diff_edit(DiffEdit::Stage);
        assert!(app.workspace.error.is_some());
        app.workspace.error = None;

        // Select the changed lines (whole hunk) and open discard dialog
        let hunk_idx = app
            .selected_diff()
            .unwrap()
            .lines
            .iter()
            .position(|l| l.kind == DiffLineKind::Hunk)
            .unwrap();
        app.workspace.diff_line_selection =
            diff_edit::hunk_changes(&app.selected_diff().unwrap().lines, hunk_idx);
        assert!(app.diff_selection_is_hunk());
        app.open_diff_edit(DiffEdit::Discard);
        assert!(
            app.dialogs.diff_discard.is_some(),
            "error: {:?}",
            app.workspace.error
        );
        app.reload_selected_diff();
        assert!(app.tasks.diff_refresh_pending);

        // Rename dialog validation paths
        app.open_rename_dialog();
        assert!(app.dialogs.rename_dialog.is_some());
        app.confirm_rename_path();
        assert!(app.dialogs.rename_dialog.as_ref().unwrap().error.is_some());
        app.dialogs.rename_dialog.as_mut().unwrap().to = "../bad".into();
        app.confirm_rename_path();
        assert!(app.dialogs.rename_dialog.as_ref().unwrap().error.is_some());
    }
}
