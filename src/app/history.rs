mod loader;
mod reveal;
mod search;
use super::{SannyGitApp, WorkerResult};
#[cfg(test)]
use crate::app::operation::OperationKind;
use crate::app::tasks::TaskHandle;
use crate::{
    history as backend,
    models::{Commit, DiffPreview, HistoryEdge},
};
pub use reveal::{GraphDropDialog, GraphDropTarget, RevealCommitDialog};
pub(crate) use search::HistorySearchState;
use std::sync::{atomic::AtomicBool, Arc};

/// Edges arrive in child row order from history::prepare. The running maximum
/// lets a row skip earlier edges without losing long merge connections.
#[derive(Default)]
pub struct GraphEdges {
    edges: Vec<HistoryEdge>,
    max_parent: Vec<usize>,
}

impl From<Vec<HistoryEdge>> for GraphEdges {
    fn from(edges: Vec<HistoryEdge>) -> Self {
        debug_assert!(edges.is_sorted_by_key(|edge| edge.child));
        let mut last = 0;
        let max_parent = edges
            .iter()
            .map(|edge| {
                last = last.max(edge.parent);
                last
            })
            .collect();
        Self { edges, max_parent }
    }
}

impl GraphEdges {
    pub fn at_row(&self, row: usize) -> impl Iterator<Item = &HistoryEdge> {
        let start = self.max_parent.partition_point(|&parent| parent < row);
        self.edges[start..]
            .iter()
            .take_while(move |edge| edge.child <= row)
            .filter(move |edge| edge.parent >= row)
    }
}

#[derive(Default)]
pub struct View {
    pub commits: Vec<Commit>,
    pub history_edges: GraphEdges,
    pub history_max_lane: usize,
    pub history_truncated: bool,
    pub history_loading: bool,
    pub history_error: Option<String>,
    pub history_all_branches: bool,
    /// Full ref added beside the current branch, such as `refs/heads/topic`.
    pub auxiliary_branch: Option<String>,
    /// Explicit refs (`refs/heads/...`, `refs/tags/...`) filtering the Journal graph.
    pub selected_refs: Vec<String>,
    pub journal_filter: String,
    pub selected_commit: Option<String>,
    pub commit_details_open: bool,
    pub commit_preview: Option<DiffPreview>,
    pub commit_preview_error: Option<String>,
    pub commit_files: Option<Vec<backend::CommitFile>>,
    pub selected_commit_file: Option<String>,
    pub tag: Option<String>,
    pub comparison_commit: Option<String>,
    pub comparing_with: Option<String>,
    pub reveal_commit: Option<String>,
    pub(super) history_worker: Option<TaskHandle<WorkerResult>>,
    pub(super) history_pending: bool,
    pub(super) automatic_read: bool,
    pub(super) automatic_preview: bool,
    pub(super) history_session: Session,
    pub(super) commit_preview_worker: Option<TaskHandle<WorkerResult>>,
    pub(super) loaded_commit: Option<String>,
    pub(super) loaded_commit_file: Option<String>,
    pub(super) commit_preview_generation: u64,
}

impl View {
    pub(super) fn reveal_head_on_reload(&mut self) {
        self.history_session.reveal_head = true;
    }

    pub(super) fn reveal_head(&mut self) {
        if self.history_loading {
            self.reveal_head_on_reload();
            return;
        }
        let Some(cursor) = &self.history_session.cursor else {
            return;
        };
        let Some(head) = self
            .commits
            .iter()
            .find(|commit| commit.hash == cursor.head())
        else {
            return;
        };
        if !head.matches(&self.journal_filter.trim().to_lowercase()) {
            self.journal_filter.clear();
        }
        self.history_session.restore = Some(Anchor {
            hash: head.hash.clone(),
            offset: 0.0,
            filter: self.journal_filter.clone(),
        });
    }

    pub fn ref_name(&self) -> Option<&str> {
        let reference = self.tag.as_deref()?;
        if let Some(path) = reference.strip_prefix("file:") {
            return Some(path);
        }
        reference
            .strip_prefix("refs/tags/")
            .or_else(|| reference.strip_prefix("refs/remotes/"))
            .or_else(|| reference.strip_prefix("refs/heads/"))
    }

    pub fn tag_commit(&self) -> Option<&str> {
        self.history_session.cursor.as_ref()?.tag_commit()
    }

    pub(super) fn invalidate_reads(&mut self) {
        if self.history_worker.take().is_some() {
            if let Some(cancel) = self.history_session.cancel.take() {
                crate::git::signal_cancel(&cancel);
            }
            self.history_session.generation = self.history_session.generation.wrapping_add(1);
            self.history_pending = true;
        }
        if self.commit_preview_worker.take().is_some() {
            if self.commit_files.is_none() {
                self.loaded_commit = None;
            }
            self.loaded_commit_file = None;
            self.commit_preview_generation = self.commit_preview_generation.wrapping_add(1);
        }
    }
}

#[derive(Clone)]
struct Anchor {
    hash: String,
    offset: f32,
    filter: String,
}

#[derive(Default)]
pub(super) struct Session {
    cursor: Option<backend::Cursor>,
    pub(super) cancel: Option<Arc<AtomicBool>>,
    pub(super) generation: u64,
    append: bool,
    notice: Option<String>,
    anchor: Option<Anchor>,
    restore: Option<Anchor>,
    reveal_head: bool,
}

impl Session {
    pub(super) fn clear_view(&mut self) {
        let generation = self.generation.wrapping_add(1);
        if let Some(cancel) = &self.cancel {
            crate::git::signal_cancel(cancel);
        }
        *self = Self {
            generation,
            ..Default::default()
        };
    }
}

