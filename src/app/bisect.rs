use super::{operation::OperationKind, Action, SannyGitApp, WorkerResult};
use crate::{bisect, git};
use std::path::Path;

pub(crate) struct StartDialog {
    pub(crate) root: String,
    pub(crate) bad: String,
    pub(crate) good: String,
    pub(crate) focus: bool,
}

impl SannyGitApp {
    pub(crate) fn can_bisect_start(&self) -> bool {
        self.allows(Action::RefsReady)
            && self.workspace.sequencing == git::Sequencing::None
            && self.workspace.bisect.is_none()
            && self.branches.branch_head_exists
    }

    pub(crate) fn can_bisect_step(&self) -> bool {
        self.allows(Action::MutateOpen) && self.workspace.bisect.is_some()
    }

    pub(crate) fn open_bisect_start(&mut self) {
        if !self.can_bisect_start() {
            return;
        }
        let Some(root) = self.current_repo_path().map(str::to_owned) else {
            return;
        };
        let good = self
            .selected_history_commit()
            .filter(|commit| {
                git::is_object_id(&commit.hash)
                    && !commit.hash.eq_ignore_ascii_case(&self.branches.head_commit)
            })
            .map(|commit| commit.hash[..commit.hash.len().min(7)].to_owned())
            .unwrap_or_default();
        self.dialogs.bisect_start = Some(StartDialog {
            root,
            bad: "HEAD".into(),
            good,
            focus: true,
        });
    }

    pub(crate) fn submit_bisect_start(&mut self) {
        let Some(dialog) = self.dialogs.bisect_start.as_ref() else {
            return;
        };
        if !self.can_bisect_start() || self.current_repo_path() != Some(&dialog.root) {
            return;
        }
        let bad = dialog.bad.trim().to_owned();
        let good = dialog.good.trim().to_owned();
        let Some(launch) = self.begin_operation("Starting bisect…", false) else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_background_operation(move |git| {
            let root = Path::new(&root);
            let outcome = bisect::start(
                git,
                root,
                (!bad.is_empty()).then_some(bad.as_str()),
                (!good.is_empty()).then_some(good.as_str()),
            );
            WorkerResult::BisectStep {
                kind: OperationKind::BisectStarted,
                outcome,
                snapshot: git::load(git, root),
            }
        });
        if started {
            self.dialogs.bisect_start = None;
        }
        self.finish_operation_launch(launch, started);
    }

    pub(crate) fn bisect_mark(&mut self, good: bool) {
        if !self.can_bisect_step() {
            return;
        }
        let status = if good {
            "Marking bisect commit as good…"
        } else {
            "Marking bisect commit as bad…"
        };
        let kind = if good {
            OperationKind::BisectMarkedGood
        } else {
            OperationKind::BisectMarkedBad
        };
        let Some(launch) = self.begin_operation(status, false) else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_background_operation(move |git| {
            let root = Path::new(&root);
            let outcome = bisect::mark(git, root, good);
            WorkerResult::BisectStep {
                kind,
                outcome,
                snapshot: git::load(git, root),
            }
        });
        self.finish_operation_launch(launch, started);
    }

    pub(crate) fn bisect_reset(&mut self) {
        if !self.can_bisect_step() {
            return;
        }
        let Some(launch) = self.begin_operation("Resetting bisect…", false) else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_background_operation(move |git| {
            let root = Path::new(&root);
            let outcome = bisect::reset(git, root).map(|()| String::new());
            WorkerResult::BisectStep {
                kind: OperationKind::BisectReset,
                outcome,
                snapshot: git::load(git, root),
            }
        });
        self.finish_operation_launch(launch, started);
    }

    pub(super) fn apply_bisect_step(
        &mut self,
        kind: OperationKind,
        outcome: Result<String, String>,
        snapshot: Result<git::Snapshot, String>,
        duration_ms: Option<u128>,
    ) {
        let summary = outcome.as_ref().ok().cloned().filter(|s| !s.is_empty());
        self.apply_operation_result(false, kind, outcome.map(|_| ()), snapshot, duration_ms);
        if self.workspace.bisect.is_none() {
            self.workspace.bisect_message = None;
        } else if let Some(summary) = summary {
            self.workspace.status = summary.clone();
            self.workspace.bisect_message = Some(summary);
        }
    }
}

#[cfg(test)]
mod tests;
