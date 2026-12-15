use std::time::{Duration, Instant};

use super::{
    GitFlowAvailability, LfsAvailabilityUpdate, SubtreeAvailability, WorktreeAvailability,
};
use crate::app::tasks::TaskHandle;
use crate::app::SannyGitApp;
use crate::{
    git,
    gitflow::{self, GitFlowState},
    lfs::{self, LfsAvailability},
    logging, repository,
};

impl SannyGitApp {
    pub(in crate::app) fn invalidate_worktree_availability(&mut self) {
        self.manager.availability_receiver = None;
        self.manager.availability_checked = None;
    }

    pub(in crate::app) fn update_worktree_availability(&mut self, context: &eframe::egui::Context) {
        if let Some(receiver) = &self.manager.availability_receiver {
            match receiver.poll_next() {
                Some(Ok(update)) => {
                    self.manager.availability_receiver = None;
                    if self
                        .repository_list
                        .repositories
                        .get(self.repository_list.selected_repository)
                        .is_some_and(|r| repository::same_path(&r.path, &update.path))
                    {
                        match update.result {
                            Ok((remove, prune)) => {
                                self.manager.worktree_availability =
                                    Some((update.path, remove, prune))
                            }
                            Err(_) => {
                                self.manager.worktree_availability = None;
                                log_worktree_probe_failure("probe_failed");
                            }
                        }
                    }
                }
                None => return,
                Some(Err(())) => {
                    self.manager.availability_receiver = None;
                    self.manager.worktree_availability = None;
                    log_worktree_probe_failure("worker_disconnected");
                }
            }
        }
        if self.busy()
            || self
                .manager
                .availability_checked
                .is_some_and(|time| time.elapsed() < Duration::from_secs(30))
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
        let git_context = git::GitContext::new(self.settings.preferences.git_executable.clone());
        let context = context.clone();
        self.manager.availability_checked = Some(Instant::now());
        match TaskHandle::spawn_channel(
            "sannygit-worktree-availability",
            None,
            None,
            false,
            move |sender, task_cancel| {
                let git_context = git_context.with_cancel(task_cancel);
                let git = &git_context;
                let result = repository::worktree_availability(git, std::path::Path::new(&path));
                let _ = sender.send(WorktreeAvailability { path, result });
                context.request_repaint();
            },
        ) {
            Ok(receiver) => self.manager.availability_receiver = Some(receiver),
            Err(_) => {
                self.manager.worktree_availability = None;
                log_worktree_probe_failure("worker_start_failed");
            }
        }
    }

    pub(in crate::app) fn invalidate_gitflow_availability(&mut self) {
        self.manager.gitflow_availability_receiver = None;
        self.manager.gitflow_availability_checked = None;
    }

    pub fn current_gitflow_state(&self) -> Option<&GitFlowState> {
        let active_path = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .map(|repository| repository.path.as_str())?;
        self.manager
            .gitflow_availability
            .as_ref()
            .filter(|(path, _)| repository::same_path(path, active_path))
            .map(|(_, state)| state)
    }

    pub(in crate::app) fn update_gitflow_availability(&mut self, context: &eframe::egui::Context) {
        if let Some(receiver) = &self.manager.gitflow_availability_receiver {
            match receiver.poll_next() {
                Some(Ok(update)) => {
                    self.manager.gitflow_availability_receiver = None;
                    if self
                        .repository_list
                        .repositories
                        .get(self.repository_list.selected_repository)
                        .is_some_and(|r| repository::same_path(&r.path, &update.path))
                    {
                        match update.result {
                            Ok(state) => {
                                self.manager.gitflow_availability = Some((update.path, state));
                            }
                            Err(_) => {
                                self.manager.gitflow_availability = None;
                            }
                        }
                    }
                }
                None => return,
                Some(Err(())) => {
                    self.manager.gitflow_availability_receiver = None;
                    self.manager.gitflow_availability = None;
                }
            }
        }
        if self.busy()
            || self
                .manager
                .gitflow_availability_checked
                .is_some_and(|time| time.elapsed() < Duration::from_secs(30))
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
        let git_context = git::GitContext::new(self.settings.preferences.git_executable.clone());
        let context = context.clone();
        self.manager.gitflow_availability_checked = Some(Instant::now());
        if let Ok(receiver) = TaskHandle::spawn_channel(
            "sannygit-gitflow-availability",
            None,
            None,
            false,
            move |sender, task_cancel| {
                let git_context = git_context.with_cancel(task_cancel);
                let result = gitflow::inspect(&git_context, std::path::Path::new(&path));
                let _ = sender.send(GitFlowAvailability { path, result });
                context.request_repaint();
            },
        ) {
            self.manager.gitflow_availability_receiver = Some(receiver);
        }
    }

