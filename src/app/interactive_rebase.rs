mod rebase_to_head;

pub(crate) use rebase_to_head::RebaseToHeadDialog;

use super::{operation::OperationKind, SannyGitApp, WorkerResult};
use crate::{
    git,
    rebase::{
        self,
        interactive::{InteractiveOutcome, InteractivePlan},
    },
};
use eframe::egui;
use std::path::Path;

pub(crate) struct InteractiveRebaseDialog {
    pub(crate) root: String,
    pub(crate) branch: String,
    pub(crate) head: String,
    pub(crate) plan: InteractivePlan,
    pub(crate) selected_index: usize,
    pub(crate) viewport: egui::ViewportId,
}

pub(crate) struct SquashDialog {
    pub(crate) root: String,
    pub(crate) branch: String,
    pub(crate) head: String,
    pub(crate) first_commit: String,
    pub(crate) commits: Vec<(String, String)>,
    pub(crate) message: String,
    pub(crate) viewport: egui::ViewportId,
    pub(crate) focus: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ModifyKind {
    Modify,
    Split,
}

pub(crate) struct ModifySplitDialog {
    pub(crate) kind: ModifyKind,
    pub(crate) root: String,
    pub(crate) branch: String,
    pub(crate) head: String,
    pub(crate) commit: String,
    pub(crate) subject: String,
    pub(crate) viewport: egui::ViewportId,
}

impl SannyGitApp {
    pub(crate) fn can_rewrite_commit(&self, hash: &str) -> bool {
        self.can_edit_commit_author(hash)
    }

    pub(crate) fn can_squash_from(&self, hash: &str) -> bool {
        if !self.can_rewrite_commit(hash) {
            return false;
        }
        if !hash.eq_ignore_ascii_case(&self.branches.head_commit) {
            return true;
        }
        self.history_commit(hash)
            .is_some_and(|commit| commit.parents.len() == 1)
    }

    fn history_commit(&self, hash: &str) -> Option<&crate::models::Commit> {
        self.workspace
            .history
            .commits
            .iter()
            .chain(self.history_window().commits.iter())
            .find(|commit| commit.hash.eq_ignore_ascii_case(hash))
    }

    pub(crate) fn open_interactive_rebase(&mut self, ctx: &egui::Context, hash: &str) {
        if !self.can_rewrite_commit(hash) {
            return;
        }
        let Some(root) = self.current_repo_path().map(str::to_owned) else {
            return;
        };
        let branch = self.branches.current_branch.clone();
        let head = self.branches.head_commit.clone();
        let from = hash.to_owned();
        let viewport = ctx.viewport_id();
        let allow_pushed = self.settings.preferences.allow_modifying_pushed_commits;
        if self.start_worker(move |git| {
            let result = rebase::interactive::load_plan(
                git,
                Path::new(&root),
                &branch,
                &head,
                &from,
                allow_pushed,
            );
            WorkerResult::InteractivePlanLoaded {
                root,
                branch,
                head,
                viewport,
                squash: false,
                result,
            }
        }) {
            self.workspace.error = None;
            self.workspace.error_dialogs.reopen_source("application");
            self.workspace.status = "Loading interactive rebase plan…".into();
        }
    }

    pub(crate) fn open_squash(&mut self, ctx: &egui::Context, hash: &str) {
        if !self.can_squash_from(hash) {
            return;
        }
        let Some(root) = self.current_repo_path().map(str::to_owned) else {
            return;
        };
        let first_commit = if hash.eq_ignore_ascii_case(&self.branches.head_commit) {
            let Some(parent) = self
                .history_commit(hash)
                .and_then(|commit| commit.parents.first())
                .cloned()
            else {
                return;
            };
            parent
        } else {
            hash.to_owned()
        };
        let branch = self.branches.current_branch.clone();
        let head = self.branches.head_commit.clone();
        let viewport = ctx.viewport_id();
        let allow_pushed = self.settings.preferences.allow_modifying_pushed_commits;
        if self.start_worker(move |git| {
            let result = rebase::interactive::load_plan(
                git,
                Path::new(&root),
                &branch,
                &head,
                &first_commit,
                allow_pushed,
            );
            WorkerResult::InteractivePlanLoaded {
                root,
                branch,
                head,
                viewport,
                squash: true,
                result,
            }
        }) {
            self.workspace.error = None;
            self.workspace.error_dialogs.reopen_source("application");
            self.workspace.status = "Loading commits to squash…".into();
        }
    }

