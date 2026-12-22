use super::{stabilize_change_order, FileDiff, Update};
use crate::app::{operation::OperationKind, SannyGitApp};
use crate::git;

impl SannyGitApp {
    pub(in crate::app) fn apply_index_update(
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
            ..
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
                let head_moved = self.apply_working_tree_snapshot(snapshot, false);
                self.clear_status_failure(&path);
                self.tasks.diff_refresh_pending |= head_moved && diff.is_none();
                self.sync_external_history(head_moved, false, refs);
                if outcome.is_ok() {
                    self.workspace.history.reveal_head();
                }
                None
            }
            Err(error) => {
                self.set_view_current(false);
                let message = format!(
                    "Could not refresh repository: {error}. Refresh before further operations."
                );
                self.mark_status_degraded(&path, &message);
                Some(message)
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
    pub(super) fn apply_working_tree_snapshot(
        &mut self,
        snapshot: git::Snapshot,
        automatic: bool,
    ) -> bool {
        if snapshot.branch != self.branches.current_branch
            || !self
                .repository_list
                .repositories
                .get(self.repository_list.selected_repository)
                .is_some_and(|r| crate::repository::same_path(&r.path, &snapshot.repository.path))
        {
            self.apply_snapshot_with_origin(snapshot, automatic);
            return false;
        }
        let head_moved = snapshot.head != self.branches.head_commit;
        self.branches.head_commit.clone_from(&snapshot.head);
        if head_moved {
            self.queue_index_editor_read(true);
        }
        self.set_view_current(true);
        let had_staged = self.workspace.changes.iter().any(|change| change.staged);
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
        self.adopt_external_staging(had_staged);
        self.update_commit_contents_after_refresh(false);
        // Row indices and file contents may have changed during the read.
        if self.tasks.diff_worker.take().is_some() {
            self.tasks.diff_refresh_pending |= previous_diff;
            self.tasks.explicit_diff_pending |= self.tasks.explicit_diff_read;
        }
        if index.is_none() {
            self.tasks.explicit_diff_pending = false;
        }
        self.workspace.selection.active = if self.diff_closed {
            usize::MAX
        } else {
            index
                .or_else(|| (!self.workspace.changes.is_empty()).then_some(0))
                .unwrap_or(usize::MAX)
        };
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

    /// The first external stage switches to staged contents when that preference
    /// is on. A later refresh leaves an explicit All choice alone.
    fn adopt_external_staging(&mut self, had_staged: bool) {
        if had_staged || !self.settings.preferences.staged_only_after_staging {
            return;
        }
        if self.workspace.changes.iter().any(|change| change.staged) {
            self.workspace.commit.contents = git::CommitContents::Staged;
        }
    }

    /// Reload the journal when another program moves HEAD or any ref.
    /// A matching branch name is not enough: `git commit` keeps `refs/heads/main`.
    pub(super) fn sync_external_history(
        &mut self,
        head_moved: bool,
        explicit: bool,
        refs: Option<Vec<u8>>,
    ) {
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
            self.queue_refs_reload(!explicit);
        }
        if reload_history {
            self.queue_history_read(!explicit);
        }
    }

    pub(in crate::app) fn apply_early_index_diff(
        &mut self,
        diff: FileDiff,
        ignore_whitespace: bool,
    ) {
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

    pub(super) fn apply_working_tree_diff(&mut self, diff: FileDiff) -> Result<(), String> {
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
                    self.workspace.clear_diff_selection();
                    if self
                        .dialogs
                        .index_editor
                        .as_ref()
                        .is_some_and(|editor| editor.path == diff.path)
                    {
                        self.queue_index_editor_read(true);
                    }
                }
                if self.workspace.changes[active].diff != patch
                    || self.workspace.diff_preview.is_none()
                {
                    self.workspace.diff_preview = Some(preview);
                }
                self.workspace.changes[active].diff = patch;
                self.workspace.loaded_diff = Some(active);
                self.tasks.diff_refresh_pending = false;
                self.tasks.explicit_diff_pending = false;
            }
            Err(error) => return Err(error),
        }
        Ok(())
    }

    pub(crate) fn toggle_index_file_visibility(&mut self, action: crate::menu::MenuAction) {
        use crate::menu::MenuAction;
        let prefs = &mut self.settings.preferences;
        let setting = match action {
            MenuAction::ShowUnchangedFiles => &mut prefs.show_unchanged_files,
            MenuAction::ShowAssumeUnchangedFiles => &mut prefs.show_assume_unchanged_files,
            MenuAction::ShowSkipWorktreeFiles => &mut prefs.show_skip_worktree_files,
            _ => return,
        };
        *setting = !*setting;
        if prefs.shows_index_files() {
            self.workspace.working_tree.read_soon();
        } else {
            self.workspace.index_files.clear();
        }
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
        self.workspace.selection.active = if self.diff_closed {
            usize::MAX
        } else {
            selected
                .as_ref()
                .and_then(|path| {
                    self.workspace
                        .changes
                        .iter()
                        .position(|change| &change.path == path)
                })
                .or_else(|| (!self.workspace.changes.is_empty()).then_some(0))
                .unwrap_or(usize::MAX)
        };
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
            self.workspace.clear_diff_selection();
        }
    }

    pub(in crate::app) fn apply_index_finished(
        &mut self,
        staged: bool,
        outcome: Result<(), String>,
        duration_ms: Option<u128>,
    ) {
        if let Err(error) = outcome {
            self.set_view_current(false);
            self.workspace.status = "Operation failed".into();
            // Refresh clears a stale error, so put this failure back afterwards.
            self.refresh_working_tree();
            self.workspace.error = Some(error);
        } else {
            self.log_index_result(staged, duration_ms);
            self.set_view_current(true);
            // Reconcile a clean worktree without blocking the checkbox.
            self.refresh_working_tree();
        }
    }
}

pub(super) fn attach_ignored(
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
