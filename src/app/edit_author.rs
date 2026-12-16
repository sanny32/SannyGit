use super::{operation::OperationKind, Action, SannyGitApp, WorkerResult};
use crate::{git, models::RefKind};
use eframe::egui;

pub(crate) struct Dialog {
    root: String,
    branch: String,
    head: String,
    pub(crate) commit: String,
    pub(crate) original_name: String,
    pub(crate) original_email: String,
    pub(crate) name: String,
    pub(crate) email: String,
    pub(crate) viewport: egui::ViewportId,
    pub(crate) visible: bool,
    pub(crate) focus: bool,
}

impl SannyGitApp {
    pub(crate) fn can_edit_commit_author(&self, hash: &str) -> bool {
        self.allows(Action::RefsReady)
            && self.workspace.sequencing == git::Sequencing::None
            && self.workspace.bisect.is_none()
            && git::is_object_id(hash)
            && git::is_object_id(&self.branches.head_commit)
            && self
                .branches
                .entries
                .iter()
                .any(|entry| entry.current && entry.kind == RefKind::Local)
    }

    pub(crate) fn edit_author_dialog_open(&self) -> bool {
        self.dialogs
            .edit_author
            .as_ref()
            .is_some_and(|dialog| dialog.visible)
    }

    pub(crate) fn open_edit_commit_author(&mut self, ctx: &egui::Context, hash: &str) {
        if !self.can_edit_commit_author(hash) {
            return;
        }
        let Some(root) = self.current_repo_path().map(str::to_owned) else {
            return;
        };
        let head = self.branches.head_commit.clone();
        let branch = self.branches.current_branch.clone();
        let dialog = Dialog {
            root,
            branch,
            head,
            commit: hash.to_owned(),
            original_name: String::new(),
            original_email: String::new(),
            name: String::new(),
            email: String::new(),
            viewport: ctx.viewport_id(),
            visible: true,
            focus: true,
        };
        let allow_pushed = self.settings.preferences.allow_modifying_pushed_commits;
        if self.start_worker(move |git| {
            let root = std::path::Path::new(&dialog.root);
            let result = git::check_published(git, root, &dialog.commit, allow_pushed)
                .and_then(|()| git::edit_author::read_author(git, root, &dialog.commit));
            WorkerResult::EditAuthorPrepared(Box::new(dialog), result)
        }) {
            self.workspace.error = None;
            self.workspace.error_dialogs.reopen_source("application");
            self.workspace.status = "Loading commit author…".into();
        }
    }

    pub(super) fn apply_edit_author_prepared(
        &mut self,
        mut dialog: Dialog,
        result: Result<(String, String), String>,
    ) {
        self.workspace.status = "Ready".into();
        if !self.edit_author_target_is_current(&dialog)
            || (dialog.viewport != egui::ViewportId::ROOT
                && !self.history_window().commit_details_open)
        {
            return;
        }
        match result {
            Ok((name, email)) => {
                dialog.original_name.clone_from(&name);
                dialog.original_email.clone_from(&email);
                dialog.name = name;
                dialog.email = email;
                self.dialogs.edit_author = Some(dialog);
            }
            Err(error) => self.workspace.error = Some(error),
        }
    }

    pub(crate) fn edit_author_target_is_current(&self, dialog: &Dialog) -> bool {
        self.can_edit_commit_author(&dialog.commit)
            && self.current_repo_path() == Some(&dialog.root)
            && self.branches.head_commit == dialog.head
            && self.branches.current_branch == dialog.branch
    }

    pub(crate) fn submit_edit_commit_author(&mut self) {
        let Some(dialog) = self
            .dialogs
            .edit_author
            .as_ref()
            .filter(|dialog| dialog.visible)
        else {
            return;
        };
        let unchanged = dialog.name.trim() == dialog.original_name
            && dialog.email.trim() == dialog.original_email;
        if !self.edit_author_target_is_current(dialog)
            || unchanged
            || git::edit_author::validate_author(&dialog.name, &dialog.email).is_err()
        {
            return;
        }
        let (branch, head, commit, name, email) = (
            dialog.branch.clone(),
            dialog.head.clone(),
            dialog.commit.clone(),
            dialog.name.clone(),
            dialog.email.clone(),
        );
        let Some(launch) = self.begin_operation("Saving commit author…", false) else {
            return;
        };
        let root = launch.root.clone();
        let allow_pushed = self.settings.preferences.allow_modifying_pushed_commits;
        let started = self.start_background_operation(move |git| WorkerResult::Operation {
            committed: false,
            kind: OperationKind::CommitAuthorEdited,
            outcome: git::edit_author::execute(
                git,
                &root,
                &branch,
                &head,
                &commit,
                &name,
                &email,
                allow_pushed,
            ),
            snapshot: git::load(git, &root),
        });
        if started {
            if let Some(dialog) = &mut self.dialogs.edit_author {
                dialog.visible = false;
            }
        }
        self.finish_operation_launch(launch, started);
    }
}

#[cfg(test)]
mod tests;
