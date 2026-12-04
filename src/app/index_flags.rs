use super::{operation::OperationKind, Action, SannyGitApp, WorkerResult};
use crate::{
    git::index_files::{self, IndexFlag},
    models::ChangeKind,
};

impl SannyGitApp {
    pub(crate) fn index_flags_available(&self) -> bool {
        self.allows(Action::MutateOpen) && !self.workspace.merging
    }

    fn index_flag_paths(&self) -> Option<Vec<String>> {
        let mut paths = Vec::new();
        let needle = self.workspace.file_filter.trim().to_lowercase();
        let selected = self.selected_change_indices();
        for &index in &selected {
            let change = &self.workspace.changes[index];
            if matches!(
                change.kind,
                ChangeKind::Untracked | ChangeKind::Ignored | ChangeKind::Conflicted
            ) {
                return None;
            }
            paths.push(change.path.clone());
        }
        paths.extend(
            self.workspace
                .selection
                .paths
                .iter()
                .filter(|path| {
                    self.workspace.index_files.get(*path).is_some_and(|&flags| {
                        self.index_file_matches_filter(path, flags, &needle)
                            && !self
                                .workspace
                                .changes
                                .iter()
                                .any(|change| change.path == **path)
                    })
                })
                .cloned(),
        );
        (!paths.is_empty()).then_some(paths)
    }

    pub(crate) fn can_set_selected_index_flag(&self) -> bool {
        self.index_flags_available() && self.index_flag_paths().is_some()
    }

    pub(crate) fn set_selected_index_flag(&mut self, flag: IndexFlag, enabled: bool) {
        let Some(paths) = self.index_flag_paths() else {
            return;
        };
        if !self.index_flags_available() {
            return;
        }
        let Some(launch) = self.begin_operation("Updating index flags…", false) else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_worker(move |git| {
            let outcome = index_files::set_flag(git, &root, &paths, flag, enabled);
            WorkerResult::Operation {
                committed: false,
                kind: OperationKind::IndexFlagsUpdated,
                outcome,
                snapshot: crate::git::load(git, &root),
            }
        });
        self.finish_operation_launch(launch, started);
    }
}
