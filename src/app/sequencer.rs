use super::{SannyGitApp, WorkerResult};
use crate::app::operation::OperationKind;
use crate::{git::Sequencing, models::ChangeKind};
use std::path::Path;

impl SannyGitApp {
    pub fn sequencer_continue_allowed(&self) -> bool {
        self.workspace.merging
            && matches!(
                self.workspace.sequencing,
                Sequencing::CherryPick | Sequencing::Revert | Sequencing::Rebase
            )
            && self.allows(super::Action::MutateOpen)
            && !self
                .workspace
                .changes
                .iter()
                .any(|change| change.kind == ChangeKind::Conflicted)
    }

    pub fn sequencer_skip_allowed(&self) -> bool {
        self.sequencer_continue_allowed() && self.workspace.sequencing.supports_skip()
    }

    pub fn continue_sequence(&mut self) {
        if !self.sequencer_continue_allowed() {
            return;
        }
        let sequencing = self.workspace.sequencing;
        let status = match sequencing {
            Sequencing::CherryPick => "Continuing cherry-pick…",
            Sequencing::Revert => "Continuing revert…",
            Sequencing::Rebase => "Continuing rebase…",
            _ => return,
        };
        let Some(launch) = self.begin_operation(status, false) else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_worker(move |git| {
            let root = Path::new(&root);
            let (outcome, paused) = match sequencing {
                Sequencing::CherryPick => {
                    let result = crate::cherry_pick::continue_pick(git, root);
                    let paused = result.as_ref() == Ok(&true);
                    (result.map(|_| ()), paused)
                }
                Sequencing::Revert => {
                    let result = crate::revert::continue_revert(git, root);
                    let paused = result.as_ref() == Ok(&true);
                    (result.map(|_| ()), paused)
                }
                Sequencing::Rebase => (crate::rebase::continue_rebase(git, root), false),
                _ => (Ok(()), false),
            };
            let success = match (sequencing, paused, outcome.is_err()) {
                (_, true, false) => OperationKind::SequenceConflicted,
                (Sequencing::CherryPick, _, false) => OperationKind::CherryPick,
                (Sequencing::CherryPick, _, true) => OperationKind::CherryPickFailed,
                (Sequencing::Revert, _, false) => OperationKind::Revert,
                (Sequencing::Revert, _, true) => OperationKind::RevertFailed,
                (Sequencing::Rebase, _, false) => OperationKind::Rebase,
                (Sequencing::Rebase, _, true) => OperationKind::RebaseFailed,
                _ => OperationKind::Complete,
            };
            WorkerResult::Operation {
                committed: false,
                kind: success,
                outcome,
                snapshot: crate::git::load(git, root),
            }
        });
        self.finish_operation_launch(launch, started);
    }

    pub fn step_rebase(&mut self) {
        if self.workspace.sequencing != Sequencing::Rebase || !self.sequencer_continue_allowed() {
            return;
        }
        let Some(launch) = self.begin_operation(crate::i18n::tr_msg("Stepping rebase…"), false)
        else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_worker(move |git| {
            let root = Path::new(&root);
            let result = crate::rebase::step(git, root);
            let kind = match result {
                Ok(true) => OperationKind::RebaseStepped,
                Ok(false) => OperationKind::Rebase,
                Err(_) => OperationKind::RebaseFailed,
            };
            WorkerResult::Operation {
                committed: false,
                kind,
                outcome: result.map(|_| ()),
                snapshot: crate::git::load(git, root),
            }
        });
        self.finish_operation_launch(launch, started);
    }

    pub fn skip_sequence(&mut self) {
        if !self.sequencer_skip_allowed() {
            return;
        }
        let sequencing = self.workspace.sequencing;
        let (status, success) = match sequencing {
            Sequencing::CherryPick => (
                "Skipping cherry-pick commit…",
                OperationKind::CherryPickSkipped,
            ),
            Sequencing::Revert => ("Skipping revert…", OperationKind::RevertSkipped),
            Sequencing::Rebase => ("Skipping rebase commit…", OperationKind::RebaseSkipped),
            _ => return,
        };
        let Some(launch) = self.begin_operation(status, false) else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_worker(move |git| {
            let root = Path::new(&root);
            let outcome = match sequencing {
                Sequencing::CherryPick => crate::cherry_pick::skip(git, root),
                Sequencing::Revert => crate::revert::skip(git, root),
                Sequencing::Rebase => crate::rebase::skip(git, root),
                _ => Ok(()),
            };
            WorkerResult::Operation {
                committed: false,
                kind: success,
                outcome,
                snapshot: crate::git::load(git, root),
            }
        });
        self.finish_operation_launch(launch, started);
    }
}

#[cfg(test)]
mod tests;
