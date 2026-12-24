use std::path::PathBuf;

use crate::{app::SannyGitApp, git};

impl SannyGitApp {
    pub(crate) fn is_cloning_status(&self) -> bool {
        if self.manager.clone_progress.is_some() {
            return true;
        }
        let Some(selected) = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
        else {
            return self.manager.pending_clone_path.is_some();
        };
        self.pending_clone_paths()
            .iter()
            .any(|path| crate::repository::same_path(&selected.path, path))
    }

    pub(crate) fn pending_clone_paths(&self) -> Vec<String> {
        let mut paths = Vec::new();
        if let Some(path) = &self.manager.pending_clone_path {
            paths.push(path.clone());
        }
        for path in &self.manager.external_pending_clones {
            if !paths
                .iter()
                .any(|existing| crate::repository::same_path(existing, path))
            {
                paths.push(path.clone());
            }
        }
        paths
    }

    pub(super) fn add_pending_clone(&mut self, path: String) {
        self.manager.pending_clone_previous_selection =
            Some(self.repository_list.selected_repository);
        if let Some(previous_path) = self.current_repo_path().map(str::to_owned) {
            self.publish_inactive_repository_status(&previous_path);
            self.remember_commit_draft();
        }
        self.tracking.detach_repository();
        let existing = self
            .repository_list
            .repositories
            .iter()
            .position(|repository| crate::repository::same_path(&repository.path, &path));
        let index = existing.unwrap_or_else(|| {
            let name = PathBuf::from(&path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.clone());
            self.repository_list
                .repositories
                .push(crate::models::Repository {
                    name,
                    path: path.clone(),
                });
            self.repository_list.repositories.len() - 1
        });
        self.manager.pending_clone_added_repository = existing.is_none();
        self.manager.pending_clone_path = Some(path.clone());
        self.repository_list.selected_repository = index;
        self.manager.highlighted_repository = Some(path);
        self.clear_workspace_for_pending_clone();
    }

    fn clear_workspace_for_pending_clone(&mut self) {
        let dialog = self.manager.dialog;
        self.workspace.commit.amend = false;
        self.workspace.commit.amend_head = None;
        self.workspace.commit.amend_draft = None;
        self.workspace.commit.message.clear();
        self.workspace.commit.merge_default_message = None;
        self.repository_list.open_dialog = false;
        self.close_tag_log();
        self.invalidate_view_reads();
        self.workspace.working_tree.invalidate();
        self.workspace.working_tree.refs_token = None;
        self.workspace.history.auxiliary_branch = None;
        self.workspace.selection.active = usize::MAX;
        self.diff_closed = false;
        self.workspace.selection.paths.clear();
        self.workspace.selection.anchor = None;
        self.branches.current_branch.clear();
        self.branches.head_commit.clear();
        self.workspace.changes.clear();
        self.workspace.submodule_changes = Default::default();
        self.reset_for_repository_change();
        self.manager.dialog = dialog;
        self.workspace.history.history_loading = false;
        self.workspace.history.history_pending = false;
        self.workspace.history.history_error = None;
        self.branches.current = false;
        self.branches.worker = None;
        self.branches.loading = false;
        self.branches.pending = false;
        self.branches.error = None;
        self.workspace.loaded_diff = None;
        self.workspace.diff_preview = None;
        self.workspace.clear_diff_selection();
        self.set_view_current(false);
        self.workspace.merging = false;
        self.workspace.sequencing = git::Sequencing::None;
        self.workspace.bisect = None;
        self.rebase_progress = None;
        self.history_search.clear();
        self.workspace.bisect_message = None;
        self.workspace.error = None;
    }

    pub(in crate::app) fn restore_pending_clone_selection(&mut self) {
        let Some(previous_selection) = self.manager.pending_clone_previous_selection else {
            return;
        };
        self.repository_list.selected_repository =
            if previous_selection < self.repository_list.repositories.len() {
                previous_selection
            } else {
                usize::MAX
            };
        self.manager.highlighted_repository = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .map(|repository| repository.path.clone());
        self.load_commit_draft();
    }

    pub(in crate::app) fn finish_pending_clone(&mut self, keep_repository: bool) {
        let mut restore_workspace = false;
        if !keep_repository {
            if self.manager.pending_clone_added_repository {
                if let Some(path) = self.manager.pending_clone_path.as_deref() {
                    if let Some(index) = self
                        .repository_list
                        .repositories
                        .iter()
                        .position(|repository| crate::repository::same_path(&repository.path, path))
                    {
                        self.repository_list.repositories.remove(index);
                    }
                }
            }
            self.restore_pending_clone_selection();
            restore_workspace = self.current_repo_path().is_some();
        }
        self.manager.pending_clone_path = None;
        self.manager.pending_clone_previous_selection = None;
        self.manager.pending_clone_added_repository = false;
        if restore_workspace {
            self.reconcile_working_tree();
            self.refresh_submodule_files();
        }
    }
}
