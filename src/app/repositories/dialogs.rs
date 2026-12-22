use super::{Dialog, GitFlowDialogKind, Job, LfsDialogKind, LfsTrackMode};
use crate::app::SannyGitApp;
use crate::lfs;

impl SannyGitApp {
    pub fn open_obsolete_repositories(&mut self) {
        if self.busy() {
            return;
        }
        let entries: Vec<(String, String, bool)> = self
            .repository_list
            .repositories
            .iter()
            .filter(|repo| crate::repository::is_obsolete(std::path::Path::new(&repo.path)))
            .map(|repo| (repo.name.clone(), repo.path.clone(), true))
            .collect();
        self.manager.obsolete_entries = entries;
        self.manager.dialog = Some(Dialog::Obsolete);
    }

    pub fn remove_selected_obsolete_repositories(&mut self) {
        let to_remove: Vec<String> = self
            .manager
            .obsolete_entries
            .iter()
            .filter(|(_, _, selected)| *selected)
            .map(|(_, path, _)| path.clone())
            .collect();
        self.manager.dialog = None;
        self.manager.obsolete_entries.clear();
        for path in to_remove {
            self.remove_listed_repository(&path);
        }
    }

    pub fn open_lfs_install_dialog(&mut self) {
        if self.lfs_install_blocker().is_some() {
            return;
        }
        self.manager.dialog = Some(Dialog::Lfs(LfsDialogKind::Install));
        self.manager.lfs_loaded = false;
        self.manager.lfs_overview = None;
        self.manager.lfs_install_force = false;
        self.manager.lfs_install_skip_smudge = false;
        self.run_repository_job(Job::InspectLfs);
    }

    pub fn open_lfs_track_dialog(&mut self) {
        if self.lfs_track_blocker().is_some() {
            return;
        }
        let paths: Vec<String> = self
            .selected_change_indices()
            .into_iter()
            .filter_map(|index| self.workspace.changes.get(index))
            .map(|change| change.path.clone())
            .collect();
        let shared_ext = lfs::shared_extension_pattern(&paths);
        let mode = if shared_ext.is_some() {
            LfsTrackMode::Extension
        } else if !paths.is_empty() {
            LfsTrackMode::SelectedPaths
        } else {
            LfsTrackMode::Custom
        };
        let initial_pattern = shared_ext
            .clone()
            .or_else(|| {
                paths
                    .first()
                    .map(|path| lfs::suggest_pattern_for_path(path))
            })
            .unwrap_or_default();
        self.manager.dialog = Some(Dialog::Lfs(LfsDialogKind::Track));
        self.manager.lfs_loaded = false;
        self.manager.lfs_overview = None;
        self.manager.selected_lfs_pattern = None;
        self.manager.lfs_track_paths = paths;
        self.manager.lfs_track_extension = shared_ext;
        self.manager.lfs_track_mode = mode;
        self.manager.lfs_pattern_input = initial_pattern;
        self.manager.lfs_track_lockable = false;
        self.run_repository_job(Job::InspectLfs);
    }

    pub fn open_lfs_prune_dialog(&mut self) {
        if self.lfs_prune_blocker().is_some() {
            return;
        }
        self.manager.dialog = Some(Dialog::Lfs(LfsDialogKind::Prune));
        self.manager.lfs_prune_recent = false;
        self.manager.lfs_prune_verify_remote = false;
        self.manager.lfs_prune_preview = None;
        self.manager.lfs_prune_loaded = false;
        self.run_repository_job(Job::PreviewLfsPrune { recent: false });
    }

    pub fn lock_selected_lfs_files(&mut self) {
        if self.lfs_lock_blocker().is_some() {
            return;
        }
        let locked = self
            .current_lfs_availability()
            .map(|availability| &availability.locked_paths);
        let paths: Vec<String> = self
            .lfs_lock_paths()
            .into_iter()
            .filter(|path| locked.is_none_or(|set| !set.contains(path)))
            .collect();
        if paths.is_empty() {
            return;
        }
        self.run_repository_job(Job::LockLfs(paths));
    }

    pub fn unlock_selected_lfs_files(&mut self) {
        if self.lfs_unlock_blocker().is_some() {
            return;
        }
        let paths = self.lfs_unlock_paths();
        if paths.is_empty() {
            return;
        }
        self.run_repository_job(Job::UnlockLfs {
            paths,
            force: false,
        });
    }

    pub fn open_git_flow_dialog(&mut self, kind: GitFlowDialogKind) {
        if self.busy()
            || self
                .repository_list
                .repositories
                .get(self.repository_list.selected_repository)
                .is_none()
        {
            return;
        }
        let cached = self.current_gitflow_state().cloned();
        let target_kind = match (kind, cached.as_ref()) {
            (GitFlowDialogKind::Overview, Some(state)) if !state.initialized => {
                GitFlowDialogKind::Configure
            }
            _ => kind,
        };
        self.manager.dialog = Some(Dialog::GitFlow(target_kind));
        self.manager.gitflow_start_name.clear();
        self.manager.gitflow_finish_tag_name.clear();
        if let Some(state) = cached {
            self.manager.gitflow_loaded = true;
            self.manager.gitflow_config_draft = state.config.clone();
            self.manager.gitflow_support_base = state.config.master.clone();
            let filter_kind = match target_kind {
                GitFlowDialogKind::Finish(flow_kind) => Some(flow_kind),
                _ => None,
            };
            self.manager.gitflow_selected_branch = state
                .active_branches
                .iter()
                .filter(|branch| filter_kind.is_none_or(|k| branch.kind == k))
                .find(|branch| branch.current)
                .or_else(|| {
                    state
                        .active_branches
                        .iter()
                        .find(|branch| filter_kind.is_none_or(|k| branch.kind == k))
                })
                .map(|branch| branch.full_branch.clone());
            self.manager.gitflow_state = Some(state);
        } else {
            self.manager.gitflow_loaded = false;
            self.manager.gitflow_state = None;
            self.manager.gitflow_selected_branch = None;
            self.manager.gitflow_support_base.clear();
        }
        self.run_repository_job(Job::InspectGitFlow);
    }
}
