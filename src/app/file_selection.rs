mod edit;
mod index;
pub(crate) use self::edit::changes_filter_id;
use super::{SannyGitApp, WorkerResult};
use crate::app::operation::OperationKind;
use crate::{git, models::ChangeKind};
use std::path::{Path, PathBuf};

pub struct IgnoreDialog {
    pub root: String,
    pub paths: Vec<String>,
    pub parent: Option<PathBuf>,
    pub use_parent: bool,
    pub use_pattern: bool,
    pub pattern: String,
}

pub struct FileSelection {
    pub active: usize,
    pub(crate) scope: crate::preferences::ChangesScope,
    pub paths: std::collections::BTreeSet<String>,
    pub anchor: Option<String>,
}

impl Default for FileSelection {
    fn default() -> Self {
        Self {
            active: usize::MAX,
            scope: Default::default(),
            paths: Default::default(),
            anchor: None,
        }
    }
}

impl FileSelection {
    fn select(
        &mut self,
        changes: &[crate::models::ChangeFile],
        index: usize,
        toggle: bool,
        extend: bool,
        visible: &[usize],
    ) {
        let Some(change) = changes.get(index) else {
            return;
        };
        let path = change.path.clone();
        if self.paths.is_empty() {
            if let Some(active) = changes.get(self.active) {
                self.paths.insert(active.path.clone());
            }
        }
        if extend {
            if self
                .anchor
                .as_ref()
                .is_none_or(|path| !visible.iter().any(|&i| changes[i].path == *path))
            {
                self.anchor = changes.get(self.active).map(|change| change.path.clone());
            }
            let anchor = self
                .anchor
                .as_ref()
                .and_then(|path| visible.iter().position(|&i| changes[i].path == *path))
                .or_else(|| visible.iter().position(|&i| i == self.active));
            if !toggle {
                self.paths.clear();
            }
            if let (Some(start), Some(end)) = (anchor, visible.iter().position(|&i| i == index)) {
                for &i in &visible[start.min(end)..=start.max(end)] {
                    self.paths.insert(changes[i].path.clone());
                }
            } else {
                self.paths.insert(path.clone());
            }
        } else if toggle {
            if !self.paths.remove(&path) {
                self.paths.insert(path.clone());
            }
            self.anchor = Some(path.clone());
        } else {
            self.paths.clear();
            self.paths.insert(path.clone());
            self.anchor = Some(path.clone());
        }
        self.active = if self.paths.contains(&path) {
            index
        } else {
            changes
                .iter()
                .position(|change| self.paths.contains(&change.path))
                .unwrap_or(usize::MAX)
        };
    }
    fn retain(
        &mut self,
        changes: &[crate::models::ChangeFile],
        tracked: &crate::git::index_files::IndexFiles,
    ) {
        let active_path = changes.get(self.active).map(|change| change.path.clone());
        self.paths.retain(|path| {
            tracked.contains_key(path) || changes.iter().any(|change| &change.path == path)
        });
        if self
            .anchor
            .as_ref()
            .is_some_and(|path| !changes.iter().any(|change| &change.path == path))
        {
            self.anchor = None;
        }
        if !self.paths.is_empty()
            && !changes
                .get(self.active)
                .is_some_and(|change| self.paths.contains(&change.path))
        {
            self.active = active_path
                .as_ref()
                .filter(|path| self.paths.contains(*path))
                .and_then(|path| changes.iter().position(|change| &change.path == path))
                .or_else(|| {
                    changes
                        .iter()
                        .position(|change| self.paths.contains(&change.path))
                })
                .unwrap_or(usize::MAX);
        }
    }
}

impl SannyGitApp {
    pub fn change_is_selected(&self, index: usize) -> bool {
        self.workspace.changes.get(index).is_some_and(|change| {
            if self.workspace.selection.paths.is_empty() {
                self.workspace.selection.active == index
            } else {
                self.workspace.selection.paths.contains(&change.path)
            }
        })
    }

    pub fn selected_change_indices(&self) -> Vec<usize> {
        (0..self.workspace.changes.len())
            .filter(|&index| self.change_is_selected(index))
            .collect()
    }

