//! Periodic, read-only working-tree checks, independent of interactive operations.
use super::SannyGitApp;
use crate::app::operation::OperationKind;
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
            git::file_diff(git, root, path, kind, original_path, ignore_whitespace).map(|patch| {
                let preview = DiffPreview::new(&patch);
                (patch, preview)
            });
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
}

impl Default for Monitor {
    fn default() -> Self {
        Self {
            receiver: None,
            next_read: Instant::now() + CHECK_INTERVAL,
            refresh_requested: false,
            refs_token: None,
            error: None,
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
                        self.workspace.diff_line_selection.clear();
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
            || self.workspace.working_tree.receiver.is_some()
            || Instant::now() < self.workspace.working_tree.next_read
        {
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
        match TaskHandle::spawn_channel(
            "sannygit-working-tree",
            None,
            None,
            false,
            move |sender, task_cancel| {
                let git_context = git_context.with_cancel(task_cancel);
                let git = &git_context;
                let _ = sender.send(Update::read(
                    git,
                    path,
                    selected,
                    ignore_whitespace,
                    show_ignored,
                    true,
                ));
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
        // Do not replace an error from an explicit user operation.
        if self.workspace.error.is_none()
            || self.workspace.error == self.workspace.working_tree.error
        {
            self.workspace.error = Some(error.clone());
        }
        self.workspace.working_tree.error = Some(error);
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
                self.working_tree_error("Background worker stopped unexpectedly".into(), explicit);
                return;
            }
        };
        let refresh_requested = self.workspace.working_tree.refresh_requested;
        self.workspace.working_tree.invalidate();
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
            snapshot,
            diff,
            ignored,
            refs,
            ..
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
        if self.workspace.working_tree.error.is_some()
            && self.workspace.error == self.workspace.working_tree.error
        {
            self.workspace.error = None;
        }
        self.workspace.working_tree.error = None;
        let head_moved = self.apply_working_tree_snapshot(snapshot);
        if let Some(diff) = diff {
            if let Err(error) = self.apply_working_tree_diff(diff) {
                self.working_tree_error(error, refresh_requested);
            }
        }
        if matches!(
            self.workspace.status.as_str(),
            "Ready" | "Working tree clean"
        ) {
            self.workspace.status = if self.workspace.changes.is_empty() {
                "Working tree clean"
            } else {
                "Ready"
            }
            .into();
        }
        self.sync_external_history(head_moved, refresh_requested, refs);
    }

    pub(super) fn apply_index_update(
        &mut self,
        update: Update,
        staged: bool,
        outcome: Result<(), String>,
    ) {
        let show_ignored = self.settings.preferences.show_ignored_files;
        let Update {
            path,
            snapshot,
            diff,
            ignored,
            refs,
        } = update;
        if !self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .is_some_and(|r| crate::repository::same_path(&r.path, &path))
        {
            return;
        }
        self.workspace.working_tree.invalidate();
        let snapshot = snapshot.map(|mut snapshot| {
            attach_ignored(&mut snapshot, ignored, show_ignored);
            snapshot
        });
        let success = if staged {
            OperationKind::FileStaged
        } else {
            OperationKind::IndexUpdated
        };
        if outcome.is_ok() && staged && self.settings.preferences.staged_only_after_staging {
            self.workspace.commit.contents = git::CommitContents::Staged;
        }
        let refresh_error = match snapshot {
            Ok(snapshot) => {
                let head_moved = self.apply_working_tree_snapshot(snapshot);
                self.tasks.diff_refresh_pending |= head_moved && diff.is_none();
                self.sync_external_history(head_moved, false, refs);
                if outcome.is_ok() {
                    self.workspace.history.reveal_head();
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
        self.workspace.status = if outcome.is_ok() {
            success.message()
        } else {
            "Operation failed"
        }
        .into();
        self.workspace.error = match (outcome, refresh_error) {
            (Ok(()), error) => error.map(|error| format!("{success}. {error}")),
            (Err(error), Some(refresh)) => Some(format!("{error}\n{refresh}")),
            (Err(error), None) => Some(error),
        };
        if !self.view_is_current() {
            self.workspace
                .status
                .push_str("; refresh required before further operations");
        } else if let Some(diff) = diff {
            if let Err(error) = self.apply_working_tree_diff(diff) {
                let refresh = format!("Could not refresh diff: {error}");
                self.workspace.error = Some(match self.workspace.error.take() {
                    Some(error) => format!("{error}\n{refresh}"),
                    None => refresh,
                });
            }
        }
    }

    /// Returns whether HEAD moved while the branch name stayed the same.
    /// A branch or repository change already reloads history.
    fn apply_working_tree_snapshot(&mut self, snapshot: git::Snapshot) -> bool {
        if snapshot.branch != self.branches.current_branch
            || !self
                .repository_list
                .repositories
                .get(self.repository_list.selected_repository)
                .is_some_and(|r| crate::repository::same_path(&r.path, &snapshot.repository.path))
        {
            self.apply_snapshot(snapshot);
            return false;
        }
        let head_moved = snapshot.head != self.branches.head_commit;
        self.branches.head_commit.clone_from(&snapshot.head);
        self.set_view_current(true);
        let selected = self
            .workspace
            .changes
            .get(self.workspace.selection.active)
            .map(|c| c.path.clone());
        let previous_diff = self.workspace.loaded_diff == Some(self.workspace.selection.active)
            && self.workspace.diff_preview.is_some();
        let retained_diff = self
            .workspace
            .changes
            .get_mut(self.workspace.selection.active)
            .map(|change| std::mem::take(&mut change.diff))
            .unwrap_or_default();
        self.update_merge_message(snapshot.merging, snapshot.merge_message, true);
        let previous_paths: Vec<_> = self
            .workspace
            .changes
            .iter()
            .map(|change| change.path.clone())
            .collect();
        self.workspace.changes = if previous_paths.is_empty() {
            snapshot.changes
        } else {
            stabilize_change_order(&previous_paths, snapshot.changes)
        };
        let index = selected.as_ref().and_then(|path| {
            self.workspace
                .changes
                .iter()
                .position(|change| &change.path == path)
        });
        self.update_commit_contents_after_refresh(false);
        // Row indices and file contents may have changed during the read.
        self.tasks.diff_refresh_pending |= self.tasks.diff_worker.take().is_some() && previous_diff;
        self.workspace.selection.active = index
            .or_else(|| (!self.workspace.changes.is_empty()).then_some(0))
            .unwrap_or(usize::MAX);
        self.retain_change_selection();
        if index.is_some()
            && previous_diff
            && self
                .workspace
                .changes
                .get(self.workspace.selection.active)
                .is_some_and(|c| Some(&c.path) == selected.as_ref())
        {
            self.workspace.loaded_diff = Some(self.workspace.selection.active);
            self.workspace.changes[self.workspace.selection.active].diff = retained_diff;
        } else {
            self.workspace.loaded_diff = None;
            self.workspace.diff_preview = None;
            self.tasks.diff_refresh_pending = false;
        }
        head_moved
    }

    /// Reload the journal when another program moves HEAD or any ref.
    /// A matching branch name is not enough: `git commit` keeps `refs/heads/main`.
    fn sync_external_history(&mut self, head_moved: bool, explicit: bool, refs: Option<Vec<u8>>) {
        if head_moved {
            self.tracking.refresh();
            self.workspace.history.reveal_head_on_reload();
        }
        let mut reload_history = explicit || head_moved;
        let mut reload_branches = explicit || head_moved;
        let refs =
            if self.workspace.history.history_loading || self.workspace.history.history_pending {
                None
            } else {
                refs
            };
        if let Some(refs) = refs {
            if self.workspace.working_tree.refs_token.as_deref() != Some(refs.as_slice()) {
                // The first sample after opening a repository matches the history
                // already loaded. Later changes are commits made outside this window.
                let adopt = !explicit
                    && !head_moved
                    && self.workspace.working_tree.refs_token.is_none()
                    && (!self.workspace.history.history_all_branches
                        || self.history_refs_match(&refs));
                self.workspace.working_tree.refs_token = Some(refs);
                if !adopt {
                    reload_branches = true;
                    if head_moved || self.workspace.history.history_all_branches {
                        reload_history = true;
                    }
                }
            }
        }
        if reload_branches {
            self.branches.pending = true;
            self.branches.loading = true;
            self.branches.error = None;
        }
        if reload_history {
            self.queue_history_reload();
        }
    }

    pub(super) fn apply_early_index_diff(&mut self, diff: FileDiff, ignore_whitespace: bool) {
        if self.settings.preferences.diff_ignore_whitespace != ignore_whitespace
            || !self
                .workspace
                .changes
                .get(self.workspace.selection.active)
                .is_some_and(|change| change.path == diff.path)
        {
            self.tasks.diff_refresh_pending = true;
            return;
        }
        if let Err(error) = self.apply_working_tree_diff(diff) {
            self.workspace.error = Some(format!("Could not refresh diff: {error}"));
        }
    }

    fn apply_working_tree_diff(&mut self, diff: FileDiff) -> Result<(), String> {
        let active = self.workspace.selection.active;
        if !self
            .workspace
            .changes
            .get(active)
            .is_some_and(|change| change.path == diff.path)
        {
            return Ok(());
        }
        match diff.result {
            Ok((patch, preview)) => {
                if self.workspace.changes[active].diff != patch {
                    self.workspace.diff_line_selection.clear();
                }
                if self.workspace.changes[active].diff != patch
                    || self.workspace.diff_preview.is_none()
                {
                    self.workspace.diff_preview = Some(preview);
                }
                self.workspace.changes[active].diff = patch;
                self.workspace.loaded_diff = Some(active);
                self.tasks.diff_refresh_pending = false;
            }
            Err(error) => return Err(error),
        }
        Ok(())
    }

    pub fn set_show_ignored_files(&mut self, show: bool) {
        if self.settings.preferences.show_ignored_files == show {
            return;
        }
        self.settings.preferences.show_ignored_files = show;
        if show {
            self.workspace.working_tree.read_soon();
            return;
        }
        let selected = self
            .workspace
            .changes
            .get(self.workspace.selection.active)
            .map(|change| change.path.clone());
        self.workspace
            .changes
            .retain(|change| change.kind != crate::models::ChangeKind::Ignored);
        self.workspace.selection.active = selected
            .as_ref()
            .and_then(|path| {
                self.workspace
                    .changes
                    .iter()
                    .position(|change| &change.path == path)
            })
            .or_else(|| (!self.workspace.changes.is_empty()).then_some(0))
            .unwrap_or(usize::MAX);
        self.retain_change_selection();
        if self
            .workspace
            .changes
            .get(self.workspace.selection.active)
            .map(|change| &change.path)
            != selected.as_ref()
        {
            self.workspace.loaded_diff = None;
            self.workspace.diff_preview = None;
            self.workspace.diff_line_selection.clear();
        }
    }
}

fn attach_ignored(
    snapshot: &mut git::Snapshot,
    ignored: Vec<crate::models::ChangeFile>,
    show: bool,
) {
    if !show {
        return;
    }
    let known: std::collections::BTreeSet<_> = snapshot
        .changes
        .iter()
        .map(|change| change.path.clone())
        .collect();
    for change in ignored {
        if !known.contains(&change.path) {
            snapshot.changes.push(change);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::SYSTEM_GIT;
    use crate::{
        models::{ChangeFile, ChangeKind},
        test_support::TempRepo,
        theme::ThemeChoice,
    };

    fn opened(repo: &TempRepo) -> SannyGitApp {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
        app
    }

    fn sample_change(path: &str) -> ChangeFile {
        ChangeFile {
            path: path.into(),
            original_path: None,
            kind: ChangeKind::Modified,
            conflict_status: None,
            staged: false,
            unstaged: true,
            diff: String::new(),
        }
    }

    #[test]
    fn stabilized_order_keeps_selection_on_the_same_path() {
        let previous = vec!["README.md".into(), "src/main.rs".into()];
        let mut snapshot = vec![sample_change("src/main.rs"), sample_change("README.md")];
        snapshot[0].staged = true;
        let stabilized = stabilize_change_order(&previous, snapshot);
        let index = stabilized
            .iter()
            .position(|change| change.path == "src/main.rs")
            .unwrap();
        let snapshot_index = 0_usize;
        assert_ne!(index, snapshot_index);
        assert_eq!(stabilized[index].path, "src/main.rs");
    }

    #[test]
    fn working_tree_refresh_preserves_change_order() {
        let previous = vec!["README.md".into(), "githooks/a".into(), "src/a.rs".into()];
        let mut reordered = vec![
            sample_change("src/a.rs"),
            sample_change("README.md"),
            sample_change("githooks/a"),
        ];
        reordered[0].staged = true;
        reordered[0].kind = ChangeKind::Added;
        let ordered = stabilize_change_order(&previous, reordered);
        assert_eq!(
            ordered
                .iter()
                .map(|change| change.path.as_str())
                .collect::<Vec<_>>(),
            &["README.md", "githooks/a", "src/a.rs"] as &[&str]
        );
    }

    #[test]
    fn index_updates_preserve_views_and_in_flight_history_and_ref_reads() {
        let repo = TempRepo::new();
        for path in ["a", "b"] {
            repo.write(path, "base\n");
        }
        repo.git(&["add", "."]);
        repo.git(&["commit", "-m", "base"]);
        for path in ["a", "b"] {
            repo.write(path, "edited\n");
        }
        let mut app = opened(&repo);
        refresh(&mut app);
        app.workspace.commit.message = "Keep draft".into();
        app.workspace.change_filter = super::super::ChangeFilter::Modified;
        app.branches.current = true;
        app.branches.pending = false;
        app.branches.loading = false;
        app.workspace.history.history_pending = false;
        app.workspace.history.history_loading = false;
        app.workspace.history.loaded_commit = Some("commit-to-keep".into());
        let generation = app.workspace.history.history_session.generation;
        let (history_sender, history_receiver) = mpsc::channel();
        app.workspace.history.history_worker = Some(history_receiver.into());
        let (refs_sender, refs_receiver) = mpsc::channel();
        app.branches.worker = Some(refs_receiver.into());
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        app.workspace.history.history_session.cancel = Some(cancel.clone());

        // Editing an unselected file must retain the parsed selected preview.
        // Group edits must refresh its staged/unstaged sections without clearing it.
        for (group, staged) in [(false, true), (false, false), (true, true), (true, false)] {
            let preview = app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr();
            let patch = app.workspace.changes[app.workspace.selection.active]
                .diff
                .clone();
            if group {
                app.workspace.selection.paths = ["a".into(), "b".into()].into_iter().collect();
                app.set_selected_staged(staged);
            } else {
                app.set_staged(1, staged);
            }
            assert!(app.busy());
            assert_eq!(
                app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr(),
                preview
            );
            assert_eq!(
                app.workspace.changes[app.workspace.selection.active].diff,
                patch
            );
            let deadline = Instant::now() + Duration::from_secs(10);
            if group {
                while app.busy()
                    && app.workspace.changes[app.workspace.selection.active].diff == patch
                {
                    assert!(Instant::now() < deadline);
                    app.poll_worker();
                    std::thread::sleep(Duration::from_millis(5));
                }
                assert!(
                    app.busy(),
                    "Selected diff should arrive before the full status"
                );
                assert!(!app.view_is_current());
                assert_eq!(
                    app.workspace.changes[app.workspace.selection.active]
                        .diff
                        .contains("Staged changes"),
                    staged
                );
            }
            while app.busy() {
                assert!(Instant::now() < deadline);
                app.poll_worker();
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
            assert_eq!(
                app.workspace.changes[app.workspace.selection.active].path,
                "a"
            );
            assert_eq!(
                app.workspace.changes[app.workspace.selection.active].staged,
                group && staged
            );
            assert_eq!(
                app.workspace.loaded_diff,
                Some(app.workspace.selection.active)
            );
            if !group {
                assert_eq!(
                    app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr(),
                    preview
                );
            } else {
                assert_eq!(app.workspace.selection.paths.len(), 2);
                assert_eq!(
                    app.workspace.changes[app.workspace.selection.active]
                        .diff
                        .contains("Staged changes"),
                    staged
                );
            }
            assert_eq!(app.workspace.commit.message, "Keep draft");
            assert_eq!(
                app.workspace.change_filter,
                super::super::ChangeFilter::Modified
            );
            assert!(app.branches.current);
            assert!(!app.branches.pending && !app.branches.loading);
            assert!(
                !app.workspace.history.history_pending && !app.workspace.history.history_loading
            );
            assert_eq!(app.workspace.history.history_session.generation, generation);
            assert_eq!(
                app.workspace.history.loaded_commit.as_deref(),
                Some("commit-to-keep")
            );
            assert!(
                app.workspace.history.history_worker.is_some() && app.branches.worker.is_some()
            );
            assert!(!cancel.load(std::sync::atomic::Ordering::Relaxed));
        }
        drop((history_sender, refs_sender));
    }

    #[test]
    fn index_refresh_errors_preserve_preview_draft_and_retry_state() {
        let repo = TempRepo::new();
        repo.write("file", "contents\n");
        let mut app = opened(&repo);
        refresh(&mut app);
        app.workspace.commit.message = "Keep draft".into();
        let preview = app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr();
        let path = app.repository_list.repositories[app.repository_list.selected_repository]
            .path
            .clone();
        app.apply_index_update(
            Update {
                path: path.clone(),
                snapshot: Err("Status failed".into()),
                diff: None,
                ignored: Vec::new(),
                refs: None,
            },
            true,
            Err("Index locked".into()),
        );
        assert!(!app.view_is_current());
        assert_eq!(app.workspace.changes.len(), 1);
        assert!(app
            .workspace
            .error
            .as_ref()
            .unwrap()
            .contains("Index locked"));
        assert!(app
            .workspace
            .error
            .as_ref()
            .unwrap()
            .contains("Status failed"));
        assert_eq!(
            app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr(),
            preview
        );
        app.apply_index_update(
            Update {
                path,
                snapshot: git::load(&SYSTEM_GIT, &repo.0),
                diff: Some(FileDiff {
                    path: "file".into(),
                    result: Err("Diff failed".into()),
                }),
                ignored: Vec::new(),
                refs: None,
            },
            true,
            Ok(()),
        );
        assert!(app.view_is_current());
        assert!(app
            .workspace
            .error
            .as_ref()
            .unwrap()
            .contains("Diff failed"));
        assert_eq!(
            app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr(),
            preview
        );
        assert_eq!(app.workspace.commit.message, "Keep draft");
    }

    #[test]
    fn index_update_falls_back_to_full_refresh_after_external_branch_change() {
        let repo = TempRepo::new();
        let mut app = opened(&repo);
        app.branches.pending = false;
        app.workspace.history.history_pending = false;
        repo.git(&["symbolic-ref", "HEAD", "refs/heads/other"]);
        app.apply_index_update(
            Update::read(
                &SYSTEM_GIT,
                app.repository_list.repositories[0].path.clone(),
                None,
                false,
                false,
                false,
            ),
            true,
            Ok(()),
        );
        assert_eq!(app.branches.current_branch, "other");
        assert!(app.branches.pending && app.workspace.history.history_pending);
    }

    fn refresh(app: &mut SannyGitApp) {
        app.workspace.working_tree.next_read = Instant::now();
        app.check_working_tree(&eframe::egui::Context::default());
        assert!(!app.busy(), "Automatic reads must not disable controls");
        let deadline = Instant::now() + Duration::from_secs(10);
        while app.workspace.working_tree.receiver.is_some() {
            assert!(Instant::now() < deadline, "Automatic refresh timed out");
            app.poll_working_tree();
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn empty_index_restores_all_changes_after_external_commit_when_enabled() {
        for enabled in [false, true] {
            let repo = TempRepo::new();
            repo.write("file", "staged contents\n");
            repo.git(&["add", "--", "file"]);
            let mut app = opened(&repo);
            app.settings.preferences.staged_only_after_staging = enabled;
            app.workspace.commit.contents = git::CommitContents::Staged;
            app.workspace.commit.message = "Keep draft".into();
            repo.git(&["commit", "-m", "external commit"]);
            refresh(&mut app);
            assert!(app.workspace.changes.is_empty());
            assert_eq!(
                app.workspace.commit.contents,
                if enabled {
                    git::CommitContents::All
                } else {
                    git::CommitContents::Staged
                }
            );
            assert_eq!(app.workspace.commit.message, "Keep draft");
        }
    }
    #[test]
    fn explicit_refresh_preserves_preview_and_draft_and_reloads_other_views() {
        let repo = TempRepo::new();
        repo.write("file", "contents");
        let mut app = opened(&repo);
        refresh(&mut app);
        app.workspace.commit.message = "Keep draft".into();
        let preview = app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr();
        app.branches.pending = false;
        app.workspace.history.history_pending = false;
        app.refresh();
        assert!(!app.busy());
        assert_eq!(
            app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr(),
            preview
        );
        refresh(&mut app);
        assert_eq!(
            app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr(),
            preview
        );
        assert_eq!(app.workspace.commit.message, "Keep draft");
        assert!(app.branches.pending && app.workspace.history.history_pending);

        app.set_view_current(false);
        app.refresh();
        refresh(&mut app);
        assert!(
            app.view_is_current(),
            "Explicit refresh must recover stale repository state"
        );
    }

    #[test]
    fn disk_changes_update_rows_index_and_selected_diff_without_resetting_ui() {
        let repo = TempRepo::new();
        repo.write("tracked", "base\n");
        repo.git(&["add", "tracked"]);
        repo.git(&["commit", "-m", "base"]);
        repo.write("tracked", "first\n");
        let mut app = opened(&repo);
        app.workspace.commit.message = "Draft to preserve".into();
        app.workspace.change_filter = super::super::ChangeFilter::Modified;
        refresh(&mut app);
        assert!(app.workspace.changes[app.workspace.selection.active]
            .diff
            .contains("+first"));
        let preview = app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr();
        refresh(&mut app);
        assert_eq!(
            app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr(),
            preview
        );

        // Same porcelain status, different contents: the preview must still refresh.
        repo.write("tracked", "second\n");
        repo.write("aaa", "new file\n");
        refresh(&mut app);
        assert_eq!(app.workspace.changes.len(), 2);
        assert_eq!(
            app.workspace.changes[app.workspace.selection.active].path,
            "tracked"
        );
        assert!(app.workspace.changes[app.workspace.selection.active]
            .diff
            .contains("+second"));
        assert_eq!(app.workspace.commit.message, "Draft to preserve");
        assert_eq!(
            app.workspace.change_filter,
            super::super::ChangeFilter::Modified
        );

        repo.git(&["add", "tracked"]);
        refresh(&mut app);
        assert!(app.workspace.changes[app.workspace.selection.active].staged);
        assert!(!app.workspace.changes[app.workspace.selection.active].unstaged);
        std::fs::remove_file(repo.0.join("tracked")).unwrap();
        refresh(&mut app);
        assert_eq!(
            app.workspace.changes[app.workspace.selection.active].kind,
            ChangeKind::Deleted
        );
        repo.git(&["restore", "--staged", "tracked"]);
        repo.git(&["restore", "tracked"]);
        std::fs::remove_file(repo.0.join("aaa")).unwrap();
        refresh(&mut app);
        assert!(app.workspace.changes.is_empty());
        assert_eq!(app.workspace.selection.active, usize::MAX);
        assert!(app.selected_diff().is_none());
        assert_eq!(app.workspace.status, "Working tree clean");
        // The next frame must not start another Git check immediately.
        app.check_working_tree(&eframe::egui::Context::default());
        assert!(app.workspace.working_tree.receiver.is_none());
    }

    fn deliver(app: &mut SannyGitApp, update: Update) {
        let (sender, receiver) = mpsc::channel();
        sender.send(update).unwrap();
        app.workspace.working_tree.receiver = Some(receiver.into());
        app.poll_working_tree();
    }

    #[test]
    fn automatic_errors_keep_rows_and_recover_without_clearing_other_errors() {
        let repo = TempRepo::new();
        repo.write("file", "contents");
        let mut app = opened(&repo);
        let path = app.repository_list.repositories[0].path.clone();
        deliver(
            &mut app,
            Update {
                path: path.clone(),
                snapshot: Err("Cannot read repository".into()),
                diff: None,
                ignored: Vec::new(),
                refs: None,
            },
        );
        assert_eq!(app.workspace.changes.len(), 1);
        assert!(app
            .workspace
            .error
            .as_deref()
            .unwrap()
            .contains("Automatic refresh failed"));
        refresh(&mut app);
        assert!(app.workspace.error.is_none());
        app.workspace.error = Some("Explicit operation failed".into());
        deliver(
            &mut app,
            Update {
                path,
                snapshot: Err("Read failed".into()),
                diff: None,
                ignored: Vec::new(),
                refs: None,
            },
        );
        refresh(&mut app);
        assert_eq!(
            app.workspace.error.as_deref(),
            Some("Explicit operation failed")
        );
    }

    #[test]
    fn operations_and_repository_switches_discard_stale_background_results() {
        let repo = TempRepo::new();
        repo.write("file", "contents");
        let mut app = opened(&repo);
        let path = app.repository_list.repositories[0].path.clone();
        let (sender, receiver) = mpsc::channel();
        app.workspace.working_tree.receiver = Some(receiver.into());
        app.open_repository(path.clone());
        assert!(sender
            .send(Update::read(
                &SYSTEM_GIT,
                path.clone(),
                None,
                false,
                false,
                false,
            ))
            .is_err());
        let deadline = Instant::now() + Duration::from_secs(10);
        while app.busy() {
            assert!(Instant::now() < deadline);
            app.poll_worker();
            std::thread::sleep(Duration::from_millis(10));
        }
        app.repository_list.selected_repository = usize::MAX;
        deliver(
            &mut app,
            Update::read(&SYSTEM_GIT, path, None, false, false, false),
        );
        assert_eq!(app.repository_list.selected_repository, usize::MAX);
        assert_eq!(app.workspace.changes.len(), 1);
    }

    fn idle_history_and_refs(app: &mut SannyGitApp) {
        app.workspace.history.history_pending = false;
        app.workspace.history.history_loading = false;
        app.branches.pending = false;
        app.branches.loading = false;
    }

    #[test]
    fn external_commit_on_the_same_branch_reveals_head_after_reload() {
        let repo = TempRepo::new();
        repo.write("file", "base\n");
        repo.git(&["add", "file"]);
        repo.git(&["commit", "-m", "base"]);
        let mut app = opened(&repo);
        let finish_history_load = |app: &mut SannyGitApp| {
            app.load_history();
            let result = app
                .workspace
                .history
                .history_worker
                .take()
                .unwrap()
                .recv_timeout(Duration::from_secs(15))
                .unwrap();
            app.apply_worker_result(result);
        };
        finish_history_load(&mut app);
        app.workspace.commit.message = "Keep draft".into();
        let head = app.branches.head_commit.clone();
        assert_eq!(app.take_history_scroll(), Some((head.clone(), 0.0)));
        app.remember_history_scroll(head.clone(), 7.0);
        idle_history_and_refs(&mut app);
        repo.git(&["commit", "--allow-empty", "-m", "external"]);
        refresh(&mut app);
        assert_ne!(app.branches.head_commit, head);
        assert_eq!(app.branches.current_branch, "main");
        assert!(app.workspace.changes.is_empty());
        assert_eq!(app.workspace.commit.message, "Keep draft");
        assert!(app.workspace.history.history_pending && app.workspace.history.history_loading);
        assert!(app.branches.pending && app.branches.loading);
        assert!(app.take_history_scroll().is_none());
        finish_history_load(&mut app);
        assert_eq!(
            app.take_history_scroll(),
            Some((app.branches.head_commit.clone(), 0.0))
        );
    }

    #[test]
    fn external_file_edits_do_not_reload_history() {
        let repo = TempRepo::new();
        repo.write("file", "base\n");
        repo.git(&["add", "file"]);
        repo.git(&["commit", "-m", "base"]);
        let mut app = opened(&repo);
        idle_history_and_refs(&mut app);
        let generation = app.workspace.history.history_session.generation;
        repo.write("file", "edited\n");
        refresh(&mut app);
        assert_eq!(app.workspace.changes.len(), 1);
        assert!(!app.workspace.history.history_pending && !app.workspace.history.history_loading);
        assert!(!app.branches.pending && !app.branches.loading);
        assert_eq!(app.workspace.history.history_session.generation, generation);
    }

    #[test]
    fn external_commit_on_another_branch_reloads_all_branch_history() {
        let repo = TempRepo::new();
        repo.write("file", "base\n");
        repo.git(&["add", "file"]);
        repo.git(&["commit", "-m", "base"]);
        let mut app = opened(&repo);
        idle_history_and_refs(&mut app);
        refresh(&mut app);
        assert!(!app.workspace.history.history_pending && !app.branches.pending);
        let head = app.branches.head_commit.clone();
        let tree = repo.git(&["rev-parse", "HEAD^{tree}"]);
        let parent = repo.git(&["rev-parse", "HEAD"]);
        let side = repo.git(&[
            "commit-tree",
            tree.trim(),
            "-p",
            parent.trim(),
            "-m",
            "side",
        ]);
        repo.git(&["update-ref", "refs/heads/side", side.trim()]);
        refresh(&mut app);
        assert_eq!(app.branches.head_commit, head);
        assert_eq!(app.branches.current_branch, "main");
        assert!(!app.workspace.history.history_pending && !app.workspace.history.history_loading);
        assert!(app.branches.pending && app.branches.loading);

        idle_history_and_refs(&mut app);
        app.workspace.history.history_all_branches = true;
        let again = repo.git(&[
            "commit-tree",
            tree.trim(),
            "-p",
            side.trim(),
            "-m",
            "side again",
        ]);
        repo.git(&["update-ref", "refs/heads/side", again.trim()]);
        refresh(&mut app);
        assert_eq!(app.branches.head_commit, head);
        assert!(app.workspace.history.history_pending && app.workspace.history.history_loading);
        assert!(app.branches.pending && app.branches.loading);
    }
}
