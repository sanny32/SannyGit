use std::path::PathBuf;

use super::{SannyGitApp, WorkerResult};
use crate::git;

impl SannyGitApp {
    pub fn refresh(&mut self) {
        self.refresh_working_tree();
        self.request_submodule_refresh();
    }

    pub(super) fn apply_snapshot(&mut self, snapshot: git::Snapshot) {
        self.apply_snapshot_with_origin(snapshot, false);
    }

    pub(super) fn apply_snapshot_with_origin(&mut self, snapshot: git::Snapshot, automatic: bool) {
        self.apply_snapshot_for_group(
            snapshot,
            self.manager.preferences.selected_group.clone(),
            automatic,
        );
    }

    pub(super) fn apply_snapshot_in_group(
        &mut self,
        snapshot: git::Snapshot,
        group: Option<String>,
    ) {
        self.apply_snapshot_for_group(snapshot, group, false);
    }

    fn apply_snapshot_for_group(
        &mut self,
        snapshot: git::Snapshot,
        group: Option<String>,
        automatic: bool,
    ) {
        self.invalidate_worktree_availability();
        self.invalidate_gitflow_availability();
        self.invalidate_lfs_availability();
        self.invalidate_subtree_availability();
        self.invalidate_view_reads();
        self.branches.worker = None;
        let same_branch = self.branches.current_branch == snapshot.branch;
        let pending_clone = self
            .manager
            .pending_clone_path
            .as_deref()
            .is_some_and(|path| crate::repository::same_path(path, &snapshot.repository.path));
        let same_repository = !pending_clone
            && self
                .repository_list
                .repositories
                .get(self.repository_list.selected_repository)
                .is_some_and(|repository| {
                    crate::repository::same_path(&repository.path, &snapshot.repository.path)
                });
        if !same_repository {
            if !pending_clone {
                // The open repository's badge is about to be cleared. Keep its latest
                // counts, unless a sync or checkout is still waiting for a reread.
                if let Some(path) = self.current_repo_path().map(str::to_owned) {
                    self.publish_inactive_repository_status(&path);
                }
            }
            self.tracking.detach_repository();
        } else if same_branch {
            self.tracking.refresh();
        } else {
            self.tracking.branch_changed();
        }
        self.set_view_current(true);
        let selected = self
            .workspace
            .changes
            .get(self.workspace.selection.active)
            .map(|c| c.path.clone());
        let existing_repository = self
            .repository_list
            .repositories
            .iter()
            .position(|r| crate::repository::same_path(&r.path, &snapshot.repository.path));
        let new_repository = existing_repository.is_none() || pending_clone;
        let index = existing_repository.unwrap_or_else(|| {
            self.repository_list.repositories.push(snapshot.repository);
            self.repository_list.repositories.len() - 1
        });
        let same_repository = !pending_clone && self.repository_list.selected_repository == index;
        if !same_repository {
            if !pending_clone {
                self.remember_commit_draft();
            }
            self.workspace.working_tree.refs_token = None;
            self.workspace.history.auxiliary_branch = None;
        }
        self.repository_list.selected_repository = index;
        if !same_repository {
            self.manager.highlighted_repository =
                Some(self.repository_list.repositories[index].path.clone());
        }
        if new_repository {
            let path = self.repository_list.repositories[index].path.clone();
            self.assign_group(&path, group);
        }
        let branch_path = self.repository_list.repositories[index].path.clone();
        self.clear_status_failure(&branch_path);
        self.remember_repository_branch(&branch_path, &snapshot.branch);
        self.branches.current_branch = snapshot.branch;
        self.branches.head_commit = snapshot.head;
        self.queue_index_editor_read(true);
        let retained_diff = if same_repository && same_branch && self.selected_diff().is_some() {
            self.workspace
                .changes
                .get_mut(self.workspace.selection.active)
                .map(|change| std::mem::take(&mut change.diff))
        } else {
            None
        };
        self.workspace.changes = snapshot.changes;
        self.update_commit_contents_after_refresh(!same_repository);
        let retained_selection = if same_repository {
            selected.and_then(|path| self.workspace.changes.iter().position(|c| c.path == path))
        } else {
            None
        };
        if !same_repository {
            self.diff_closed = false;
        }
        self.workspace.selection.active = if same_repository && self.diff_closed {
            usize::MAX
        } else {
            retained_selection
                .or_else(|| (!self.workspace.changes.is_empty()).then_some(0))
                .unwrap_or(usize::MAX)
        };
        if let (Some(index), Some(diff)) = (retained_selection, retained_diff) {
            self.workspace.loaded_diff = Some(index);
            self.workspace.changes[index].diff = diff;
            self.tasks.diff_refresh_pending = true;
        } else {
            self.workspace.loaded_diff = None;
            self.workspace.diff_preview = None;
            self.tasks.diff_refresh_pending = false;
            self.workspace.clear_diff_selection();
        }
        self.repository_list.open_dialog = false;
        if !same_repository {
            self.workspace.selection.paths.clear();
            self.workspace.selection.anchor = None;
        }
        self.retain_change_selection();
        self.branches.current = false;
        if !same_repository {
            self.branches.loading = false;
            self.workspace.history.history_loading = false;
            self.tasks.explicit_diff_pending = false;
        }
        self.queue_refs_reload(automatic);
        self.queue_history_read(automatic);
        if !same_repository {
            self.reset_for_repository_change();
            self.load_commit_draft();
            self.workspace.history.reveal_head_on_reload();
        } else if self.workspace.tag_log.is_some() {
            self.with_history_window(|app| app.queue_history_read(automatic));
        }
        self.workspace.sequencing = snapshot.sequencing;
        self.workspace.bisect = snapshot.bisect;
        self.rebase_progress = snapshot.rebase_progress.map(|progress| *progress);
        if self.workspace.bisect.is_none() || !same_repository {
            self.workspace.bisect_message = None;
        }
        self.update_merge_message(snapshot.merging, snapshot.merge_message, same_repository);
        if self.settings.preferences.show_ignored_files
            || self.settings.preferences.shows_index_files()
        {
            self.workspace.working_tree.read_soon();
        }
        self.workspace.status = if self.workspace.changes.is_empty() {
            "Working tree clean"
        } else {
            "Ready"
        }
        .into();
    }

