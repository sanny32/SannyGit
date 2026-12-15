use super::{SannyGitApp, WorkerResult};
use crate::app::operation::OperationKind;
use crate::branches;
use std::path::Path;

#[derive(Clone, Copy)]
pub(crate) enum PickOrRevert {
    CherryPick,
    Revert,
}

impl PickOrRevert {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::CherryPick => "Cherry-Pick",
            Self::Revert => "Revert",
        }
    }

    fn progress(self) -> &'static str {
        match self {
            Self::CherryPick => "Cherry-pick…",
            Self::Revert => "Revert…",
        }
    }

    fn success(self, conflicts: bool, failed: bool) -> OperationKind {
        match (self, conflicts, failed) {
            (_, _, true) => match self {
                Self::CherryPick => OperationKind::CherryPickFailed,
                Self::Revert => OperationKind::RevertFailed,
            },
            (Self::CherryPick, true, false) => OperationKind::CherryPickConflicted,
            (Self::CherryPick, false, false) => OperationKind::CherryPick,
            (Self::Revert, true, false) => OperationKind::RevertConflicted,
            (Self::Revert, false, false) => OperationKind::Revert,
        }
    }

    fn run(
        self,
        git: &crate::git::GitContext,
        root: &Path,
        head: &str,
        branch: &str,
        target: &str,
        mainline: Option<u8>,
    ) -> Result<bool, String> {
        match self {
            Self::CherryPick => crate::cherry_pick::execute(git, root, head, branch, target),
            Self::Revert => crate::revert::execute(git, root, head, branch, target, mainline),
        }
    }
}

#[derive(Clone)]
pub struct RevertMergeDialog {
    pub root: String,
    pub commit: String,
    pub parents: Vec<String>,
    pub expected_head: String,
    pub expected_branch: String,
}

pub(crate) struct CommitConfirmation {
    pub operation: PickOrRevert,
    pub target: RevertMergeDialog,
}

impl SannyGitApp {
    pub fn selected_history_operation_commit(&self) -> Option<String> {
        if !self.merge_allowed() {
            return None;
        }
        let hash = &self.selected_history_commit()?.hash;
        (branches::is_commit_id(hash) && *hash != self.branches.head_commit).then(|| hash.clone())
    }

    pub fn selected_history_checkout_commit(&self) -> Option<String> {
        if !self.allows(super::Action::RefsReady) {
            return None;
        }
        let hash = &self.selected_history_commit()?.hash;
        branches::is_commit_id(hash).then(|| hash.clone())
    }

    pub fn cherry_pick_selected(&mut self) {
        if let Some(commit) = self.selected_history_operation_commit() {
            self.cherry_pick_commit(commit);
        }
    }

    pub fn revert_selected(&mut self) {
        if let Some(commit) = self.selected_history_operation_commit() {
            self.revert_commit(commit);
        }
    }

    pub fn cherry_pick_commit(&mut self, commit: String) {
        if !self.merge_allowed() || !branches::is_commit_id(&commit) {
            return;
        }
        let target = RevertMergeDialog {
            root: self.repository_list.repositories[self.repository_list.selected_repository]
                .path
                .clone(),
            commit,
            parents: Vec::new(),
            expected_head: self.branches.head_commit.clone(),
            expected_branch: self.branches.current_branch.clone(),
        };
        self.request_commit_operation(PickOrRevert::CherryPick, target);
    }

    pub fn revert_commit(&mut self, commit: String) {
        if !self.merge_allowed() || !branches::is_commit_id(&commit) {
            return;
        }
        let root = self.repository_list.repositories[self.repository_list.selected_repository]
            .path
            .clone();
        let expected_head = self.branches.head_commit.clone();
        let expected_branch = self.branches.current_branch.clone();
        if self.start_worker(move |git| {
            let path = Path::new(&root);
            match crate::revert::parent_ids(git, path, &commit) {
                Ok(parents) => WorkerResult::RevertMergeParents(Ok(RevertMergeDialog {
                    root,
                    commit,
                    parents,
                    expected_head,
                    expected_branch,
                })),
                Err(error) => WorkerResult::RevertMergeParents(Err(error)),
            }
        }) {
            self.workspace.status = "Checking revert…".into();
        }
    }