    pub(super) fn apply_interactive_plan_loaded(
        &mut self,
        root: String,
        branch: String,
        head: String,
        viewport: egui::ViewportId,
        squash: bool,
        result: Result<InteractivePlan, String>,
    ) {
        self.workspace.status = "Ready".into();
        if self.current_repo_path() != Some(&root)
            || self.branches.current_branch != branch
            || self.branches.head_commit != head
        {
            return;
        }
        match result {
            Ok(plan) => {
                if squash {
                    if plan.entries.len() < 2 {
                        self.workspace.error = Some(
                            "Select an ancestor commit so at least two commits can be squashed."
                                .into(),
                        );
                        return;
                    }
                    let first_commit = plan.entries[0].hash.clone();
                    let commits = plan
                        .entries
                        .iter()
                        .map(|entry| (entry.short_hash.clone(), entry.subject.clone()))
                        .collect();
                    let message = plan
                        .entries
                        .iter()
                        .map(|entry| entry.full_message.trim())
                        .filter(|msg| !msg.is_empty())
                        .collect::<Vec<_>>()
                        .join("\n\n");
                    self.dialogs.squash = Some(SquashDialog {
                        root,
                        branch,
                        head,
                        first_commit,
                        commits,
                        message,
                        viewport,
                        focus: true,
                    });
                } else {
                    self.dialogs.interactive_rebase = Some(InteractiveRebaseDialog {
                        root,
                        branch,
                        head,
                        plan,
                        selected_index: 0,
                        viewport,
                    });
                }
            }
            Err(error) => self.workspace.error = Some(error),
        }
    }

    pub(crate) fn submit_interactive_rebase(&mut self) {
        let Some(dialog) = self.dialogs.interactive_rebase.as_ref() else {
            return;
        };
        if !self.allows(super::Action::RefsReady)
            || self.current_repo_path() != Some(&dialog.root)
            || self.branches.head_commit != dialog.head
            || self.branches.current_branch != dialog.branch
            || rebase::interactive::validate_plan(&dialog.plan.entries).is_err()
        {
            return;
        }
        let (head, branch, plan) = (
            dialog.head.clone(),
            dialog.branch.clone(),
            dialog.plan.clone(),
        );
        let Some(launch) = self.begin_operation("Running interactive rebase…", false) else {
            return;
        };
        let root = launch.root.clone();
        let allow_pushed = self.settings.preferences.allow_modifying_pushed_commits;
        let started = self.start_background_operation(move |git| {
            let root = Path::new(&root);
            let result =
                rebase::interactive::execute_plan(git, root, &head, &branch, &plan, allow_pushed);
            let kind = match &result {
                Ok(InteractiveOutcome::Completed) => OperationKind::Rebase,
                Ok(InteractiveOutcome::Paused) => OperationKind::RebasePausedForEdit,
                Err(_) => OperationKind::RebaseFailed,
            };
            WorkerResult::Operation {
                committed: false,
                kind,
                outcome: result.map(|_| ()),
                snapshot: git::load(git, root),
            }
        });
        if started {
            self.dialogs.interactive_rebase = None;
        }
        self.finish_operation_launch(launch, started);
    }

    pub(crate) fn submit_squash(&mut self) {
        let Some(dialog) = self.dialogs.squash.as_ref() else {
            return;
        };
        if !self.allows(super::Action::RefsReady)
            || self.current_repo_path() != Some(&dialog.root)
            || self.branches.head_commit != dialog.head
            || self.branches.current_branch != dialog.branch
            || git::validate_message(&dialog.message).is_err()
        {
            return;
        }
        let (head, branch, first_commit, message) = (
            dialog.head.clone(),
            dialog.branch.clone(),
            dialog.first_commit.clone(),
            dialog.message.clone(),
        );
        let Some(launch) = self.begin_operation("Squashing commits…", false) else {
            return;
        };
        let root = launch.root.clone();
        let allow_pushed = self.settings.preferences.allow_modifying_pushed_commits;
        let started = self.start_background_operation(move |git| {
            let root = Path::new(&root);
            let result = rebase::interactive::execute_squash(
                git,
                root,
                &head,
                &branch,
                &first_commit,
                &message,
                allow_pushed,
            );
            let kind = match &result {
                Ok(InteractiveOutcome::Completed) => OperationKind::CommitsSquashed,
                Ok(InteractiveOutcome::Paused) => OperationKind::RebasePausedForEdit,
                Err(_) => OperationKind::RebaseFailed,
            };
            WorkerResult::Operation {
                committed: false,
                kind,
                outcome: result.map(|_| ()),
                snapshot: git::load(git, root),
            }
        });
        if started {
            self.dialogs.squash = None;
        }
        self.finish_operation_launch(launch, started);
    }

