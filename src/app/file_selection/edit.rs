use super::super::{ChangeFilter, SannyGitApp};
use crate::models::{ChangeFile, ChangeKind};
use std::path::Path;

pub(crate) fn changes_filter_id() -> eframe::egui::Id {
    eframe::egui::Id::unique("changes.filter")
}

impl SannyGitApp {
    pub(crate) fn index_file_matches_filter(
        &self,
        path: &str,
        flags: crate::git::index_files::IndexFlags,
        needle: &str,
    ) -> bool {
        let prefs = &self.settings.preferences;
        prefs.changes_scope == crate::preferences::ChangesScope::All
            && self.workspace.change_filter == ChangeFilter::All
            && prefs.shows_index_entry(flags)
            && (prefs.show_subdirectory_files || !path.contains(['/', '\\']))
            && (needle.is_empty() || path.to_lowercase().contains(needle))
    }

    pub fn change_matches_filter(&self, change: &ChangeFile) -> bool {
        self.change_matches_display_path(change, &change.path)
    }

    pub(crate) fn change_matches_display_path(
        &self,
        change: &ChangeFile,
        display_path: &str,
    ) -> bool {
        if !self.settings.preferences.show_subdirectory_files && display_path.contains(['/', '\\'])
        {
            return false;
        }
        if !self.settings.preferences.show_unversioned_files && change.kind == ChangeKind::Untracked
        {
            return false;
        }
        let kind_ok = match self.workspace.change_filter {
            ChangeFilter::All => true,
            ChangeFilter::Modified => change.kind == ChangeKind::Modified,
            ChangeFilter::Added => change.kind == ChangeKind::Added,
            ChangeFilter::Deleted => change.kind == ChangeKind::Deleted,
            ChangeFilter::Conflicted => change.kind == ChangeKind::Conflicted,
        };
        if !kind_ok {
            return false;
        }
        let scope_ok = match self.settings.preferences.changes_scope {
            crate::preferences::ChangesScope::All => true,
            crate::preferences::ChangesScope::Staged => change.staged,
            crate::preferences::ChangesScope::Unstaged => change.unstaged,
        };
        if !scope_ok {
            return false;
        }
        let needle = self.workspace.file_filter.trim().to_lowercase();
        if needle.is_empty() {
            return true;
        }
        display_path.to_lowercase().contains(&needle)
            || change
                .original_path
                .as_deref()
                .is_some_and(|path| path.to_lowercase().contains(&needle))
    }

    pub fn visible_change_indices(&self) -> Vec<usize> {
        self.workspace
            .changes
            .iter()
            .enumerate()
            .filter(|(_, change)| self.change_matches_filter(change))
            .map(|(index, _)| index)
            .collect()
    }

    pub fn sync_visible_change_selection(&mut self) {
        if self.workspace.submodule_changes.selected.is_some() {
            self.sync_submodule_file_selection();
            return;
        }
        let previous = self.workspace.selection.active;
        let visible: Vec<String> = self
            .workspace
            .changes
            .iter()
            .filter(|change| self.change_matches_filter(change))
            .map(|change| change.path.clone())
            .collect();
        let active_ok = self
            .workspace
            .changes
            .get(self.workspace.selection.active)
            .is_some_and(|change| visible.iter().any(|path| path == &change.path));
        self.workspace
            .selection
            .paths
            .retain(|path| visible.iter().any(|item| item == path));
        if !active_ok {
            self.workspace.selection.active = self
                .workspace
                .changes
                .iter()
                .position(|change| {
                    visible.iter().any(|path| path == &change.path)
                        && (self.workspace.selection.paths.is_empty()
                            || self.workspace.selection.paths.contains(&change.path))
                })
                .unwrap_or(usize::MAX);
        }
        self.workspace.selection.anchor = None;
        if self.workspace.selection.active != previous {
            self.workspace.selection.scope = Default::default();
            self.workspace.clear_diff_selection();
        }
    }

    pub fn visible_committable_change_indices(&self) -> Vec<usize> {
        self.visible_change_indices()
            .into_iter()
            .filter(|&index| {
                !matches!(
                    self.workspace.changes[index].kind,
                    ChangeKind::Conflicted | ChangeKind::Ignored
                )
            })
            .collect()
    }

    pub fn active_selected_change_index(&self) -> Option<usize> {
        let active = self.workspace.selection.active;
        if self.workspace.changes.get(active).is_some_and(|change| {
            self.change_is_selected(active) && self.change_matches_filter(change)
        }) {
            return Some(active);
        }
        self.selected_change_indices()
            .into_iter()
            .find(|&index| self.change_matches_filter(&self.workspace.changes[index]))
    }

    pub fn can_select_directory(&self) -> bool {
        self.active_selected_change_index()
            .and_then(|index| self.workspace.changes.get(index))
            .is_some_and(|change| {
                Path::new(&change.path)
                    .parent()
                    .is_some_and(|folder| !folder.as_os_str().is_empty())
            })
    }

