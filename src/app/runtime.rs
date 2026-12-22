use std::{
    path::PathBuf,
    sync::{atomic::AtomicBool, Arc},
};

use super::tasks::TaskHandle;
use super::{SannyGitApp, WorkerResult};
use crate::git::GitContext;

pub(super) struct OperationLaunch {
    pub(super) root: PathBuf,
    pub(super) previous_state: bool,
    previous_branches: Option<bool>,
}

impl SannyGitApp {
    /// Marks the view stale without requiring a selected repository.
    /// Callers that run Git against the open repository use [`Self::begin_operation`].
    pub(super) fn mark_operation(
        &mut self,
        status: impl Into<String>,
        refresh_branches: bool,
    ) -> OperationLaunch {
        let root = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .map(|repository| PathBuf::from(&repository.path))
            .unwrap_or_default();
        let launch = OperationLaunch {
            root,
            previous_state: self.view_is_current(),
            previous_branches: refresh_branches.then_some(self.branches.current),
        };
        self.set_view_current(false);
        if refresh_branches {
            self.branches.current = false;
        }
        self.workspace.error = None;
        self.workspace.status = status.into();
        launch
    }

    /// Marks the open repository stale, then restores that view if the worker does not start.
    pub(super) fn begin_operation(
        &mut self,
        status: impl Into<String>,
        refresh_branches: bool,
    ) -> Option<OperationLaunch> {
        self.repository_list
            .repositories
            .get(self.repository_list.selected_repository)?;
        Some(self.mark_operation(status, refresh_branches))
    }

    pub(super) fn finish_operation_launch(
        &mut self,
        launch: OperationLaunch,
        started: bool,
    ) -> bool {
        if !started {
            self.set_view_current(launch.previous_state);
            if let Some(current) = launch.previous_branches {
                self.branches.current = current;
            }
            self.workspace.background_progress_only = false;
            self.manager.cancel = None;
        }
        started
    }

    pub(super) fn start_background_operation(
        &mut self,
        job: impl FnOnce(&GitContext) -> WorkerResult + Send + 'static,
    ) -> bool {
        let started = self.start_worker(job);
        if started {
            self.workspace.background_progress_only = true;
        }
        started
    }

    pub(super) fn current_repo_path(&self) -> Option<&str> {
        self.repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .map(|repository| repository.path.as_str())
    }

    pub(super) fn current_branch_name(&self) -> Option<&str> {
        let branch = self.branches.current_branch.trim();
        (!branch.is_empty()).then_some(branch)
    }

    pub(super) fn new_operation_context(&self) -> crate::logging::OperationContext {
        crate::logging::OperationContext::new(
            self.current_repo_path().map(str::to_owned),
            self.current_branch_name().map(str::to_owned),
        )
    }

    pub(super) fn active_or_new_operation_context(&self) -> crate::logging::OperationContext {
        crate::logging::current_operation().unwrap_or_else(|| self.new_operation_context())
    }

