use crate::app::{SannyGitApp, WorkerResult};
use crate::history as backend;
use std::path::PathBuf;

pub struct RevealCommitDialog {
    pub query: String,
    pub error: Option<String>,
    pub loading: bool,
    pub focus_input: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GraphDropTarget {
    Branch { full_name: String, label: String },
    Commit { hash: String, label: String },
}

pub struct GraphDropDialog {
    pub source_label: String,
    pub target_label: String,
    pub action_target: GraphDropTarget,
}

impl SannyGitApp {
    pub fn open_reveal_commit(&mut self) {
        if self.blocks_reads()
            || self
                .repository_list
                .repositories
                .get(self.repository_list.selected_repository)
                .is_none()
        {
            return;
        }
        self.dialogs.reveal_commit = Some(RevealCommitDialog {
            query: String::new(),
            error: None,
            loading: false,
            focus_input: true,
        });
    }

    pub fn submit_reveal_commit(&mut self) {
        let Some(dialog) = self.dialogs.reveal_commit.as_mut() else {
            return;
        };
        if dialog.loading {
            return;
        }
        let query = dialog.query.trim().to_owned();
        if query.is_empty() {
            dialog.error = Some("Enter a commit ID, branch, or tag to reveal.".into());
            return;
        }
        // Fast path: if the query uniquely matches a loaded commit hash prefix, reveal directly.
        if query.len() >= 4 && query.bytes().all(|b| b.is_ascii_hexdigit()) {
            let lower = query.to_ascii_lowercase();
            let mut matches = self
                .workspace
                .history
                .commits
                .iter()
                .filter(|commit| commit.hash.starts_with(&lower));
            if let Some(first) = matches.next() {
                if matches.next().is_none() {
                    let hash = first.hash.clone();
                    self.dialogs.reveal_commit = None;
                    self.reveal_commit_hash(hash);
                    return;
                }
            }
        }
        let Some(repository) = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
        else {
            return;
        };
        let path = repository.path.clone();
        let root = PathBuf::from(&path);
        dialog.error = None;
        dialog.loading = true;
        if !self.start_worker(move |git| WorkerResult::RevealCommit {
            root: path,
            result: backend::resolve_commit(git, &root, &query),
        }) {
            if let Some(dialog) = self.dialogs.reveal_commit.as_mut() {
                dialog.loading = false;
                dialog.error = Some("Wait for the current operation to finish.".into());
            }
        }
    }

    pub(in crate::app) fn finish_reveal_commit(
        &mut self,
        root: String,
        result: Result<String, String>,
    ) {
        let same_repo = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .is_some_and(|repo| crate::repository::same_path(&repo.path, &root));
        if !same_repo {
            self.dialogs.reveal_commit = None;
            return;
        }
        match result {
            Ok(hash) => {
                self.dialogs.reveal_commit = None;
                self.reveal_commit_hash(hash);
            }
            Err(error) => {
                if let Some(dialog) = self.dialogs.reveal_commit.as_mut() {
                    dialog.loading = false;
                    dialog.error = Some(error);
                } else {
                    self.workspace.error = Some(error);
                }
            }
        }
    }

    pub fn reveal_commit_hash(&mut self, hash: String) {
        if self
            .workspace
            .history
            .commits
            .iter()
            .any(|commit| commit.hash == hash)
        {
            if !self
                .workspace
                .history
                .commits
                .iter()
                .find(|commit| commit.hash == hash)
                .is_some_and(|commit| {
                    commit.matches(&self.workspace.history.journal_filter.trim().to_lowercase())
                })
            {
                self.workspace.history.journal_filter.clear();
            }
            self.select_commit(hash.clone());
            self.workspace.history.reveal_commit = Some(hash);
            return;
        }
        self.workspace.history.journal_filter.clear();
        self.workspace.history.selected_commit = Some(hash.clone());
        self.workspace.history.reveal_commit = Some(hash);
        if self.workspace.history.tag.is_none() {
            self.workspace.history.selected_refs.clear();
            self.workspace.history.history_all_branches = true;
        }
        self.queue_history_reload();
    }

    pub fn toggle_journal_ref_filter(&mut self, full_name: String) {
        let refs = &mut self.workspace.history.selected_refs;
        if let Some(pos) = refs.iter().position(|r| r == &full_name) {
            refs.remove(pos);
        } else {
            refs.push(full_name);
            refs.sort();
        }
        if !self.workspace.history.selected_refs.is_empty() {
            self.workspace.history.history_all_branches = false;
        }
        self.reload_history();
    }

    pub fn clear_journal_ref_filter(&mut self) {
        if !self.workspace.history.selected_refs.is_empty() {
            self.workspace.history.selected_refs.clear();
            self.reload_history();
        }
    }

    pub fn set_journal_comparison_ref(&mut self, full_name: Option<String>) {
        if self.workspace.history.auxiliary_branch == full_name
            && (full_name.is_none()
                || (!self.workspace.history.history_all_branches
                    && self.workspace.history.selected_refs.is_empty()))
        {
            return;
        }
        self.workspace.history.auxiliary_branch = full_name.clone();
        if full_name.is_some() {
            self.workspace.history.history_all_branches = false;
            self.workspace.history.selected_refs.clear();
        }
        self.reload_history();
    }

    pub fn open_graph_drop(
        &mut self,
        source_label: String,
        target_label: String,
        action_target: GraphDropTarget,
    ) {
        if !self.merge_allowed() {
            return;
        }
        self.dialogs.graph_drop = Some(GraphDropDialog {
            source_label,
            target_label,
            action_target,
        });
    }

    pub fn apply_graph_drop(&mut self, rebase: bool) {
        let Some(drop) = self.dialogs.graph_drop.take() else {
            return;
        };
        match (drop.action_target, rebase) {
            (GraphDropTarget::Branch { full_name, .. }, true) => {
                self.branches.selected_branch = full_name;
                self.open_rebase();
            }
            (GraphDropTarget::Branch { full_name, .. }, false) => {
                self.branches.selected_branch = full_name;
                self.open_merge();
            }
            (GraphDropTarget::Commit { hash, .. }, true) => self.open_rebase_commit(hash),
            (GraphDropTarget::Commit { hash, .. }, false) => self.open_merge_commit(hash),
        }
    }
}
