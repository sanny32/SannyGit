use super::{operation::OperationKind, SannyGitApp, WorkerResult};
use crate::git;
use eframe::egui;

pub(crate) struct Dialog {
    root: String,
    pub(crate) commit: String,
    pub(crate) original_note: Option<String>,
    pub(crate) draft: String,
    pub(crate) viewport: egui::ViewportId,
    pub(crate) visible: bool,
    pub(crate) focus: bool,
}

#[cfg(test)]
impl Dialog {
    pub(crate) fn for_viewport(viewport: egui::ViewportId) -> Self {
        Self {
            root: ".".into(),
            commit: "0123456789abcdef0123456789abcdef01234567".into(),
            original_note: None,
            draft: String::new(),
            viewport,
            visible: true,
            focus: false,
        }
    }
}

impl SannyGitApp {
    pub(crate) fn can_edit_commit_note(&self, hash: &str) -> bool {
        !self.busy()
            && self.view_is_current()
            && git::is_object_id(hash)
            && self.current_repo_path().is_some()
    }

    pub(crate) fn open_commit_note(&mut self, ctx: &egui::Context, hash: &str) {
        if !self.can_edit_commit_note(hash) {
            return;
        }
        let Some(root) = self.current_repo_path().map(str::to_owned) else {
            return;
        };
        let dialog = Dialog {
            root,
            commit: hash.to_owned(),
            original_note: None,
            draft: String::new(),
            viewport: ctx.viewport_id(),
            visible: true,
            focus: true,
        };
        if self.start_worker(move |git| {
            let root = std::path::Path::new(&dialog.root);
            let result = git::notes::read_note(git, root, &dialog.commit);
            WorkerResult::NotePrepared(Box::new(dialog), result)
        }) {
            self.workspace.error = None;
            self.workspace.error_dialogs.reopen_source("application");
            self.workspace.status = "Loading Git note…".into();
        }
    }

    pub(super) fn apply_note_prepared(
        &mut self,
        mut dialog: Dialog,
        result: Result<Option<String>, String>,
    ) {
        self.workspace.status = "Ready".into();
        if self.current_repo_path() != Some(&dialog.root)
            || (dialog.viewport != egui::ViewportId::ROOT
                && !self.history_window().commit_details_open)
        {
            return;
        }
        match result {
            Ok(note) => {
                dialog.draft = note.clone().unwrap_or_default();
                dialog.original_note = note;
                self.dialogs.git_note = Some(dialog);
            }
            Err(error) => self.workspace.error = Some(error),
        }
    }

    pub(crate) fn submit_save_commit_note(&mut self) {
        let Some(dialog) = self
            .dialogs
            .git_note
            .as_ref()
            .filter(|dialog| dialog.visible)
        else {
            return;
        };
        let trimmed = dialog.draft.trim().to_owned();
        if trimmed.is_empty() || dialog.original_note.as_deref() == Some(trimmed.as_str()) {
            return;
        }
        let commit = dialog.commit.clone();
        let Some(launch) = self.begin_operation("Saving Git note…", false) else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_background_operation(move |git| WorkerResult::Operation {
            committed: false,
            kind: OperationKind::GitNoteSaved,
            outcome: git::notes::save_note(git, &root, &commit, &trimmed),
            snapshot: git::load(git, &root),
        });
        if started {
            self.dialogs.git_note = None;
        }
        self.finish_operation_launch(launch, started);
    }

    pub(crate) fn submit_remove_commit_note(&mut self) {
        let Some(dialog) = self
            .dialogs
            .git_note
            .as_ref()
            .filter(|dialog| dialog.visible && dialog.original_note.is_some())
        else {
            return;
        };
        let commit = dialog.commit.clone();
        let Some(launch) = self.begin_operation("Removing Git note…", false) else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_background_operation(move |git| WorkerResult::Operation {
            committed: false,
            kind: OperationKind::GitNoteRemoved,
            outcome: git::notes::remove_note(git, &root, &commit),
            snapshot: git::load(git, &root),
        });
        if started {
            self.dialogs.git_note = None;
        }
        self.finish_operation_launch(launch, started);
    }
}

#[cfg(test)]
mod tests;
