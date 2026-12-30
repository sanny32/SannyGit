#[cfg(test)]
use std::collections::BTreeMap;
mod config;

pub(crate) use config::configured_remote_url;

use self::config::fill_remote_dialog;
use super::{SannyGitApp, WorkerResult};
use crate::remotes::{self, Operation, State};
use std::{
    path::PathBuf,
    sync::{atomic::AtomicBool, Arc},
};

pub struct RemoteDialog {
    pub operation: Operation,
    pub state: Option<State>,
    pub remote: String,
    pub branch: String,
    pub set_upstream: bool,
    pub force_with_lease: bool,
    pub dont_show_again: bool,
    pub sync_order: crate::remotes::SyncOrder,
    pub pull: PullDialog,
    pub depth: DepthDialog,
}

#[derive(Default)]
pub struct PullDialog {
    pub more_options: bool,
    pub update_tags: bool,
    pub prune_tags: bool,
    pub recurse_submodules: bool,
    pub remember: bool,
    pub rebase: bool,
}

pub struct DepthDialog {
    pub commits: String,
    pub unshallow: bool,
}

impl Default for DepthDialog {
    fn default() -> Self {
        Self {
            commits: "10".into(),
            unshallow: false,
        }
    }
}

impl RemoteDialog {
    pub fn can_skip_confirmation(&self) -> bool {
        let Some(state) = self.state.as_ref() else {
            return false;
        };
        // One configured remote leaves nothing to choose.
        if self.operation == Operation::Fetch {
            return state.remotes.len() == 1 && state.remotes.contains(&self.remote);
        }
        matches!(self.operation, Operation::Push | Operation::Sync)
            && !self.force_with_lease
            && state.branch.is_some()
            && state.remotes.contains(&self.remote)
            && state.upstream_remote.as_deref() == Some(self.remote.as_str())
            && state.upstream_ref.as_deref() == Some(self.branch.as_str())
            && crate::branches::name_hint(&self.branch).is_none()
            && (self.operation != Operation::Push
                || state.force_push_lease(&self.remote, &self.branch).is_none())
    }
}

impl SannyGitApp {
    pub fn remote_confirmation_hidden(&self) -> bool {
        self.dialogs.network_dialog.as_ref().is_some_and(|dialog| {
            if dialog.operation == Operation::Fetch {
                return dialog.can_skip_confirmation();
            }
            self.skip_remote_confirmation(dialog.operation)
                && (dialog.state.is_none() || dialog.can_skip_confirmation())
        })
    }

    fn skip_remote_confirmation(&self, operation: Operation) -> bool {
        match operation {
            Operation::Push => self.settings.skip_push_confirmation,
            Operation::Sync => self.settings.preferences.skip_sync_confirmation,
            Operation::Fetch => true,
            _ => false,
        }
    }

    pub(super) fn finish_hidden_remote(&mut self) {
        self.dialogs.network_dialog = None;
    }

    pub fn remote_allowed(&self) -> bool {
        self.allows(super::Action::MutateOpen)
    }

    pub fn open_remote(&mut self, operation: Operation) {
        self.open_remote_for(operation, String::new());
    }

    /// Open a remote dialog with `remote` preselected when that name is configured.
    pub fn open_remote_for(&mut self, operation: Operation, remote: String) {
        if !self.remote_allowed() {
            return;
        }
        let root = PathBuf::from(
            &self.repository_list.repositories[self.repository_list.selected_repository].path,
        );
        let defaults =
            self.manager.preferences.pull_defaults.get(
                &self.repository_list.repositories[self.repository_list.selected_repository].path,
            );
        let mut dialog = RemoteDialog {
            operation,
            state: None,
            remote,
            branch: String::new(),
            set_upstream: false,
            force_with_lease: false,
            dont_show_again: false,
            sync_order: self.settings.preferences.sync_order,
            pull: PullDialog {
                update_tags: operation == Operation::Pull
                    && defaults.is_none_or(|defaults| defaults.update_tags),
                prune_tags: operation == Operation::Pull
                    && defaults.is_some_and(|defaults| defaults.prune_tags),
                recurse_submodules: false,
                rebase: operation == Operation::Pull
                    && defaults.is_some_and(|defaults| defaults.rebase),
                remember: defaults.is_some(),
                more_options: false,
            },
            depth: DepthDialog::default(),
        };
        if !matches!(operation, Operation::FetchMore | Operation::SetDepth) {
            if let Some(state) = self.known_remote_state(&root) {
                fill_remote_dialog(&mut dialog, state, defaults);
            }
        }
        self.dialogs.network_dialog = Some(dialog);
        self.workspace.error = None;
        if self.dialogs.network_dialog.as_ref().is_some_and(|dialog| {
            dialog.operation == Operation::Fetch && dialog.can_skip_confirmation()
        }) {
            self.run_remote();
            return;
        }
        self.workspace.status = "Loading remotes…".into();
        if !self.start_worker(move |git| WorkerResult::RemoteInfo {
            operation,
            result: remotes::load(git, &root),
        }) && self.remote_confirmation_hidden()
        {
            self.finish_hidden_remote();
        }
    }

