use super::{operation::OperationKind, Action, SannyGitApp, WorkerResult};

pub(crate) struct Dialog {
    pub root: String,
    pub paths: Vec<String>,
}

impl SannyGitApp {
    pub(crate) fn case_change_available(&self) -> bool {
        self.allows(Action::MutateOpen) && !self.workspace.merging
    }

    pub(crate) fn can_fix_case_change(&self) -> bool {
        self.case_change_available() && !self.selected_change_indices().is_empty()
    }

    pub(crate) fn open_case_change(&mut self) {
        let paths = self
            .selected_change_indices()
            .into_iter()
            .map(|index| self.workspace.changes[index].path.clone())
            .collect();
        self.review_case_change(paths);
    }

    pub(crate) fn review_case_change(&mut self, paths: Vec<String>) {
        if !self.case_change_available() || paths.is_empty() {
            return;
        }
        let root = self.repository_list.repositories[self.repository_list.selected_repository]
            .path
            .clone();
        self.dialogs.case_change = Some(Dialog { root, paths });
    }

    pub(crate) fn confirm_case_change(&mut self) {
        let Some(dialog) = self.dialogs.case_change.take() else {
            return;
        };
        if !self.case_change_available()
            || self.repository_list.repositories[self.repository_list.selected_repository].path
                != dialog.root
        {
            return;
        }
        let Some(launch) = self.begin_operation("Fixing file name case…", false) else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_worker(move |git| {
            let outcome = crate::git::case_change::fix(git, &root, &dialog.paths);
            WorkerResult::Operation {
                committed: false,
                kind: OperationKind::CaseChangeFixed,
                outcome,
                snapshot: crate::git::load(git, &root),
            }
        });
        self.finish_operation_launch(launch, started);
    }
}
