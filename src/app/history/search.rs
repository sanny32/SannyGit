//! Background full-repository history search state for Journal and History window.
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
};

use super::super::SannyGitApp;
use crate::{git::GitContext, history, models::Commit};

struct SearchMessage {
    generation: u64,
    query: String,
    result: Result<Vec<Commit>, String>,
}

#[derive(Default)]
pub(crate) struct HistorySearchState {
    generation: u64,
    pub active_query: Option<String>,
    pub loading: bool,
    pub error: Option<String>,
    pub results: Vec<Commit>,
    cancel: Option<Arc<AtomicBool>>,
    receiver: Option<mpsc::Receiver<SearchMessage>>,
}

impl HistorySearchState {
    pub(crate) fn matches_filter(&self, filter: &str) -> bool {
        let trimmed = filter.trim();
        !trimmed.is_empty() && self.active_query.as_deref() == Some(trimmed)
    }

    pub(crate) fn clear(&mut self) {
        if let Some(flag) = self.cancel.take() {
            flag.store(true, Ordering::Release);
        }
        self.generation = self.generation.wrapping_add(1);
        self.active_query = None;
        self.loading = false;
        self.error = None;
        self.results.clear();
        self.receiver = None;
    }
}

impl SannyGitApp {
    pub(crate) fn search_full_history(&mut self) {
        let query = self.workspace.history.journal_filter.trim().to_owned();
        if query.is_empty() {
            self.history_search.clear();
            return;
        }
        let Some(repo_path) = self.current_repo_path().map(str::to_owned) else {
            return;
        };
        if let Some(flag) = self.history_search.cancel.take() {
            flag.store(true, Ordering::Release);
        }
        let generation = self.history_search.generation.wrapping_add(1);
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_worker = Arc::clone(&cancel);
        let git = GitContext::new(self.settings.preferences.git_executable.clone())
            .with_proxy(self.settings.preferences.proxy.clone());
        let root = PathBuf::from(repo_path);
        let all_branches = self.workspace.history.history_all_branches;
        let repaint = self.tasks.index_repaint.clone();
        let (tx, rx) = mpsc::channel();

        self.history_search.generation = generation;
        self.history_search.active_query = Some(query.clone());
        self.history_search.loading = true;
        self.history_search.error = None;
        self.history_search.results.clear();
        self.history_search.cancel = Some(cancel);
        self.history_search.receiver = Some(rx);

        let _ = std::thread::Builder::new()
            .name("sannygit-history-search".into())
            .spawn(move || {
                let result =
                    history::search_commits(&git, &root, &query, all_branches, &cancel_worker);
                let _ = tx.send(SearchMessage {
                    generation,
                    query,
                    result,
                });
                if let Some(ctx) = repaint {
                    ctx.request_repaint();
                }
            });
    }

    pub(crate) fn clear_history_search(&mut self) {
        self.history_search.clear();
    }

    pub(crate) fn poll_history_search(&mut self) {
        let received = match self.history_search.receiver.as_ref() {
            Some(rx) => match rx.try_recv() {
                Ok(msg) => Some(Ok(msg)),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => Some(Err(())),
            },
            None => None,
        };
        let Some(received) = received else {
            return;
        };
        self.history_search.receiver = None;
        self.history_search.cancel = None;
        self.history_search.loading = false;
        let Ok(msg) = received else {
            self.history_search.error = Some("History search stopped unexpectedly.".into());
            return;
        };
        if msg.generation != self.history_search.generation {
            return;
        }
        self.history_search.active_query = Some(msg.query);
        match msg.result {
            Ok(commits) => {
                self.history_search.results = commits;
                self.history_search.error = None;
            }
            Err(error) => {
                self.history_search.results.clear();
                self.history_search.error = Some(error);
            }
        }
    }
}
