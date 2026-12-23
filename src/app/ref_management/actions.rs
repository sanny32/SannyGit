use std::{
    path::PathBuf,
    sync::{atomic::AtomicBool, Arc},
};

use super::{BranchAction, Kind, RefAction};
use crate::app::operation::OperationKind;
use crate::app::{Action, SannyGitApp, WorkerResult};
use crate::{branches, git, remote_config, remotes};

impl SannyGitApp {
    pub fn run_ref_action(&mut self) {
        if !self.allows(Action::MutateCurrent) {
            return;
        }
        let Some(dialog) = &mut self.branches.ref_dialog else {
            return;
        };
        if !dialog.confirmed
            || dialog.running
            || !self
                .repository_list
                .repositories
                .get(self.repository_list.selected_repository)
                .is_some_and(|repo| crate::repository::same_path(&repo.path, &dialog.root))
        {
            return;
        }
        let root = PathBuf::from(&dialog.root);
        let action = match &dialog.kind {
            Kind::Branch {
                prepared: Some(prepared),
                action,
                ..
            } => RefAction::Branch(prepared.clone(), action.clone()),
            Kind::Delete {
                prepared: Some(prepared),
                ..
            } => RefAction::DeleteBranch(prepared.clone()),
            Kind::DeleteTag {
                prepared: Some(prepared),
                also_remote,
                ..
            } => RefAction::DeleteTag(prepared.clone(), *also_remote),
            Kind::Tag {
                prepared: Some(prepared),
                remote,
                ..
            } if prepared.remote == *remote => RefAction::PushTag(prepared.clone()),
            _ => return,
        };
        let remote_branch_progress = match &action {
            RefAction::Branch(_, BranchAction::Push { .. } | BranchAction::PushLocal { .. }) => {
                Some("Pushing branch…")
            }
            RefAction::Branch(_, BranchAction::SetTracking { .. } | BranchAction::StopTracking) => {
                Some("Updating branch tracking…")
            }
            RefAction::Branch(_, BranchAction::Delete { .. }) => Some("Deleting branch…"),
            _ => None,
        };
        let cancel = Arc::new(AtomicBool::new(false));
        if matches!(
            action,
            RefAction::PushTag(_)
                | RefAction::DeleteTag(_, true)
                | RefAction::Branch(
                    _,
                    BranchAction::Push { .. } | BranchAction::PushLocal { .. }
                )
                | RefAction::Branch(_, BranchAction::Delete { also_remote: true })
        ) {
            self.manager.cancel = Some(cancel.clone());
        }
        dialog.running = true;
        dialog.error = None;
        let Some(launch) = self.begin_operation(
            remote_branch_progress.unwrap_or("Ref operation in progress…"),
            false,
        ) else {
            return;
        };
        if !self.start_background_operation(move |git| {
            let (outcome, success) = match action {
                RefAction::Branch(
                    prepared,
                    BranchAction::Push {
                        custom,
                        destination,
                        force_with_lease,
                    },
                ) => {
                    let custom_ref = custom.then_some(destination.as_str());
                    let outcome = if force_with_lease {
                        match prepared.force_push_lease(&prepared.owner, custom_ref) {
                            Some(lease) => remotes::push_branch(
                                git,
                                &root,
                                &prepared,
                                custom_ref,
                                Some(&lease),
                                &cancel,
                            ),
                            None => Err(
                                "Force push is only available for a reviewed non-fast-forward update."
                                    .into(),
                            ),
                        }
                    } else {
                        remotes::push_branch(git, &root, &prepared, custom_ref, None, &cancel)
                    };
                    (outcome, OperationKind::RemoteBranchPushed)
                }
                RefAction::Branch(
                    prepared,
                    BranchAction::PushLocal {
                        remote,
                        custom,
                        destination,
                        force_with_lease,
                        ..
                    },
                ) => {
                    let custom_ref = custom.then_some(destination.as_str());
                    let outcome = if force_with_lease {
                        match prepared.force_push_lease(&remote, custom_ref) {
                            Some(lease) => remotes::push_branch_to(
                                git,
                                &root,
                                &prepared,
                                &remote,
                                custom_ref,
                                Some(&lease),
                                &cancel,
                            ),
                            None => Err(
                                "Force push is only available for a reviewed non-fast-forward update."
                                    .into(),
                            ),
                        }
                    } else {
                        remotes::push_branch_to(
                            git,
                            &root,
                            &prepared,
                            &remote,
                            custom_ref,
                            None,
                            &cancel,
                        )
                    };
                    (outcome, OperationKind::LocalBranchPushed)
                }
                RefAction::Branch(prepared, BranchAction::SetTracking { upstream }) => (
                    remotes::update_branch_tracking(git, &root, &prepared, Some(&upstream)),
                    OperationKind::TrackingUpdated,
                ),
                RefAction::Branch(prepared, BranchAction::StopTracking) => (
                    remotes::update_branch_tracking(git, &root, &prepared, None),
                    OperationKind::TrackingStopped,
                ),
                RefAction::Branch(prepared, BranchAction::Delete { also_remote }) => (
                    remotes::delete_branch(git, &root, &prepared, also_remote, &cancel),
                    OperationKind::RemoteBranchDeleted,
                ),
                RefAction::DeleteBranch(prepared) => (
                    branches::delete(git, &root, &prepared),
                    OperationKind::BranchDeleted,
                ),
                RefAction::DeleteTag(prepared, also_remote) => (
                    remotes::delete_tag(git, &root, &prepared, also_remote, &cancel),
                    OperationKind::TagDeleted,
                ),
                RefAction::PushTag(prepared) => (
                    remotes::push_tag(git, &root, &prepared, &cancel),
                    OperationKind::TagPushed,
                ),
            };
            let pushes = matches!(
                success,
                OperationKind::RemoteBranchPushed | OperationKind::LocalBranchPushed
            );
            if pushes {
                super::super::worker::counted_operation(
                    git,
                    &root,
                    false,
                    success,
                    outcome,
                    true,
                )
            } else {
                WorkerResult::Operation {
                    committed: false,
                    kind: success,
                    outcome,
                    snapshot: git::load(git, &root),
                }
            }
        }) {
            self.ref_worker_failed();
            self.finish_operation_launch(launch, false);
        } else {
            self.finish_operation_launch(launch, true);
            if remote_branch_progress.is_some() {
                self.branches.ref_dialog = None;
            }
        }
    }

