//! Periodic, read-only working-tree checks, independent of interactive operations.
mod apply;
mod external;
mod failure;

use self::apply::attach_ignored;
use self::failure::AUTOMATIC_REFRESH_FAILURE;
use super::SannyGitApp;
use crate::app::tasks::TaskHandle;
use crate::git::GitContext;
use crate::models::{ChangeFile, ChangeKind};
use crate::{git, models::DiffPreview};

pub(super) use self::failure::is_automatic_refresh_failure;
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
    refresh_requested: Option<bool>,
    last_fingerprint: Option<u64>,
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
            refresh_requested: None,
            last_fingerprint: None,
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
        self.refresh_requested = None;
        self.last_fingerprint = None;
    }

    pub(super) fn read_soon(&mut self) {
        self.next_read = Instant::now();
    }

    pub(super) fn next_read(&self) -> Instant {
        self.next_read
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
                    self.report_git_read_error(
                        !self.tasks.explicit_diff_read,
                        "working diff",
                        error,
                    );
                    if !self.workspace.commit.generating_message {
                        self.workspace.status = "Could not load diff".into();
                    }
                }
            }
        }
    }

    pub(super) fn refresh_working_tree(&mut self) {
        self.request_working_tree_refresh(true);
    }

    pub(super) fn reconcile_working_tree(&mut self) {
        if self.workspace.working_tree.refresh_requested != Some(true) {
            self.request_working_tree_refresh(false);
        }
    }

    fn request_working_tree_refresh(&mut self, explicit: bool) {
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
        self.workspace.working_tree.refresh_requested = Some(explicit);
        self.workspace.working_tree.next_read = Instant::now();
        if explicit {
            self.workspace.error = None;
        }
    }

    pub(super) fn check_working_tree(&mut self, context: &eframe::egui::Context) {
        if self.blocks_reads()
            || (!self.view_is_current() && self.workspace.working_tree.refresh_requested.is_none())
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
        let focused = context
            .input(|input| input.viewport().focused)
            .unwrap_or(true);
        let software = crate::render_mode::is_software_renderer(&context);
        let interval = external::check_interval(focused, software);
        let previous_fingerprint = if self.workspace.working_tree.refresh_requested.is_some()
            || self.workspace.working_tree.error.is_some()
            || self.status_degraded_summary(&path).is_some()
        {
            None
        } else {
            self.workspace.working_tree.last_fingerprint
        };
        self.workspace.working_tree.next_read = Instant::now() + interval;
        let git_context = crate::git::GitContext::from_preferences(&self.settings.preferences);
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
                let changed = previous_fingerprint.is_none()
                    || external::update_fingerprint(&update) != previous_fingerprint;
                let _ = sender.send(update);
                if changed {
                    context.request_repaint();
                }
            },
        ) {
            Ok(receiver) => self.workspace.working_tree.receiver = Some(receiver),
            Err(error) => self.working_tree_error(
                format!("Cannot check working tree: {error}"),
                self.workspace.working_tree.refresh_requested == Some(true),
            ),
        }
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
                let explicit = self.workspace.working_tree.refresh_requested == Some(true);
                self.workspace.working_tree.invalidate();
                self.remember_index_stamp();
                self.working_tree_error("Background worker stopped unexpectedly".into(), explicit);
                return;
            }
        };
        let refresh_requested = self.workspace.working_tree.refresh_requested == Some(true);
        let fingerprint = external::update_fingerprint(&update);
        self.workspace.working_tree.receiver = None;
        self.workspace.working_tree.refresh_requested = None;
        if refresh_requested {
            self.workspace.working_tree.next_read = Instant::now() + CHECK_INTERVAL;
        }
        self.workspace.working_tree.last_fingerprint = fingerprint;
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
        let head_moved = self.apply_working_tree_snapshot(snapshot, !refresh_requested);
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
            && (refresh_requested
                || matches!(
                    self.workspace.status.as_str(),
                    "Ready" | "Working tree clean" | AUTOMATIC_REFRESH_FAILURE
                ))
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
