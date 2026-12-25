use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::{BranchRead, HostingUpdate, REPOSITORY_BRANCH_REFRESH};
use crate::app::tasks::TaskHandle;
use crate::app::SannyGitApp;
use crate::{git, repository};

const UNREACHABLE_PROBE_RETRY: Duration = Duration::from_secs(600);

impl SannyGitApp {
    pub(in crate::app) fn invalidate_all_repository_hosting(&mut self) {
        self.manager.hosting_receiver = None;
        self.manager.hosting_checked.clear();
        self.manager.hosting_probe_cache.clear();
    }

    pub(in crate::app) fn invalidate_repository_hosting(&mut self) {
        self.manager.hosting_receiver = None;
        if let Some(repository) = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
        {
            self.manager.hosting_checked.remove(&repository.path);
        }
    }

    pub(in crate::app) fn update_repository_hosting(&mut self, context: &eframe::egui::Context) {
        if let Some(receiver) = &self.manager.hosting_receiver {
            match receiver.poll_next() {
                Some(Ok(update)) => {
                    let now = Instant::now();
                    for (host_key, result) in update.probed_hosts {
                        self.manager
                            .hosting_probe_cache
                            .insert(host_key, (result, now));
                    }
                    if self
                        .repository_list
                        .repositories
                        .iter()
                        .any(|r| repository::same_path(&r.path, &update.path))
                    {
                        // Keep the last known icon on read errors and retry later.
                        if let Ok(provider) = update.provider {
                            self.apply_repository_icon(&update.path, provider);
                        }
                        self.manager.hosting_checked.insert(update.path, now);
                    }
                    self.manager.hosting_receiver = None;
                }
                None => return,
                Some(Err(())) => {
                    self.manager.hosting_receiver = None;
                }
            }
        }
        let Some(repository) = self.repository_list.repositories.iter().find(|r| {
            self.manager
                .hosting_checked
                .get(&r.path)
                .is_none_or(|checked| checked.elapsed() >= Duration::from_secs(30))
        }) else {
            return;
        };
        let path = repository.path.clone();
        let context = context.clone();
        // Rate-limit retries even when a thread cannot be started.
        self.manager
            .hosting_checked
            .insert(path.clone(), Instant::now());
        let git_context = git::GitContext::from_preferences(&self.settings.preferences);
        let servers = self.settings.preferences.hosting_servers.clone();
        let probe_cache: HashMap<String, crate::hosting::probe::ProbeCacheEntry> = self
            .manager
            .hosting_probe_cache
            .iter()
            .filter(|(_, (entry, checked))| match entry {
                crate::hosting::probe::ProbeCacheEntry::Definitive(_) => true,
                crate::hosting::probe::ProbeCacheEntry::Unreachable => {
                    checked.elapsed() < UNREACHABLE_PROBE_RETRY
                }
            })
            .map(|(key, (entry, _))| (key.clone(), *entry))
            .collect();
        if let Ok(receiver) = TaskHandle::spawn_channel(
            "sannygit-hosting",
            None,
            None,
            false,
            move |sender, task_cancel| {
                let git_context = git_context.with_cancel(task_cancel);
                let git = &git_context;
                let (provider, probed_hosts) = match repository::detect_hosting_with_probe(
                    git,
                    std::path::Path::new(&path),
                    &servers,
                    &probe_cache,
                ) {
                    Ok(detection) => (Ok(detection.provider), detection.probed_hosts),
                    Err(error) => (Err(error), Vec::new()),
                };
                let _ = sender.send(HostingUpdate {
                    path,
                    provider,
                    probed_hosts,
                });
                context.request_repaint();
            },
        ) {
            self.manager.hosting_receiver = Some(receiver);
        }
    }

    pub(in crate::app) fn next_repository_branches_wakeup(&self, focused: bool) -> Option<Instant> {
        let interval = if focused {
            REPOSITORY_BRANCH_REFRESH
        } else {
            Duration::from_secs(60)
        };
        self.repository_list
            .repositories
            .iter()
            .map(|repository| {
                self.manager
                    .repository_branches_checked
                    .get(&repository.path)
                    .map_or_else(Instant::now, |checked| *checked + interval)
            })
            .min()
    }

