use super::{operation::OperationKind, Action, SannyGitApp, WorkerResult};
use crate::git::{self, garbage_collection::Options};

pub(crate) struct Dialog {
    root: String,
    pub(crate) options: Options,
}

impl SannyGitApp {
    pub(crate) fn can_run_garbage_collector(&self) -> bool {
        self.allows(Action::MutateOpen)
    }

    pub(crate) fn open_garbage_collector(&mut self) {
        if self.can_run_garbage_collector() {
            if let Some(root) = self.current_repo_path() {
                self.dialogs.garbage_collection = Some(Dialog {
                    root: root.to_owned(),
                    options: Options::default(),
                });
            }
        }
    }

    pub(crate) fn confirm_garbage_collection(&mut self) {
        let Some(dialog) = self.dialogs.garbage_collection.take() else {
            return;
        };
        if !self.can_run_garbage_collector() || self.current_repo_path() != Some(&dialog.root) {
            return;
        }
        let Some(launch) = self.begin_operation("Running garbage collection…", false) else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_worker(move |git| WorkerResult::Operation {
            committed: false,
            kind: OperationKind::GarbageCollectionComplete,
            outcome: git::garbage_collection::run(git, &root, dialog.options),
            snapshot: git::load(git, &root),
        });
        if !self.finish_operation_launch(launch, started) {
            self.dialogs.garbage_collection = Some(dialog);
        }
    }
}
