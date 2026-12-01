use super::operation::OperationKind;
use super::{
    commit_ops, merge, ref_management, repositories, stash, working_tree, AiConnectionStatus,
    SannyGitApp,
};
use crate::logging;

pub(super) enum WorkerResult {
    ConflictReview(Result<Box<crate::conflict::Review>, String>),
    IndexPathsUpdated {
        staged: bool,
        paths: Vec<String>,
        changes: Vec<crate::models::ChangeFile>,
    },
    IndexDiffUpdated {
        diff: working_tree::FileDiff,
        ignore_whitespace: bool,
    },
    Index {
        staged: bool,
        outcome: Result<(), String>,
        update: working_tree::Update,
    },
    /// Unstage finished. Row flags were already published; no full status snapshot.
    IndexFinished {
        staged: bool,
        outcome: Result<(), String>,
    },
    DiscardBatchPrepared {
        root: String,
        paths: Vec<String>,
        result: Result<Vec<crate::discard::Prepared>, String>,
    },
    MergeDetails {
        root: String,
        result: Result<merge::Snapshot, String>,
    },
    PushUpToDetails {
        root: String,
        result: Result<crate::remotes::PushUpToPreview, String>,
    },
    RefDetails {
        root: String,
        result: Box<ref_management::ResultMessage>,
    },
    TagPushSelection {
        root: String,
        source: String,
        preferred_remote: Option<String>,
        /// The probe does not change the repository, so the view freshness from
        /// before the worker is restored when this result is applied.
        restore_view: bool,
    },
    DiscardPrepared {
        root: String,
        path: String,
        result: Result<crate::discard::Prepared, String>,
    },
    Stash {
        path: String,
        result: Box<stash::ResultMessage>,
    },
    RemoteInfo {
        operation: crate::remotes::Operation,
        result: Result<crate::remotes::State, String>,
    },
    RepositoryTask(Box<repositories::ResultMessage>),
    Refs {
        path: String,
        result: Result<crate::models::RefSnapshot, String>,
    },
    History {
        path: String,
        all: bool,
        generation: u64,
        append: bool,
        result: Result<crate::history::Page, String>,
    },
    CommitFiles {
        path: String,
        hash: String,
        generation: u64,
        result: Result<Vec<crate::history::CommitFile>, String>,
    },
    CommitPatch {
        path: String,
        file: String,
        generation: u64,
        hash: String,
        result: Result<crate::models::DiffPreview, String>,
    },
    CommitMessage {
        result: Result<crate::llm::GenerationResult, String>,
        config: crate::llm::Config,
        repository: Option<String>,
        repository_path: Option<String>,
    },
    AiConnection {
        sign_in: bool,
        result: Result<String, String>,
    },
    CopilotConnection {
        sign_in: bool,
        result: Result<String, String>,
    },
    AmendMessage(Result<(String, String), String>),
    Repository(Result<crate::git::Snapshot, String>),
    Operation {
        committed: bool,
        kind: OperationKind,
        outcome: Result<(), String>,
        snapshot: Result<crate::git::Snapshot, String>,
    },
    RevertMergeParents(Result<commit_ops::RevertMergeDialog, String>),
    CommitCompare {
        path: String,
        from: String,
        to: String,
        generation: u64,
        result: Result<crate::models::DiffPreview, String>,
    },
    Diff {
        index: usize,
        result: Result<(String, crate::models::DiffPreview), String>,
    },
}

