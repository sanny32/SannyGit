use crate::app::{
    tasks::TaskHandle,
    working_tree::{FileDiff, Update},
    SannyGitApp, WorkerResult,
};
use crate::git::{self, GitContext};
use crate::models::ChangeKind;
struct IndexRow {
    path: String,
    kind: ChangeKind,
    original_path: Option<String>,
}

fn index_rows(changes: &[crate::models::ChangeFile], paths: &[String]) -> Vec<IndexRow> {
    changes
        .iter()
        .filter(|row| paths.iter().any(|path| path == &row.path))
        .map(|row| IndexRow {
            path: row.path.clone(),
            kind: row.kind,
            original_path: row.original_path.clone(),
        })
        .collect()
}

/// Rows the file list can show after one unstage command, before the next status read.
fn preview_unstage(rows: &[IndexRow], paths: &[String]) -> Vec<crate::models::ChangeFile> {
    let mut changes = Vec::new();
    for path in paths {
        let Some(row) = rows.iter().find(|row| row.path == *path) else {
            continue;
        };
        let mut push = |path: String, kind: ChangeKind| {
            changes.push(crate::models::ChangeFile {
                path,
                original_path: None,
                kind,
                conflict_status: None,
                staged: false,
                unstaged: true,
                diff: String::new(),
            });
        };
        match row.kind {
            ChangeKind::Renamed => {
                if let Some(source) = &row.original_path {
                    push(source.clone(), ChangeKind::Deleted);
                }
                push(path.clone(), ChangeKind::Untracked);
            }
            ChangeKind::Added => push(path.clone(), ChangeKind::Untracked),
            ChangeKind::Deleted => push(path.clone(), ChangeKind::Deleted),
            _ => push(path.clone(), ChangeKind::Modified),
        }
    }
    changes
}

impl SannyGitApp {
    pub fn selected_staging_allowed(&self, staged: bool) -> bool {
        let selected = self.selected_change_indices();
        !selected.is_empty()
            && !self.busy()
            && self.view_is_current()
            && self
                .repository_list
                .repositories
                .get(self.repository_list.selected_repository)
                .is_some()
            && selected.iter().all(|&i| {
                self.workspace.changes[i].kind != ChangeKind::Conflicted
                    || (self.workspace.merging && staged)
            })
            && selected.iter().any(|&i| self.staging_allowed(i, staged))
    }

    pub fn set_selected_staged(&mut self, staged: bool) {
        if !self.selected_staging_allowed(staged) {
            return;
        }
        let paths: Vec<_> = self
            .selected_change_indices()
            .into_iter()
            .filter(|&i| self.staging_allowed(i, staged))
            .map(|i| self.workspace.changes[i].path.clone())
            .collect();
        self.update_index(paths, staged);
    }

    pub fn set_indices_staged(&mut self, indices: &[usize], staged: bool) {
        let paths: Vec<_> = indices
            .iter()
            .copied()
            .filter(|&i| {
                self.workspace
                    .changes
                    .get(i)
                    .is_some_and(|c| c.kind != ChangeKind::Conflicted)
                    && self.staging_allowed(i, staged)
            })
            .map(|i| self.workspace.changes[i].path.clone())
            .collect();
        if !paths.is_empty() {
            self.update_index(paths, staged);
        }
    }

