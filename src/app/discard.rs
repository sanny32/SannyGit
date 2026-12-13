use super::{SannyGitApp, WorkerResult};
use crate::app::operation::OperationKind;
use crate::git::GitContext;
use crate::{discard as backend, git, models::ChangeKind};
use std::path::PathBuf;

pub struct Dialog {
    pub root: String,
    pub path: String,
    pub action: backend::Action,
    pub prepared: Option<backend::Prepared>,
    pub paths: Vec<String>,
    pub additional: Vec<backend::Prepared>,
    pub confirmed: bool,
    pub running: bool,
    pub error: Option<String>,
}

impl SannyGitApp {
    pub fn discard_blocker(&self) -> Option<&'static str> {
        self.file_action_blocker(false)
    }

    pub fn remove_blocker(&self) -> Option<&'static str> {
        self.file_action_blocker(true)
    }

    pub fn delete_file_blocker(&self) -> Option<&'static str> {
        self.discard_blocker().or_else(|| {
            let all_untracked = self.selected_change_indices().into_iter().all(|index| {
                matches!(
                    self.workspace.changes[index].kind,
                    ChangeKind::Untracked | ChangeKind::Ignored
                )
            });
            (!all_untracked).then_some("Select untracked or ignored files to delete")
        })
    }

    fn file_action_blocker(&self, remove: bool) -> Option<&'static str> {
        if self.busy() {
            Some("Wait for the current operation to finish")
        } else if self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .is_none()
        {
            Some("Open a repository first")
        } else if !self.view_is_current() {
            Some("Refresh the repository before discarding changes")
        } else if self.selected_change_indices().is_empty() {
            Some("Select changed files first")
        } else {
            for index in self.selected_change_indices() {
                let change = &self.workspace.changes[index];
                if remove && matches!(change.kind, ChangeKind::Untracked | ChangeKind::Ignored) {
                    return Some("Select tracked files to remove");
                }
                if change.kind == ChangeKind::Conflicted && !self.workspace.merging {
                    return Some("Resolve conflicts outside SannyGit");
                }
                if !remove && self.workspace.merging && change.original_path.is_some() {
                    return Some(
                        "Review both paths of a merge rename before restoring them with Git",
                    );
                }
                if !remove
                    && !self.workspace.merging
                    && !change.unstaged
                    && !matches!(change.kind, ChangeKind::Untracked | ChangeKind::Ignored)
                {
                    return Some("Only staged changes remain in a selected file; use Unstage separately before discarding");
                }
            }
            None
        }
    }

    pub fn open_discard(&mut self) {
        self.open_file_action(false);
    }

    pub fn open_remove(&mut self) {
        self.open_file_action(true);
    }

    pub fn open_delete_file(&mut self) {
        if self.delete_file_blocker().is_some() {
            return;
        }
        self.open_file_action(false);
    }

    fn open_file_action(&mut self, remove: bool) {
        if self.file_action_blocker(remove).is_some() {
            return;
        }
        let selected = self.selected_change_indices();
        let change = &self.workspace.changes[selected[0]];
        self.dialogs.discard_dialog = Some(Dialog {
            root: self.repository_list.repositories[self.repository_list.selected_repository]
                .path
                .clone(),
            path: change.path.clone(),
            action: if remove {
                backend::Action::Remove
            } else if self.workspace.merging
                && (change.staged || change.kind == ChangeKind::Conflicted)
            {
                backend::Action::RestoreHead
            } else if matches!(change.kind, ChangeKind::Untracked | ChangeKind::Ignored) {
                backend::Action::DeleteUntracked
            } else {
                backend::Action::Restore
            },
            prepared: None,
            paths: self
                .selected_change_indices()
                .iter()
                .map(|&i| self.workspace.changes[i].path.clone())
                .collect(),
            additional: Vec::new(),
            confirmed: false,
            running: false,
            error: None,
        });
        self.prepare_discard();
    }

    fn prepare_discard(&mut self) {
        if self.busy() {
            return;
        }
        let Some(dialog) = &mut self.dialogs.discard_dialog else {
            return;
        };
        dialog.prepared = None;
        dialog.additional.clear();
        dialog.confirmed = false;
        dialog.error = None;
        let root = dialog.root.clone();
        let path = dialog.path.clone();
        let merging = self.workspace.merging;
        let remove = dialog.action == backend::Action::Remove;
        let prepare = move |git: &GitContext, root: &PathBuf, path: &str| {
            if merging || remove {
                backend::prepare_action(git, root, path, remove, merging)
            } else {
                backend::prepare(git, root, path)
            }
        };
        if dialog.paths.len() > 1 {
            let paths = dialog.paths.clone();
            self.start_worker(move |git| WorkerResult::DiscardBatchPrepared {
                result: backend::prepare_many(
                    git,
                    std::path::Path::new(&root),
                    &paths,
                    remove,
                    merging,
                ),
                root,
                paths,
            });
            return;
        }
        if !self.start_worker(move |git| WorkerResult::DiscardPrepared {
            result: prepare(git, &PathBuf::from(&root), &path),
            root,
            path,
        }) {
            if let Some(dialog) = &mut self.dialogs.discard_dialog {
                dialog.error = self.workspace.error.clone();
            }
        }
    }

    pub fn confirm_discard(&mut self) {
        if !self.allows(super::Action::MutateCurrent) {
            return;
        }
        let Some(dialog) = &mut self.dialogs.discard_dialog else {
            return;
        };
        if !dialog.confirmed
            || dialog.running
            || dialog.prepared.is_none()
            || dialog.error.is_some()
        {
            return;
        }
        if !self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .is_some_and(|repo| crate::repository::same_path(&repo.path, &dialog.root))
        {
            return;
        }
        let Some(prepared) = dialog.prepared.clone() else {
            return;
        };
        if prepared.action != dialog.action || prepared.path != dialog.path {
            return;
        }
        let root = PathBuf::from(&dialog.root);
        let mut entries = vec![prepared.clone()];
        entries.extend(dialog.additional.clone());
        if dialog.paths.len() > 1
            && entries
                .iter()
                .map(|entry| &entry.path)
                .ne(dialog.paths.iter())
        {
            return;
        }
        dialog.running = true;
        dialog.error = None;
        let Some(launch) = self.begin_operation("Discard operation in progress…", false) else {
            return;
        };
        if !self.start_background_operation(move |git| WorkerResult::Operation {
            committed: false,
            kind: if prepared.action == backend::Action::Remove {
                OperationKind::FilesRemoved
            } else if entries.len() > 1 {
                OperationKind::FilesDiscarded
            } else {
                match prepared.action {
                    backend::Action::Restore => OperationKind::FileRestored,
                    backend::Action::DeleteUntracked => OperationKind::UntrackedDeleted,
                    backend::Action::RestoreHead => OperationKind::MergeChangesDiscarded,
                    backend::Action::Remove => OperationKind::FilesRemoved,
                }
            },
            outcome: backend::execute_many(git, &root, &entries),
            snapshot: git::load(git, &root),
        }) {
            self.finish_discard(false);
            self.finish_operation_launch(launch, false);
        }
    }

    pub(super) fn apply_discard_prepared(
        &mut self,
        root: String,
        path: String,
        result: Result<backend::Prepared, String>,
    ) {
        let Some(dialog) = self.dialogs.discard_dialog.as_mut().filter(|dialog| {
            crate::repository::same_path(&dialog.root, &root) && dialog.path == path
        }) else {
            return;
        };
        match result {
            Ok(prepared) if prepared.action == dialog.action => dialog.prepared = Some(prepared),
            Ok(_) => dialog.error = Some("The file's tracking state changed. Cancel and reopen Discard to review the correct action.".into()),
            Err(error) => dialog.error = Some(error),
        }
    }

    pub(super) fn apply_discard_batch(
        &mut self,
        root: String,
        paths: Vec<String>,
        result: Result<Vec<backend::Prepared>, String>,
    ) {
        let Some(dialog) = self.dialogs.discard_dialog.as_mut().filter(|dialog| {
            crate::repository::same_path(&dialog.root, &root) && dialog.paths == paths
        }) else {
            return;
        };
        match result {
            Ok(mut entries)
                if entries.iter().map(|entry| &entry.path).eq(paths.iter())
                    && !entries.is_empty() =>
            {
                let first = entries.remove(0);
                if first.action != dialog.action {
                    dialog.error =
                        Some("Tracking state changed. Cancel and reopen Discard.".into());
                    return;
                }
                dialog.prepared = Some(first);
                dialog.additional = entries;
            }
            Ok(_) => {
                dialog.error = Some("Selected files changed. Cancel and reopen Discard.".into())
            }
            Err(error) => dialog.error = Some(error),
        }
    }

    pub(super) fn finish_discard(&mut self, succeeded: bool) {
        if succeeded {
            self.dialogs.discard_dialog = None;
        } else if let Some(dialog) = &mut self.dialogs.discard_dialog {
            dialog.running = false;
            dialog.prepared = None;
            dialog.additional.clear();
            dialog.confirmed = false;
            dialog.error = self.workspace.error.clone();
        }
    }
}

#[cfg(test)]
mod tests;
