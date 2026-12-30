use super::Anchor;
use crate::app::{SannyGitApp, WorkerResult};
use crate::history as backend;
use std::path::PathBuf;
use std::sync::{atomic::AtomicBool, Arc};

impl SannyGitApp {
    pub(in crate::app) fn queue_history_reload(&mut self) {
        self.queue_history_read(false);
    }

    pub(in crate::app) fn queue_history_read(&mut self, automatic: bool) {
        self.workspace.history.automatic_read = automatic
            && (!self.workspace.history.history_loading || self.workspace.history.automatic_read);
        if let Some(cancel) = self.workspace.history.history_session.cancel.take() {
            crate::git::signal_cancel(&cancel);
            self.workspace.history.history_worker = None;
        }
        self.workspace.history.history_session.generation = self
            .workspace
            .history
            .history_session
            .generation
            .wrapping_add(1);
        self.workspace.history.history_session.append = false;
        self.workspace.history.history_session.notice = None;
        self.workspace.history.history_pending = true;
        self.workspace.history.history_loading = true;
        self.workspace.history.history_error = None;
    }

    pub fn reload_history(&mut self) {
        if self.blocks_reads()
            || self
                .repository_list
                .repositories
                .get(self.repository_list.selected_repository)
                .is_none()
        {
            return;
        }
        self.queue_history_reload();
        if self.workspace.history.tag.is_none() {
            self.workspace.history.reveal_head_on_reload();
        }
    }

    pub(crate) fn history_reload_pending(&self) -> bool {
        self.workspace.history.history_pending || self.workspace.history.history_loading
    }

    pub fn history_can_load_more(&self) -> bool {
        !self.blocks_reads()
            && !self.workspace.history.history_loading
            && !self.workspace.history.history_pending
            && self
                .repository_list
                .repositories
                .get(self.repository_list.selected_repository)
                .is_some()
            && self
                .workspace
                .history
                .history_session
                .cursor
                .as_ref()
                .is_some_and(|cursor| {
                    cursor.has_more()
                        && cursor.accepts_walk(
                            self.workspace.history.history_all_branches,
                            &self.journal_walk(),
                        )
                        && cursor.loaded() == self.workspace.history.commits.len()
                })
    }

    pub fn history_at_limit(&self) -> bool {
        self.workspace
            .history
            .history_session
            .cursor
            .as_ref()
            .is_some_and(backend::Cursor::at_limit)
    }

    pub fn history_cancellable(&self) -> bool {
        self.workspace.history.history_loading
            && (self.workspace.history.history_pending
                || self.workspace.history.history_session.cancel.is_some())
    }

    pub fn history_notice(&self) -> Option<&str> {
        self.workspace.history.history_session.notice.as_deref()
    }

    pub fn load_more_history(&mut self) {
        if !self.history_can_load_more() {
            return;
        }
        self.workspace.history.history_session.generation = self
            .workspace
            .history
            .history_session
            .generation
            .wrapping_add(1);
        self.workspace.history.history_session.append = true;
        self.workspace.history.automatic_read = false;
        self.workspace.history.history_session.notice = None;
        self.workspace.history.history_pending = true;
        self.workspace.history.history_loading = true;
        self.workspace.history.history_error = None;
    }

    pub fn cancel_history(&mut self) {
        if !self.history_cancellable() {
            return;
        }
        if let Some(cancel) = self.workspace.history.history_session.cancel.take() {
            crate::git::signal_cancel(&cancel);
            self.workspace.history.history_worker = None;
        }
        self.workspace.history.history_error = None;
        self.workspace.history.history_session.generation = self
            .workspace
            .history
            .history_session
            .generation
            .wrapping_add(1);
        self.workspace.history.history_loading = false;
        self.workspace.history.history_pending = false;
        self.workspace.history.history_session.reveal_head = false;
        self.workspace.history.history_session.notice = Some("History loading cancelled; previous rows and selection are retained. Use More or Reload to retry.".into());
    }

