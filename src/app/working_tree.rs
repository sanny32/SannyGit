//! Periodic, read-only working-tree checks, independent of interactive operations.
mod apply;
mod external;

use self::apply::attach_ignored;
use super::SannyGitApp;
use crate::app::tasks::TaskHandle;
use crate::git::GitContext;
use crate::models::{ChangeFile, ChangeKind};
use crate::{git, models::DiffPreview};
#[cfg(test)]
use std::sync::mpsc;
use std::{
    collections::HashMap,
    path::Path,
    time::{Duration, Instant},
};

fn stabilize_change_order(previous_paths: &[String], changes: Vec<ChangeFile>) -> Vec<ChangeFile> {
    let mut by_path: HashMap<String, ChangeFile> = changes
        .into_iter()
        .map(|change| (change.path.clone(), change))
        .collect();
    let mut ordered = Vec::with_capacity(by_path.len());
    for path in previous_paths {
        if let Some(change) = by_path.remove(path) {
            ordered.push(change);
        }
    }
    let mut rest: Vec<_> = by_path.into_values().collect();
    rest.sort_by(|left, right| left.path.cmp(&right.path));
    ordered.extend(rest);
    ordered
}

const CHECK_INTERVAL: Duration = Duration::from_secs(2);

pub(super) struct Update {
    path: String,
    snapshot: Result<git::Snapshot, String>,
    diff: Option<FileDiff>,
    ignored: Vec<crate::models::ChangeFile>,
    index_files: Option<Result<git::index_files::IndexFiles, String>>,
    /// Full ref identity when this read sampled refs. `None` skips that comparison.
    refs: Option<Vec<u8>>,
}

pub(super) struct FileDiff {
    path: String,
    result: Result<(String, DiffPreview), String>,
}

impl FileDiff {
    pub(super) fn read(
        git: &GitContext,
        root: &Path,
        path: &str,
        kind: ChangeKind,
        original_path: Option<&str>,
        ignore_whitespace: bool,
    ) -> Self {
        let result =
            git::file_diff_preview(git, root, path, kind, original_path, ignore_whitespace).map(
                |patch| {
                    let preview = DiffPreview::new(&patch);
                    (patch, preview)
                },
            );
        Self {
            path: path.into(),
            result,
        }
    }

    pub(super) fn succeeded(&self) -> bool {
        self.result.is_ok()
    }
}

impl Update {
    pub(super) fn read(
        git: &GitContext,
        path: String,
        selected: Option<String>,
        ignore_whitespace: bool,
        show_ignored: bool,
        sample_refs: bool,
    ) -> Self {
        let mut update = Self::read_status(git, path, show_ignored, sample_refs);
        update.read_diff(git, selected.as_deref(), ignore_whitespace, None);
        update
    }

    pub(super) fn read_status(
        git: &GitContext,
        path: String,
        show_ignored: bool,
        sample_refs: bool,
    ) -> Self {
        let snapshot = git::load(git, Path::new(&path));
        let ignored = if show_ignored && snapshot.is_ok() {
            git::ignored_changes(git, Path::new(&path))
        } else {
            Ok(Vec::new())
        };
        let (snapshot, ignored) = match (snapshot, ignored) {
            (Ok(snapshot), Ok(ignored)) => (Ok(snapshot), ignored),
            (Err(error), _) | (Ok(_), Err(error)) => (Err(error), Vec::new()),
        };
        let refs = match &snapshot {
            Ok(_) if sample_refs => crate::history::ref_identity(git, Path::new(&path)).ok(),
            _ => None,
        };
        Self {
            path,
            snapshot,
            diff: None,
            ignored,
            index_files: None,
            refs,
        }
    }

    pub(super) fn read_diff(
        &mut self,
        git: &GitContext,
        selected: Option<&str>,
        ignore_whitespace: bool,
        already_read: Option<(ChangeKind, Option<&str>)>,
    ) {
        let change = selected.and_then(|selected| {
            self.snapshot
                .as_ref()
                .ok()?
                .changes
                .iter()
                .chain(&self.ignored)
                .find(|change| change.path == selected)
        });
        self.diff = change.and_then(|change| {
            let metadata = (change.kind, change.original_path.as_deref());
            (already_read != Some(metadata)).then(|| {
                FileDiff::read(
                    git,
                    Path::new(&self.path),
                    &change.path,
                    metadata.0,
                    metadata.1,
                    ignore_whitespace,
                )
            })
        });
    }
}

pub(super) struct Monitor {
    receiver: Option<TaskHandle<Update>>,
    next_read: Instant,
    refresh_requested: bool,
    /// Last full ref identity. Not cleared when a read is cancelled.
    pub(super) refs_token: Option<Vec<u8>>,
    pub(super) error: Option<String>,
    index_watch: external::IndexWatch,
}

