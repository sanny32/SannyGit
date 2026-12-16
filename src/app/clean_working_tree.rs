use std::path::PathBuf;

use super::{operation::OperationKind, Action, SannyGitApp, WorkerResult};
use crate::git::{self, clean_working_tree as backend};

pub(crate) struct Dialog {
    root: String,
    pub(crate) options: backend::Options,
    pub(crate) preview: Option<backend::Preview>,
}

impl SannyGitApp {
    pub(crate) fn can_clean_working_tree(&self) -> bool {
        self.allows(Action::MutateOpen)
    }

    pub(crate) fn open_clean_working_tree(&mut self) {
        if self.can_clean_working_tree() {
            if let Some(root) = self.current_repo_path() {
                self.dialogs.clean_working_tree = Some(Dialog {
                    root: root.to_owned(),
                    options: backend::Options::default(),
                    preview: None,
                });
            }
        }
    }

    pub(crate) fn preview_clean_working_tree(&mut self) {
        let Some(dialog) = &self.dialogs.clean_working_tree else {
            return;
        };
        if !self.can_clean_working_tree() || self.current_repo_path() != Some(&dialog.root) {
            return;
        }
        let root = PathBuf::from(&dialog.root);
        let options = dialog.options;
        self.workspace.error = None;
        self.workspace.status = "Preparing cleanup preview…".into();
        self.start_background_operation(move |git| {
            WorkerResult::CleanPreview(backend::preview(git, &root, options))
        });
    }

    pub(super) fn finish_clean_preview(&mut self, result: Result<backend::Preview, String>) {
        match result {
            Ok(preview) => {
                self.workspace.status = "Cleanup preview complete".into();
                if let Some(dialog) = &mut self.dialogs.clean_working_tree {
                    dialog.preview = Some(preview);
                }
            }
            Err(error) => {
                self.workspace.status = "Operation failed".into();
                self.workspace.error = Some(error);
            }
        }
    }

    pub(crate) fn confirm_clean_working_tree(&mut self) {
        let Some(dialog) = self.dialogs.clean_working_tree.take() else {
            return;
        };
        if !self.can_clean_working_tree() || self.current_repo_path() != Some(&dialog.root) {
            return;
        }
        let Some(reviewed) = dialog
            .preview
            .as_ref()
            .filter(|preview| !preview.entries.is_empty())
        else {
            self.dialogs.clean_working_tree = Some(dialog);
            return;
        };
        let reviewed = reviewed.clone();
        let options = dialog.options;
        let Some(launch) = self.begin_operation("Cleaning working tree…", false) else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_worker(move |git| WorkerResult::Operation {
            committed: false,
            kind: OperationKind::WorkingTreeCleaned,
            outcome: backend::clean(git, &root, options, &reviewed),
            snapshot: git::load(git, &root),
        });
        if !self.finish_operation_launch(launch, started) {
            self.dialogs.clean_working_tree = Some(dialog);
        }
    }
}

#[cfg(test)]
mod tests;
