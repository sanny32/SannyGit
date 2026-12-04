use super::{operation::OperationKind, SannyGitApp, WorkerResult};
use crate::{
    git::line_endings::{self, LineEnding},
    models::ChangeKind,
};

pub(crate) struct Dialog {
    pub root: String,
    pub paths: Vec<String>,
    pub ending: LineEnding,
}

impl SannyGitApp {
    pub(crate) fn can_fix_line_endings(&self) -> bool {
        let selected = self.selected_change_indices();
        self.allows(super::Action::MutateOpen)
            && !self.workspace.merging
            && !selected.is_empty()
            && selected.iter().all(|&index| {
                !matches!(
                    self.workspace.changes[index].kind,
                    ChangeKind::Deleted | ChangeKind::Conflicted
                )
            })
    }

    pub(crate) fn open_line_endings(&mut self) {
        if !self.can_fix_line_endings() {
            return;
        }
        let root = self.repository_list.repositories[self.repository_list.selected_repository]
            .path
            .clone();
        let paths = self
            .selected_change_indices()
            .into_iter()
            .map(|index| self.workspace.changes[index].path.clone())
            .collect();
        self.dialogs.line_endings = Some(Dialog {
            root,
            paths,
            ending: LineEnding::default(),
        });
    }

    pub(crate) fn confirm_line_endings(&mut self) {
        let Some(dialog) = self.dialogs.line_endings.take() else {
            return;
        };
        if !self.allows(super::Action::MutateOpen)
            || self.workspace.merging
            || self.repository_list.repositories[self.repository_list.selected_repository].path
                != dialog.root
        {
            return;
        }
        let Some(launch) = self.begin_operation("Converting line endings…", false) else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_worker(move |git| {
            let outcome = crate::git::require_no_operation(git, &root)
                .and_then(|()| line_endings::convert(&root, &dialog.paths, dialog.ending));
            WorkerResult::Operation {
                committed: false,
                kind: OperationKind::LineEndingsFixed,
                outcome,
                snapshot: crate::git::load(git, &root),
            }
        });
        self.finish_operation_launch(launch, started);
    }
}
