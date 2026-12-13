use super::{SannyGitApp, WorkerResult};
use crate::app::operation::OperationKind;
use crate::{git, stash as backend};
use std::path::PathBuf;

#[derive(Clone, Copy)]
pub enum Action {
    Save,
    Apply,
    Pop,
    Drop,
    Rename,
}

pub struct Dialog {
    pub managing: bool,
    pub path: String,
    pub entries: Vec<backend::Entry>,
    pub selected: Option<usize>,
    pub entries_current: bool,
    pub reload_pending: bool,
    pub focus_rename: bool,
    pub message: String,
    pub rename_message: String,
    pub paths: Vec<String>,
    pub include_untracked: bool,
    pub restore_index: bool,
    pub confirm_drop: bool,
    pub entry_files: Option<Vec<String>>,
    pub error: Option<String>,
    pub status: String,
}

impl Dialog {
    pub fn invalidate_entry_files(&mut self) {
        self.entry_files = None;
        self.confirm_drop = false;
    }

    pub fn selected_entry(&self) -> Option<&backend::Entry> {
        self.selected.and_then(|index| self.entries.get(index))
    }
}

pub enum ResultMessage {
    List(Result<Vec<backend::Entry>, String>),
    EntryFiles {
        entry: backend::Entry,
        result: Result<Vec<String>, String>,
    },
}

impl SannyGitApp {
    pub fn stash_allowed(&self) -> bool {
        self.allows(super::Action::MutateOpen)
    }

    pub fn open_stashes(&mut self) {
        self.open_stash_dialog(true);
    }

    pub fn open_save_stash(&mut self) {
        self.open_stash_dialog(false);
    }

    pub fn can_apply_stash(&self) -> bool {
        self.stash_allowed() && (!self.branches.current || !self.branches.stashes.is_empty())
    }

    pub fn can_manage_selected_stash(&self) -> bool {
        self.stash_allowed()
            && self
                .branches
                .selected_stash
                .is_some_and(|index| index < self.branches.stashes.len())
    }

    pub fn open_apply_stash(&mut self) {
        if !self.can_apply_stash() {
            return;
        }
        if let Some(index) = self
            .branches
            .selected_stash
            .filter(|&index| index < self.branches.stashes.len())
        {
            self.open_stash_entry(index, false);
        } else {
            self.open_stashes();
        }
    }

    pub fn open_rename_stash(&mut self) {
        if !self.can_manage_selected_stash() {
            return;
        }
        if let Some(index) = self.branches.selected_stash {
            self.open_stash_entry(index, true);
        }
    }

    pub fn open_drop_stash(&mut self) {
        if !self.can_manage_selected_stash() {
            return;
        }
        if let Some(index) = self.branches.selected_stash {
            self.open_stash_entry(index, false);
        }
    }

    pub fn open_stash_entry(&mut self, index: usize, focus_rename: bool) {
        if !self.stash_allowed() {
            return;
        }
        let Some(entry) = self.branches.stashes.get(index).cloned() else {
            self.open_stashes();
            return;
        };
        let entries_current = self.branches.current;
        self.dialogs.stash_dialog = Some(Dialog {
            managing: true,
            path: self.repository_list.repositories[self.repository_list.selected_repository]
                .path
                .clone(),
            entries: self.branches.stashes.clone(),
            selected: Some(index),
            entries_current,
            reload_pending: !entries_current,
            focus_rename,
            message: String::new(),
            rename_message: entry.message,
            paths: Vec::new(),
            include_untracked: false,
            restore_index: true,
            confirm_drop: false,
            entry_files: None,
            error: None,
            status: if entries_current {
                "Loading files…"
            } else {
                "Loading stashes…"
            }
            .into(),
        });
        if entries_current {
            self.load_selected_stash_files();
        } else {
            self.load_pending_stashes();
        }
    }

