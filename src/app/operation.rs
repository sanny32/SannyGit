//! Typed completion semantics, independent of presentation text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OperationKind {
    BranchRenamed,
    FileRenamed,
    TagCreatedAndPushed,
    TagCreated,
    RefSwitched,
    Checkout,
    BranchCreatedAndSwitched,
    BranchCreated,
    CommitAmended,
    CommitCreated,
    BranchDeleted,
    TagDeleted,
    TagPushed,
    RemoteBranchPushed,
    RemoteBranchDeleted,
    LocalBranchPushed,
    CommitsPushed,
    TrackingUpdated,
    TrackingStopped,
    Reset,
    RemoteConfigurationUpdated,
    FileRestored,
    UntrackedDeleted,
    FilesDiscarded,
    FilesRemoved,
    MergeChangesDiscarded,
    Merge,
    MergeConflicted,
    MergeReady,
    Rebase,
    SquashMerge,
    FastForwardMerge,
    FileStaged,
    IndexUpdated,
    StashSaved,
    StashApplied,
    StashPopped,
    StashDropped,
    StashRenamed,
    Push,
    Sync,
    Fetch,
    Pull,
    IgnoreUpdated,
    ConflictResolved,
    ConflictRecreated,
    CherryPickFailed,
    RevertFailed,
    CherryPickConflicted,
    CherryPick,
    RevertConflicted,
    Revert,
    CherryPickAborted,
    RevertAborted,
    RebaseAborted,
    MergeAborted,
    SequenceConflicted,
    RebaseFailed,
    Complete,
    CherryPickSkipped,
    RevertSkipped,
    RebaseSkipped,
    HunkStaged,
    LinesStaged,
    HunkUnstaged,
    LinesUnstaged,
    HunkDiscarded,
    LinesDiscarded,
}

impl OperationKind {
    pub(super) fn is_stash(self) -> bool {
        matches!(
            self,
            Self::StashSaved
                | Self::StashApplied
                | Self::StashPopped
                | Self::StashDropped
                | Self::StashRenamed
        )
    }

    pub(super) fn creates_branch(self) -> bool {
        matches!(self, Self::BranchCreated | Self::BranchCreatedAndSwitched)
    }

