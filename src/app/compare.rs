use super::{SannyGitApp, WorkerResult};
use crate::{history as backend, models::DiffPreview};
use std::path::PathBuf;

impl SannyGitApp {
    pub fn open_file_log(&mut self, file: String) {
        if self.blocks_reads()
            || self
                .repository_list
                .repositories
                .get(self.repository_list.selected_repository)
                .is_none()
            || file.is_empty()
        {
            return;
        }
        let tag = format!("file:{file}");
        if self
            .workspace
            .tag_log
            .as_ref()
            .and_then(|view| view.tag.as_ref())
            == Some(&tag)
        {
            self.with_history_window(|app| {
                if let Some(hash) = app
                    .workspace
                    .history
                    .commits
                    .first()
                    .map(|c| c.hash.clone())
                {
                    app.select_commit(hash);
                }
            });
            return;
        }
        self.close_tag_log();
        self.workspace.history.commit_details_open = false;
        self.workspace.tag_log = Some(super::history::View {
            tag: Some(tag),
            commit_details_open: true,
            ..Default::default()
        });
        self.with_history_window(|app| app.queue_history_reload());
    }

    pub fn set_comparison_commit(&mut self, commit: String) {
        if crate::branches::is_commit_id(&commit) {
            self.workspace.history.comparison_commit = Some(commit);
            self.workspace.status = "Comparison commit set".into();
        }
    }

    pub fn clear_commit_comparison(&mut self) {
        self.workspace.history.comparison_commit = None;
        if self.workspace.history.comparing_with.take().is_some() {
            self.workspace.history.automatic_preview = false;
            self.workspace.history.commit_preview = None;
            self.workspace.history.commit_preview_error = None;
            self.workspace.history.commit_preview_generation = self
                .workspace
                .history
                .commit_preview_generation
                .wrapping_add(1);
            if self.workspace.history.commit_details_open {
                self.load_commit_preview();
            }
        }
    }

    pub fn compare_selected_with_head(&mut self) {
        let Some(to) = self.workspace.history.selected_commit.clone() else {
            return;
        };
        let from = self.branches.head_commit.clone();
        if from.is_empty() || to.eq_ignore_ascii_case(&from) {
            return;
        }
        self.start_commit_compare(from, to);
    }

    pub fn compare_selected_with_marker(&mut self) {
        let Some(from) = self.workspace.history.comparison_commit.clone() else {
            return;
        };
        let Some(to) = self.workspace.history.selected_commit.clone() else {
            return;
        };
        if to.eq_ignore_ascii_case(&from) {
            return;
        }
        self.start_commit_compare(from, to);
    }

    pub(super) fn start_commit_compare(&mut self, from: String, to: String) {
        self.workspace.history.automatic_preview = false;
        self.workspace.history.commit_preview_worker = None;
        self.workspace.history.commit_preview = None;
        self.workspace.history.commit_preview_error = None;
        self.workspace.history.commit_files = None;
        self.workspace.history.selected_commit_file = None;
        self.workspace.history.loaded_commit = None;
        self.workspace.history.loaded_commit_file = None;
        self.workspace.history.comparing_with = Some(from.clone());
        self.workspace.history.selected_commit = Some(to.clone());
        self.workspace.history.commit_details_open = true;
        self.workspace.history.commit_preview_generation = self
            .workspace
            .history
            .commit_preview_generation
            .wrapping_add(1);
        let Some(repository) = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
        else {
            return;
        };
        let path = repository.path.clone();
        let root = PathBuf::from(&path);
        let generation = self.workspace.history.commit_preview_generation;
        let from_for_diff = from.clone();
        let to_for_diff = to.clone();
        match self.spawn_reader(None, move |git| {
            let patch = backend::compare_commits(git, &root, &from_for_diff, &to_for_diff)
                .map(|text| DiffPreview::new(&text));
            WorkerResult::CommitCompare {
                path,
                from,
                to,
                generation,
                result: patch,
            }
        }) {
            Ok(receiver) => self.workspace.history.commit_preview_worker = Some(receiver),
            Err(error) => self.workspace.history.commit_preview_error = Some(error),
        }
    }

    pub(super) fn apply_commit_compare(
        &mut self,
        path: String,
        from: String,
        to: String,
        generation: u64,
        result: Result<DiffPreview, String>,
    ) {
        if !self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .is_some_and(|repo| crate::repository::same_path(&repo.path, &path))
            || self.workspace.history.commit_preview_generation != generation
            || self.workspace.history.comparing_with.as_deref() != Some(from.as_str())
            || self.workspace.history.selected_commit.as_deref() != Some(to.as_str())
        {
            return;
        }
        match result {
            Ok(preview) => {
                self.workspace.history.commit_preview = Some(preview);
                self.workspace.history.commit_preview_error = None;
            }
            Err(error) => self.workspace.history.commit_preview_error = Some(error),
        }
    }