impl SannyGitApp {
    pub(super) fn poll_worker(&mut self) {
        if let Some(result) = Self::poll_reader(&mut self.tasks.generation_worker) {
            let active = self.tasks.generation_operation.take();
            let duration_ms = active.as_ref().map(|op| op.started.elapsed().as_millis());
            let _scope = active.map(|op| logging::enter_operation(op.context));
            match result {
                Ok(result) => self.apply_worker_result_timed(result, duration_ms),
                Err(error) => {
                    logging::emit(
                        self.timed_event(
                            logging::Level::Error,
                            logging::Category::Llm,
                            "llm.generate_finished",
                            logging::Outcome::WorkerError,
                            duration_ms,
                        )
                        .detail(&error),
                    );
                    self.workspace.commit.generating_message = false;
                    self.workspace.commit.generation_cancel = None;
                    self.workspace.error = Some(error);
                    self.workspace.status = "Could not generate commit message".into();
                }
            }
        }
        let Some(receiver) = &self.tasks.worker else {
            return;
        };
        let result = match receiver.poll_next() {
            Some(Ok(result)) => result,
            None => return,
            Some(Err(())) => {
                self.tasks.worker = None;
                let active = self.tasks.worker_operation.take();
                let duration_ms = active.as_ref().map(|op| op.started.elapsed().as_millis());
                let _scope = active.map(|op| logging::enter_operation(op.context));
                logging::emit(self.timed_event(
                    logging::Level::Error,
                    logging::Category::Job,
                    "job.worker_stopped",
                    logging::Outcome::WorkerError,
                    duration_ms,
                ));
                if self.settings.settings_window.chatgpt_status
                    == AiConnectionStatus::ChangingSession
                {
                    self.settings.settings_window.chatgpt_status = AiConnectionStatus::Unknown;
                }
                if self.settings.settings_window.copilot_status
                    == AiConnectionStatus::ChangingSession
                {
                    self.settings.settings_window.copilot_status = AiConnectionStatus::Unknown;
                }
                self.workspace.background_progress_only = false;
                self.workspace.commit.generating_message = false;
                self.workspace.commit.generation_cancel = None;
                self.manager.cancel = None;
                self.workspace.error = Some("Background worker stopped unexpectedly".into());
                if self.branches.loading && !self.branches.pending {
                    self.branches.loading = false;
                    self.branches.current = false;
                    self.branches.error = self.workspace.error.clone();
                }
                if self.workspace.history.history_loading && !self.workspace.history.history_pending
                {
                    self.workspace.history.history_loading = false;
                    self.workspace.history.history_session.cancel = None;
                    self.workspace.history.history_error = self.workspace.error.clone();
                }
                if self.workspace.history.commit_details_open
                    && self.workspace.history.loaded_commit.is_some()
                    && self.workspace.history.commit_preview.is_none()
                {
                    self.workspace.history.commit_preview_error = self.workspace.error.clone();
                }
                self.workspace.status = "Operation failed".into();
                self.finish_discard(false);
                if self
                    .dialogs
                    .conflict_dialog
                    .as_ref()
                    .is_some_and(|dialog| dialog.review.is_none())
                {
                    self.dialogs.conflict_dialog = None;
                }
                self.ref_worker_failed();
                if self.remote_confirmation_hidden() {
                    self.finish_hidden_remote();
                }
                return;
            }
        };
        let (duration_ms, _scope) = if !matches!(
            result,
            WorkerResult::IndexPathsUpdated { .. } | WorkerResult::IndexDiffUpdated { .. }
        ) {
            self.tasks.worker = None;
            self.workspace.background_progress_only = false;
            let active = self.tasks.worker_operation.take();
            let duration_ms = active.as_ref().map(|op| op.started.elapsed().as_millis());
            let scope = active.map(|op| logging::enter_operation(op.context));
            (duration_ms, scope)
        } else {
            (None, None)
        };
        self.apply_worker_result_timed(result, duration_ms);
    }

    pub(super) fn apply_worker_result(&mut self, result: WorkerResult) {
        self.apply_worker_result_timed(result, None);
    }

