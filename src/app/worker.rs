use super::operation::OperationKind;
use super::{commit_ops, merge, ref_management, repositories, stash, working_tree, SannyGitApp};
use crate::logging;

pub(super) enum WorkerResult {
    Review(Result<super::review::Outcome, String>),
    CleanPreview(Result<crate::git::clean_working_tree::Preview, String>),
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
    SubmoduleFile(Box<super::submodule_changes::actions::Loaded>),
    SubmoduleIndex {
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
    RevealCommit {
        root: String,
        result: Result<String, String>,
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
    /// An operation that changes ahead/behind. `upstream` is read before this
    /// result is applied, so the repository list updates in the same turn.
    CountedOperation {
        committed: bool,
        kind: OperationKind,
        outcome: Result<(), String>,
        snapshot: Result<crate::git::Snapshot, String>,
        upstream: Option<crate::tracking::Status>,
        /// The operation talked to the remote, so the counts are confirmed.
        mark_checked: bool,
    },
    EditMessageChecked(Box<super::edit_message::Dialog>, Result<(), String>),
    EditAuthorPrepared(
        Box<super::edit_author::Dialog>,
        Result<(String, String), String>,
    ),
    NotePrepared(Box<super::notes::Dialog>, Result<Option<String>, String>),
    InteractivePlanLoaded {
        root: String,
        branch: String,
        head: String,
        viewport: eframe::egui::ViewportId,
        squash: bool,
        result: Result<crate::rebase::interactive::InteractivePlan, String>,
    },
    ModifySplitChecked(
        Box<super::interactive_rebase::ModifySplitDialog>,
        Result<(), String>,
    ),
    BisectStep {
        kind: OperationKind,
        outcome: Result<String, String>,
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

pub(super) fn counted_operation(
    git: &crate::git::GitContext,
    root: &std::path::Path,
    committed: bool,
    kind: OperationKind,
    outcome: Result<(), String>,
    mark_checked: bool,
) -> WorkerResult {
    let snapshot = crate::git::load(git, root);
    let upstream = outcome
        .is_ok()
        .then(|| crate::tracking::read_counts(git, root).ok())
        .flatten();
    WorkerResult::CountedOperation {
        committed,
        kind,
        outcome,
        snapshot,
        upstream,
        mark_checked,
    }
}

impl SannyGitApp {
    #[cfg(test)]
    pub(crate) fn poll_worker_for_test(&mut self) {
        self.poll_worker();
    }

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
                self.handle_worker_stopped();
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

    fn handle_worker_stopped(&mut self) {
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
        self.reset_ai_connection_sessions();
        self.workspace.background_progress_only = false;
        self.workspace.commit.generating_message = false;
        self.workspace.commit.generation_cancel = None;
        self.manager.cancel = None;
        self.manager.clone_progress = None;
        let automatic = std::mem::take(&mut self.tasks.restoring_repository);
        if !automatic {
            self.workspace.error = Some("Background worker stopped unexpectedly".into());
        }
        if self.branches.loading && !self.branches.pending {
            self.branches.loading = false;
            self.branches.current = false;
            self.branches.error = self.workspace.error.clone();
        }
        if self.workspace.history.history_loading && !self.workspace.history.history_pending {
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
    }

    pub(super) fn apply_worker_result(&mut self, result: WorkerResult) {
        self.apply_worker_result_timed(result, None);
    }

    fn apply_worker_result_timed(&mut self, result: WorkerResult, duration_ms: Option<u128>) {
        match result {
            WorkerResult::Review(result) => self.finish_review(result),
            WorkerResult::CleanPreview(result) => self.finish_clean_preview(result),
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
                    self.log_index_result(staged, duration_ms);
                }
                self.apply_index_update(update, staged, outcome);
            }
            WorkerResult::IndexFinished { staged, outcome } => {
                self.apply_index_finished(staged, outcome, duration_ms);
            }
            WorkerResult::SubmoduleFile(loaded) => self.finish_submodule_file_action(*loaded),
            WorkerResult::SubmoduleIndex { staged, outcome } => {
                if outcome.is_ok() {
                    self.log_index_result(staged, duration_ms);
                }
                self.finish_submodule_index(staged, outcome);
            }
            WorkerResult::DiscardBatchPrepared {
                root,
                paths,
                result,
            } => self.apply_discard_batch(root, paths, result),
            WorkerResult::MergeDetails { root, result } => self.apply_merge_details(root, result),
            WorkerResult::EditMessageChecked(dialog, result) => {
                self.apply_edit_message_check(*dialog, result)
            }
            WorkerResult::EditAuthorPrepared(dialog, result) => {
                self.apply_edit_author_prepared(*dialog, result)
            }
            WorkerResult::NotePrepared(dialog, result) => self.apply_note_prepared(*dialog, result),
            WorkerResult::InteractivePlanLoaded {
                root,
                branch,
                head,
                viewport,
                squash,
                result,
            } => self.apply_interactive_plan_loaded(root, branch, head, viewport, squash, result),
            WorkerResult::ModifySplitChecked(dialog, result) => {
                self.apply_modify_split_checked(*dialog, result)
            }
            WorkerResult::BisectStep {
                kind,
                outcome,
                snapshot,
            } => self.apply_bisect_step(kind, outcome, snapshot, duration_ms),
            WorkerResult::RevertMergeParents(result) => {
                self.apply_revert_merge_parents_result(result);
            }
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
            WorkerResult::RevealCommit { root, result } => self.finish_reveal_commit(root, result),
            WorkerResult::AmendMessage(result) => self.apply_amend_message_result(result),
            WorkerResult::CommitMessage {
                result,
                config,
                repository,
                repository_path,
            } => {
                self.apply_commit_message_result(
                    result,
                    config,
                    repository,
                    repository_path,
                    duration_ms,
                );
            }
            WorkerResult::AiConnection { sign_in, result } => {
                self.apply_ai_connection_result(sign_in, result);
            }
            WorkerResult::CopilotConnection { sign_in, result } => {
                self.apply_copilot_connection_result(sign_in, result);
            }
            WorkerResult::Repository(result) => {
                self.apply_repository_load_result(result, duration_ms);
            }
            WorkerResult::Operation {
                committed,
                kind,
                outcome,
                snapshot,
            } => self.apply_operation_result(committed, kind, outcome, snapshot, duration_ms),
            WorkerResult::CountedOperation {
                committed,
                kind,
                outcome,
                snapshot,
                upstream,
                mark_checked,
            } => {
                let succeeded = outcome.is_ok();
                if succeeded {
                    self.last_remote_retry = None;
                }
                self.apply_operation_result(committed, kind, outcome, snapshot, duration_ms);
                if succeeded {
                    if let Some(status) = upstream {
                        self.install_upstream_counts(status, mark_checked);
                    }
                }
            }
            WorkerResult::Diff { index, result } => self.apply_selected_diff(index, result),
        }
    }
}