    pub fn query_open_file_path(&self) -> Option<PathBuf> {
        if self.blocks_reads() {
            return None;
        }
        let repository = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)?;
        let index = self.active_selected_change_index()?;
        let change = self.workspace.changes.get(index)?;
        (change.kind != crate::models::ChangeKind::Deleted)
            .then(|| PathBuf::from(&repository.path).join(&change.path))
    }

    pub fn can_query_open(&self) -> bool {
        self.query_open_file_path().is_some()
    }

    pub fn open_selected_query_file(&mut self) {
        if let Some(path) = self.query_open_file_path() {
            self.run_repository_job(super::RepositoryJob::OpenFile(path));
        }
    }

    pub fn can_show_changes(&self) -> bool {
        if self.blocks_reads() {
            return false;
        }
        if self.active_selected_change_index().is_some()
            || self.workspace.submodule_changes.selected.is_some()
        {
            return true;
        }
        self.repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .is_some()
            && self
                .selected_history_commit()
                .is_some_and(|commit| !commit.hash.is_empty())
    }

    pub(crate) fn show_change(
        &mut self,
        index: usize,
        visible: &[usize],
        context: &eframe::egui::Context,
    ) {
        if self.blocks_reads() || self.workspace.changes.get(index).is_none() {
            return;
        }
        self.select_change(index, false, false, visible);
        self.reload_selected_diff();
        self.open_changes_editor(context, index);
    }

    pub fn show_selected_changes(&mut self, context: &eframe::egui::Context) {
        if self.blocks_reads() {
            return;
        }
        if let Some(index) = self.active_selected_change_index() {
            let visible = self.visible_change_indices();
            self.show_change(index, &visible, context);
            return;
        }
        if let Some((key, scope)) = self.workspace.submodule_changes.selected.clone() {
            if let Some(index) = self
                .workspace
                .submodule_changes
                .entries
                .iter()
                .position(|entry| entry.key == key)
            {
                self.show_submodule_changes(index, scope, context);
                return;
            }
        }
        if let Some(hash) = self
            .selected_history_commit()
            .map(|commit| commit.hash.clone())
            .filter(|hash| !hash.is_empty())
        {
            if self.open_commit_history(&hash) {
                crate::ui::focus_history(context);
            }
        }
    }

    pub fn open_query_log(&mut self, context: &eframe::egui::Context) {
        if !self.allows(super::Action::Refresh) {
            return;
        }
        if let Some(index) = self.active_selected_change_index() {
            let path = self.workspace.changes[index].path.clone();
            self.open_file_log(path);
            crate::ui::focus_history(context);
            return;
        }
        if self.branches.selected_ref_group.is_none()
            && self.branches.selected_stash.is_none()
            && !self.branches.selected_stashes_group
            && self
                .branches
                .entries
                .iter()
                .any(|entry| entry.full_name == self.branches.selected_branch)
        {
            let full_name = self.branches.selected_branch.clone();
            self.open_ref_log(full_name);
            crate::ui::focus_history(context);
            return;
        }
        if let Some(hash) = self
            .selected_history_commit()
            .map(|commit| commit.hash.clone())
            .filter(|hash| !hash.is_empty())
        {
            if self.open_commit_history(&hash) {
                crate::ui::focus_history(context);
                return;
            }
        }
        self.open_repository_log(context);
    }

    pub fn open_repository_log(&mut self, context: &eframe::egui::Context) {
        if !self.allows(super::Action::Refresh) {
            return;
        }
        if !self.workspace.history.commits.is_empty()
            || self.branches.entries.iter().any(|entry| entry.current)
        {
            self.open_current_branch_log();
            if self.workspace.tag_log.is_none() && !self.workspace.history.commits.is_empty() {
                self.workspace.history.commit_details_open = true;
            }
            crate::ui::focus_history(context);
        } else {
            self.close_tag_log();
            self.reload_history();
        }
    }

    pub fn can_open_in_file_manager(&self) -> bool {
        self.allows(super::Action::Refresh)
    }

    pub fn open_selected_in_file_manager(&mut self) {
        if let Some(dir) = self.tools_terminal_directory() {
            self.run_repository_job(super::RepositoryJob::Reveal(dir));
        }
    }

    pub fn tools_reveal_file_path(&self) -> Option<PathBuf> {
        if !self.allows(super::Action::Refresh) {
            return None;
        }
        let repository = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)?;
        let index = self.active_selected_change_index()?;
        let change = self.workspace.changes.get(index)?;
        Some(PathBuf::from(&repository.path).join(&change.path))
    }

    pub fn can_reveal_in_file_manager(&self) -> bool {
        self.tools_reveal_file_path().is_some()
    }

    pub fn reveal_selected_in_file_manager(&mut self) {
        if let Some(path) = self.tools_reveal_file_path() {
            self.run_repository_job(super::RepositoryJob::RevealFile(path));
        }
    }

    pub fn can_open_in_terminal(&self) -> bool {
        self.allows(super::Action::Refresh)
    }

    pub fn tools_terminal_directory(&self) -> Option<String> {
        if !self.can_open_in_terminal() {
            return None;
        }
        let repository = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)?;
        if let Some(index) = self.active_selected_change_index() {
            if let Some(change) = self.workspace.changes.get(index) {
                let candidate = PathBuf::from(&repository.path)
                    .join(&change.path)
                    .parent()
                    .map(std::path::Path::to_path_buf);
                if let Some(dir) = candidate.filter(|dir| dir.is_dir()) {
                    return Some(dir.to_string_lossy().into_owned());
                }
            }
        }
        Some(repository.path.clone())
    }

    pub fn open_selected_in_terminal(&mut self) {
        if let Some(dir) = self.tools_terminal_directory() {
            self.run_repository_job(super::RepositoryJob::OpenInTerminal(dir));
        }
    }

    pub fn open_selected_in_vscode(&mut self) {
        if let Some(dir) = self.tools_terminal_directory() {
            self.run_repository_job(super::RepositoryJob::OpenInVsCode(dir));
        }
    }

    pub fn tools_edit_file_path(&self) -> Option<PathBuf> {
        if self.busy() {
            return None;
        }
        self.query_open_file_path()
    }

    pub fn can_tools_edit(&self) -> bool {
        self.tools_edit_file_path().is_some()
    }

    pub fn edit_selected_tool_file(&mut self) {
        if let Some(path) = self.tools_edit_file_path() {
            self.run_repository_job(super::RepositoryJob::EditFile(path));
        }
    }
}

#[cfg(test)]
mod tests;