    pub(crate) fn open_modify_or_split(
        &mut self,
        ctx: &egui::Context,
        kind: ModifyKind,
        hash: &str,
    ) {
        if !self.can_rewrite_commit(hash) {
            return;
        }
        let Some(root) = self.current_repo_path().map(str::to_owned) else {
            return;
        };
        let subject = self
            .history_commit(hash)
            .map(|commit| commit.message.lines().next().unwrap_or_default().to_owned())
            .unwrap_or_default();
        let dialog = ModifySplitDialog {
            kind,
            root,
            branch: self.branches.current_branch.clone(),
            head: self.branches.head_commit.clone(),
            commit: hash.to_owned(),
            subject,
            viewport: ctx.viewport_id(),
        };
        let allow_pushed = self.settings.preferences.allow_modifying_pushed_commits;
        if self.start_worker(move |git| {
            let result = rebase::interactive::load_plan(
                git,
                Path::new(&dialog.root),
                &dialog.branch,
                &dialog.head,
                &dialog.commit,
                allow_pushed,
            )
            .and_then(|plan| {
                if kind == ModifyKind::Split && plan.base.is_none() {
                    Err("Cannot split the root commit.".into())
                } else {
                    Ok(())
                }
            });
            WorkerResult::ModifySplitChecked(Box::new(dialog), result)
        }) {
            self.workspace.error = None;
            self.workspace.error_dialogs.reopen_source("application");
            self.workspace.status = "Checking commit…".into();
        }
    }

    pub(super) fn apply_modify_split_checked(
        &mut self,
        dialog: ModifySplitDialog,
        result: Result<(), String>,
    ) {
        self.workspace.status = "Ready".into();
        if self.current_repo_path() != Some(&dialog.root)
            || self.branches.current_branch != dialog.branch
            || self.branches.head_commit != dialog.head
        {
            return;
        }
        match result {
            Ok(()) => self.dialogs.modify_split = Some(dialog),
            Err(error) => self.workspace.error = Some(error),
        }
    }

    pub(crate) fn submit_modify_or_split(&mut self) {
        let Some(dialog) = self.dialogs.modify_split.as_ref() else {
            return;
        };
        if !self.allows(super::Action::RefsReady)
            || self.current_repo_path() != Some(&dialog.root)
            || self.branches.head_commit != dialog.head
            || self.branches.current_branch != dialog.branch
        {
            return;
        }
        let (kind, head, branch, commit) = (
            dialog.kind,
            dialog.head.clone(),
            dialog.branch.clone(),
            dialog.commit.clone(),
        );
        let status = match kind {
            ModifyKind::Modify => "Pausing at commit for modification…",
            ModifyKind::Split => "Pausing at commit for splitting…",
        };
        let Some(launch) = self.begin_operation(status, false) else {
            return;
        };
        let root = launch.root.clone();
        let allow_pushed = self.settings.preferences.allow_modifying_pushed_commits;
        let started = self.start_background_operation(move |git| {
            let root = Path::new(&root);
            let result = match kind {
                ModifyKind::Modify => rebase::interactive::execute_modify(
                    git,
                    root,
                    &head,
                    &branch,
                    &commit,
                    allow_pushed,
                ),
                ModifyKind::Split => rebase::interactive::execute_split(
                    git,
                    root,
                    &head,
                    &branch,
                    &commit,
                    allow_pushed,
                ),
            };
            let op_kind = match (&result, kind) {
                (Ok(InteractiveOutcome::Paused), ModifyKind::Modify) => {
                    OperationKind::RebasePausedForEdit
                }
                (Ok(InteractiveOutcome::Paused), ModifyKind::Split) => {
                    OperationKind::RebasePausedForSplit
                }
                (Ok(InteractiveOutcome::Completed), _) => OperationKind::Rebase,
                (Err(_), _) => OperationKind::RebaseFailed,
            };
            WorkerResult::Operation {
                committed: false,
                kind: op_kind,
                outcome: result.map(|_| ()),
                snapshot: git::load(git, root),
            }
        });
        if started {
            self.dialogs.modify_split = None;
        }
        self.finish_operation_launch(launch, started);
    }
}

#[cfg(test)]
mod tests;