impl Default for Monitor {
    fn default() -> Self {
        Self {
            receiver: None,
            next_read: Instant::now() + CHECK_INTERVAL,
            refresh_requested: false,
            refs_token: None,
            error: None,
            index_watch: external::IndexWatch::default(),
        }
    }
}

impl Monitor {
    pub(super) fn invalidate(&mut self) {
        self.receiver = None;
        self.next_read = Instant::now() + CHECK_INTERVAL;
        self.refresh_requested = false;
    }

    pub(super) fn read_soon(&mut self) {
        self.next_read = Instant::now();
    }
}

impl SannyGitApp {
    pub(super) fn apply_selected_diff(
        &mut self,
        index: usize,
        result: Result<(String, DiffPreview), String>,
    ) {
        if self.workspace.selection.active == index {
            self.workspace.loaded_diff = Some(index);
            match result {
                Ok((diff, preview)) => {
                    let changed = self
                        .workspace
                        .changes
                        .get(index)
                        .is_some_and(|change| change.diff != diff);
                    if changed {
                        self.workspace.clear_diff_selection();
                    }
                    self.workspace.diff_preview = Some(preview);
                    if let Some(change) = self.workspace.changes.get_mut(index) {
                        change.diff = diff;
                    }
                    if self.workspace.status == "Loading diff…" {
                        self.workspace.status = "Ready".into();
                    }
                }
                Err(error) => {
                    self.workspace.error = Some(error);
                    if !self.workspace.commit.generating_message {
                        self.workspace.status = "Could not load diff".into();
                    }
                }
            }
        }
    }

    pub(super) fn refresh_working_tree(&mut self) {
        if self.blocks_reads()
            || self
                .repository_list
                .repositories
                .get(self.repository_list.selected_repository)
                .is_none()
        {
            return;
        }
        self.workspace.working_tree.invalidate();
        self.workspace.working_tree.refresh_requested = true;
        self.workspace.working_tree.next_read = Instant::now();
        self.workspace.error = None;
    }

    pub(super) fn check_working_tree(&mut self, context: &eframe::egui::Context) {
        if self.blocks_reads()
            || (!self.view_is_current() && !self.workspace.working_tree.refresh_requested)
            || (self.automatic_status_paused() && !self.workspace.working_tree.refresh_requested)
            || self.workspace.working_tree.receiver.is_some()
        {
            return;
        }
        self.note_external_repository_changes(context);
        if Instant::now() < self.workspace.working_tree.next_read {
            return;
        }
        let Some(repository) = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
        else {
            return;
        };
        let path = repository.path.clone();
        let selected = self
            .workspace
            .changes
            .get(self.workspace.selection.active)
            .map(|c| c.path.clone());
        let context = context.clone();
        self.workspace.working_tree.next_read = Instant::now() + CHECK_INTERVAL;
        let git_context =
            crate::git::GitContext::new(self.settings.preferences.git_executable.clone());
        let ignore_whitespace = self.settings.preferences.diff_ignore_whitespace;
        let show_ignored = self.settings.preferences.show_ignored_files;
        let show_index_files = self.settings.preferences.shows_index_files();
        match TaskHandle::spawn_channel(
            "sannygit-working-tree",
            None,
            None,
            false,
            move |sender, task_cancel| {
                let git_context = git_context.with_cancel(task_cancel);
                let git = &git_context;
                let mut update =
                    Update::read(git, path, selected, ignore_whitespace, show_ignored, true);
                if show_index_files && update.snapshot.is_ok() {
                    update.index_files =
                        Some(git::index_files::index_files(git, Path::new(&update.path)));
                }
                let _ = sender.send(update);
                context.request_repaint();
            },
        ) {
            Ok(receiver) => self.workspace.working_tree.receiver = Some(receiver),
            Err(error) => self.working_tree_error(
                format!("Cannot check working tree: {error}"),
                self.workspace.working_tree.refresh_requested,
            ),
        }
    }

    fn working_tree_error(&mut self, error: String, explicit: bool) {
        let operation = if explicit {
            "Refresh"
        } else {
            "Automatic refresh"
        };
        let error = format!("{operation} failed; previous view retained: {error}");
        let path = self.current_repo_path().map(str::to_owned);
        let already = path
            .as_deref()
            .is_some_and(|path| self.status_degraded_summary(path).is_some());
        if let Some(path) = &path {
            self.mark_status_degraded(path, &error);
        }
        // Later automatic failures stay on the row. Repeating the modal, or
        // changing `working_tree.error`, would queue Attention required again.
        if !explicit && already {
            return;
        }
        // Do not replace an error from an explicit user operation.
        if self.workspace.error.is_none()
            || self.workspace.error == self.workspace.working_tree.error
        {
            self.workspace.error = Some(error.clone());
        }
        self.workspace.working_tree.error = Some(error.clone());
        if explicit {
            self.workspace.error_dialogs.reopen_source("working tree");
            if self.workspace.error.as_deref() == Some(error.as_str()) {
                self.workspace.error_dialogs.reopen_source("application");
            }
        } else if matches!(
            self.workspace.status.as_str(),
            "Ready" | "Working tree clean"
        ) {
            self.workspace.status = "Automatic refresh failed".into();
        }
    }