    pub fn select_committable_files(&mut self) {
        let committable = self.visible_committable_change_indices();
        if committable.is_empty() {
            return;
        }
        self.clear_submodule_file_selection();
        let previous = self.workspace.selection.active;
        let active = if committable.contains(&previous) {
            previous
        } else {
            committable[0]
        };
        self.workspace.selection.active = active;
        self.workspace.selection.anchor = self
            .workspace
            .changes
            .get(active)
            .map(|change| change.path.clone());
        self.workspace.selection.paths = committable
            .iter()
            .map(|&index| self.workspace.changes[index].path.clone())
            .collect();
        if self.workspace.selection.active != previous {
            self.tasks.explicit_diff_pending = true;
            self.workspace.clear_diff_selection();
        }
    }

    pub fn select_directory_for(&mut self, index: usize, visible: &[usize]) {
        let Some(change) = self.workspace.changes.get(index) else {
            return;
        };
        let Some(dir) = Path::new(&change.path)
            .parent()
            .filter(|folder| !folder.as_os_str().is_empty())
            .map(Path::to_path_buf)
        else {
            return;
        };
        let anchor = change.path.clone();
        self.clear_submodule_file_selection();
        let previous = self.workspace.selection.active;
        self.workspace.selection.active = index;
        self.workspace.selection.anchor = Some(anchor);
        self.workspace.selection.paths = visible
            .iter()
            .map(|&item| &self.workspace.changes[item].path)
            .filter(|path| Path::new(path).starts_with(&dir))
            .cloned()
            .collect();
        if self.workspace.selection.active != previous {
            self.tasks.explicit_diff_pending = true;
            self.workspace.clear_diff_selection();
        }
    }

    pub fn select_repository_root_in(&mut self, anchor_index: Option<usize>, visible: &[usize]) {
        if visible.is_empty() {
            return;
        }
        self.clear_submodule_file_selection();
        let previous = self.workspace.selection.active;
        let active = anchor_index
            .filter(|index| visible.contains(index))
            .unwrap_or(visible[0]);
        self.workspace.selection.active = active;
        self.workspace.selection.anchor = self
            .workspace
            .changes
            .get(active)
            .map(|change| change.path.clone());
        self.workspace.selection.paths = visible
            .iter()
            .map(|&index| self.workspace.changes[index].path.clone())
            .collect();
        if self.workspace.selection.active != previous {
            self.tasks.explicit_diff_pending = true;
            self.workspace.clear_diff_selection();
        }
    }

    pub fn selected_change_names_text(&self) -> Option<String> {
        let selected = self.selected_change_indices();
        if selected.is_empty() {
            return None;
        }
        Some(
            selected
                .iter()
                .map(|&index| {
                    let path = &self.workspace.changes[index].path;
                    path.rsplit(['/', '\\']).next().unwrap_or(path).to_owned()
                })
                .collect::<Vec<_>>()
                .join("\n"),
        )
    }

    pub fn selected_change_paths_text(&self) -> Option<String> {
        let selected = self.selected_change_indices();
        if selected.is_empty() {
            return None;
        }
        let repository = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)?;
        Some(
            selected
                .iter()
                .map(|&index| {
                    Path::new(&repository.path)
                        .join(&self.workspace.changes[index].path)
                        .to_string_lossy()
                        .into_owned()
                })
                .collect::<Vec<_>>()
                .join("\n"),
        )
    }

    pub fn selected_change_relative_paths_text(&self) -> Option<String> {
        let selected = self.selected_change_indices();
        if selected.is_empty() {
            return None;
        }
        Some(
            selected
                .iter()
                .map(|&index| self.workspace.changes[index].path.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
        )
    }

    pub fn selected_history_commit(&self) -> Option<&crate::models::Commit> {
        let view = if self.history_window().commit_details_open {
            self.history_window()
        } else {
            &self.workspace.history
        };
        let hash = view.selected_commit.as_deref()?;
        view.commits.iter().find(|commit| commit.hash == hash)
    }

    fn step_change_target(&self, visible: &[usize], delta: isize) -> Option<usize> {
        if visible.is_empty() || delta == 0 {
            return None;
        }
        let position = visible
            .iter()
            .position(|&index| index == self.workspace.selection.active);
        let next = if delta < 0 {
            match position {
                Some(0) => return None,
                Some(index) => index - 1,
                None => visible.len() - 1,
            }
        } else {
            match position {
                Some(index) if index + 1 >= visible.len() => return None,
                Some(index) => index + 1,
                None => 0,
            }
        };
        visible.get(next).copied()
    }

    pub fn can_step_change(&self, delta: isize) -> bool {
        let visible = self.visible_change_indices();
        self.step_change_target(&visible, delta).is_some()
    }

    pub fn step_change(&mut self, delta: isize) {
        let visible = self.visible_change_indices();
        if let Some(target) = self.step_change_target(&visible, delta) {
            self.select_change(target, false, false, &visible);
        }
    }
}