    /// Drop view state that belongs to the repository being left.
    ///
    /// Refreshing the same repository keeps this state. Closing a repository
    /// uses the same list, then clears the empty-workspace fields itself.
    pub(super) fn reset_for_repository_change(&mut self) {
        if self.branches.suggesting_tag {
            self.cancel_tag_suggestion();
        }
        self.close_index_editor();
        self.workspace.index_files.clear();
        self.close_tag_log();
        self.clear_commit_preview();
        self.manager.dialog = None;
        self.manager.worktrees.clear();
        self.manager.settings = None;
        self.branches.clear_for_repository_change();
        let keep_conflict_solver = self.conflict_solver_open();
        self.dialogs
            .clear_for_repository_change(keep_conflict_solver);
        self.workspace.history.commits.clear();
        self.workspace.history.history_session.clear_view();
        self.workspace.history.history_edges.clear();
        self.workspace.history.history_max_lane = 0;
        self.workspace.history.history_truncated = false;
        self.workspace.history.selected_commit = None;
        self.workspace.history.commit_details_open = false;
        self.workspace.history.commit_preview_error = None;
        self.workspace.history.journal_filter.clear();
        self.workspace.file_filter.clear();
        self.workspace.file_filter_open = false;
    }

    pub(super) fn update_merge_message(
        &mut self,
        merging: bool,
        message: Option<String>,
        same_repository: bool,
    ) {
        if !same_repository {
            self.workspace.commit.merge_default_message = None;
        } else if self.workspace.merging
            && !merging
            && self.workspace.commit.merge_default_message.take().as_ref()
                == Some(&self.workspace.commit.message)
        {
            self.workspace.commit.message.clear();
        }
        if merging
            && (!self.workspace.merging || !same_repository)
            && self.workspace.commit.message.is_empty()
        {
            if let Some(message) = message {
                self.workspace.commit.message.clone_from(&message);
                self.workspace.commit.merge_default_message = Some(message);
            }
        }
        self.workspace.merging = merging;
    }

    pub(super) fn update_commit_contents_after_refresh(&mut self, opening_repository: bool) {
        if !self.settings.preferences.staged_only_after_staging {
            return;
        }
        if !self.workspace.changes.iter().any(|change| change.staged) {
            self.workspace.commit.contents = git::CommitContents::All;
        } else if opening_repository {
            self.workspace.commit.contents = git::CommitContents::Staged;
        }
    }