    pub(crate) fn automatic_status_paused(&self) -> bool {
        self.current_repo_path()
            .is_some_and(|path| self.status_degraded_summary(path).is_some())
    }

    pub(crate) fn status_degraded_summary(&self, path: &str) -> Option<&str> {
        self.repository_list
            .status_degraded
            .iter()
            .find(|entry| crate::repository::same_path(&entry.path, path))
            .map(|entry| entry.summary.as_str())
    }

    pub(super) fn mark_status_degraded(&mut self, path: &str, error: &str) {
        let summary = error.lines().next().unwrap_or(error).to_owned();
        if let Some(entry) = self
            .repository_list
            .status_degraded
            .iter_mut()
            .find(|entry| crate::repository::same_path(&entry.path, path))
        {
            entry.summary = summary;
        } else {
            self.repository_list
                .status_degraded
                .push(super::state::DegradedRepository {
                    path: path.to_owned(),
                    summary,
                });
        }
    }

    pub(super) fn clear_status_degraded(&mut self, path: &str) {
        self.repository_list
            .status_degraded
            .retain(|entry| !crate::repository::same_path(&entry.path, path));
    }

    /// Drop the degraded flag together with the working-tree and tracking errors
    /// when this repository was the one that failed.
    pub(super) fn clear_status_failure(&mut self, path: &str) {
        let current = self
            .current_repo_path()
            .is_some_and(|current| crate::repository::same_path(current, path));
        let recovering = self.status_degraded_summary(path).is_some()
            || (current && self.workspace.working_tree.error.is_some());
        self.clear_status_degraded(path);
        if !recovering || !current {
            return;
        }
        if self.workspace.error.is_some()
            && self.workspace.error == self.workspace.working_tree.error
        {
            self.workspace.error = None;
        }
        self.workspace.working_tree.error = None;
        self.tracking.error = None;
    }

    /// Git executable changes are global, so every paused repository may retry.
    pub(super) fn recover_automatic_status(&mut self) {
        self.repository_list.status_degraded.clear();
        if self.workspace.error.is_some()
            && self.workspace.error == self.workspace.working_tree.error
        {
            self.workspace.error = None;
        }
        self.workspace.working_tree.error = None;
        self.tracking.error = None;
        self.workspace.working_tree.read_soon();
        self.tracking.refresh();
    }

    pub(super) fn poll_working_tree(&mut self) {
        if self.blocks_reads() {
            return;
        }
        let Some(receiver) = &self.workspace.working_tree.receiver else {
            return;
        };
        let update = match receiver.poll_next() {
            Some(Ok(update)) => update,
            None => return,
            Some(Err(())) => {
                let explicit = self.workspace.working_tree.refresh_requested;
                self.workspace.working_tree.invalidate();
                self.remember_index_stamp();
                self.working_tree_error("Background worker stopped unexpectedly".into(), explicit);
                return;
            }
        };
        let refresh_requested = self.workspace.working_tree.refresh_requested;
        self.workspace.working_tree.invalidate();
        self.remember_index_stamp();
        if !self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .is_some_and(|r| crate::repository::same_path(&r.path, &update.path))
        {
            return;
        }
        let show_ignored = self.settings.preferences.show_ignored_files;
        let Update {
            path: update_path,
            snapshot,
            diff,
            ignored,
            index_files,
            refs,
        } = update;
        let snapshot = match snapshot {
            Ok(mut snapshot) => {
                attach_ignored(&mut snapshot, ignored, show_ignored);
                snapshot
            }
            Err(error) => {
                self.working_tree_error(error, refresh_requested);
                return;
            }
        };
        let index_files = index_files.filter(|_| self.settings.preferences.shows_index_files());
        if !matches!(index_files, Some(Err(_))) {
            let path = update_path.clone();
            self.clear_status_failure(&path);
        }
        let head_moved = self.apply_working_tree_snapshot(snapshot);
        match index_files {
            Some(Ok(files)) => self.workspace.index_files = files,
            Some(Err(error)) => self.working_tree_error(error, refresh_requested),
            None => {}
        }
        if let Some(diff) = diff {
            if let Err(error) = self.apply_working_tree_diff(diff) {
                self.working_tree_error(error, refresh_requested);
            }
        }
        if self.workspace.working_tree.error.is_none()
            && matches!(
                self.workspace.status.as_str(),
                "Ready" | "Working tree clean" | "Automatic refresh failed"
            )
        {
            self.workspace.status = if self.workspace.changes.is_empty() {
                "Working tree clean"
            } else {
                "Ready"
            }
            .into();
        }
        self.sync_external_history(head_moved, refresh_requested, refs);
    }
}

#[cfg(test)]
mod tests;