    pub fn select_change(&mut self, index: usize, toggle: bool, extend: bool, visible: &[usize]) {
        self.clear_submodule_file_selection();
        self.diff_closed = false;
        let previous = self.workspace.selection.active;
        self.workspace
            .selection
            .select(&self.workspace.changes, index, toggle, extend, visible);
        if self.workspace.selection.active != previous {
            self.workspace.selection.scope = Default::default();
            self.workspace.clear_diff_selection();
            self.tasks.explicit_diff_pending = true;
        }
    }

    pub(crate) fn close_diff_view(&mut self) {
        self.diff_closed = true;
        self.workspace.selection.active = usize::MAX;
        self.workspace.loaded_diff = None;
        self.workspace.diff_preview = None;
        self.workspace.clear_diff_selection();
        self.tasks.diff_refresh_pending = false;
        self.tasks.explicit_diff_pending = false;
    }

    pub(super) fn retain_change_selection(&mut self) {
        self.workspace
            .selection
            .retain(&self.workspace.changes, &self.workspace.index_files);
    }

    pub(crate) fn select_index_file(&mut self, path: &str, toggle: bool) {
        self.clear_submodule_file_selection();
        let selection = &mut self.workspace.selection;
        if !toggle {
            selection.paths.clear();
        } else if selection.paths.is_empty() {
            if let Some(active) = self.workspace.changes.get(selection.active) {
                selection.paths.insert(active.path.clone());
            }
        }
        if !toggle || !selection.paths.remove(path) {
            selection.paths.insert(path.to_owned());
        }
        selection.active = self
            .workspace
            .changes
            .iter()
            .position(|change| selection.paths.contains(&change.path))
            .unwrap_or(usize::MAX);
        selection.anchor = None;
        selection.scope = Default::default();
        self.workspace.clear_diff_selection();
    }

    pub fn can_ignore_selected_changes(&self) -> bool {
        let selected = self.selected_change_indices();
        !self.busy()
            && self.view_is_current()
            && self
                .repository_list
                .repositories
                .get(self.repository_list.selected_repository)
                .is_some()
            && !selected.is_empty()
            && selected.iter().all(|&index| {
                let change = &self.workspace.changes[index];
                change.kind == ChangeKind::Untracked
                    && crate::git::ignore_pattern(&change.path).is_ok()
            })
    }

    pub fn open_ignore_dialog(&mut self) {
        if !self.can_ignore_selected_changes() {
            return;
        }
        let paths: Vec<_> = self
            .selected_change_indices()
            .into_iter()
            .map(|index| self.workspace.changes[index].path.clone())
            .collect();
        let first = Path::new(&paths[0]);
        let parent = first.parent().filter(|parent| {
            paths
                .iter()
                .all(|path| Path::new(path).parent() == Some(parent))
        });
        let pattern = first
            .extension()
            .and_then(|extension| extension.to_str())
            .filter(|extension| !extension.is_empty())
            .map(|extension| format!("*.{extension}"))
            .unwrap_or_default();
        self.dialogs.ignore_dialog = Some(IgnoreDialog {
            root: self.repository_list.repositories[self.repository_list.selected_repository]
                .path
                .clone(),
            parent: parent.map(Path::to_path_buf),
            use_parent: parent.is_some_and(|path| !path.as_os_str().is_empty()),
            paths,
            use_pattern: false,
            pattern,
        });
    }

    pub fn confirm_ignore(&mut self) {
        let Some(dialog) = &self.dialogs.ignore_dialog else {
            return;
        };
        if self.busy()
            || !self.view_is_current()
            || self
                .repository_list
                .repositories
                .get(self.repository_list.selected_repository)
                .map(|repo| &repo.path)
                != Some(&dialog.root)
            || (dialog.use_pattern
                && (dialog.parent.is_none() || !git::valid_ignore_glob(&dialog.pattern)))
        {
            return;
        }
        let paths = dialog.paths.clone();
        let target_dir = if dialog.use_parent {
            dialog.parent.clone().unwrap_or_default()
        } else {
            PathBuf::new()
        };
        let pattern = dialog.use_pattern.then(|| dialog.pattern.clone());
        let Some(launch) = self.begin_operation("Updating .gitignore…", false) else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_background_operation(move |git| WorkerResult::Operation {
            committed: false,
            kind: OperationKind::IgnoreUpdated,
            outcome: git::ignore_paths(git, &root, &paths, &target_dir, pattern.as_deref()),
            snapshot: git::load(git, &root),
        });
        self.finish_operation_launch(launch, started);
    }
}

#[cfg(test)]
mod tests;