    pub(in crate::app) fn load_history(&mut self) {
        if self.blocks_reads()
            || self.workspace.history.history_worker.is_some()
            || !self.workspace.history.history_pending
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
        let all = self.workspace.history.history_all_branches;
        let walk = self.journal_walk();
        let tag = self.workspace.history.tag.clone();
        let generation = self.workspace.history.history_session.generation;
        let append = self.workspace.history.history_session.append;
        let cursor = self.workspace.history.history_session.cursor.clone();
        let previous = if append {
            self.workspace.history.commits.clone()
        } else {
            Vec::new()
        };
        let requested = self.workspace.history.commits.len().max(backend::PAGE_SIZE);
        let keep = self
            .workspace
            .history
            .selected_commit
            .iter()
            .cloned()
            .chain(
                self.workspace
                    .history
                    .history_session
                    .anchor
                    .iter()
                    .map(|anchor| anchor.hash.clone()),
            )
            .chain(
                self.workspace
                    .history
                    .commits
                    .last()
                    .map(|commit| commit.hash.clone()),
            )
            .collect::<Vec<_>>();
        let cancel = Arc::new(AtomicBool::new(false));
        self.workspace.history.history_session.cancel = Some(cancel.clone());
        self.workspace.history.history_pending = false;
        match self.spawn_reader_with_cancel(
            None,
            self.workspace.history.history_session.cancel.clone(),
            move |git| {
                let root = PathBuf::from(&path);
                let result = if append {
                    cursor
                        .as_ref()
                        .ok_or_else(|| "Reload history before loading more.".to_owned())
                        .and_then(|cursor| backend::more(git, &root, cursor, previous, &cancel))
                } else if let Some(tag) = tag.as_deref() {
                    if let Some(file) = tag.strip_prefix("file:") {
                        backend::reload_file(git, &root, file, requested, &keep, &cancel)
                    } else {
                        backend::reload_tag(git, &root, tag, requested, &keep, &cancel)
                    }
                } else if all {
                    backend::reload_all(
                        git,
                        &root,
                        true,
                        walk.recyclable,
                        requested,
                        &keep,
                        &cancel,
                    )
                } else {
                    backend::reload_walk(git, &root, &walk, requested, &keep, &cancel)
                };
                WorkerResult::History {
                    path,
                    all,
                    generation,
                    append,
                    result,
                }
            },
        ) {
            Ok(receiver) => self.workspace.history.history_worker = Some(receiver),
            Err(error) => {
                self.workspace.history.history_session.cancel = None;
                self.workspace.history.history_loading = false;
                self.workspace.history.history_error = Some(error);
            }
        }
    }

    pub(in crate::app) fn apply_history(
        &mut self,
        path: String,
        all: bool,
        generation: u64,
        append: bool,
        result: Result<backend::Page, String>,
    ) {
        if !self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .is_some_and(|repository| crate::repository::same_path(&repository.path, &path))
            || self.workspace.history.history_all_branches != all
            || self.workspace.history.history_session.generation != generation
        {
            return;
        }
        self.workspace.history.history_loading = false;
        self.workspace.history.history_session.cancel = None;
        match result {
            Ok(page) => {
                if all && self.workspace.history.tag.is_none() {
                    self.workspace.working_tree.refs_token =
                        Some(page.cursor.listed_refs().to_vec());
                }
                if !append {
                    self.workspace.history.history_session.restore =
                        self.workspace.history.history_session.anchor.clone();
                }
                self.workspace.history.commits = page.history.commits;
                self.workspace.history.history_edges = page.history.edges.into();
                self.workspace.history.history_max_lane = page.history.max_lane;
                self.workspace.history.history_truncated = page.history.truncated;
                let tag_commit = page.cursor.tag_commit().map(str::to_owned);
                self.workspace.history.history_session.cursor = Some(page.cursor);
                if std::mem::take(&mut self.workspace.history.history_session.reveal_head) {
                    self.workspace.history.reveal_head();
                }
                self.workspace.history.history_error = None;
                self.workspace.history.history_session.notice = None;
                self.clear_status_degraded(&path);
                if !self.workspace.history.commits.iter().any(|commit| {
                    Some(&commit.hash) == self.workspace.history.selected_commit.as_ref()
                }) {
                    self.clear_commit_preview();
                    self.workspace.history.automatic_preview =
                        self.workspace.history.automatic_read;
                    let fallback = tag_commit.or_else(|| {
                        self.workspace
                            .history
                            .tag
                            .as_ref()
                            .and_then(|_| self.workspace.history.commits.first())
                            .map(|commit| commit.hash.clone())
                    });
                    self.workspace.history.selected_commit = fallback.clone();
                    self.workspace.history.reveal_commit = fallback;
                    self.workspace.history.commit_details_open =
                        self.workspace.history.tag.is_some()
                            || self.workspace.history.selected_commit.is_some();
                }
            }
            Err(error) => self.workspace.history.history_error = Some(error),
        }
    }

    pub(in crate::app) fn history_refs_match(&self, refs: &[u8]) -> bool {
        self.workspace
            .history
            .history_session
            .cursor
            .as_ref()
            .is_some_and(|cursor| cursor.all_branches() && cursor.listed_refs() == refs)
    }

    pub(crate) fn journal_walk(&self) -> backend::JournalWalk {
        let preferences = &self.settings.preferences;
        backend::JournalWalk {
            incoming: preferences.journal_show_incoming,
            rewritten: preferences.journal_show_rewritten,
            recyclable: preferences.journal_show_recyclable,
            common: preferences.journal_show_common,
            auxiliary: self.workspace.history.auxiliary_branch.clone(),
            selected_refs: self.workspace.history.selected_refs.clone(),
        }
    }

    pub(crate) fn remember_history_scroll(&mut self, hash: String, offset: f32) {
        self.workspace.history.history_session.anchor = Some(Anchor {
            hash,
            offset,
            filter: self.workspace.history.journal_filter.clone(),
        });
    }

    pub(crate) fn take_history_scroll(&mut self) -> Option<(String, f32)> {
        self.workspace
            .history
            .history_session
            .restore
            .take()
            .filter(|anchor| anchor.filter == self.workspace.history.journal_filter)
            .map(|anchor| (anchor.hash, anchor.offset))
    }
}