    pub(super) fn message(self) -> &'static str {
        match self {
            Self::BranchRenamed => "Branch renamed",
            Self::FileRenamed => "File renamed",
            Self::TagCreatedAndPushed => "Tag created and pushed",
            Self::TagCreated => "Tag created",
            Self::RefSwitched => "Branch or tag switched",
            Self::Checkout => "Checkout complete",
            Self::BranchCreatedAndSwitched => "Branch created and switched",
            Self::BranchCreated => "Branch created",
            Self::CommitAmended => "Commit amended",
            Self::CommitCreated => "Commit created",
            Self::BranchDeleted => "Branch deleted",
            Self::TagDeleted => "Tag deleted",
            Self::TagPushed => "Tag pushed",
            Self::RemoteBranchPushed => "Remote branch pushed",
            Self::RemoteBranchDeleted => "Remote branch deleted",
            Self::LocalBranchPushed => "Local branch pushed",
            Self::CommitsPushed => "Commits pushed",
            Self::TrackingUpdated => "Branch tracking updated",
            Self::TrackingStopped => "Branch tracking stopped",
            Self::Reset => "Reset complete",
            Self::RemoteConfigurationUpdated => "Remote configuration updated",
            Self::FileRestored => "File restored from index",
            Self::UntrackedDeleted => "Untracked file deleted",
            Self::FilesDiscarded => "Files discarded",
            Self::FilesRemoved => "Files removed",
            Self::MergeChangesDiscarded => "Merge changes discarded",
            Self::Merge => "Merge complete",
            Self::MergeConflicted => "Merge started. Resolve conflicts in the working tree",
            Self::MergeReady => "Merge ready to review and commit",
            Self::Rebase => "Rebase complete",
            Self::SquashMerge => "Squash merge staged. Review and commit",
            Self::FastForwardMerge => "Fast-forward merge complete",
            Self::FileStaged => "File staged",
            Self::IndexUpdated => "Index updated",
            Self::StashSaved => "Stash saved",
            Self::StashApplied => "Stash applied; entry retained",
            Self::StashPopped => "Stash applied and removed",
            Self::StashDropped => "Stash dropped",
            Self::StashRenamed => "Stash renamed",
            Self::Push => "Push complete",
            Self::Sync => "Sync complete",
            Self::Fetch => "Fetch complete",
            Self::Pull => "Pull complete",
            Self::IgnoreUpdated => ".gitignore updated",
            Self::ConflictResolved => "Conflict resolved",
            Self::ConflictRecreated => "Conflict recreated",
            Self::CherryPickFailed => "Cherry-pick failed",
            Self::RevertFailed => "Revert failed",
            Self::CherryPickConflicted => {
                "Cherry-pick started. Resolve conflicts in the working tree"
            }
            Self::CherryPick => "Cherry-pick complete",
            Self::RevertConflicted => "Revert started. Resolve conflicts in the working tree",
            Self::Revert => "Revert complete",
            Self::CherryPickAborted => "Cherry-pick aborted",
            Self::RevertAborted => "Revert aborted",
            Self::RebaseAborted => "Rebase aborted",
            Self::MergeAborted => "Merge aborted",
            Self::SequenceConflicted => "Resolve conflicts in the working tree",
            Self::RebaseFailed => "Rebase failed",
            Self::Complete => "Operation complete",
            Self::CherryPickSkipped => "Cherry-pick skipped",
            Self::RevertSkipped => "Revert skipped",
            Self::RebaseSkipped => "Rebase step skipped",
            Self::HunkStaged => "Hunk staged",
            Self::LinesStaged => "Lines staged",
            Self::HunkUnstaged => "Hunk unstaged",
            Self::LinesUnstaged => "Lines unstaged",
            Self::HunkDiscarded => "Hunk discarded",
            Self::LinesDiscarded => "Lines discarded",
        }
    }
    pub(super) fn code(self) -> &'static str {
        match self {
            Self::BranchRenamed => "branch_renamed",
            Self::FileRenamed => "file_renamed",
            Self::TagCreatedAndPushed => "tag_created_and_pushed",
            Self::TagCreated => "tag_created",
            Self::RefSwitched => "ref_switched",
            Self::Checkout => "checkout",
            Self::BranchCreatedAndSwitched => "branch_created_and_switched",
            Self::BranchCreated => "branch_created",
            Self::CommitAmended => "commit_amended",
            Self::CommitCreated => "commit_created",
            Self::BranchDeleted => "branch_deleted",
            Self::TagDeleted => "tag_deleted",
            Self::TagPushed => "tag_pushed",
            Self::RemoteBranchPushed => "remote_branch_pushed",
            Self::RemoteBranchDeleted => "remote_branch_deleted",
            Self::LocalBranchPushed => "local_branch_pushed",
            Self::CommitsPushed => "commits_pushed",
            Self::TrackingUpdated => "tracking_updated",
            Self::TrackingStopped => "tracking_stopped",
            Self::Reset => "reset",
            Self::RemoteConfigurationUpdated => "remote_configuration_updated",
            Self::FileRestored => "file_restored",
            Self::UntrackedDeleted => "untracked_deleted",
            Self::FilesDiscarded => "files_discarded",
            Self::FilesRemoved => "files_removed",
            Self::MergeChangesDiscarded => "merge_changes_discarded",
            Self::Merge => "merge",
            Self::MergeConflicted => "merge_conflicted",
            Self::MergeReady => "merge_ready",
            Self::Rebase => "rebase",
            Self::SquashMerge => "squash_merge",
            Self::FastForwardMerge => "fast_forward_merge",
            Self::FileStaged => "file_staged",
            Self::IndexUpdated => "index_updated",
            Self::StashSaved => "stash_saved",
            Self::StashApplied => "stash_applied",
            Self::StashPopped => "stash_popped",
            Self::StashDropped => "stash_dropped",
            Self::StashRenamed => "stash_renamed",
            Self::Push => "push",
            Self::Sync => "sync",
            Self::Fetch => "fetch",
            Self::Pull => "pull",
            Self::IgnoreUpdated => "ignore_updated",
            Self::ConflictResolved => "conflict_resolved",
            Self::ConflictRecreated => "conflict_recreated",
            Self::CherryPickFailed => "cherry_pick_failed",
            Self::RevertFailed => "revert_failed",
            Self::CherryPickConflicted => "cherry_pick_conflicted",
            Self::CherryPick => "cherry_pick",
            Self::RevertConflicted => "revert_conflicted",
            Self::Revert => "revert",
            Self::CherryPickAborted => "cherry_pick_aborted",
            Self::RevertAborted => "revert_aborted",
            Self::RebaseAborted => "rebase_aborted",
            Self::MergeAborted => "merge_aborted",
            Self::SequenceConflicted => "sequence_conflicted",
            Self::RebaseFailed => "rebase_failed",
            Self::Complete => "complete",
            Self::CherryPickSkipped => "cherry_pick_skipped",
            Self::RevertSkipped => "revert_skipped",
            Self::RebaseSkipped => "rebase_skipped",
            Self::HunkStaged => "hunk_staged",
            Self::LinesStaged => "lines_staged",
            Self::HunkUnstaged => "hunk_unstaged",
            Self::LinesUnstaged => "lines_unstaged",
            Self::HunkDiscarded => "hunk_discarded",
            Self::LinesDiscarded => "lines_discarded",
        }
    }
}

