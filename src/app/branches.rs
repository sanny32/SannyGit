use std::{
    path::PathBuf,
    sync::{atomic::AtomicBool, Arc},
};

use super::operation::OperationKind;
use super::{repositories, Action, SannyGitApp, WorkerResult};
use crate::git;

pub struct RemoteCheckoutDialog {
    pub remote: String,
    pub mode: u8,
    pub local: String,
    pub new_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorktreeCheckoutDialog {
    pub branch: String,
    pub path: String,
}

pub struct RenameBranchDialog {
    pub source: String,
    pub name: String,
}

impl SannyGitApp {
    pub fn reload_refs(&mut self) {
        if self.blocks_reads()
            || self
                .repository_list
                .repositories
                .get(self.repository_list.selected_repository)
                .is_none()
        {
            return;
        }
        self.queue_refs_reload(false);
    }

    pub(super) fn queue_refs_reload(&mut self, automatic: bool) {
        self.branches.automatic_read =
            automatic && (!self.branches.loading || self.branches.automatic_read);
        self.branches.worker = None;
        self.branches.pending = true;
        self.branches.loading = true;
        self.branches.error = None;
    }

    pub(super) fn load_refs(&mut self) {
        if self.blocks_reads()
            || self.workspace.history.history_pending
            || self.branches.worker.is_some()
            || !self.branches.pending
        {
            return;
        }
        let Some(repository) = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
        else {
            return;
        };
        let path = repository.path.clone();
        self.branches.pending = false;
        match self.spawn_reader(self.tasks.index_repaint.clone(), move |git| {
            WorkerResult::Refs {
                result: crate::branches::load(git, &PathBuf::from(&path)),
                path,
            }
        }) {
            Ok(receiver) => self.branches.worker = Some(receiver),
            Err(error) => self.ref_read_failed(error),
        }
    }

    fn ref_read_failed(&mut self, error: String) {
        self.branches.loading = false;
        self.branches.current = false;
        self.branches.error = Some(error);
    }

    pub(super) fn poll_refs(&mut self) {
        let Some(receiver) = &self.branches.worker else {
            return;
        };
        let result = match receiver.poll_next() {
            Some(Ok(result)) => result,
            None => return,
            Some(Err(())) => {
                self.branches.worker = None;
                self.ref_read_failed("Background worker stopped unexpectedly".into());
                return;
            }
        };
        self.branches.worker = None;
        self.apply_worker_result(result);
    }

    pub(super) fn branch_base_blocker(&self) -> Option<&'static str> {
        if !self.allows(Action::Idle) {
            Some("Wait for the current operation to finish")
        } else if !self.repository_open() {
            Some("Open a repository first")
        } else if !self.allows(Action::RefsReady) {
            Some("Refresh the repository and branches before continuing")
        } else {
            None
        }
    }

