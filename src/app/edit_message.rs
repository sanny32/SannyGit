use super::{operation::OperationKind, Action, SannyGitApp, WorkerResult};
use crate::{git, models::RefKind};
use eframe::egui;

pub(crate) struct Dialog {
    root: String,
    branch: String,
    head: String,
    pub(crate) commit: String,
    pub(crate) original: String,
    pub(crate) message: String,
    pub(crate) viewport: egui::ViewportId,
    pub(crate) visible: bool,
    pub(crate) focus: bool,
}

impl SannyGitApp {
    pub(crate) fn can_edit_commit_message(&self, hash: &str) -> bool {
        self.allows(Action::RefsReady)
            && self.workspace.sequencing == git::Sequencing::None
            && git::is_object_id(hash)
            && git::is_object_id(&self.branches.head_commit)
            && self
                .branches
                .entries
                .iter()
                .any(|entry| entry.current && entry.kind == RefKind::Local)
    }

    pub(crate) fn edit_message_dialog_open(&self) -> bool {
        self.dialogs
            .edit_message
            .as_ref()
            .is_some_and(|dialog| dialog.visible)
    }

    pub(crate) fn open_edit_commit_message(&mut self, ctx: &egui::Context, hash: &str) {
        if !self.can_edit_commit_message(hash) {
            return;
        }
        let Some(root) = self.current_repo_path().map(str::to_owned) else {
            return;
        };
        let Some(commit) = self
            .workspace
            .history
            .commits
            .iter()
            .chain(self.history_window().commits.iter())
            .find(|commit| commit.hash == hash)
        else {
            return;
        };
        let head = self.branches.head_commit.clone();
        let branch = self.branches.current_branch.clone();
        let original = commit.message.replace("\r\n", "\n");
        let draft = self.dialogs.edit_message.take().filter(|dialog| {
            dialog.root == root
                && dialog.commit == hash
                && dialog.head == head
                && dialog.branch == branch
        });
        let message = draft.map_or_else(|| original.clone(), |dialog| dialog.message);
        self.dialogs.edit_message = Some(Dialog {
            root,
            branch,
            head,
            commit: hash.to_owned(),
            original,
            message,
            viewport: ctx.viewport_id(),
            visible: true,
            focus: true,
        });
    }

    pub(crate) fn edit_message_target_is_current(&self, dialog: &Dialog) -> bool {
        self.can_edit_commit_message(&dialog.commit)
            && self.current_repo_path() == Some(&dialog.root)
            && self.branches.head_commit == dialog.head
            && self.branches.current_branch == dialog.branch
    }

    pub(crate) fn submit_edit_commit_message(&mut self) {
        let Some(dialog) = self
            .dialogs
            .edit_message
            .as_ref()
            .filter(|dialog| dialog.visible)
        else {
            return;
        };
        if !self.edit_message_target_is_current(dialog)
            || dialog.message == dialog.original
            || git::validate_message(&dialog.message).is_err()
        {
            return;
        }
        let (branch, head, commit, message) = (
            dialog.branch.clone(),
            dialog.head.clone(),
            dialog.commit.clone(),
            dialog.message.clone(),
        );
        let Some(launch) = self.begin_operation("Saving commit message…", false) else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_background_operation(move |git| WorkerResult::Operation {
            committed: false,
            kind: OperationKind::CommitMessageEdited,
            outcome: git::edit_message::execute(git, &root, &branch, &head, &commit, &message),
            snapshot: git::load(git, &root),
        });
        if started {
            if let Some(dialog) = &mut self.dialogs.edit_message {
                dialog.visible = false;
            }
        }
        self.finish_operation_launch(launch, started);
    }
}
