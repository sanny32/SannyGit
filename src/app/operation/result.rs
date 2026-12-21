use super::OperationKind;

impl crate::app::SannyGitApp {
    pub(in crate::app) fn log_index_result(&self, staged: bool, duration_ms: Option<u128>) {
        let name = if staged {
            "index.staged"
        } else {
            "index.unstaged"
        };
        crate::logging::emit(self.timed_event(
            crate::logging::Level::Info,
            crate::logging::Category::Job,
            name,
            crate::logging::Outcome::Ok,
            duration_ms,
        ));
    }

    pub(in crate::app) fn apply_operation_result(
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
                dialog.invalidate_entry_files();
                dialog.entries_current = false;
                dialog.reload_pending = true;
            }
        }
        let hidden_remote = matches!(
            success,
            OperationKind::Push | OperationKind::Sync | OperationKind::Fetch
        ) && self.remote_confirmation_hidden();
        if matches!(
            success,
            OperationKind::Fetch
                | OperationKind::FetchMore
                | OperationKind::SetDepth
                | OperationKind::Pull
                | OperationKind::Push
                | OperationKind::Sync
        ) {
            self.manager.cancel = None;
            if outcome.is_ok() {
                let is_fetch_like = matches!(
                    success,
                    OperationKind::Fetch | OperationKind::FetchMore | OperationKind::SetDepth
                );
                let checked_upstream = self.dialogs.network_dialog.as_ref().map_or_else(
                    || {
                        is_fetch_like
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
                                    && (is_fetch_like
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
            self.branches.tag_template_reader = None;
            self.branches.new_tag_name.clear();
            self.branches.new_tag_message.clear();
        }
        if operation_succeeded && success == OperationKind::CommitMessageEdited {
            self.dialogs.edit_message = None;
        }
        if operation_succeeded
            && matches!(
                success,
                OperationKind::CommitMessageEdited | OperationKind::CommitUndone
            )
            && self.workspace.commit.amend
        {
            self.workspace.commit.cancel_amend();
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
                let message = format!(
                    "Could not refresh repository: {error}. Refresh before further operations."
                );
                if let Some(path) = self.current_repo_path().map(str::to_owned) {
                    self.mark_status_degraded(&path, &message);
                }
                Some(message)
            }
        };
        match outcome {
            Ok(()) => {
                self.workspace.status = if success == OperationKind::Pull
                    && self.workspace.sequencing == crate::git::Sequencing::Merge
                {
                    "Pull started. Resolve conflicts in the working tree".into()
                } else if success == OperationKind::Sync
                    && refresh_error.is_none()
                    && self.workspace.sequencing == crate::git::Sequencing::Merge
                {
                    OperationKind::MergeConflicted.message().into()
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