impl From<crate::remotes::Operation> for OperationKind {
    fn from(operation: crate::remotes::Operation) -> Self {
        match operation {
            crate::remotes::Operation::Fetch => Self::Fetch,
            crate::remotes::Operation::Pull => Self::Pull,
            crate::remotes::Operation::Push => Self::Push,
            crate::remotes::Operation::Sync => Self::Sync,
        }
    }
}

impl std::fmt::Display for OperationKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}

impl super::SannyGitApp {
    pub(super) fn apply_operation_result(
        &mut self,
        committed: bool,
        success: OperationKind,
        outcome: Result<(), String>,
        snapshot: Result<crate::git::Snapshot, String>,
        duration_ms: Option<u128>,
    ) {
        use std::sync::atomic::Ordering;

        let managing_refs = matches!(
            success,
            OperationKind::BranchDeleted
                | OperationKind::TagDeleted
                | OperationKind::TagPushed
                | OperationKind::RemoteBranchPushed
                | OperationKind::RemoteBranchDeleted
                | OperationKind::LocalBranchPushed
                | OperationKind::CommitsPushed
                | OperationKind::TrackingUpdated
                | OperationKind::TrackingStopped
                | OperationKind::Reset
                | OperationKind::RemoteConfigurationUpdated
        );
        let discarding = matches!(
            success,
            OperationKind::FileRestored
                | OperationKind::UntrackedDeleted
                | OperationKind::FilesDiscarded
                | OperationKind::FilesRemoved
                | OperationKind::MergeChangesDiscarded
        );
        let operation_succeeded = outcome.is_ok();
        let cancellation_requested = self
            .manager
            .cancel
            .as_ref()
            .is_some_and(|cancel| cancel.load(Ordering::Relaxed));
        {
            let mut event = if operation_succeeded {
                crate::logging::Event::new(
                    crate::logging::Level::Info,
                    crate::logging::Category::Job,
                    "job.finished",
                )
                .outcome(crate::logging::Outcome::Ok)
                .detail(success.message())
            } else {
                let err_summary = outcome
                    .as_ref()
                    .err()
                    .and_then(|err| err.lines().next())
                    .unwrap_or("Operation failed");
                crate::logging::Event::new(
                    crate::logging::Level::Error,
                    crate::logging::Category::Job,
                    "job.failed",
                )
                .outcome(if cancellation_requested {
                    crate::logging::Outcome::Cancelled
                } else {
                    crate::logging::Outcome::Err
                })
                .detail(err_summary)
            }
            .repo_opt(self.current_repo_path())
            .branch_opt(self.current_branch_name())
            .field("action", success.code());
            if let Some(ms) = duration_ms {
                event = event.duration_ms(ms);
            }
            crate::logging::emit(event);
        }
        if matches!(
            success,
            OperationKind::Merge
                | OperationKind::MergeConflicted
                | OperationKind::MergeReady
                | OperationKind::Rebase
        ) && operation_succeeded
        {
            self.dialogs.merge_dialog = None;
        }
        if operation_succeeded
            && success == OperationKind::FileStaged
            && self.settings.preferences.staged_only_after_staging
        {
            self.workspace.commit.contents = crate::git::CommitContents::Staged;
        }
        if operation_succeeded && success.is_stash() {
            self.dialogs.stash_dialog = None;
        } else if success.is_stash() {
            if let Some(dialog) = &mut self.dialogs.stash_dialog {
                dialog.invalidate_preview();
                dialog.entries_current = false;
                dialog.reload_pending = true;
            }
        }
        let hidden_remote = matches!(success, OperationKind::Push | OperationKind::Sync)
            && self.remote_confirmation_hidden();
        if matches!(
            success,
            OperationKind::Fetch | OperationKind::Pull | OperationKind::Push | OperationKind::Sync
        ) {
            self.manager.cancel = None;
            if outcome.is_ok() {
                let checked_upstream = self.dialogs.network_dialog.as_ref().map_or_else(
                    || {
                        success == OperationKind::Fetch
                            && self
                                .tracking
                                .status
                                .as_ref()
                                .is_some_and(|status| status.remote.is_some())
                    },
                    |dialog| {
                        dialog.set_upstream
                            || self.tracking.status.as_ref().is_some_and(|status| {
                                status.remote.as_deref() == Some(dialog.remote.as_str())
                                    && (success == OperationKind::Fetch
                                        || status.remote_ref.as_deref()
                                            == Some(
                                                format!("refs/heads/{}", dialog.branch).as_str(),
                                            ))
                            })
                    },
                );
                if checked_upstream {
                    self.tracking.checked = true;
                    self.tracking.error = None;
                }
                self.dialogs.network_dialog = None;
            }
        }
        if outcome.is_ok() && success == OperationKind::BranchRenamed {
            if let Some(dialog) = self.branches.rename_branch_dialog.take() {
                self.branches.selected_branch = format!("refs/heads/{}", dialog.name);
                self.branches.selected_ref_group = None;
                self.branches.clear_stash_selection();
            }
        }
        if success == OperationKind::TagCreatedAndPushed {
            self.manager.cancel = None;
        }
        if outcome.is_ok()
            && matches!(
                success,
                OperationKind::TagCreated | OperationKind::TagCreatedAndPushed
            )
        {
            self.branches.selected_branch = format!("refs/tags/{}", self.branches.new_tag_name);
            self.branches.selected_ref_group = None;
            self.branches.clear_stash_selection();
            self.branches.tag_dialog_open = false;
            self.branches.new_tag_name.clear();
            self.branches.new_tag_message.clear();
        }
        if committed {
            self.workspace.commit.finish_commit();
            self.remember_commit_draft();
        }
        if outcome.is_ok() && success.creates_branch() {
            self.branches.branch_dialog_open = false;
            self.branches.new_branch_name.clear();
        }
        if outcome.is_ok() && success == OperationKind::Checkout {
            self.branches.remote_checkout = None;
        }
        let refresh_error = match snapshot {
            Ok(snapshot) => {
                self.apply_snapshot(snapshot);
                if operation_succeeded {
                    self.workspace.history.reveal_head_on_reload();
                }
                None
            }
            Err(error) => {
                self.set_view_current(false);
                Some(format!(
                    "Could not refresh repository: {error}. Refresh before further operations."
                ))
            }
        };
        match outcome {
            Ok(()) => {
                self.workspace.status = if success == OperationKind::Pull
                    && self.workspace.sequencing == crate::git::Sequencing::Merge
                {
                    "Pull started. Resolve conflicts in the working tree".into()
                } else {
                    success.message().into()
                };
                self.workspace.error = refresh_error.map(|error| format!("{success}. {error}"));
            }
            Err(error) => {
                self.workspace.status = if cancellation_requested {
                    "Cancellation requested; verify local and remote state before retrying"
                } else {
                    "Operation failed"
                }
                .into();
                let error = if cancellation_requested {
                    format!("{error}\nCancellation does not roll back local or remote changes.")
                } else {
                    error
                };
                self.workspace.error = Some(match refresh_error {
                    Some(refresh) => format!("{error}\n{refresh}"),
                    None => error,
                });
            }
        }
        if !self.view_is_current() {
            self.workspace
                .status
                .push_str("; refresh required before further operations");
        }
        if operation_succeeded && success == OperationKind::IgnoreUpdated {
            self.dialogs.ignore_dialog = None;
        }
        if discarding {
            self.finish_discard(operation_succeeded);
        }
        if operation_succeeded
            && matches!(
                success,
                OperationKind::ConflictResolved | OperationKind::ConflictRecreated
            )
        {
            self.dialogs.conflict_dialog = None;
        }
        if managing_refs {
            self.finish_ref_operation(success, operation_succeeded);
        }
        if hidden_remote {
            self.dialogs.network_dialog = None;
        }
    }
}
