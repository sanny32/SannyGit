//! Dispatch explicit commit actions outside the journal renderer.
use super::SannyGitApp;
use eframe::egui;

#[derive(Clone)]
pub(crate) enum CommitAction {
    Log(String),
    Merge(String),
    Rebase(String),
    CherryPick(String),
    Revert(String),
    Checkout(String),
    AddBranch(String),
    AddTag(String),
    UseMessage(String),
    EditMessage(String),
    ExplainCommit(String),
    EditAuthor(String),
    EditNote(String),
    Modify(String),
    Split(String),
    Squash(String),
    RebaseInteractiveFrom(String),
    CompareWithHead,
    SetComparison(String),
    CompareWithComparison,
    ClearComparison,
    Reset(String),
    ResetAdvanced(String),
    PushUpTo(String),
    CopyMessage(String),
    CopyId(String),
}

impl CommitAction {
    pub(crate) fn shortcut_id(&self) -> Option<&'static str> {
        Some(match self {
            Self::Log(_) => "query.log",
            Self::Merge(_) => "branch.merge",
            Self::Rebase(_) => "branch.rebase_head_to",
            Self::CherryPick(_) => "branch.cherry_pick",
            Self::Revert(_) => "branch.revert",
            Self::AddBranch(_) => "branch.create",
            Self::AddTag(_) => "branch.add_tag",
            Self::Reset(_) => "local.reset",
            Self::ResetAdvanced(_) => "local.reset_advanced",
            Self::PushUpTo(_) => "remote.push_up_to",
            Self::EditMessage(_) => "branch.edit_commit_message",
            Self::EditAuthor(_) => "branch.edit_commit_author",
            Self::EditNote(_) => "commit.git_note",
            Self::Modify(_) => "branch.modify_commit",
            Self::Split(_) => "branch.split_commit",
            Self::Squash(_) => "branch.squash_commits",
            Self::RebaseInteractiveFrom(_) => "branch.rebase_interactive_from",
            Self::UseMessage(_) => "local.use_commit_message",
            Self::CopyMessage(_) => "edit.copy_message",
            Self::CopyId(_) => "edit.copy_id",
            _ => return None,
        })
    }
}

impl SannyGitApp {
    pub(crate) fn apply_commit_action(
        &mut self,
        ctx: &egui::Context,
        action: CommitAction,
        history_window: bool,
    ) -> Option<String> {
        match action {
            CommitAction::Log(hash) if !history_window => {
                if self.open_commit_history(&hash) {
                    return Some(hash);
                }
            }
            CommitAction::Log(hash) => {
                if self
                    .workspace
                    .history
                    .commits
                    .iter()
                    .any(|commit| commit.hash == hash)
                {
                    self.select_commit(hash.clone());
                    self.workspace.history.commit_details_open = true;
                    self.workspace.history.reveal_commit = Some(hash);
                }
            }
            CommitAction::Merge(hash) => self.open_merge_commit(hash),
            CommitAction::Rebase(hash) => self.open_rebase_commit(hash),
            CommitAction::CherryPick(hash) => self.cherry_pick_commit(hash),
            CommitAction::Revert(hash) => self.revert_commit(hash),
            CommitAction::Checkout(hash) => self.checkout_commit(hash),
            CommitAction::AddBranch(hash) => self.open_branch_at_commit(hash),
            CommitAction::AddTag(hash) => self.open_tag_dialog(Some(hash)),
            CommitAction::EditMessage(hash) => self.open_edit_commit_message(ctx, &hash),
            CommitAction::ExplainCommit(hash) => self.start_ai_explain_commit(ctx, hash),
            CommitAction::EditAuthor(hash) => self.open_edit_commit_author(ctx, &hash),
            CommitAction::EditNote(hash) => self.open_commit_note(ctx, &hash),
            CommitAction::Modify(hash) => {
                self.open_modify_or_split(ctx, super::interactive_rebase::ModifyKind::Modify, &hash)
            }
            CommitAction::Split(hash) => {
                self.open_modify_or_split(ctx, super::interactive_rebase::ModifyKind::Split, &hash)
            }
            CommitAction::Squash(hash) => self.open_squash(ctx, &hash),
            CommitAction::RebaseInteractiveFrom(hash) => self.open_interactive_rebase(ctx, &hash),
            CommitAction::UseMessage(message) => {
                if self.can_use_commit_message(&message) {
                    self.workspace.commit.message = message;
                    self.workspace.commit.last_generation_tokens = None;
                }
            }
            CommitAction::CompareWithHead => self.compare_selected_with_head(),
            CommitAction::SetComparison(hash) => self.set_comparison_commit(hash),
            CommitAction::CompareWithComparison => self.compare_selected_with_marker(),
            CommitAction::ClearComparison => self.clear_commit_comparison(),
            CommitAction::Reset(hash) => self.open_commit_reset(hash),
            CommitAction::ResetAdvanced(hash) => self.open_advanced_commit_reset(hash),
            CommitAction::PushUpTo(hash) => self.open_push_up_to(hash),
            CommitAction::CopyMessage(message) => crate::app::copy_to_clipboard(ctx, message),
            CommitAction::CopyId(hash) => ctx.copy_text(hash),
        }
        None
    }