    pub fn stash_selection_allowed(&self) -> bool {
        let selected = self.selected_change_indices();
        self.stash_allowed()
            && !selected.is_empty()
            && selected.iter().all(|&index| {
                self.workspace.changes[index].kind != crate::models::ChangeKind::Conflicted
            })
    }

    pub fn open_stash_selection(&mut self) {
        if !self.stash_selection_allowed() {
            return;
        }
        let selected = self.selected_change_indices();
        let paths: Vec<_> = selected
            .iter()
            .map(|&index| self.workspace.changes[index].path.clone())
            .collect();
        let include_untracked = selected.iter().any(|&index| {
            matches!(
                self.workspace.changes[index].kind,
                crate::models::ChangeKind::Untracked | crate::models::ChangeKind::Ignored
            )
        });
        self.open_stash_dialog(false);
        if let Some(dialog) = &mut self.dialogs.stash_dialog {
            dialog.paths = paths;
            dialog.include_untracked = include_untracked;
        }
    }

    fn open_stash_dialog(&mut self, managing: bool) {
        if !self.stash_allowed() {
            return;
        }
        self.dialogs.stash_dialog = Some(Dialog {
            managing,
            path: self.repository_list.repositories[self.repository_list.selected_repository]
                .path
                .clone(),
            entries: Vec::new(),
            selected: None,
            entries_current: false,
            reload_pending: managing,
            focus_rename: false,
            message: String::new(),
            rename_message: String::new(),
            paths: Vec::new(),
            include_untracked: false,
            restore_index: true,
            confirm_drop: false,
            entry_files: None,
            error: None,
            status: if managing { "Loading stashes…" } else { "" }.into(),
        });
        self.load_pending_stashes();
    }

    pub fn reload_stashes(&mut self) {
        if self.busy() {
            return;
        }
        if let Some(dialog) = &mut self.dialogs.stash_dialog {
            dialog.entries_current = false;
            dialog.reload_pending = true;
            dialog.error = None;
            dialog.status = "Loading stashes…".into();
            dialog.invalidate_entry_files();
        }
        self.load_pending_stashes();
    }

    pub(super) fn load_pending_stashes(&mut self) {
        if self.busy() {
            return;
        }
        let Some(dialog) = &mut self.dialogs.stash_dialog else {
            return;
        };
        if !dialog.reload_pending {
            return;
        }
        dialog.reload_pending = false;
        let path = dialog.path.clone();
        if !self.start_worker(move |git| WorkerResult::Stash {
            result: Box::new(ResultMessage::List(backend::list(
                git,
                &PathBuf::from(&path),
            ))),
            path,
        }) {
            if let Some(dialog) = &mut self.dialogs.stash_dialog {
                dialog.error = self.workspace.error.clone();
            }
        }
    }

    pub fn load_selected_stash_files(&mut self) {
        if !self.stash_allowed() {
            return;
        }
        let Some(dialog) = &mut self.dialogs.stash_dialog else {
            return;
        };
        let Some(entry) = dialog
            .selected_entry()
            .filter(|_| dialog.entries_current)
            .cloned()
        else {
            return;
        };
        let path = dialog.path.clone();
        dialog.invalidate_entry_files();
        dialog.error = None;
        dialog.status = "Loading files…".into();
        self.start_worker(move |git| {
            let root = PathBuf::from(&path);
            let result = backend::entry_paths(git, &root, &entry);
            WorkerResult::Stash {
                path,
                result: Box::new(ResultMessage::EntryFiles { entry, result }),
            }
        });
    }