    pub(crate) fn can_undo_last_commit(&self) -> bool {
        self.ref_reset_allowed() && self.workspace.sequencing == git::Sequencing::None
    }

    pub(crate) fn confirm_undo_last_commit(&mut self, retention: branches::UndoRetention) {
        if !self.can_undo_last_commit() {
            return;
        }
        let Some(dialog) = &self.branches.ref_dialog else {
            return;
        };
        let Kind::UndoLastCommit {
            prepared: Some(prepared),
        } = &dialog.kind
        else {
            return;
        };
        if !self
            .current_repo_path()
            .is_some_and(|path| crate::repository::same_path(path, &dialog.root))
            || (retention == branches::UndoRetention::Unstaged && prepared.has_staged_changes)
        {
            return;
        }
        let prepared = prepared.clone();
        let Some(launch) = self.begin_operation("Undoing last commit…", true) else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_background_operation(move |git| WorkerResult::Operation {
            committed: false,
            kind: OperationKind::CommitUndone,
            outcome: branches::undo_last_commit(git, &root, &prepared, retention),
            snapshot: git::load(git, &root),
        });
        if self.finish_operation_launch(launch, started) {
            self.branches.ref_dialog = None;
        } else {
            self.ref_worker_failed();
        }
    }

    pub fn confirm_tag_reset(&mut self, mode: branches::ResetMode) {
        if !self.allows(Action::MutateCurrent) {
            return;
        }
        let Some(dialog) = &mut self.branches.ref_dialog else {
            return;
        };
        if dialog.running
            || !self
                .repository_list
                .repositories
                .get(self.repository_list.selected_repository)
                .is_some_and(|repo| crate::repository::same_path(&repo.path, &dialog.root))
        {
            return;
        }
        let Kind::Reset {
            prepared: Some(prepared),
            choose_changes,
            advanced,
            ..
        } = &mut dialog.kind
        else {
            return;
        };
        if mode != branches::ResetMode::Clean && !*choose_changes
            || mode == branches::ResetMode::Clean && *choose_changes
        {
            return;
        }
        if let Some(options) = advanced {
            self.branches.last_reset_strategy = options.strategy;
        }
        let hard = advanced.is_none_or(|options| options.strategy == branches::ResetStrategy::Hard);
        if hard && mode == branches::ResetMode::Clean && prepared.has_tracked_changes {
            *choose_changes = true;
            return;
        }
        let prepared = prepared.clone();
        let advanced = *advanced;
        dialog.running = true;
        dialog.error = None;
        let Some(launch) = self.begin_operation("Resetting HEAD…", false) else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_background_operation(move |git| WorkerResult::Operation {
            committed: false,
            kind: OperationKind::Reset,
            outcome: branches::reset_tag(git, &root, &prepared, mode, advanced),
            snapshot: git::load(git, &root),
        });
        if !started {
            self.ref_worker_failed();
        }
        self.finish_operation_launch(launch, started);
    }

    pub fn change_remote(&mut self, remove: bool) {
        if !self.allows(Action::MutateCurrent) {
            return;
        }
        let Some(dialog) = &mut self.branches.ref_dialog else {
            return;
        };
        if !self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .is_some_and(|repo| crate::repository::same_path(&repo.path, &dialog.root))
        {
            return;
        }
        let Kind::Remotes(editor) = &mut dialog.kind else {
            return;
        };
        if !editor.current || dialog.running || (remove && !editor.confirm_remove) {
            return;
        }
        let Some(snapshot) = editor.snapshot.clone() else {
            return;
        };
        let selected = editor
            .selected
            .as_ref()
            .filter(|_| editor.form != Some(super::RemoteForm::Add));
        let name = selected.unwrap_or(&editor.name).clone();
        let change = if remove {
            if editor.selected.is_none() {
                return;
            }
            remote_config::Change::Remove { name }
        } else if editor.form == Some(super::RemoteForm::Rename) {
            let Some(old_name) = editor.selected.clone() else {
                return;
            };
            remote_config::Change::Rename {
                name: old_name,
                new_name: editor.name.clone(),
            }
        } else if selected.is_some() {
            remote_config::Change::Update {
                name,
                url: editor.url.clone(),
                push_url: editor.push_url.clone(),
            }
        } else {
            remote_config::Change::Add {
                name,
                url: editor.url.clone(),
                push_url: editor.push_url.clone(),
            }
        };
        editor.current = false;
        editor.confirm_remove = false;
        dialog.running = true;
        dialog.error = None;
        let Some(launch) = self.begin_operation("Updating remote configuration…", false) else {
            return;
        };
        let root = launch.root.clone();
        if !self.start_background_operation(move |git| WorkerResult::Operation {
            committed: false,
            kind: OperationKind::RemoteConfigurationUpdated,
            outcome: remote_config::change(git, &root, &snapshot, &change),
            snapshot: git::load(git, &root),
        }) {
            self.ref_worker_failed();
            self.finish_operation_launch(launch, false);
        } else {
            self.finish_operation_launch(launch, true);
        }
    }
}