    pub(super) fn apply_remote_info(
        &mut self,
        operation: Operation,
        result: Result<State, String>,
    ) {
        self.workspace.status = "Ready".into();
        let skip = self.skip_remote_confirmation(operation);
        match result {
            Ok(state) => {
                if let Some(dialog) = self
                    .dialogs
                    .network_dialog
                    .as_mut()
                    .filter(|d| d.operation == operation)
                {
                    let defaults = self
                        .repository_list
                        .repositories
                        .get(self.repository_list.selected_repository)
                        .and_then(|repository| {
                            self.manager.preferences.pull_defaults.get(&repository.path)
                        });
                    fill_remote_dialog(dialog, state, defaults);
                    if skip && dialog.can_skip_confirmation() {
                        self.run_remote();
                    }
                }
            }
            Err(error) => {
                self.workspace.error = Some(error);
                if self.remote_confirmation_hidden() {
                    self.finish_hidden_remote();
                }
            }
        }
    }

    pub fn run_remote(&mut self) {
        self.run_remote_action(false);
    }

    pub fn run_pull_fetch_only(&mut self) {
        if self
            .dialogs
            .network_dialog
            .as_ref()
            .is_some_and(|dialog| dialog.operation == Operation::Pull)
        {
            self.run_remote_action(true);
        }
    }