    pub(in crate::app) fn invalidate_lfs_availability(&mut self) {
        self.manager.lfs_availability_receiver = None;
        self.manager.lfs_availability_checked = None;
    }

    pub fn current_lfs_availability(&self) -> Option<&LfsAvailability> {
        let active_path = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .map(|repository| repository.path.as_str())?;
        self.manager
            .lfs_availability
            .as_ref()
            .filter(|(path, _)| repository::same_path(path, active_path))
            .map(|(_, availability)| availability)
    }

    pub(in crate::app) fn update_lfs_availability(&mut self, context: &eframe::egui::Context) {
        if let Some(receiver) = &self.manager.lfs_availability_receiver {
            match receiver.poll_next() {
                Some(Ok(update)) => {
                    self.manager.lfs_availability_receiver = None;
                    if self
                        .repository_list
                        .repositories
                        .get(self.repository_list.selected_repository)
                        .is_some_and(|r| repository::same_path(&r.path, &update.path))
                    {
                        match update.result {
                            Ok(availability) => {
                                self.manager.lfs_availability = Some((update.path, availability));
                            }
                            Err(_) => {
                                self.manager.lfs_availability = None;
                            }
                        }
                    }
                }
                None => return,
                Some(Err(())) => {
                    self.manager.lfs_availability_receiver = None;
                    self.manager.lfs_availability = None;
                }
            }
        }
        if self.busy()
            || self
                .manager
                .lfs_availability_checked
                .is_some_and(|time| time.elapsed() < Duration::from_secs(30))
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
        let git_context = git::GitContext::new(self.settings.preferences.git_executable.clone());
        let context = context.clone();
        self.manager.lfs_availability_checked = Some(Instant::now());
        if let Ok(receiver) = TaskHandle::spawn_channel(
            "sannygit-lfs-availability",
            None,
            None,
            false,
            move |sender, task_cancel| {
                let git_context = git_context.with_cancel(task_cancel);
                let result = lfs::availability(&git_context, std::path::Path::new(&path));
                let _ = sender.send(LfsAvailabilityUpdate { path, result });
                context.request_repaint();
            },
        ) {
            self.manager.lfs_availability_receiver = Some(receiver);
        }
    }

    pub fn lfs_repo_configured(&self) -> bool {
        self.current_lfs_availability()
            .is_some_and(|availability| availability.repo_configured)
    }