    pub(in crate::app) fn update_index(&mut self, paths: Vec<String>, staged: bool) {
        let Some(launch) =
            self.begin_operation(if staged { "Staging?" } else { "Unstaging?" }, false)
        else {
            return;
        };
        let root = launch.root.clone();
        let mut refresh_paths = paths.clone();
        if !staged {
            // Unstaging a rename can recreate a separate row for its source.
            refresh_paths.extend(
                self.workspace
                    .changes
                    .iter()
                    .filter(|row| row.kind == ChangeKind::Renamed && paths.contains(&row.path))
                    .filter_map(|row| row.original_path.clone()),
            );
            refresh_paths.sort_unstable();
            refresh_paths.dedup();
        }
        let selected = self
            .workspace
            .changes
            .get(self.workspace.selection.active)
            .map(|c| c.path.clone());
        let ignore_whitespace = self.settings.preferences.diff_ignore_whitespace;
        let show_ignored = self.settings.preferences.show_ignored_files;
        // The file list already shows this HEAD. Unstage does not ask Git again.
        let has_head = !self.branches.head_commit.is_empty();
        let rows = index_rows(&self.workspace.changes, &paths);
        let git = GitContext::new(self.settings.preferences.git_executable.clone());
        let repaint = self.tasks.index_repaint.clone();
        let worker = TaskHandle::spawn_channel(
            "sannygit-index",
            repaint.clone(),
            None,
            true,
            move |sender, task_cancel| {
                let git = git.with_cancel(task_cancel);
                let publish = |result| {
                    if sender.send(result).is_err() {
                        return false;
                    }
                    if let Some(context) = &repaint {
                        context.request_repaint();
                    }
                    true
                };
                let outcome = if staged {
                    git::set_staged_paths(&git, &root, &paths, true)
                } else {
                    git::unstage_paths(&git, &root, &refresh_paths, has_head)
                };
                if !staged {
                    if outcome.is_ok() {
                        let changes = preview_unstage(&rows, &paths);
                        let selected_change = changes
                            .iter()
                            .find(|change| Some(&change.path) == selected.as_ref())
                            .map(|change| (change.kind, change.original_path.clone()));
                        if !publish(WorkerResult::IndexPathsUpdated {
                            staged,
                            paths: refresh_paths,
                            changes,
                        }) {
                            return;
                        }
                        if let (Some(path), Some((kind, original_path))) =
                            (&selected, selected_change)
                        {
                            let diff = FileDiff::read(
                                &git,
                                &root,
                                path,
                                kind,
                                original_path.as_deref(),
                                ignore_whitespace,
                            );
                            if diff.succeeded()
                                && !publish(WorkerResult::IndexDiffUpdated {
                                    diff,
                                    ignore_whitespace,
                                })
                            {
                                return;
                            }
                        }
                    }
                    publish(WorkerResult::IndexFinished { staged, outcome });
                    return;
                }
                let mut early_diff = None;
                let scoped_changes = outcome
                    .is_ok()
                    .then(|| git::load_path_changes(&git, &root, &refresh_paths).ok())
                    .flatten();
                if let Some(changes) = scoped_changes {
                    let selected_change = changes
                        .iter()
                        .find(|change| Some(&change.path) == selected.as_ref())
                        .map(|change| (change.kind, change.original_path.clone()));
                    if !publish(WorkerResult::IndexPathsUpdated {
                        staged,
                        paths: refresh_paths,
                        changes,
                    }) {
                        return;
                    }
                    if let (Some(path), Some((kind, original_path))) = (&selected, selected_change)
                    {
                        let diff = FileDiff::read(
                            &git,
                            &root,
                            path,
                            kind,
                            original_path.as_deref(),
                            ignore_whitespace,
                        );
                        if diff.succeeded() {
                            if !publish(WorkerResult::IndexDiffUpdated {
                                diff,
                                ignore_whitespace,
                            }) {
                                return;
                            }
                            early_diff = Some((kind, original_path));
                        }
                    }
                }
                let mut update = Update::read_status(
                    &git,
                    root.to_string_lossy().into_owned(),
                    show_ignored,
                    false,
                );
                // Full status can discover a rename outside the selected paths.
                update.read_diff(
                    &git,
                    selected.as_deref(),
                    ignore_whitespace,
                    early_diff
                        .as_ref()
                        .map(|(kind, path)| (*kind, path.as_deref())),
                );
                publish(WorkerResult::Index {
                    staged,
                    outcome,
                    update,
                });
            },
        );
        match worker {
            Ok(receiver) => {
                // Keep immutable previews and history reads while replacing stale working-tree reads.
                self.workspace.working_tree.invalidate();
                self.tasks.diff_worker = None;
                self.tasks.worker = Some(receiver);
                self.finish_operation_launch(launch, true);
            }
            Err(error) => {
                self.workspace.error = Some(format!("Cannot start index worker: {error}"));
                self.workspace.status = "Operation failed".into();
                self.finish_operation_launch(launch, false);
            }
        }
    }

    pub(in crate::app) fn show_updated_index_paths(
        &mut self,
        staged: bool,
        paths: Vec<String>,
        changes: Vec<crate::models::ChangeFile>,
    ) {
        let paths: std::collections::HashSet<_> = paths.iter().map(String::as_str).collect();
        let mut changed: std::collections::HashMap<_, _> = changes
            .into_iter()
            .map(|change| (change.path.clone(), change))
            .collect();
        for row in &mut self.workspace.changes {
            if let Some(change) = changed.remove(&row.path) {
                row.staged = change.staged;
                row.unstaged = change.unstaged;
                row.kind = change.kind;
                row.original_path = change.original_path;
                row.conflict_status = change.conflict_status;
            } else if paths.contains(row.path.as_str()) {
                // A path may become clean when its index entry matches HEAD.
                row.staged = false;
                row.unstaged = false;
            }
        }
        let mut new_rows: Vec<_> = changed.into_values().collect();
        new_rows.sort_unstable_by(|left, right| left.path.cmp(&right.path));
        self.workspace.changes.extend(new_rows);
        self.workspace.status = if staged {
            "File staged"
        } else {
            "Index updated"
        }
        .into();
        if staged
            && self.settings.preferences.staged_only_after_staging
            && self.workspace.changes.iter().any(|row| row.staged)
        {
            self.workspace.commit.contents = git::CommitContents::Staged;
        }
        self.update_commit_contents_after_refresh(false);
    }
}