    fn run_remote_action(&mut self, fetch_only: bool) {
        if !self.remote_allowed() {
            return;
        }
        let Some(dialog) = &self.dialogs.network_dialog else {
            return;
        };
        let Some(state) = &dialog.state else {
            return;
        };
        let skip_confirmation = dialog.dont_show_again && dialog.can_skip_confirmation();
        let operation = if fetch_only {
            Operation::Fetch
        } else {
            dialog.operation
        };
        let (tag_policy, prune_tags) = match dialog.operation {
            Operation::Pull => (Some(dialog.pull.update_tags), dialog.pull.prune_tags),
            Operation::Sync => {
                let path = &self.repository_list.repositories
                    [self.repository_list.selected_repository]
                    .path;
                match self.manager.preferences.pull_defaults.get(path) {
                    Some(defaults) if defaults.remote == dialog.remote => {
                        (Some(defaults.update_tags), defaults.prune_tags)
                    }
                    // Pull also honors Repository Settings without a remembered dialog.
                    _ if state.prune_tags => (Some(true), true),
                    _ => (None, false),
                }
            }
            _ => (None, false),
        };
        let prune_tags = tag_policy == Some(true) && prune_tags;
        let recurse_submodules = matches!(dialog.operation, Operation::Fetch | Operation::Pull)
            && dialog.pull.recurse_submodules;
        let pull_strategy =
            (dialog.operation == Operation::Pull).then_some(if dialog.pull.rebase {
                remotes::PullStrategy::Rebase
            } else {
                remotes::PullStrategy::FastForward
            });
        let remote = dialog.remote.clone();
        let target = dialog.branch.clone();
        let expected_branch = state.branch.clone();
        let sync_order = dialog.sync_order;
        let set_upstream = operation == Operation::Push && dialog.set_upstream;
        let force_push = if operation == Operation::Push && dialog.force_with_lease {
            let Some(lease) = state.force_push_lease(&remote, &target) else {
                return;
            };
            let Some(expected_local_oid) = state.branch_oid.clone() else {
                return;
            };
            Some(remotes::ReviewedForcePush {
                lease,
                expected_local_oid,
            })
        } else {
            None
        };
        let depth_request = match operation {
            Operation::FetchMore => {
                if !state.is_shallow {
                    return;
                }
                Some(if dialog.depth.unshallow {
                    remotes::DepthRequest::Unshallow
                } else {
                    let Ok(count) = remotes::parse_depth(&dialog.depth.commits) else {
                        return;
                    };
                    remotes::DepthRequest::Deepen(count)
                })
            }
            Operation::SetDepth => Some(if dialog.depth.unshallow {
                if !state.is_shallow {
                    return;
                }
                remotes::DepthRequest::Unshallow
            } else {
                let Ok(depth) = remotes::parse_depth(&dialog.depth.commits) else {
                    return;
                };
                remotes::DepthRequest::Depth(depth)
            }),
            _ => None,
        };
        if dialog.operation == Operation::Sync {
            self.settings.preferences.sync_order = sync_order;
        }
        if dialog.operation == Operation::Pull {
            let path = self.repository_list.repositories[self.repository_list.selected_repository]
                .path
                .clone();
            if dialog.pull.remember {
                self.manager.preferences.pull_defaults.insert(
                    path,
                    crate::repository::PullDefaults {
                        remote: remote.clone(),
                        update_tags: dialog.pull.update_tags,
                        prune_tags: dialog.pull.prune_tags,
                        rebase: dialog.pull.rebase,
                    },
                );
            } else {
                self.manager.preferences.pull_defaults.remove(&path);
            }
        }
        let cancel = Arc::new(AtomicBool::new(false));
        if skip_confirmation {
            match operation {
                Operation::Push => self.settings.skip_push_confirmation = true,
                Operation::Sync => self.settings.preferences.skip_sync_confirmation = true,
                _ => {}
            }
        }
        let Some(launch) = self.begin_operation(
            crate::i18n::tr_args(
                "%{operation} in progress…",
                &[("operation", &crate::i18n::tr_msg(operation.label()))],
            ),
            true,
        ) else {
            return;
        };
        let root = launch.root.clone();
        let action = super::ssl_cert::RemoteRetryAction::Remote {
            operation,
            remote,
            target,
            expected_branch,
            tag_policy,
            prune_tags,
            pull_strategy,
            sync_order,
            set_upstream,
            force_push,
            recurse_submodules,
            depth_request,
        };
        self.last_remote_retry = Some(super::ssl_cert::PendingRemoteRetry {
            root: root.clone(),
            action: action.clone(),
        });
        self.manager.cancel = Some(cancel.clone());
        if !self.start_background_operation(move |git| {
            let outcome = action.execute(git, &root, &cancel);
            remote_operation_result(git, &root, action.operation_kind(), outcome)
        }) {
            self.finish_operation_launch(launch, false);
            if self.remote_confirmation_hidden() {
                self.finish_hidden_remote();
            }
        } else {
            self.finish_operation_launch(launch, true);
            if matches!(
                operation,
                Operation::Pull | Operation::FetchMore | Operation::SetDepth
            ) {
                self.dialogs.network_dialog = None;
            }
        }
    }

    pub fn run_fetch_all(&mut self) {
        if !self.remote_allowed() {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let Some(launch) = self.begin_operation(
            crate::i18n::tr_args(
                "%{operation} in progress…",
                &[("operation", &crate::i18n::tr_msg("Fetch All"))],
            ),
            true,
        ) else {
            return;
        };
        let root = launch.root.clone();
        let action = super::ssl_cert::RemoteRetryAction::FetchAll;
        self.last_remote_retry = Some(super::ssl_cert::PendingRemoteRetry {
            root: root.clone(),
            action: action.clone(),
        });
        self.manager.cancel = Some(cancel.clone());
        let started = self.start_background_operation(move |git| {
            let outcome = action.execute(git, &root, &cancel);
            remote_operation_result(git, &root, action.operation_kind(), outcome)
        });
        self.finish_operation_launch(launch, started);
    }
}

fn remote_operation_result(
    git: &crate::git::GitContext,
    root: &std::path::Path,
    kind: crate::app::operation::OperationKind,
    outcome: Result<(), String>,
) -> WorkerResult {
    crate::app::worker::counted_operation(git, root, false, kind, outcome, true)
}

#[cfg(test)]
mod tests;
