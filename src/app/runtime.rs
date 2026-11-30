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

    pub(super) fn start_worker(
        &mut self,
        job: impl FnOnce(&GitContext) -> WorkerResult + Send + 'static,
    ) -> bool {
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
        let git_context =
            crate::git::GitContext::new(self.settings.preferences.git_executable.clone());
        match TaskHandle::spawn(
            "sannygit-worker",
            self.tasks.index_repaint.clone(),
            self.manager.cancel.clone(),
            move |cancel| job(&git_context.with_cancel(cancel)),
        ) {
            Ok(worker) => {
                self.tasks.worker = Some(worker);
                true
            }
            Err(error) => {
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
        let git_context =
            crate::git::GitContext::new(self.settings.preferences.git_executable.clone());
        TaskHandle::spawn(
            "sannygit-view",
            repaint.or_else(|| self.tasks.index_repaint.clone()),
            cancel,
            move |cancel| job(&git_context.with_cancel(cancel)),
        )
        .map_err(|error| format!("Cannot start background reader: {error}"))
    }

    pub(super) fn invalidate_view_reads(&mut self) {
        self.workspace.history.invalidate_reads();
        if let Some(view) = &mut self.workspace.tag_log {
            view.invalidate_reads();
        }
        if self.tasks.diff_worker.take().is_some() {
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
                Err(error) => self.workspace.error = Some(error),
            }
        }
        if let Some(result) = Self::poll_reader(&mut self.tasks.external_reader) {
            match result {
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
            self.refresh();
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