    pub(super) fn load_selected_diff(&mut self, context: &eframe::egui::Context) {
        if self.blocks_reads()
            || (!self.tasks.diff_refresh_pending
                && self.workspace.loaded_diff == Some(self.workspace.selection.active))
        {
            return;
        }
        let Some(change) = self.workspace.changes.get(self.workspace.selection.active) else {
            return;
        };
        let Some(repository) = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
        else {
            return;
        };
        let root = PathBuf::from(&repository.path);
        let path = change.path.clone();
        let kind = change.kind;
        let original_path = change.original_path.clone();
        let index = self.workspace.selection.active;
        let retain_preview = self.selected_diff().is_some();
        self.tasks.diff_refresh_pending = false;
        self.tasks.explicit_diff_read = std::mem::take(&mut self.tasks.explicit_diff_pending);
        if !retain_preview {
            self.workspace.diff_preview = None;
            if let Some(previous) = self
                .workspace
                .loaded_diff
                .and_then(|i| self.workspace.changes.get_mut(i))
            {
                previous.diff = String::new();
            }
        }
        self.workspace.loaded_diff = Some(index);
        self.tasks.diff_worker = None;
        if !retain_preview
            && self.workspace.error.is_none()
            && !self.workspace.commit.generating_message
            && !self.workspace.status.starts_with("Push ")
            && !self.workspace.status.starts_with("Stash ")
            && !matches!(
                self.workspace.status.as_str(),
                "Commit created"
                    | "Pull complete"
                    | "Index updated"
                    | "File staged"
                    | "File restored from index"
                    | "Untracked file deleted"
                    | "Branch deleted"
                    | "Tag deleted"
                    | "Reset complete"
                    | "Tag pushed"
                    | "Remote branch pushed"
                    | "Remote branch deleted"
                    | "Local branch pushed"
                    | "Branch tracking updated"
                    | "Branch tracking stopped"
                    | "Remote configuration updated"
                    | "Branch switched"
                    | "Branch renamed"
                    | "Branch created"
                    | "Branch created and switched"
                    | "Hunk staged"
                    | "Lines staged"
                    | "Hunk unstaged"
                    | "Lines unstaged"
                    | "Hunk discarded"
                    | "Lines discarded"
                    | "Fragment staged"
                    | "Fragment unstaged"
                    | "Fragment discarded"
                    | "File renamed"
                    | "Line endings converted"
                    | "File name case fixed"
                    | "Index flags updated"
            )
        {
            self.workspace.status = "Loading diff…".into();
        }
        let ignore_whitespace = self.settings.preferences.diff_ignore_whitespace;
        match self.spawn_reader(Some(context.clone()), move |git| WorkerResult::Diff {
            index,
            result: git::file_diff_preview(
                git,
                &root,
                &path,
                kind,
                original_path.as_deref(),
                ignore_whitespace,
            )
            .map(|patch| {
                let preview = crate::models::DiffPreview::new(&patch);
                (patch, preview)
            }),
        }) {
            Ok(receiver) => self.tasks.diff_worker = Some(receiver),
            Err(error) => {
                self.report_git_read_error(!self.tasks.explicit_diff_read, "working diff", error)
            }
        }
    }

    pub(super) fn apply_repository_load_result(
        &mut self,
        result: Result<git::Snapshot, String>,
        duration_ms: Option<u128>,
    ) {
        let automatic = std::mem::take(&mut self.tasks.restoring_repository);
        match result {
            Ok(snapshot) => {
                let mut event = crate::logging::Event::new(
                    crate::logging::Level::Info,
                    crate::logging::Category::Job,
                    "repo.opened",
                )
                .repo(&snapshot.repository.path)
                .branch_opt((!snapshot.branch.is_empty()).then_some(snapshot.branch.as_str()))
                .outcome(crate::logging::Outcome::Ok);
                if let Some(ms) = duration_ms {
                    event = event.duration_ms(ms);
                }
                crate::logging::emit(event);
                self.apply_snapshot_with_origin(snapshot, automatic);
                self.workspace.history.reveal_head_on_reload();
            }
            Err(error) => {
                crate::logging::emit(
                    self.timed_event(
                        crate::logging::Level::Error,
                        crate::logging::Category::Job,
                        "repo.open_failed",
                        crate::logging::Outcome::Err,
                        duration_ms,
                    )
                    .detail(error.lines().next().unwrap_or(&error)),
                );
                if !automatic {
                    self.workspace.error = Some(error);
                }
                self.workspace.status = "Could not load repository; previous view retained".into();
            }
        }
    }
}