    pub(in crate::app) fn update_repository_branches(&mut self, context: &eframe::egui::Context) {
        if let Some(receiver) = &self.manager.repository_branches_receiver {
            match receiver.poll_next() {
                Some(Ok(updates)) => {
                    for update in updates {
                        self.apply_repository_branch(update);
                    }
                    self.manager.repository_branches_receiver = None;
                }
                None => return,
                Some(Err(())) => {
                    self.manager.repository_branches_receiver = None;
                }
            }
        }
        let focused = context
            .input(|input| input.viewport().focused)
            .unwrap_or(true);
        let interval = if focused {
            REPOSITORY_BRANCH_REFRESH
        } else {
            Duration::from_secs(60)
        };
        let now = Instant::now();
        let stale: Vec<(String, u64, Option<String>)> = self
            .repository_list
            .repositories
            .iter()
            .filter(|repository| {
                self.manager
                    .repository_branches_checked
                    .get(&repository.path)
                    .is_none_or(|checked| checked.elapsed() >= interval)
            })
            .map(|repository| {
                (
                    repository.path.clone(),
                    self.manager
                        .repository_branch_generation
                        .get(&repository.path)
                        .copied()
                        .unwrap_or(0),
                    self.manager
                        .repository_branches
                        .get(&repository.path)
                        .cloned(),
                )
            })
            .collect();
        if stale.is_empty() {
            return;
        }
        for (path, _, _) in &stale {
            self.manager
                .repository_branches_checked
                .insert(path.clone(), now);
        }
        let context = context.clone();
        let git_context = git::GitContext::from_preferences(&self.settings.preferences);
        if let Ok(receiver) = TaskHandle::spawn_channel(
            "sannygit-repository-branches",
            None,
            None,
            false,
            move |sender, task_cancel| {
                let git_context = git_context.with_cancel(task_cancel);
                let git = &git_context;
                let mut changed = false;
                let updates = stale
                    .into_iter()
                    .map(|(path, generation, previous)| {
                        let branch = git::head_branch(git, std::path::Path::new(&path));
                        if branch.as_ref().ok() != previous.as_ref() {
                            changed = true;
                        }
                        BranchRead {
                            branch,
                            path,
                            generation,
                        }
                    })
                    .collect();
                let _ = sender.send(updates);
                if changed {
                    context.request_repaint();
                }
            },
        ) {
            self.manager.repository_branches_receiver = Some(receiver);
        }
    }

    fn apply_repository_branch(&mut self, update: BranchRead) {
        if !self
            .repository_list
            .repositories
            .iter()
            .any(|r| repository::same_path(&r.path, &update.path))
        {
            return;
        }
        if self
            .manager
            .repository_branch_generation
            .get(&update.path)
            .copied()
            .unwrap_or(0)
            != update.generation
        {
            return;
        }
        let active = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .map(|repository| repository.path.as_str());
        if active == Some(update.path.as_str()) && !self.branches.current_branch.is_empty() {
            let branch = self.branches.current_branch.clone();
            self.store_repository_branch(&update.path, &branch);
            return;
        }
        if let Ok(branch) = update.branch {
            self.store_repository_branch(&update.path, &branch);
        }
    }

    fn store_repository_branch(&mut self, path: &str, branch: &str) {
        if branch.is_empty() {
            self.manager.repository_branches.remove(path);
            self.manager.preferences.branches.remove(path);
            return;
        }
        self.manager
            .repository_branches
            .insert(path.to_owned(), branch.to_owned());
        self.manager
            .preferences
            .branches
            .insert(path.to_owned(), branch.to_owned());
    }

    pub(in crate::app) fn remember_repository_branch(&mut self, path: &str, branch: &str) {
        if branch.is_empty() {
            return;
        }
        if self
            .manager
            .repository_branches
            .get(path)
            .map(String::as_str)
            != Some(branch)
        {
            let generation = self
                .manager
                .repository_branch_generation
                .entry(path.to_owned())
                .or_insert(0);
            *generation = generation.wrapping_add(1);
        }
        self.store_repository_branch(path, branch);
    }

    /// Shows saved branches on the first frame and skips the startup Git read.
    pub(in crate::app) fn restore_repository_branches(&mut self) {
        let now = Instant::now();
        for repository in &self.repository_list.repositories {
            let Some(branch) = self
                .manager
                .preferences
                .branches
                .get(&repository.path)
                .filter(|branch| !branch.is_empty())
            else {
                continue;
            };
            self.manager
                .repository_branches
                .insert(repository.path.clone(), branch.clone());
            self.manager
                .repository_branches_checked
                .insert(repository.path.clone(), now);
        }
    }

    /// Shows saved icons on the first frame, before Git reports the remote host.
    pub(in crate::app) fn restore_repository_icons(&mut self) {
        for repository in &self.repository_list.repositories {
            if let Some(icon) = self
                .manager
                .preferences
                .icons
                .get(&repository.path)
                .copied()
            {
                self.manager
                    .hosting
                    .insert(repository.path.clone(), icon.provider());
            }
        }
    }

    fn apply_repository_icon(
        &mut self,
        path: &str,
        provider: Option<crate::clone_source::Provider>,
    ) {
        match provider {
            Some(provider) => {
                self.manager.hosting.insert(path.to_owned(), provider);
            }
            None => {
                self.manager.hosting.remove(path);
            }
        }
        match provider.and_then(repository::RepositoryIcon::from_provider) {
            Some(icon) => {
                self.manager.preferences.icons.insert(path.to_owned(), icon);
            }
            None => {
                self.manager.preferences.icons.remove(path);
            }
        }
    }
}