    pub fn switch_branch_blocker(&self) -> Option<&'static str> {
        if let Some(reason) = self.branch_base_blocker() {
            return Some(reason);
        }
        let Some(target) = self
            .branches
            .entries
            .iter()
            .find(|r| r.full_name == self.branches.selected_branch)
        else {
            return Some("Select a branch or tag");
        };
        if target.current {
            return Some("This branch is already checked out");
        }
        if target.kind == crate::models::RefKind::Local {
            if let Some(reason) = crate::branches::name_hint(&target.name) {
                return Some(reason);
            }
        }
        None
    }

    pub(super) fn rename_branch_target_blocker(&self, source: &str) -> Option<&'static str> {
        self.branch_base_blocker().or_else(|| {
            (!self
                .branches
                .entries
                .iter()
                .any(|r| r.full_name == source && r.kind == crate::models::RefKind::Local))
            .then_some("Select an existing local branch")
        })
    }

    pub fn open_rename_branch(&mut self) {
        if self
            .rename_branch_target_blocker(&self.branches.selected_branch)
            .is_some()
        {
            return;
        }
        self.branches.rename_branch_dialog = Some(RenameBranchDialog {
            source: self.branches.selected_branch.clone(),
            name: self
                .branches
                .selected_branch
                .strip_prefix("refs/heads/")
                .unwrap_or_default()
                .into(),
        });
        self.workspace.error = None;
    }

    pub fn rename_branch_blocker(&self) -> Option<&'static str> {
        let dialog = self.branches.rename_branch_dialog.as_ref()?;
        self.rename_branch_target_blocker(&dialog.source)
            .or_else(|| crate::branches::name_hint(&dialog.name))
            .or_else(|| {
                self.branches
                    .entries
                    .iter()
                    .any(|r| r.full_name == format!("refs/heads/{}", dialog.name))
                    .then_some("A local branch with this name already exists")
            })
    }

    pub fn rename_branch(&mut self) {
        if self.rename_branch_blocker().is_some() {
            return;
        }
        let Some(dialog) = &self.branches.rename_branch_dialog else {
            return;
        };
        let source = dialog.source.clone();
        let name = dialog.name.clone();
        let Some(launch) = self.begin_operation("Renaming branch…", true) else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_background_operation(move |git| {
            let outcome = crate::branches::rename(git, &root, &source, &name);
            WorkerResult::Operation {
                committed: false,
                kind: OperationKind::BranchRenamed,
                outcome,
                snapshot: git::load(git, &root),
            }
        });
        self.finish_operation_launch(launch, started);
    }

    pub(crate) fn open_tag_dialog(&mut self, commit: Option<String>) {
        if self.branch_base_blocker().is_some()
            || !self.branches.branch_head_exists
            || commit
                .as_deref()
                .is_some_and(|id| !crate::branches::is_commit_id(id))
        {
            return;
        }
        self.branches.tag_from_commit = commit;
        self.branches.tag_dialog_open = true;
        self.workspace.error = None;
    }

    pub fn create_tag_blocker(&self) -> Option<&'static str> {
        self.branch_base_blocker()
            .or_else(|| {
                (!self.branches.branch_head_exists)
                    .then_some("Create the first commit before creating a tag")
            })
            .or_else(|| {
                crate::branches::tag_hint(
                    &self.branches.new_tag_name,
                    &self.branches.new_tag_message,
                )
            })
            .or_else(|| {
                (self.branches.new_tag_sign && self.branches.new_tag_message.trim().is_empty())
                    .then_some("Signed tags require a tag message")
            })
            .or_else(|| {
                let key = self.branches.new_tag_signing_key.trim();
                (self.branches.new_tag_sign && (key.starts_with('-') || key.contains(['\n', '\r'])))
                    .then_some("Invalid signing key identifier")
            })
            .or_else(|| {
                self.branches
                    .entries
                    .iter()
                    .any(|r| r.full_name == format!("refs/tags/{}", self.branches.new_tag_name))
                    .then_some("A tag with this name already exists")
            })
    }

    pub fn create_tag(&mut self, push: bool) {
        if self.create_tag_blocker().is_some() {
            return;
        }
        let name = self.branches.new_tag_name.clone();
        let message = self.branches.new_tag_message.clone();
        let sign = self.branches.new_tag_sign;
        let signing_key = self.branches.new_tag_signing_key.clone();
        let commit = self.branches.tag_from_commit.clone();
        let Some(launch) = self.begin_operation(
            if push {
                "Creating and pushing tag…"
            } else {
                "Creating tag…"
            },
            true,
        ) else {
            return;
        };
        let root = launch.root.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        if push {
            self.manager.cancel = Some(cancel.clone());
        }
        let started = self.start_background_operation(move |git| WorkerResult::Operation {
            committed: false,
            kind: if push {
                OperationKind::TagCreatedAndPushed
            } else {
                OperationKind::TagCreated
            },
            outcome: if push {
                crate::remotes::create_and_push_tag(
                    git,
                    &root,
                    &name,
                    &message,
                    commit.as_deref(),
                    &cancel,
                )
            } else {
                crate::branches::create_tag_with_signing(
                    git,
                    &root,
                    &name,
                    &message,
                    commit.as_deref(),
                    sign,
                    &signing_key,
                )
            },
            snapshot: git::load(git, &root),
        });
        if started {
            self.branches.tag_dialog_open = false;
            self.branches.tag_from_commit = None;
        }
        self.finish_operation_launch(launch, started);
    }

    pub fn create_branch_blocker(&self) -> Option<&'static str> {
        if let Some(reason) = self.branch_base_blocker() {
            return Some(reason);
        }
        if !self.branches.branch_head_exists {
            return Some("Create the first commit before creating another branch");
        }
        if let Some(reason) = crate::branches::name_hint(&self.branches.new_branch_name) {
            return Some(reason);
        }
        if self
            .branches
            .entries
            .iter()
            .any(|r| r.full_name == format!("refs/heads/{}", self.branches.new_branch_name))
        {
            return Some("A local branch with this name already exists");
        }
        None
    }

    pub fn switch_branch(&mut self) {
        if self.switch_branch_blocker().is_some() {
            return;
        }
        if let Some(remote) = self.branches.entries.iter().find(|r| {
            r.full_name == self.branches.selected_branch && r.kind == crate::models::RefKind::Remote
        }) {
            if let Some(local) = crate::branches::local_for_remote(&self.branches.entries, remote) {
                let current = local.current;
                self.branches.selected_branch = local.full_name.clone();
                if current {
                    self.workspace.status = "Local branch already checked out".into();
                    return;
                }
            } else {
                self.branches.remote_checkout = Some(RemoteCheckoutDialog {
                    remote: remote.full_name.clone(),
                    mode: 1,
                    local: self
                        .branches
                        .entries
                        .iter()
                        .find(|r| r.kind == crate::models::RefKind::Local)
                        .map(|r| r.full_name.clone())
                        .unwrap_or_default(),
                    new_name: remote
                        .name
                        .split_once('/')
                        .map(|(_, name)| name)
                        .unwrap_or(&remote.name)
                        .into(),
                });
                self.workspace.error = None;
                return;
            }
        }
        if let Some(local) = self.branches.entries.iter().find(|r| {
            r.full_name == self.branches.selected_branch && r.kind == crate::models::RefKind::Local
        }) {
            if let Some(path) = &local.worktree_path {
                self.branches.worktree_checkout = Some(WorktreeCheckoutDialog {
                    branch: local.name.clone(),
                    path: path.clone(),
                });
                self.workspace.error = None;
                return;
            }
        }
        let target = self.branches.selected_branch.clone();
        let Some(launch) = self.begin_operation("Switching branch or tag…", true) else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_worker(move |git| {
            let outcome = crate::branches::switch(git, &root, &target);
            let snapshot = git::load(git, &root);
            WorkerResult::Operation {
                committed: false,
                kind: OperationKind::RefSwitched,
                outcome,
                snapshot,
            }
        });
        self.finish_operation_launch(launch, started);
    }

    pub fn open_checked_out_worktree(&mut self, new_window: bool) {
        if self.busy() {
            return;
        }
        let Some(dialog) = self.branches.worktree_checkout.take() else {
            return;
        };
        if new_window {
            self.run_repository_job(repositories::Job::NewRepositoryWindow(dialog.path));
        } else {
            self.open_repository(dialog.path);
        }
    }

    pub fn checkout_remote(
        &mut self,
        remote: String,
        choice: crate::branches::RemoteChoice,
    ) -> bool {
        if let Some(reason) = self.branch_base_blocker() {
            self.workspace.error = Some(reason.into());
            return false;
        }
        if let crate::branches::RemoteChoice::Local(local) = &choice {
            if let Some(branch) = self
                .branches
                .entries
                .iter()
                .find(|r| r.kind == crate::models::RefKind::Local && r.full_name == *local)
            {
                if let Some(path) = &branch.worktree_path {
                    self.branches.remote_checkout = None;
                    self.branches.worktree_checkout = Some(WorktreeCheckoutDialog {
                        branch: branch.name.clone(),
                        path: path.clone(),
                    });
                    self.workspace.error = None;
                    return true;
                }
            }
        }
        let Some(launch) = self.begin_operation("Checking out remote branch…", true) else {
            return false;
        };
        let root = launch.root.clone();
        let started = self.start_background_operation(move |git| {
            let outcome = crate::branches::checkout_remote(git, &root, &remote, &choice);
            WorkerResult::Operation {
                committed: false,
                kind: OperationKind::Checkout,
                outcome,
                snapshot: git::load(git, &root),
            }
        });
        self.finish_operation_launch(launch, started)
    }

    pub fn create_branch(&mut self) {
        if self.create_branch_blocker().is_some() {
            return;
        }
        let name = self.branches.new_branch_name.clone();
        let switch_to = self.branches.switch_to_new_branch;
        let Some(launch) = self.begin_operation("Creating branch…", true) else {
            return;
        };
        let root = launch.root.clone();
        let start = self.branches.create_from_commit.clone();
        let started = self.start_background_operation(move |git| {
            let outcome = crate::branches::create(git, &root, &name, switch_to, start.as_deref());
            let snapshot = git::load(git, &root);
            WorkerResult::Operation {
                committed: false,
                kind: if switch_to {
                    OperationKind::BranchCreatedAndSwitched
                } else {
                    OperationKind::BranchCreated
                },
                outcome,
                snapshot,
            }
        });
        if started {
            self.branches.branch_dialog_open = false;
            self.branches.create_from_commit = None;
        }
        self.finish_operation_launch(launch, started);
    }
}
