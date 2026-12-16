use std::path::PathBuf;

use super::{SannyGitApp, WorkerResult};

impl SannyGitApp {
    pub(super) fn clear_commit_preview(&mut self) {
        self.workspace.history.automatic_preview = false;
        self.workspace.history.commit_preview_worker = None;
        self.workspace.history.commit_preview = None;
        self.workspace.history.commit_preview_error = None;
        self.workspace.history.loaded_commit = None;
        self.workspace.history.commit_files = None;
        self.workspace.history.selected_commit_file = None;
        self.workspace.history.loaded_commit_file = None;
        self.workspace.history.comparing_with = None;
        self.workspace.history.commit_preview_generation = self
            .workspace
            .history
            .commit_preview_generation
            .wrapping_add(1);
    }

    pub(crate) fn load_commit_preview(&mut self) {
        if self.blocks_reads()
            || self.workspace.history.commit_preview_worker.is_some()
            || !self.workspace.history.commit_details_open
            || self.workspace.history.comparing_with.is_some()
        {
            return;
        }
        self.load_commit_preview_inner();
    }

    pub fn select_commit(&mut self, hash: String) {
        if !self
            .workspace
            .history
            .commits
            .iter()
            .any(|c| c.hash == hash)
        {
            return;
        }
        if self.workspace.history.selected_commit.as_ref() != Some(&hash)
            || self.workspace.history.automatic_preview
        {
            self.clear_commit_preview();
        }
        self.workspace.history.selected_commit = Some(hash);
        self.workspace.history.commit_details_open = true;
    }

    pub fn select_commit_file(&mut self, path: String) {
        if !self
            .workspace
            .history
            .commit_files
            .as_ref()
            .is_some_and(|files| files.iter().any(|f| f.path == path))
            || self.workspace.history.selected_commit_file.as_ref() == Some(&path)
        {
            return;
        }
        self.workspace.history.selected_commit_file = Some(path);
        self.workspace.history.automatic_preview = false;
        self.workspace.history.commit_preview_worker = None;
        self.workspace.history.commit_preview = None;
        self.workspace.history.commit_preview_error = None;
        self.workspace.history.loaded_commit_file = None;
        self.workspace.history.commit_preview_generation = self
            .workspace
            .history
            .commit_preview_generation
            .wrapping_add(1);
    }

    pub fn retry_commit_preview(&mut self) {
        if self.blocks_reads() {
            return;
        }
        self.workspace.history.commit_preview_worker = None;
        self.workspace.history.automatic_preview = false;
        if self.workspace.history.commit_files.is_none() {
            self.workspace.history.loaded_commit = None;
        }
        self.workspace.history.loaded_commit_file = None;
        self.workspace.history.commit_preview_error = None;
        self.workspace.history.commit_preview_generation = self
            .workspace
            .history
            .commit_preview_generation
            .wrapping_add(1);
    }

    fn load_commit_preview_inner(&mut self) {
        let Some(hash) = self.workspace.history.selected_commit.clone() else {
            return;
        };
        let Some(commit) = self
            .workspace
            .history
            .commits
            .iter()
            .find(|c| c.hash == hash)
        else {
            return;
        };
        let parent = commit.parents.first().cloned();
        let Some(repository) = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
        else {
            return;
        };
        let path = repository.path.clone();
        let root = PathBuf::from(&path);
        let generation = self.workspace.history.commit_preview_generation;
        if self.workspace.history.loaded_commit.as_ref() != Some(&hash) {
            self.workspace.history.loaded_commit = Some(hash.clone());
            match self.spawn_reader(None, move |git| WorkerResult::CommitFiles {
                result: crate::history::files(git, &root, &hash, parent.as_deref()),
                path,
                hash,
                generation,
            }) {
                Ok(receiver) => self.workspace.history.commit_preview_worker = Some(receiver),
                Err(error) => self.workspace.history.commit_preview_error = Some(error),
            }
            return;
        }
        let Some(file) = self
            .workspace
            .history
            .commit_files
            .as_ref()
            .and_then(|files| {
                files.iter().find(|file| {
                    Some(&file.path) == self.workspace.history.selected_commit_file.as_ref()
                })
            })
            .cloned()
        else {
            return;
        };
        if self.workspace.history.loaded_commit_file.as_ref() == Some(&file.path) {
            return;
        }
        self.workspace.history.loaded_commit_file = Some(file.path.clone());
        match self.spawn_reader(None, move |git| WorkerResult::CommitPatch {
            result: crate::history::file_patch(git, &root, &hash, parent.as_deref(), &file)
                .map(|patch| crate::models::DiffPreview::new(&patch)),
            path,
            file: file.path,
            generation,
            hash,
        }) {
            Ok(receiver) => self.workspace.history.commit_preview_worker = Some(receiver),
            Err(error) => self.workspace.history.commit_preview_error = Some(error),
        }
    }
}