    pub fn run_stash(&mut self, action: Action) {
        if !self.stash_allowed() {
            return;
        }
        let Some(dialog) = &mut self.dialogs.stash_dialog else {
            return;
        };
        let entry_ready = dialog.entries_current
            && dialog.selected_entry().is_some()
            && dialog.entry_files.is_some();
        match action {
            Action::Save if dialog.managing => return,
            Action::Apply | Action::Pop | Action::Drop if !entry_ready => return,
            Action::Drop if !dialog.confirm_drop => return,
            Action::Rename
                if !entry_ready
                    || dialog.rename_message.trim().is_empty()
                    || dialog
                        .selected_entry()
                        .is_some_and(|entry| entry.message == dialog.rename_message) =>
            {
                return;
            }
            _ => {}
        }
        let root = PathBuf::from(&dialog.path);
        let include_untracked = dialog.include_untracked;
        let paths = dialog.paths.clone();
        let entries = dialog.entries.clone();
        let selected = dialog.selected.unwrap_or(usize::MAX);
        let message = dialog.message.clone();
        let rename_message = dialog.rename_message.clone();
        let restore_index = dialog.restore_index;
        dialog.error = None;
        dialog.status = "Stash operation in progress…".into();
        dialog.invalidate_entry_files();
        dialog.entries_current = false;
        let Some(launch) = self.begin_operation("Stash operation in progress…", false) else {
            return;
        };
        let started = self.start_background_operation(move |git| {
            let (outcome, success) = match action {
                Action::Save => (
                    backend::preview_save_paths(git, &root, include_untracked, &paths)
                        .and_then(|preview| backend::save(git, &root, &message, &preview)),
                    OperationKind::StashSaved,
                ),
                Action::Apply => (
                    backend::apply(git, &root, &entries, selected, restore_index, false),
                    OperationKind::StashApplied,
                ),
                Action::Pop => (
                    backend::apply(git, &root, &entries, selected, restore_index, true),
                    OperationKind::StashPopped,
                ),
                Action::Drop => (
                    backend::drop_entry(git, &root, &entries, selected),
                    OperationKind::StashDropped,
                ),
                Action::Rename => (
                    backend::rename_entry(git, &root, &entries, selected, &rename_message),
                    OperationKind::StashRenamed,
                ),
            };
            WorkerResult::Operation {
                committed: false,
                kind: success,
                outcome,
                snapshot: git::load(git, &root),
            }
        });
        self.finish_operation_launch(launch, started);
    }

    pub(super) fn apply_stash_result(&mut self, path: String, result: ResultMessage) {
        if let ResultMessage::List(Ok(entries)) = &result {
            if self
                .repository_list
                .repositories
                .get(self.repository_list.selected_repository)
                .is_some_and(|repo| crate::repository::same_path(&repo.path, &path))
            {
                self.branches.sync_stashes(entries.clone());
            }
        }
        let mut load_files = false;
        let Some(dialog) = self
            .dialogs
            .stash_dialog
            .as_mut()
            .filter(|dialog| crate::repository::same_path(&dialog.path, &path))
        else {
            return;
        };
        match result {
            ResultMessage::List(result) => match result {
                Ok(entries) => {
                    let selected = dialog.selected_entry().cloned();
                    dialog.entries = entries;
                    dialog.selected = selected
                        .and_then(|entry| dialog.entries.iter().position(|item| *item == entry));
                    let message = dialog.selected_entry().map(|entry| entry.message.clone());
                    if let Some(message) = message {
                        dialog.rename_message = message;
                    }
                    dialog.entries_current = true;
                    load_files = dialog.selected.is_some();
                    dialog.status = crate::i18n::tr_args(
                        "%{count} stashes. Apply retains the entry; Pop removes it only after a successful apply.",
                        &[("count", &dialog.entries.len().to_string())],
                    );
                }
                Err(error) => {
                    dialog.entries_current = false;
                    dialog.error = Some(error);
                }
            },
            ResultMessage::EntryFiles { entry, result }
                if dialog.selected_entry() == Some(&entry) =>
            {
                match result {
                    Ok(paths) => {
                        dialog.entry_files = Some(paths);
                        dialog.status.clear();
                    }
                    Err(error) => dialog.error = Some(error),
                }
            }
            ResultMessage::EntryFiles { .. } => {}
        }
        if load_files {
            self.load_selected_stash_files();
        }
    }
}

#[cfg(test)]
mod tests;