    pub(crate) fn can_use_commit_message(&self, message: &str) -> bool {
        self.allows(super::Action::MutateOpen) && !message.trim().is_empty()
    }

    pub fn staging_allowed(&self, index: usize, staged: bool) -> bool {
        !self.busy()
            && self.view_is_current()
            && self
                .repository_list
                .repositories
                .get(self.repository_list.selected_repository)
                .is_some()
            && self.workspace.changes.get(index).is_some_and(|c| {
                if c.kind == crate::models::ChangeKind::Conflicted {
                    self.workspace.merging && staged
                } else if staged {
                    c.unstaged
                } else {
                    !self.workspace.merging && c.staged
                }
            })
    }

    pub fn set_staged(&mut self, index: usize, staged: bool) {
        if !self.staging_allowed(index, staged) {
            return;
        }
        self.update_index(vec![self.workspace.changes[index].path.clone()], staged);
    }

    pub fn amend_blocker(&self) -> Option<&'static str> {
        if self.busy() {
            Some("Wait for the current operation to finish")
        } else if self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .is_none()
        {
            Some("Open a repository first")
        } else if self.workspace.commit.amend {
            None
        } else if !self.view_is_current() || !self.branches.current {
            Some("Refresh the repository before amending")
        } else if self.workspace.merging {
            Some("Finish the merge before amending")
        } else if !self.branches.branch_head_exists {
            Some("There is no commit to amend")
        } else {
            None
        }
    }

    pub fn set_amend(&mut self, enabled: bool) {
        if self.amend_blocker().is_some() || enabled == self.workspace.commit.amend {
            return;
        }
        if !enabled {
            self.workspace.commit.cancel_amend();
            return;
        }
        let root = std::path::PathBuf::from(
            &self.repository_list.repositories[self.repository_list.selected_repository].path,
        );
        self.workspace.error = None;
        self.workspace.error_dialogs.reopen_source("application");
        self.workspace.status = "Loading last commit message…".into();
        let allow_pushed = self.settings.preferences.allow_modifying_pushed_commits;
        self.start_worker(move |git| {
            let result = crate::git::amend_message(git, &root).and_then(|(head, message)| {
                crate::git::check_published(git, &root, &head, allow_pushed)?;
                Ok((head, message))
            });
            super::WorkerResult::AmendMessage(result)
        });
    }

    pub fn commit_blocker(&self) -> Option<&'static str> {
        if self.busy() {
            Some("Wait for the current operation to finish")
        } else if self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .is_none()
        {
            Some("Open a repository first")
        } else if !self.view_is_current() {
            Some("Refresh the repository before committing")
        } else if self
            .workspace
            .changes
            .iter()
            .any(|c| c.kind == crate::models::ChangeKind::Conflicted)
        {
            Some("Resolve all conflicts before committing")
        } else if self.workspace.commit.amend && self.workspace.commit.amend_head.is_none() {
            Some("Load the last commit before amending")
        } else if self.workspace.merging && self.workspace.commit.amend {
            Some("Turn off Amend to finish the merge")
        } else if self.workspace.changes.is_empty()
            && !self.workspace.commit.amend
            && !self.workspace.merging
        {
            Some("There are no changes to commit")
        } else if self.workspace.commit.contents == crate::git::CommitContents::Staged
            && !self.workspace.commit.amend
            && !self.workspace.merging
            && !self.workspace.changes.iter().any(|c| c.staged)
        {
            Some("There are no staged changes to commit")
        } else if self.workspace.commit.message.trim().is_empty() {
            Some("Enter a commit message")
        } else if self.workspace.commit.message.contains('\0')
            || self.workspace.commit.message.len() > 65_536
        {
            Some("Use a message without NUL characters and no larger than 64 KiB")
        } else {
            None
        }
    }

    pub fn create_commit(&mut self) {
        if self.commit_blocker().is_some() {
            return;
        }
        let message = self.workspace.commit.message.clone();
        let contents = self.workspace.commit.contents;
        let amend_head = self
            .workspace
            .commit
            .amend_head
            .clone()
            .filter(|_| self.workspace.commit.amend);
        let Some(launch) = self.begin_operation(
            if amend_head.is_some() {
                "Amending last commit…"
            } else {
                "Creating commit…"
            },
            false,
        ) else {
            return;
        };
        let root = launch.root.clone();
        let allow_pushed = self.settings.preferences.allow_modifying_pushed_commits;
        let started = self.start_worker(move |git| {
            let outcome = if let Some(head) = &amend_head {
                crate::git::amend_commit(git, &root, &message, head, contents, allow_pushed)
            } else {
                crate::git::commit(git, &root, &message, contents)
            };
            let committed = outcome.is_ok();
            let snapshot = crate::git::load(git, &root);
            super::WorkerResult::Operation {
                committed,
                kind: if amend_head.is_some() {
                    super::operation::OperationKind::CommitAmended
                } else {
                    super::operation::OperationKind::CommitCreated
                },
                outcome,
                snapshot,
            }
        });
        self.finish_operation_launch(launch, started);
    }
}