    pub(super) fn apply_revert_merge_parents(&mut self, dialog: RevertMergeDialog) {
        let Some(repository) = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
        else {
            return;
        };
        if repository.path != dialog.root {
            return;
        }
        if dialog.parents.len() > 1 {
            self.dialogs.revert_merge_dialog = Some(dialog);
            self.workspace.status = "Ready".into();
            return;
        }
        self.request_commit_operation(PickOrRevert::Revert, dialog);
    }

    fn request_commit_operation(&mut self, operation: PickOrRevert, target: RevertMergeDialog) {
        if self.settings.preferences.confirm_pick_or_revert {
            self.dialogs.commit_confirmation = Some(CommitConfirmation { operation, target });
            self.workspace.status = "Ready".into();
        } else {
            self.run_commit_operation(operation, target, None);
        }
    }

    pub(crate) fn confirm_commit_operation(&mut self) {
        if let Some(dialog) = self.dialogs.commit_confirmation.take() {
            self.run_commit_operation(dialog.operation, dialog.target, None);
        }
    }

    pub fn confirm_revert_merge_parent(&mut self, parent: u8) {
        let Some(dialog) = self.dialogs.revert_merge_dialog.take() else {
            return;
        };
        if parent == 0 || parent as usize > dialog.parents.len() {
            return;
        }
        self.run_commit_operation(PickOrRevert::Revert, dialog, Some(parent));
    }

    pub fn checkout_commit(&mut self, commit: String) {
        if self.busy() || self.branch_base_blocker().is_some() || !branches::is_commit_id(&commit) {
            return;
        }
        let Some(launch) = self.begin_operation("Checking out commit…", true) else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_background_operation(move |git| {
            let outcome = crate::branches::checkout_commit(git, &root, &commit);
            WorkerResult::Operation {
                committed: false,
                kind: OperationKind::Checkout,
                outcome,
                snapshot: crate::git::load(git, &root),
            }
        });
        self.finish_operation_launch(launch, started);
    }

    pub fn open_branch_at_commit(&mut self, commit: String) {
        if self.busy() || self.branch_base_blocker().is_some() || !branches::is_commit_id(&commit) {
            return;
        }
        self.branches.create_from_commit = Some(commit);
        self.branches.branch_dialog_open = true;
        self.branches.new_branch_name.clear();
    }

    fn run_commit_operation(
        &mut self,
        operation: PickOrRevert,
        target: RevertMergeDialog,
        mainline: Option<u8>,
    ) {
        if !self.merge_allowed()
            || self.repository_list.repositories[self.repository_list.selected_repository].path
                != target.root
        {
            return;
        }
        let Some(launch) = self.begin_operation(operation.progress(), false) else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_background_operation(move |git| {
            let root = Path::new(&root);
            let result = operation.run(
                git,
                root,
                &target.expected_head,
                &target.expected_branch,
                &target.commit,
                mainline,
            );
            let snapshot = crate::git::load(git, root);
            let success = operation.success(result.as_ref() == Ok(&true), result.is_err());
            WorkerResult::Operation {
                committed: false,
                kind: success,
                outcome: result.map(|_| ()),
                snapshot,
            }
        });
        self.finish_operation_launch(launch, started);
    }

    pub(super) fn apply_amend_message_result(&mut self, result: Result<(String, String), String>) {
        match result {
            Ok((head, message)) => {
                self.workspace.commit.begin_amend(head, message);
                self.workspace.status = "Ready to amend last commit".into();
            }
            Err(error) => {
                self.workspace.error = Some(error);
                self.workspace.status = "Could not load last commit".into();
            }
        }
    }

    pub(super) fn apply_revert_merge_parents_result(
        &mut self,
        result: Result<RevertMergeDialog, String>,
    ) {
        match result {
            Ok(dialog) => self.apply_revert_merge_parents(dialog),
            Err(error) => {
                self.workspace.error = Some(error);
                self.workspace.status = "Could not prepare revert".into();
            }
        }
    }
}