    pub fn lfs_install_blocker(&self) -> Option<&'static str> {
        if self.busy() {
            Some("Wait for the current operation to finish")
        } else if self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .is_none()
        {
            Some("Open a repository first")
        } else {
            None
        }
    }

    pub fn lfs_track_blocker(&self) -> Option<&'static str> {
        if let Some(reason) = self.lfs_install_blocker() {
            return Some(reason);
        }
        if !self.lfs_repo_configured() {
            return Some("Install Git LFS in this repository first (Local → LFS → Install…)");
        }
        None
    }

    pub fn lfs_prune_blocker(&self) -> Option<&'static str> {
        self.lfs_track_blocker()
    }

    pub(super) fn lfs_lock_paths(&self) -> Vec<String> {
        use crate::models::ChangeKind;
        self.selected_change_indices()
            .into_iter()
            .filter_map(|index| self.workspace.changes.get(index))
            .filter(|change| {
                !matches!(
                    change.kind,
                    ChangeKind::Deleted | ChangeKind::Conflicted | ChangeKind::Ignored
                )
            })
            .map(|change| change.path.clone())
            .collect()
    }

    pub(super) fn lfs_unlock_paths(&self) -> Vec<String> {
        use crate::models::ChangeKind;
        let locked = self
            .current_lfs_availability()
            .map(|availability| &availability.locked_paths);
        self.selected_change_indices()
            .into_iter()
            .filter_map(|index| self.workspace.changes.get(index))
            .filter(|change| {
                locked.is_some_and(|paths| paths.contains(&change.path))
                    || !matches!(change.kind, ChangeKind::Untracked | ChangeKind::Ignored)
            })
            .map(|change| change.path.clone())
            .collect()
    }

    pub fn lfs_lock_blocker(&self) -> Option<&'static str> {
        if let Some(reason) = self.lfs_track_blocker() {
            return Some(reason);
        }
        if !self.view_is_current() {
            return Some("Refresh the working tree before locking files");
        }
        let paths = self.lfs_lock_paths();
        if paths.is_empty() {
            return Some("Select one or more files in Changes to lock");
        }
        if let Some(availability) = self.current_lfs_availability() {
            if paths
                .iter()
                .all(|path| availability.locked_paths.contains(path))
            {
                return Some("Selected files are already locked");
            }
        }
        None
    }

    pub fn lfs_unlock_blocker(&self) -> Option<&'static str> {
        if let Some(reason) = self.lfs_track_blocker() {
            return Some(reason);
        }
        if !self.view_is_current() {
            return Some("Refresh the working tree before unlocking files");
        }
        if self.lfs_unlock_paths().is_empty() {
            return Some("Select one or more tracked files in Changes to unlock");
        }
        None
    }

    pub(in crate::app) fn invalidate_subtree_availability(&mut self) {
        self.manager.subtree_availability_receiver = None;
        self.manager.subtree_availability_checked = None;
    }

    pub fn has_subtrees(&self) -> bool {
        let Some(active_path) = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .map(|repository| repository.path.as_str())
        else {
            return false;
        };
        self.manager
            .subtree_availability
            .as_ref()
            .is_some_and(|(path, present)| *present && repository::same_path(path, active_path))
    }

    pub(in crate::app) fn update_subtree_availability(&mut self, context: &eframe::egui::Context) {
        if let Some(receiver) = &self.manager.subtree_availability_receiver {
            match receiver.poll_next() {
                Some(Ok(update)) => {
                    self.manager.subtree_availability_receiver = None;
                    if self
                        .repository_list
                        .repositories
                        .get(self.repository_list.selected_repository)
                        .is_some_and(|r| repository::same_path(&r.path, &update.path))
                    {
                        match update.result {
                            Ok(present) => {
                                self.manager.subtree_availability = Some((update.path, present));
                            }
                            Err(_) => {
                                self.manager.subtree_availability = None;
                            }
                        }
                    }
                }
                None => return,
                Some(Err(())) => {
                    self.manager.subtree_availability_receiver = None;
                    self.manager.subtree_availability = None;
                }
            }
        }
        if self.busy()
            || self
                .manager
                .subtree_availability_checked
                .is_some_and(|time| time.elapsed() < Duration::from_secs(30))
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
        let git_context = git::GitContext::new(self.settings.preferences.git_executable.clone());
        let context = context.clone();
        self.manager.subtree_availability_checked = Some(Instant::now());
        if let Ok(receiver) = TaskHandle::spawn_channel(
            "sannygit-subtree-availability",
            None,
            None,
            false,
            move |sender, task_cancel| {
                let git_context = git_context.with_cancel(task_cancel);
                let result =
                    crate::subtree::list_subtrees(&git_context, std::path::Path::new(&path))
                        .map(|entries| !entries.is_empty());
                let _ = sender.send(SubtreeAvailability { path, result });
                context.request_repaint();
            },
        ) {
            self.manager.subtree_availability_receiver = Some(receiver);
        }
    }
}

fn log_worktree_probe_failure(reason: &'static str) {
    logging::emit(
        logging::Event::new(
            logging::Level::Warn,
            logging::Category::App,
            "worktree.availability",
        )
        .outcome(logging::Outcome::Err)
        .field("reason", reason),
    );
}