impl SannyGitApp {
    fn commit_preview_matches(&self, path: &str, hash: &str, generation: u64) -> bool {
        self.repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .is_some_and(|repo| crate::repository::same_path(&repo.path, path))
            && self.workspace.history.selected_commit.as_deref() == Some(hash)
            && self.workspace.history.commit_preview_generation == generation
    }

    pub(super) fn apply_commit_patch(
        &mut self,
        path: String,
        file: String,
        hash: String,
        generation: u64,
        result: Result<DiffPreview, String>,
    ) {
        if self.commit_preview_matches(&path, &hash, generation)
            && self.workspace.history.selected_commit_file.as_ref() == Some(&file)
        {
            match result {
                Ok(preview) => {
                    self.workspace.history.commit_preview = Some(preview);
                    self.workspace.history.commit_preview_error = None;
                }
                Err(error) => self.workspace.history.commit_preview_error = Some(error),
            }
        }
    }

    pub(super) fn apply_commit_files(
        &mut self,
        path: String,
        hash: String,
        generation: u64,
        result: Result<Vec<backend::CommitFile>, String>,
    ) {
        if self.commit_preview_matches(&path, &hash, generation) {
            match result {
                Ok(files) => {
                    self.workspace.history.selected_commit_file =
                        files.first().map(|file| file.path.clone());
                    self.workspace.history.commit_files = Some(files);
                    self.workspace.history.commit_preview_error = None;
                }
                Err(error) => self.workspace.history.commit_preview_error = Some(error),
            }
        }
    }

    /// Same entry point as branch Log: opens the history window on the current branch.
    pub fn open_current_branch_log(&mut self) {
        if self.blocks_reads()
            || self
                .repository_list
                .repositories
                .get(self.repository_list.selected_repository)
                .is_none()
        {
            return;
        }
        let Some(current) = self
            .branches
            .entries
            .iter()
            .find(|entry| entry.current && entry.kind == crate::models::RefKind::Local)
        else {
            self.open_head_log();
            return;
        };
        let full_name = current.full_name.clone();
        self.branches.selected_branch = full_name.clone();
        self.branches.selected_ref_group = None;
        self.branches.clear_stash_selection();
        self.open_ref_log(full_name);
    }

    pub fn open_head_log(&mut self) {
        if self.blocks_reads()
            || self
                .repository_list
                .repositories
                .get(self.repository_list.selected_repository)
                .is_none()
            || self.workspace.history.commits.is_empty()
        {
            return;
        }
        self.close_tag_log();
        let hash = self
            .branches
            .entries
            .iter()
            .find(|entry| entry.current)
            .map(|entry| entry.hash.clone())
            .filter(|hash| {
                self.workspace
                    .history
                    .commits
                    .iter()
                    .any(|commit| &commit.hash == hash)
            })
            .unwrap_or_else(|| self.workspace.history.commits[0].hash.clone());
        self.workspace.history.journal_filter.clear();
        self.select_commit(hash.clone());
        self.workspace.history.reveal_commit = Some(hash);
    }

    /// Open current-branch history on a journal commit, replacing a ref-scoped log.
    pub fn open_commit_history(&mut self, hash: &str) -> bool {
        if self.blocks_reads()
            || self
                .repository_list
                .repositories
                .get(self.repository_list.selected_repository)
                .is_none()
            || !self
                .workspace
                .history
                .commits
                .iter()
                .any(|commit| commit.hash == hash)
        {
            return false;
        }
        self.close_tag_log();
        let hash = hash.to_owned();
        self.select_commit(hash.clone());
        self.workspace.history.commit_details_open = true;
        self.workspace.history.reveal_commit = Some(hash);
        if self.workspace.history.history_all_branches {
            self.workspace.history.history_all_branches = false;
            self.queue_history_reload();
        }
        true
    }

    pub fn open_ref_log(&mut self, tag: String) {
        if self.blocks_reads()
            || self
                .repository_list
                .repositories
                .get(self.repository_list.selected_repository)
                .is_none()
            || !self
                .branches
                .entries
                .iter()
                .any(|entry| entry.full_name == tag)
        {
            return;
        }
        if self
            .workspace
            .tag_log
            .as_ref()
            .and_then(|view| view.tag.as_ref())
            == Some(&tag)
        {
            self.with_history_window(|app| {
                if let Some(hash) = app.workspace.history.tag_commit().map(str::to_owned) {
                    app.workspace.history.journal_filter.clear();
                    app.select_commit(hash.clone());
                    app.workspace.history.reveal_commit = Some(hash);
                }
            });
            return;
        }
        self.close_tag_log();
        self.workspace.history.commit_details_open = false;
        self.workspace.tag_log = Some(View {
            tag: Some(tag),
            commit_details_open: true,
            ..View::default()
        });
        self.with_history_window(|app| app.queue_history_reload());
    }

    pub fn close_tag_log(&mut self) {
        if let Some(mut view) = self.workspace.tag_log.take() {
            view.history_session.clear_view();
        }
    }

    pub fn history_window(&self) -> &View {
        self.workspace
            .tag_log
            .as_ref()
            .unwrap_or(&self.workspace.history)
    }

    pub fn with_history_window(&mut self, f: impl FnOnce(&mut Self)) {
        if let Some(mut view) = self.workspace.tag_log.take() {
            std::mem::swap(&mut self.workspace.history, &mut view);
            f(self);
            std::mem::swap(&mut self.workspace.history, &mut view);
            self.workspace.tag_log = Some(view);
        } else {
            f(self);
        }
    }

    pub fn close_history_window(&mut self) {
        self.close_tag_log();
        self.workspace.history.commit_details_open = false;
    }
}

#[cfg(test)]
mod tests;