    pub(super) fn timed_event<'a>(
        &'a self,
        level: crate::logging::Level,
        category: crate::logging::Category,
        name: &'static str,
        outcome: crate::logging::Outcome,
        duration_ms: Option<u128>,
    ) -> crate::logging::Event<'a> {
        let mut event = crate::logging::Event::new(level, category, name)
            .repo_opt(self.current_repo_path())
            .branch_opt(self.current_branch_name())
            .outcome(outcome);
        if let Some(ms) = duration_ms {
            event = event.duration_ms(ms);
        }
        event
    }

    pub(super) fn start_worker(
        &mut self,
        job: impl FnOnce(&GitContext) -> WorkerResult + Send + 'static,
    ) -> bool {
        self.tasks.restoring_repository = false;
        self.invalidate_view_reads();
        // An operation supersedes a ref read; reload after the operation completes.
        if self.branches.worker.take().is_some() {
            self.branches.pending = true;
        }
        // A user operation supersedes any in-flight automatic read.
        self.workspace.working_tree.invalidate();
        self.tracking.cancel();
        // Drop the previous worker before the replacement observes `manager.cancel`.
        // A shared flag would otherwise be raised by that drop and abort the new job.
        let previous = self.tasks.worker.take();
        if previous.as_ref().is_some_and(|task| {
            self.manager
                .cancel
                .as_ref()
                .is_some_and(|flag| Arc::ptr_eq(flag, &task.cancellation()))
        }) {
            self.manager.cancel = None;
        }
        drop(previous);
        let operation = self.active_or_new_operation_context();
        crate::logging::emit(
            crate::logging::Event::new(
                crate::logging::Level::Debug,
                crate::logging::Category::Job,
                "job.started",
            )
            .context(&operation)
            .detail(&self.workspace.status),
        );
        let worker_operation = operation.clone();
        let git_context =
            crate::git::GitContext::new(self.settings.preferences.git_executable.clone())
                .with_proxy(self.settings.preferences.proxy.clone())
                .with_operation(operation.clone());
        match TaskHandle::spawn(
            "sannygit-worker",
            self.tasks.index_repaint.clone(),
            self.manager.cancel.clone(),
            move |cancel| {
                let _scope = crate::logging::enter_operation(worker_operation);
                job(&git_context.with_cancel(cancel))
            },
        ) {
            Ok(worker) => {
                self.tasks.worker = Some(worker);
                self.tasks.worker_operation = Some(super::state::ActiveOperation {
                    context: operation,
                    started: std::time::Instant::now(),
                });
                true
            }
            Err(error) => {
                self.tasks.worker_operation = None;
                crate::logging::emit(
                    crate::logging::Event::new(
                        crate::logging::Level::Error,
                        crate::logging::Category::Job,
                        "job.start_failed",
                    )
                    .context(&operation)
                    .outcome(crate::logging::Outcome::StartFailed)
                    .detail(error.to_string()),
                );
                self.workspace.error = Some(format!("Cannot start background worker: {error}"));
                self.workspace.status = "Operation failed".into();
                false
            }
        }
    }

    pub(super) fn spawn_reader<T: Send + 'static>(
        &self,
        repaint: Option<eframe::egui::Context>,
        job: impl FnOnce(&GitContext) -> T + Send + 'static,
    ) -> Result<TaskHandle<T>, String> {
        self.spawn_reader_with_cancel(repaint, None, job)
    }

    pub(super) fn spawn_reader_with_cancel<T: Send + 'static>(
        &self,
        repaint: Option<eframe::egui::Context>,
        cancel: Option<Arc<AtomicBool>>,
        job: impl FnOnce(&GitContext) -> T + Send + 'static,
    ) -> Result<TaskHandle<T>, String> {
        let operation = crate::logging::current_operation();
        let mut git_context =
            crate::git::GitContext::new(self.settings.preferences.git_executable.clone())
                .with_proxy(self.settings.preferences.proxy.clone());
        if let Some(op) = operation.clone() {
            git_context = git_context.with_operation(op);
        }
        TaskHandle::spawn(
            "sannygit-view",
            repaint.or_else(|| self.tasks.index_repaint.clone()),
            cancel,
            move |cancel| {
                let _scope = operation.map(crate::logging::enter_operation);
                job(&git_context.with_cancel(cancel))
            },
        )
        .map_err(|error| format!("Cannot start background reader: {error}"))
    }

    pub(super) fn invalidate_view_reads(&mut self) {
        self.workspace.history.invalidate_reads();
        if let Some(view) = &mut self.workspace.tag_log {
            view.invalidate_reads();
        }
        if self.tasks.diff_worker.take().is_some() {
            self.tasks.explicit_diff_pending |= self.tasks.explicit_diff_read;
            if self.selected_diff().is_some() {
                self.tasks.diff_refresh_pending = true;
            } else {
                self.workspace.loaded_diff = None;
            }
        }
    }

    pub(super) fn poll_reader<T>(
        receiver: &mut Option<TaskHandle<T>>,
    ) -> Option<Result<T, String>> {
        TaskHandle::poll(receiver)
    }

    pub(super) fn poll_view_reads(&mut self) {
        self.poll_history_reads();
        if self.workspace.tag_log.is_some() {
            self.with_history_window(|app| app.poll_history_reads());
        }
        if let Some(result) = Self::poll_reader(&mut self.tasks.diff_worker) {
            match result {
                Ok(result) => self.apply_worker_result(result),
                Err(error) => self.report_git_read_error(
                    !self.tasks.explicit_diff_read,
                    "working diff",
                    error,
                ),
            }
        }
        if let Some(result) = Self::poll_reader(&mut self.tasks.external_reader) {
            match result {
                Ok(WorkerResult::RepositoryTask(message))
                    if matches!(*message, super::repositories::ResultMessage::Window(_)) =>
                {
                    if let super::repositories::ResultMessage::Window(Err(error)) = *message {
                        self.workspace.error = Some(error);
                    }
                }
                Ok(result) => self.apply_worker_result(result),
                Err(error) => self.workspace.error = Some(error),
            }
        }
        let mut refresh_after_merge = false;
        let current_repo = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .map(|repository| repository.path.clone());
        self.tasks
            .external_merge_watchers
            .retain(|(repo_path, receiver)| match receiver.poll_next() {
                Some(Ok(())) | Some(Err(())) => {
                    if current_repo.as_deref() == Some(repo_path.as_str()) {
                        refresh_after_merge = true;
                    }
                    false
                }
                None => true,
            });
        if refresh_after_merge && !self.busy() {
            self.reconcile_working_tree();
            self.refresh_submodule_files();
        }
    }

    fn poll_history_reads(&mut self) {
        if let Some(result) = Self::poll_reader(&mut self.workspace.history.history_worker) {
            match result {
                Ok(result) => self.apply_worker_result(result),
                Err(error) => {
                    self.workspace.history.history_loading = false;
                    self.workspace.history.history_session.cancel = None;
                    self.workspace.history.history_error = Some(error);
                }
            }
        }
        if let Some(result) = Self::poll_reader(&mut self.workspace.history.commit_preview_worker) {
            match result {
                Ok(result) => self.apply_worker_result(result),
                Err(error) => self.workspace.history.commit_preview_error = Some(error),
            }
        }
    }
}