    fn apply_worker_result_timed(&mut self, result: WorkerResult, duration_ms: Option<u128>) {
        let log_index = |app: &Self, staged: bool| {
            let name = if staged {
                "index.staged"
            } else {
                "index.unstaged"
            };
            logging::emit(app.timed_event(
                logging::Level::Info,
                logging::Category::Job,
                name,
                logging::Outcome::Ok,
                duration_ms,
            ));
        };
        match result {
            WorkerResult::ConflictReview(result) => self.finish_conflict_review(result),
            WorkerResult::IndexPathsUpdated {
                staged,
                paths,
                changes,
            } => self.show_updated_index_paths(staged, paths, changes),
            WorkerResult::IndexDiffUpdated {
                diff,
                ignore_whitespace,
            } => self.apply_early_index_diff(diff, ignore_whitespace),
            WorkerResult::Index {
                staged,
                outcome,
                update,
            } => {
                if outcome.is_ok() {
                    log_index(self, staged);
                }
                self.apply_index_update(update, staged, outcome);
            }
            WorkerResult::IndexFinished { staged, outcome } => {
                if let Err(error) = outcome {
                    self.set_view_current(false);
                    self.workspace.status = "Operation failed".into();
                    // Refresh clears a stale error, so put this failure back afterwards.
                    self.refresh_working_tree();
                    self.workspace.error = Some(error);
                } else {
                    log_index(self, staged);
                    self.set_view_current(true);
                    // Reconcile a clean worktree without blocking the checkbox.
                    self.refresh_working_tree();
                }
            }
            WorkerResult::DiscardBatchPrepared {
                root,
                paths,
                result,
            } => self.apply_discard_batch(root, paths, result),
            WorkerResult::MergeDetails { root, result } => self.apply_merge_details(root, result),
            WorkerResult::RevertMergeParents(result) => match result {
                Ok(dialog) => self.apply_revert_merge_parents(dialog),
                Err(error) => {
                    self.workspace.error = Some(error);
                    self.workspace.status = "Could not prepare revert".into();
                }
            },
            WorkerResult::CommitCompare {
                path,
                from,
                to,
                generation,
                result,
            } => self.apply_commit_compare(path, from, to, generation, result),
            WorkerResult::PushUpToDetails { root, result } => self.apply_push_up_to(root, result),
            WorkerResult::RefDetails { root, result } => self.apply_ref_details(root, *result),
            WorkerResult::TagPushSelection {
                root,
                source,
                preferred_remote,
                restore_view,
            } => self.apply_tag_push_selection(root, source, preferred_remote, restore_view),
            WorkerResult::DiscardPrepared { root, path, result } => {
                self.apply_discard_prepared(root, path, result)
            }
            WorkerResult::Stash { path, result } => self.apply_stash_result(path, *result),
            WorkerResult::RemoteInfo { operation, result } => {
                self.apply_remote_info(operation, result)
            }
            WorkerResult::RepositoryTask(result) => self.apply_repository_result(*result),
            WorkerResult::Refs { path, result } => self.apply_refs(path, result),
            WorkerResult::History {
                path,
                all,
                generation,
                append,
                result,
            } => self.apply_history(path, all, generation, append, result),
            WorkerResult::CommitFiles {
                path,
                hash,
                generation,
                result,
            } => self.apply_commit_files(path, hash, generation, result),
            WorkerResult::CommitPatch {
                path,
                file,
                hash,
                generation,
                result,
            } => self.apply_commit_patch(path, file, hash, generation, result),
            WorkerResult::AmendMessage(result) => match result {
                Ok((head, message)) => {
                    self.workspace.commit.begin_amend(head, message);
                    self.workspace.status = "Ready to amend last commit".into();
                }
                Err(error) => {
                    self.workspace.error = Some(error);
                    self.workspace.status = "Could not load last commit".into();
                }
            },
            WorkerResult::CommitMessage {
                result,
                config,
                repository,
                repository_path,
            } => {
                self.workspace.commit.generating_message = false;
                self.workspace.commit.generation_cancel = None;
                let current = match repository.as_deref() {
                    Some(path) => self.settings.repository_llm_configs.get_mut(path),
                    None => Some(&mut self.settings.llm_config),
                };
                if let Some(current) = current {
                    // Keep an unlocked key for this session, including after network
                    // errors. Never overwrite a newer key or a different endpoint.
                    if current.endpoint == config.endpoint
                        && current.store_api_key
                        && current.api_key.is_empty()
                        && !config.api_key.is_empty()
                    {
                        current.api_key = config.api_key.clone();
                        if current.model.trim().is_empty() {
                            current.model = config.model.clone();
                        }
                    }
                }
                match result {
                    Ok(generation) => {
                        let mut event = self.timed_event(
                            logging::Level::Info,
                            logging::Category::Llm,
                            "llm.generate_finished",
                            logging::Outcome::Ok,
                            duration_ms,
                        );
                        if let Some(usage) = generation.usage {
                            event = event.field("tokens", usage.total);
                        }
                        logging::emit(event);
                        if let Some(usage) = generation.usage {
                            let usage_repo = repository_path
                                .or(repository)
                                .or_else(|| self.current_repo_path().map(str::to_owned));
                            self.record_llm_token_usage(
                                usage,
                                &config,
                                generation.model.as_deref(),
                                usage_repo.as_deref(),
                            );
                        }
                        self.workspace.commit.message = generation.message;
                        self.workspace.status = "Commit message generated".into();
                    }
                    Err(error) => {
                        logging::emit(
                            self.timed_event(
                                logging::Level::Error,
                                logging::Category::Llm,
                                "llm.generate_finished",
                                logging::Outcome::Err,
                                duration_ms,
                            )
                            .detail(error.lines().next().unwrap_or(&error)),
                        );
                        self.workspace.error = Some(error);
                        self.workspace.status = "Could not generate commit message".into();
                    }
                }
            }
            WorkerResult::AiConnection { sign_in, result } => match result {
                Ok(status) => {
                    self.settings.settings_window.chatgpt_status = if sign_in {
                        AiConnectionStatus::Connected
                    } else {
                        AiConnectionStatus::SignedOut
                    };
                    self.sync_global_ai_connection_from_draft();
                    self.workspace.status = status;
                }
                Err(error) => {
                    self.settings.settings_window.chatgpt_status = AiConnectionStatus::Unknown;
                    self.workspace.error = Some(error);
                    self.workspace.status = "AI connection failed".into();
                }
            },
            WorkerResult::CopilotConnection { sign_in, result } => match result {
                Ok(status) => {
                    self.settings.settings_window.copilot_status = if sign_in {
                        AiConnectionStatus::Connected
                    } else {
                        AiConnectionStatus::SignedOut
                    };
                    self.sync_global_ai_connection_from_draft();
                    self.workspace.status = status;
                }
                Err(error) => {
                    self.settings.settings_window.copilot_status = AiConnectionStatus::Unknown;
                    self.workspace.error = Some(error);
                    self.workspace.status = "GitHub Copilot connection failed".into();
                }
            },
            WorkerResult::Repository(Ok(snapshot)) => {
                let mut event = logging::Event::new(
                    logging::Level::Info,
                    logging::Category::Job,
                    "repo.opened",
                )
                .repo(&snapshot.repository.path)
                .branch_opt((!snapshot.branch.is_empty()).then_some(snapshot.branch.as_str()))
                .outcome(logging::Outcome::Ok);
                if let Some(ms) = duration_ms {
                    event = event.duration_ms(ms);
                }
                logging::emit(event);
                self.apply_snapshot(snapshot);
                self.workspace.history.reveal_head_on_reload();
            }
            WorkerResult::Repository(Err(error)) => {
                logging::emit(
                    self.timed_event(
                        logging::Level::Error,
                        logging::Category::Job,
                        "repo.open_failed",
                        logging::Outcome::Err,
                        duration_ms,
                    )
                    .detail(error.lines().next().unwrap_or(&error)),
                );
                self.workspace.error = Some(error);
                self.workspace.status = "Could not load repository; previous view retained".into();
            }
            WorkerResult::Operation {
                committed,
                kind,
                outcome,
                snapshot,
            } => self.apply_operation_result(committed, kind, outcome, snapshot, duration_ms),
            WorkerResult::Diff { index, result } => self.apply_selected_diff(index, result),
        }
    }
}
