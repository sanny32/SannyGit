use super::{SannyGitApp, WorkerResult};
use crate::app::tasks::TaskHandle;
use crate::{
    external_tools::{self, DiffTarget},
    git,
    gitflow::{self, FinishOptions, FinishOutcome, FlowKind, GitFlowConfig, GitFlowState},
    lfs::{self, InstallOptions, LfsAvailability, LfsOverview, PruneOptions, TrackOptions},
    repository::{self, BookmarkPreferences, SearchResult, Settings, Worktree},
    submodules::{self, Submodule},
};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{atomic::AtomicBool, Arc},
    time::{Duration, Instant},
};

struct HostingUpdate {
    path: String,
    provider: Result<Option<crate::clone_source::Provider>, String>,
}

struct BranchRead {
    path: String,
    generation: u64,
    branch: Result<String, String>,
}

/// How long a listed repository keeps its branch label before Git is asked again.
const REPOSITORY_BRANCH_REFRESH: Duration = Duration::from_secs(20);

struct WorktreeAvailability {
    path: String,
    result: Result<(bool, bool), String>,
}

struct GitFlowAvailability {
    path: String,
    result: Result<GitFlowState, String>,
}

struct LfsAvailabilityUpdate {
    path: String,
    result: Result<LfsAvailability, String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfsDialogKind {
    Install,
    Track,
    Prune,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LfsTrackMode {
    Extension,
    SelectedPaths,
    #[default]
    Custom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitFlowDialogKind {
    Overview,
    Configure,
    Start(FlowKind),
    IntegrateDevelop,
    Finish(FlowKind),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialog {
    Group,
    RenameGroup,
    DeleteGroup,
    RenameRepository,
    Clone,
    Search,
    Worktrees,
    AddWorktree,
    Prune,
    Submodules,
    Lfs(LfsDialogKind),
    GitFlow(GitFlowDialogKind),
    Settings,
    CloseRepository,
    RemoveRepository,
}

pub struct RepositoryManager {
    availability_receiver: Option<TaskHandle<WorktreeAvailability>>,
    availability_checked: Option<Instant>,
    pub worktree_availability: Option<(String, bool, bool)>,
    lfs_availability_receiver: Option<TaskHandle<LfsAvailabilityUpdate>>,
    lfs_availability_checked: Option<Instant>,
    pub lfs_availability: Option<(String, LfsAvailability)>,
    gitflow_availability_receiver: Option<TaskHandle<GitFlowAvailability>>,
    gitflow_availability_checked: Option<Instant>,
    pub gitflow_availability: Option<(String, GitFlowState)>,
    pub hosting: HashMap<String, crate::clone_source::Provider>,
    hosting_checked: HashMap<String, Instant>,
    hosting_receiver: Option<TaskHandle<HostingUpdate>>,
    /// Last known checked-out branch for each listed repository.
    pub repository_branches: HashMap<String, String>,
    repository_branch_generation: HashMap<String, u64>,
    repository_branches_checked: HashMap<String, Instant>,
    repository_branches_receiver: Option<TaskHandle<Vec<BranchRead>>>,
    pub preferences: BookmarkPreferences,
    pub dialog: Option<Dialog>,
    pub highlighted_repository: Option<String>,
    pub repository_to_remove: Option<String>,
    pub clone_step: usize,
    pub clone_options: repository::CloneOptions,
    pub clone_branches: Vec<String>,
    pub clone_parent: String,
    pub clone_name: String,
    pub group_name: String,
    pub group_rename_from: Option<String>,
    pub bookmark_name: String,
    pub repository_rename_path: Option<String>,
    pub clone_source: String,
    pub clone_form: crate::clone_source::Form,
    pub destination: String,
    pub search_root: String,
    pub search_depth: usize,
    pub found: Vec<(String, String, bool)>,
    pub search_summary: String,
    pub worktrees: Vec<Worktree>,
    pub selected_worktree: Option<String>,
    pub worktree_branch: String,
    pub worktree_branches: Vec<String>,
    pub worktree_new_branch: bool,
    pub confirm_remove: bool,
    pub prune_preview: Option<String>,
    pub submodules: Vec<Submodule>,
    pub submodules_loaded: bool,
    pub selected_submodule: Option<String>,
    pub submodule_url: String,
    pub submodule_path: String,
    pub submodule_branch: String,
    pub submodule_recursive: bool,
    pub confirm_reset_submodule: bool,
    pub lfs_overview: Option<LfsOverview>,
    pub lfs_loaded: bool,
    pub selected_lfs_pattern: Option<String>,
    pub lfs_pattern_input: String,
    pub lfs_install_force: bool,
    pub lfs_install_skip_smudge: bool,
    pub lfs_track_paths: Vec<String>,
    pub lfs_track_extension: Option<String>,
    pub lfs_track_mode: LfsTrackMode,
    pub lfs_track_lockable: bool,
    pub lfs_prune_recent: bool,
    pub lfs_prune_verify_remote: bool,
    pub lfs_prune_preview: Option<String>,
    pub lfs_prune_loaded: bool,
    pub gitflow_state: Option<GitFlowState>,
    pub gitflow_loaded: bool,
    pub gitflow_config_draft: GitFlowConfig,
    pub gitflow_start_name: String,
    pub gitflow_support_base: String,
    pub gitflow_selected_branch: Option<String>,
    pub gitflow_finish_delete: bool,
    pub gitflow_finish_create_tag: bool,
    pub gitflow_finish_tag_name: String,
    pub settings: Option<Settings>,
    pub cancel: Option<Arc<AtomicBool>>,
}
impl Default for RepositoryManager {
    fn default() -> Self {
        Self {
            availability_receiver: None,
            availability_checked: None,
            worktree_availability: None,
            lfs_availability_receiver: None,
            lfs_availability_checked: None,
            lfs_availability: None,
            gitflow_availability_receiver: None,
            gitflow_availability_checked: None,
            gitflow_availability: None,
            hosting: HashMap::new(),
            hosting_checked: HashMap::new(),
            hosting_receiver: None,
            repository_branches: HashMap::new(),
            repository_branch_generation: HashMap::new(),
            repository_branches_checked: HashMap::new(),
            repository_branches_receiver: None,
            preferences: BookmarkPreferences::default(),
            dialog: None,
            highlighted_repository: None,
            repository_to_remove: None,
            clone_step: 0,
            clone_options: repository::CloneOptions::default(),
            clone_branches: Vec::new(),
            clone_parent: "~".into(),
            clone_name: String::new(),
            group_name: String::new(),
            group_rename_from: None,
            bookmark_name: String::new(),
            repository_rename_path: None,
            clone_source: String::new(),
            clone_form: crate::clone_source::Form::default(),
            destination: String::new(),
            search_root: String::new(),
            search_depth: 6,
            found: Vec::new(),
            search_summary: String::new(),
            worktrees: Vec::new(),
            selected_worktree: None,
            worktree_branch: String::new(),
            worktree_branches: Vec::new(),
            worktree_new_branch: false,
            confirm_remove: false,
            prune_preview: None,
            submodules: Vec::new(),
            submodules_loaded: false,
            selected_submodule: None,
            submodule_url: String::new(),
            submodule_path: String::new(),
            submodule_branch: String::new(),
            submodule_recursive: true,
            confirm_reset_submodule: false,
            lfs_overview: None,
            lfs_loaded: false,
            selected_lfs_pattern: None,
            lfs_pattern_input: String::new(),
            lfs_install_force: false,
            lfs_install_skip_smudge: false,
            lfs_track_paths: Vec::new(),
            lfs_track_extension: None,
            lfs_track_mode: LfsTrackMode::Custom,
            lfs_track_lockable: false,
            lfs_prune_recent: false,
            lfs_prune_verify_remote: false,
            lfs_prune_preview: None,
            lfs_prune_loaded: false,
            gitflow_state: None,
            gitflow_loaded: false,
            gitflow_config_draft: GitFlowConfig::default(),
            gitflow_start_name: String::new(),
            gitflow_support_base: String::new(),
            gitflow_selected_branch: None,
            gitflow_finish_delete: true,
            gitflow_finish_create_tag: true,
            gitflow_finish_tag_name: String::new(),
            settings: None,
            cancel: None,
        }
    }
}

fn bookmark_label(name: &str) -> Result<&str, &'static str> {
    let name = name.trim();
    if name.is_empty() || name.len() > 128 || name.chars().any(char::is_control) {
        Err("Enter a name of 1–128 characters without line breaks.")
    } else {
        Ok(name)
    }
}

pub enum Job {
    NewWindow,
    NewRepositoryWindow(String),
    Reveal(String),
    OpenInTerminal(String),
    OpenFile(PathBuf),
    RevealFile(PathBuf),
    ExternalDiff(DiffTarget),
    ExternalMerge(String),
    AddOrCreate(String),
    InspectClone(String),
    Clone {
        source: String,
        destination: String,
        options: repository::CloneOptions,
    },
    Search {
        root: String,
        depth: usize,
    },
    ListWorktrees,
    PrepareAddWorktree,
    AddWorktree {
        destination: String,
        branch: String,
        new_branch: bool,
    },
    RemoveWorktree(String),
    PreviewPrune,
    Prune,
    ListSubmodules,
    AddSubmodule {
        url: String,
        path: String,
        branch: Option<String>,
    },
    InitSubmodule(Option<String>),
    UpdateSubmodule {
        path: Option<String>,
        init: bool,
        recursive: bool,
    },
    ResetSubmoduleGitlink(String),
    InspectLfs,
    InstallLfs(InstallOptions),
    TrackLfs {
        patterns: Vec<String>,
        options: TrackOptions,
    },
    UntrackLfsPattern(String),
    LockLfs(Vec<String>),
    UnlockLfs {
        paths: Vec<String>,
        force: bool,
    },
    PreviewLfsPrune {
        recent: bool,
    },
    PruneLfs(PruneOptions),
    InspectGitFlow,
    ConfigureGitFlow(GitFlowConfig),
    StartGitFlow {
        kind: FlowKind,
        name: String,
    },
    StartGitFlowSupport {
        name: String,
        base_ref: String,
    },
    IntegrateGitFlowDevelop,
    FinishGitFlow {
        kind: FlowKind,
        branch: String,
        options: FinishOptions,
    },
    LoadSettings,
    SaveSettings(Settings),
    EditConfig {
        global: bool,
    },
}
pub enum ResultMessage {
    WorktreeBranches(Result<Vec<String>, String>),
    CloneBranches {
        source: String,
        result: Result<Vec<String>, String>,
    },
    Window(Result<(), String>),
    Open(Result<git::Snapshot, String>),
    Search(Result<SearchResult, String>),
    Worktrees {
        result: Result<Vec<Worktree>, String>,
        snapshot: Option<Result<git::Snapshot, String>>,
    },
    Prune(Result<String, String>),
    Submodules {
        result: Result<Vec<Submodule>, String>,
        snapshot: Option<Result<git::Snapshot, String>>,
        status: Option<&'static str>,
        clear_form: bool,
    },
    Lfs {
        result: Result<LfsOverview, String>,
        snapshot: Option<Result<git::Snapshot, String>>,
        status: Option<&'static str>,
        clear_input: bool,
    },
    LfsLock {
        result: Result<usize, String>,
        availability: Option<LfsAvailability>,
        snapshot: Option<Result<git::Snapshot, String>>,
        locked: bool,
    },
    LfsPrunePreview(Result<String, String>),
    LfsPruned(Result<String, String>),
    GitFlow {
        result: Result<Box<GitFlowState>, String>,
        snapshot: Option<Result<git::Snapshot, String>>,
        status: Option<String>,
        clear_inputs: bool,
    },
    Settings {
        result: Result<Settings, String>,
        saved: bool,
    },
    Editor(Result<(), String>),
    ExternalMerge {
        repository: String,
        result: Result<crate::external_tools::MergeWatch, String>,
    },
}

impl SannyGitApp {
    pub(super) fn invalidate_worktree_availability(&mut self) {
        self.manager.availability_receiver = None;
        self.manager.availability_checked = None;
    }

    pub(super) fn update_worktree_availability(&mut self, context: &eframe::egui::Context) {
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
                            Err(error) => {
                                self.manager.worktree_availability = None;
                                self.workspace.error = Some(error);
                            }
                        }
                    }
                }
                None => return,
                Some(Err(())) => {
                    self.manager.availability_receiver = None;
                    self.manager.worktree_availability = None;
                    self.workspace.error = Some("Worktree availability worker disconnected".into());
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
            Err(error) => self.workspace.error = Some(format!("Cannot inspect worktrees: {error}")),
        }
    }

    pub(super) fn invalidate_gitflow_availability(&mut self) {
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

    pub(super) fn update_gitflow_availability(&mut self, context: &eframe::egui::Context) {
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

    pub(super) fn invalidate_lfs_availability(&mut self) {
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

    pub(super) fn update_lfs_availability(&mut self, context: &eframe::egui::Context) {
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

    pub(super) fn invalidate_repository_hosting(&mut self) {
        self.manager.hosting_receiver = None;
        if let Some(repository) = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
        {
            self.manager.hosting_checked.remove(&repository.path);
        }
    }

    pub(super) fn update_repository_hosting(&mut self, context: &eframe::egui::Context) {
        if let Some(receiver) = &self.manager.hosting_receiver {
            match receiver.poll_next() {
                Some(Ok(update)) => {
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
                        self.manager
                            .hosting_checked
                            .insert(update.path, Instant::now());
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
        let git_context = git::GitContext::new(self.settings.preferences.git_executable.clone());
        if let Ok(receiver) = TaskHandle::spawn_channel(
            "sannygit-hosting",
            None,
            None,
            false,
            move |sender, task_cancel| {
                let git_context = git_context.with_cancel(task_cancel);
                let git = &git_context;
                let provider = repository::hosting_provider(git, std::path::Path::new(&path));
                let _ = sender.send(HostingUpdate { path, provider });
                context.request_repaint();
            },
        ) {
            self.manager.hosting_receiver = Some(receiver);
        }
    }

    pub(super) fn update_repository_branches(&mut self, context: &eframe::egui::Context) {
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
        let now = Instant::now();
        let stale: Vec<(String, u64)> = self
            .repository_list
            .repositories
            .iter()
            .filter(|repository| {
                self.manager
                    .repository_branches_checked
                    .get(&repository.path)
                    .is_none_or(|checked| checked.elapsed() >= REPOSITORY_BRANCH_REFRESH)
            })
            .map(|repository| {
                (
                    repository.path.clone(),
                    self.manager
                        .repository_branch_generation
                        .get(&repository.path)
                        .copied()
                        .unwrap_or(0),
                )
            })
            .collect();
        if stale.is_empty() {
            return;
        }
        for (path, _) in &stale {
            self.manager
                .repository_branches_checked
                .insert(path.clone(), now);
        }
        let context = context.clone();
        let git_context = git::GitContext::new(self.settings.preferences.git_executable.clone());
        if let Ok(receiver) = TaskHandle::spawn_channel(
            "sannygit-repository-branches",
            None,
            None,
            false,
            move |sender, task_cancel| {
                let git_context = git_context.with_cancel(task_cancel);
                let git = &git_context;
                let updates = stale
                    .into_iter()
                    .map(|(path, generation)| BranchRead {
                        branch: git::head_branch(git, std::path::Path::new(&path)),
                        path,
                        generation,
                    })
                    .collect();
                let _ = sender.send(updates);
                context.request_repaint();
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

    pub(super) fn remember_repository_branch(&mut self, path: &str, branch: &str) {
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
    pub(super) fn restore_repository_branches(&mut self) {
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
    pub(super) fn restore_repository_icons(&mut self) {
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

    pub fn open_external_diff(&mut self, index: usize) {
        let Some(change) = self.workspace.changes.get(index) else {
            return;
        };
        let target = DiffTarget {
            path: change.path.clone(),
            original_path: change.original_path.clone(),
            kind: change.kind,
        };
        self.run_repository_job(Job::ExternalDiff(target));
    }

    pub fn open_external_merge(&mut self, path: String) {
        self.run_repository_job(Job::ExternalMerge(path));
    }

    pub fn run_repository_job(&mut self, job: Job) {
        if self.view_job_during_generation(&job) {
            self.start_view_job(job);
            return;
        }
        if self.busy() {
            return;
        }
        let root = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .map(|r| PathBuf::from(&r.path));
        let needs_root = matches!(
            job,
            Job::ExternalDiff(_)
                | Job::ExternalMerge(_)
                | Job::ListWorktrees
                | Job::PrepareAddWorktree
                | Job::AddWorktree { .. }
                | Job::RemoveWorktree(_)
                | Job::PreviewPrune
                | Job::Prune
                | Job::ListSubmodules
                | Job::AddSubmodule { .. }
                | Job::InitSubmodule(_)
                | Job::UpdateSubmodule { .. }
                | Job::ResetSubmoduleGitlink(_)
                | Job::InspectLfs
                | Job::InstallLfs(_)
                | Job::TrackLfs { .. }
                | Job::UntrackLfsPattern(_)
                | Job::LockLfs(_)
                | Job::UnlockLfs { .. }
                | Job::PreviewLfsPrune { .. }
                | Job::PruneLfs(_)
                | Job::InspectGitFlow
                | Job::ConfigureGitFlow(_)
                | Job::StartGitFlow { .. }
                | Job::StartGitFlowSupport { .. }
                | Job::IntegrateGitFlowDevelop
                | Job::FinishGitFlow { .. }
                | Job::LoadSettings
                | Job::SaveSettings(_)
                | Job::EditConfig { global: false }
        );
        if needs_root && root.is_none() {
            return;
        }
        let diff_tool = self.settings.preferences.external_diff_tool.clone();
        let merge_tool = self.settings.preferences.external_merge_tool.clone();
        let repaint = self.tasks.index_repaint.clone();
        let repository_path = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .map(|r| r.path.clone())
            .unwrap_or_default();
        self.workspace.error = None;
        self.workspace.status = match &job {
            Job::NewWindow | Job::NewRepositoryWindow(_) => "Opening new window…",
            Job::Reveal(_) => "Opening repository folder…",
            Job::OpenInTerminal(_) => "Opening terminal…",
            Job::OpenFile(_) => "Opening file…",
            Job::RevealFile(_) => "Opening containing folder…",
            Job::ExternalDiff(_) => "Opening external diff tool…",
            Job::ExternalMerge(_) => "Opening external merge tool…",
            Job::AddOrCreate(_) => "Opening repository…",
            Job::InspectClone(_) => "Inspecting repository…",
            Job::Clone { .. } => "Cloning repository…",
            Job::Search { .. } => "Searching repositories…",
            Job::ListWorktrees | Job::PrepareAddWorktree => "Loading worktrees…",
            Job::AddWorktree { .. } => "Adding worktree…",
            Job::RemoveWorktree(_) => "Removing worktree…",
            Job::PreviewPrune => "Inspecting obsolete worktrees…",
            Job::Prune => "Pruning obsolete worktree metadata…",
            Job::ListSubmodules => "Loading submodules…",
            Job::AddSubmodule { .. } => "Adding submodule…",
            Job::InitSubmodule(_) => "Initializing submodule…",
            Job::UpdateSubmodule { .. } => "Updating submodules…",
            Job::ResetSubmoduleGitlink(_) => "Resetting submodule gitlink…",
            Job::InspectLfs => "Loading Git LFS status…",
            Job::InstallLfs(_) => "Installing Git LFS in repository…",
            Job::TrackLfs { .. } => "Tracking Git LFS pattern…",
            Job::UntrackLfsPattern(_) => "Untracking Git LFS pattern…",
            Job::LockLfs(_) => "Locking files in Git LFS…",
            Job::UnlockLfs { .. } => "Unlocking files in Git LFS…",
            Job::PreviewLfsPrune { .. } => "Calculating prunable Git LFS objects…",
            Job::PruneLfs(_) => "Pruning local Git LFS objects…",
            Job::InspectGitFlow => "Loading Git-Flow configuration…",
            Job::ConfigureGitFlow(_) => "Configuring Git-Flow…",
            Job::StartGitFlow { .. } | Job::StartGitFlowSupport { .. } => {
                "Starting Git-Flow branch…"
            }
            Job::IntegrateGitFlowDevelop => "Integrating develop into feature branch…",
            Job::FinishGitFlow { .. } => "Finishing Git-Flow branch…",
            Job::LoadSettings => "Loading repository settings…",
            Job::SaveSettings(_) => "Saving repository settings…",
            Job::EditConfig { .. } => "Opening Git config…",
        }
        .into();
        let cancel = Arc::new(AtomicBool::new(false));
        self.manager.cancel = matches!(
            job,
            Job::InspectClone(_)
                | Job::Clone { .. }
                | Job::Search { .. }
                | Job::AddWorktree { .. }
                | Job::AddSubmodule { .. }
                | Job::UpdateSubmodule { .. }
                | Job::LockLfs(_)
                | Job::UnlockLfs { .. }
                | Job::PreviewLfsPrune { .. }
                | Job::PruneLfs(_)
        )
        .then(|| cancel.clone());
        let close_on_start = matches!(
            &job,
            Job::AddOrCreate(_)
                | Job::Clone { .. }
                | Job::AddWorktree { .. }
                | Job::RemoveWorktree(_)
                | Job::Prune
                | Job::AddSubmodule { .. }
                | Job::InitSubmodule(_)
                | Job::UpdateSubmodule { .. }
                | Job::ResetSubmoduleGitlink(_)
                | Job::InstallLfs(_)
                | Job::TrackLfs { .. }
                | Job::UntrackLfsPattern(_)
                | Job::LockLfs(_)
                | Job::UnlockLfs { .. }
                | Job::PruneLfs(_)
                | Job::ConfigureGitFlow(_)
                | Job::StartGitFlow { .. }
                | Job::StartGitFlowSupport { .. }
                | Job::IntegrateGitFlowDevelop
                | Job::FinishGitFlow { .. }
                | Job::SaveSettings(_)
        );
        if !self.start_worker(move |git| {
            let result = match job {
                Job::NewWindow => ResultMessage::Window(repository::new_window()),
                Job::NewRepositoryWindow(path) => {
                    ResultMessage::Window(repository::new_repository_window(&PathBuf::from(path)))
                }
                Job::Reveal(path) => {
                    ResultMessage::Editor(repository::reveal(&PathBuf::from(path)))
                }
                Job::OpenInTerminal(path) => {
                    ResultMessage::Editor(repository::open_in_terminal(&PathBuf::from(path)))
                }
                Job::OpenFile(path) => ResultMessage::Editor(repository::open_file(&path)),
                Job::RevealFile(path) => ResultMessage::Editor(repository::reveal_file(&path)),
                Job::AddOrCreate(path) => {
                    ResultMessage::Open(repository::add_or_create(git, &path))
                }
                Job::InspectClone(source) => {
                    let result = repository::clone_branches(git, &source, &cancel);
                    ResultMessage::CloneBranches { source, result }
                }
                Job::Clone {
                    source,
                    destination,
                    options,
                } => ResultMessage::Open(repository::clone_with_options(
                    git,
                    &source,
                    &PathBuf::from(destination),
                    &options,
                    &cancel,
                )),
                Job::Search { root, depth } => ResultMessage::Search(repository::search(
                    git,
                    &PathBuf::from(root),
                    depth,
                    &cancel,
                )),
                other => {
                    let root = root.unwrap_or_default();
                    match other {
                        Job::ExternalDiff(target) => ResultMessage::Editor(
                            external_tools::launch_diff(git, &root, &target, &diff_tool),
                        ),
                        Job::ExternalMerge(path) => {
                            let on_exit = repaint.map(|ctx| {
                                Box::new(move || ctx.request_repaint()) as Box<dyn FnOnce() + Send>
                            });
                            ResultMessage::ExternalMerge {
                                repository: repository_path,
                                result: external_tools::launch_merge(
                                    git,
                                    &root,
                                    &path,
                                    &merge_tool,
                                    on_exit,
                                ),
                            }
                        }
                        Job::PrepareAddWorktree => ResultMessage::WorktreeBranches(
                            repository::available_worktree_branches(git, &root),
                        ),
                        Job::ListWorktrees => ResultMessage::Worktrees {
                            result: repository::worktrees(git, &root),
                            snapshot: None,
                        },
                        Job::AddWorktree {
                            destination,
                            branch,
                            new_branch,
                        } => {
                            let result = repository::add_worktree(
                                git,
                                &root,
                                &PathBuf::from(destination),
                                &branch,
                                new_branch,
                                &cancel,
                            );
                            ResultMessage::Worktrees {
                                result,
                                snapshot: Some(git::load(git, &root)),
                            }
                        }
                        Job::RemoveWorktree(path) => {
                            let result =
                                repository::remove_worktree(git, &root, &PathBuf::from(path));
                            ResultMessage::Worktrees {
                                result,
                                snapshot: Some(git::load(git, &root)),
                            }
                        }
                        Job::PreviewPrune => {
                            ResultMessage::Prune(repository::prune_preview(git, &root))
                        }
                        Job::Prune => ResultMessage::Worktrees {
                            result: repository::prune(git, &root),
                            snapshot: Some(git::load(git, &root)),
                        },
                        Job::ListSubmodules => ResultMessage::Submodules {
                            result: submodules::list(git, &root),
                            snapshot: None,
                            status: None,
                            clear_form: false,
                        },
                        Job::AddSubmodule { url, path, branch } => {
                            let result = submodules::add(
                                git,
                                &root,
                                &url,
                                &path,
                                branch.as_deref(),
                                &cancel,
                            )
                            .and_then(|()| submodules::list(git, &root));
                            ResultMessage::Submodules {
                                result,
                                snapshot: Some(git::load(git, &root)),
                                status: Some("Submodule added"),
                                clear_form: true,
                            }
                        }
                        Job::InitSubmodule(path) => {
                            let result = submodules::init(git, &root, path.as_deref())
                                .and_then(|()| submodules::list(git, &root));
                            ResultMessage::Submodules {
                                result,
                                snapshot: Some(git::load(git, &root)),
                                status: Some("Submodule initialized"),
                                clear_form: false,
                            }
                        }
                        Job::UpdateSubmodule {
                            path,
                            init,
                            recursive,
                        } => {
                            let result = submodules::update(
                                git,
                                &root,
                                path.as_deref(),
                                init,
                                recursive,
                                &cancel,
                            )
                            .and_then(|()| submodules::list(git, &root));
                            ResultMessage::Submodules {
                                result,
                                snapshot: Some(git::load(git, &root)),
                                status: Some("Submodules updated"),
                                clear_form: false,
                            }
                        }
                        Job::ResetSubmoduleGitlink(path) => {
                            let result = submodules::reset_gitlink(git, &root, &path)
                                .and_then(|()| submodules::list(git, &root));
                            ResultMessage::Submodules {
                                result,
                                snapshot: Some(git::load(git, &root)),
                                status: Some("Submodule gitlink reset"),
                                clear_form: false,
                            }
                        }
                        Job::InspectLfs => ResultMessage::Lfs {
                            result: lfs::inspect(git, &root),
                            snapshot: None,
                            status: None,
                            clear_input: false,
                        },
                        Job::InstallLfs(options) => {
                            let result = lfs::install_local_with_options(git, &root, options)
                                .and_then(|()| lfs::inspect(git, &root));
                            ResultMessage::Lfs {
                                result,
                                snapshot: Some(git::load(git, &root)),
                                status: Some("Git LFS installed in repository"),
                                clear_input: false,
                            }
                        }
                        Job::TrackLfs { patterns, options } => {
                            let result = lfs::track_patterns(git, &root, &patterns, options)
                                .and_then(|()| lfs::inspect(git, &root));
                            ResultMessage::Lfs {
                                result,
                                snapshot: Some(git::load(git, &root)),
                                status: Some("Git LFS pattern tracked"),
                                clear_input: true,
                            }
                        }
                        Job::UntrackLfsPattern(pattern) => {
                            let result = lfs::untrack(git, &root, &pattern)
                                .and_then(|()| lfs::inspect(git, &root));
                            ResultMessage::Lfs {
                                result,
                                snapshot: Some(git::load(git, &root)),
                                status: Some("Git LFS pattern untracked"),
                                clear_input: false,
                            }
                        }
                        Job::LockLfs(paths) => {
                            let result = lfs::lock_files(git, &root, &paths, &cancel);
                            let availability = lfs::availability(git, &root).ok();
                            ResultMessage::LfsLock {
                                result,
                                locked: true,
                                availability,
                                snapshot: Some(git::load(git, &root)),
                            }
                        }
                        Job::UnlockLfs { paths, force } => {
                            let result = lfs::unlock_files(git, &root, &paths, force, &cancel);
                            let availability = lfs::availability(git, &root).ok();
                            ResultMessage::LfsLock {
                                result,
                                locked: false,
                                availability,
                                snapshot: Some(git::load(git, &root)),
                            }
                        }
                        Job::PreviewLfsPrune { recent } => ResultMessage::LfsPrunePreview(
                            lfs::preview_prune(git, &root, recent, &cancel),
                        ),
                        Job::PruneLfs(options) => {
                            ResultMessage::LfsPruned(lfs::prune(git, &root, options, &cancel))
                        }
                        Job::InspectGitFlow => ResultMessage::GitFlow {
                            result: gitflow::inspect(git, &root).map(Box::new),
                            snapshot: None,
                            status: None,
                            clear_inputs: false,
                        },
                        Job::ConfigureGitFlow(config) => ResultMessage::GitFlow {
                            result: gitflow::configure(git, &root, &config).map(Box::new),
                            snapshot: Some(git::load(git, &root)),
                            status: Some("Git-Flow configured".into()),
                            clear_inputs: false,
                        },
                        Job::StartGitFlow { kind, name } => ResultMessage::GitFlow {
                            result: gitflow::start(git, &root, kind, &name).map(Box::new),
                            snapshot: Some(git::load(git, &root)),
                            status: Some("Git-Flow branch started".into()),
                            clear_inputs: true,
                        },
                        Job::StartGitFlowSupport { name, base_ref } => ResultMessage::GitFlow {
                            result: gitflow::start_support(
                                git,
                                &root,
                                &name,
                                (!base_ref.trim().is_empty()).then_some(base_ref.as_str()),
                            )
                            .map(Box::new),
                            snapshot: Some(git::load(git, &root)),
                            status: Some("Support branch started".into()),
                            clear_inputs: true,
                        },
                        Job::IntegrateGitFlowDevelop => {
                            match gitflow::integrate_develop(git, &root) {
                                Ok(FinishOutcome::Completed { state, message }) => {
                                    ResultMessage::GitFlow {
                                        result: Ok(Box::new(state)),
                                        snapshot: Some(git::load(git, &root)),
                                        status: Some(message),
                                        clear_inputs: false,
                                    }
                                }
                                Ok(FinishOutcome::Conflicts {
                                    state,
                                    target_branch: _,
                                    message,
                                }) => ResultMessage::GitFlow {
                                    result: Ok(Box::new(state)),
                                    snapshot: Some(git::load(git, &root)),
                                    status: Some(message),
                                    clear_inputs: false,
                                },
                                Err(error) => ResultMessage::GitFlow {
                                    result: Err(error),
                                    snapshot: Some(git::load(git, &root)),
                                    status: None,
                                    clear_inputs: false,
                                },
                            }
                        }
                        Job::FinishGitFlow {
                            kind,
                            branch,
                            options,
                        } => match gitflow::finish(git, &root, kind, &branch, &options) {
                            Ok(FinishOutcome::Completed { state, message }) => {
                                ResultMessage::GitFlow {
                                    result: Ok(Box::new(state)),
                                    snapshot: Some(git::load(git, &root)),
                                    status: Some(message),
                                    clear_inputs: true,
                                }
                            }
                            Ok(FinishOutcome::Conflicts {
                                state,
                                target_branch: _,
                                message,
                            }) => ResultMessage::GitFlow {
                                result: Ok(Box::new(state)),
                                snapshot: Some(git::load(git, &root)),
                                status: Some(message),
                                clear_inputs: false,
                            },
                            Err(error) => ResultMessage::GitFlow {
                                result: Err(error),
                                snapshot: Some(git::load(git, &root)),
                                status: None,
                                clear_inputs: false,
                            },
                        },
                        Job::LoadSettings => ResultMessage::Settings {
                            result: repository::settings(git, &root),
                            saved: false,
                        },
                        Job::SaveSettings(settings) => ResultMessage::Settings {
                            result: repository::save_settings(git, &root, &settings),
                            saved: true,
                        },
                        Job::EditConfig { global } => ResultMessage::Editor(
                            (if global {
                                repository::user_config_path()
                            } else {
                                repository::config_path(git, &root)
                            })
                            .and_then(|path| repository::edit_config(&path)),
                        ),
                        _ => ResultMessage::Editor(Err(
                            "This repository action is not available.".into()
                        )),
                    }
                }
            };
            WorkerResult::RepositoryTask(Box::new(result))
        }) {
            self.manager.cancel = None;
        } else if close_on_start {
            self.workspace.background_progress_only = true;
        }
    }

    pub fn cancel_repository_job(&mut self) {
        if let Some(cancel) = &self.manager.cancel {
            git::signal_cancel(cancel);
            self.workspace.status = "Cancelling operation…".into();
        }
    }

    fn view_job_during_generation(&self, job: &Job) -> bool {
        self.workspace.commit.generating_message
            && self.tasks.worker.is_none()
            && matches!(
                job,
                Job::NewWindow
                    | Job::NewRepositoryWindow(_)
                    | Job::Reveal(_)
                    | Job::OpenInTerminal(_)
                    | Job::OpenFile(_)
                    | Job::RevealFile(_)
                    | Job::ExternalDiff(_)
            )
    }

    fn start_view_job(&mut self, job: Job) {
        let root = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .map(|r| PathBuf::from(&r.path));
        if matches!(job, Job::ExternalDiff(_)) && root.is_none() {
            return;
        }
        let diff_tool = self.settings.preferences.external_diff_tool.clone();
        self.workspace.error = None;
        self.workspace.status = match &job {
            Job::NewWindow | Job::NewRepositoryWindow(_) => "Opening new window…",
            Job::Reveal(_) => "Opening repository folder…",
            Job::OpenInTerminal(_) => "Opening terminal…",
            Job::OpenFile(_) => "Opening file…",
            Job::RevealFile(_) => "Opening containing folder…",
            Job::ExternalDiff(_) => "Opening external diff tool…",
            _ => return,
        }
        .into();
        match self.spawn_reader(None, move |git| {
            let result = match job {
                Job::NewWindow => ResultMessage::Window(repository::new_window()),
                Job::NewRepositoryWindow(path) => {
                    ResultMessage::Window(repository::new_repository_window(&PathBuf::from(path)))
                }
                Job::Reveal(path) => {
                    ResultMessage::Editor(repository::reveal(&PathBuf::from(path)))
                }
                Job::OpenInTerminal(path) => {
                    ResultMessage::Editor(repository::open_in_terminal(&PathBuf::from(path)))
                }
                Job::OpenFile(path) => ResultMessage::Editor(repository::open_file(&path)),
                Job::RevealFile(path) => ResultMessage::Editor(repository::reveal_file(&path)),
                Job::ExternalDiff(target) => ResultMessage::Editor(external_tools::launch_diff(
                    git,
                    &root.unwrap_or_default(),
                    &target,
                    &diff_tool,
                )),
                _ => ResultMessage::Editor(Err("This action cannot run as a view job.".into())),
            };
            WorkerResult::RepositoryTask(Box::new(result))
        }) {
            Ok(receiver) => self.tasks.external_reader = Some(receiver),
            Err(error) => {
                self.workspace.error = Some(error);
                if self.workspace.commit.generating_message {
                    self.workspace.status = "Generating commit message…".into();
                }
            }
        }
    }

    pub(super) fn apply_repository_result(&mut self, message: ResultMessage) {
        let keep_generation_status = self.workspace.commit.generating_message;
        self.manager.cancel = None;
        self.workspace.status = "Ready".into();
        let outcome = match message {
            ResultMessage::WorktreeBranches(result) => result.map(|branches| {
                self.manager.worktree_branch = branches.first().cloned().unwrap_or_default();
                self.manager.destination = self
                    .repository_list
                    .repositories
                    .get(self.repository_list.selected_repository)
                    .map(|repository| {
                        format!(
                            "{}-{}",
                            repository.path,
                            self.manager.worktree_branch.replace('/', "-")
                        )
                    })
                    .unwrap_or_default();
                self.manager.worktree_branches = branches;
                self.manager.dialog = Some(Dialog::AddWorktree);
            }),
            ResultMessage::CloneBranches { source, result } => result.map(|branches| {
                if self.manager.dialog == Some(Dialog::Clone) && self.manager.clone_source == source
                {
                    self.manager.clone_options.branch =
                        branches.first().cloned().unwrap_or_default();
                    self.manager.clone_branches = branches;
                    self.manager.clone_name = source
                        .trim_end_matches('/')
                        .rsplit(['/', ':'])
                        .next()
                        .unwrap_or("repository")
                        .trim_end_matches(".git")
                        .into();
                    self.manager.clone_step = 1;
                }
            }),
            ResultMessage::Window(result) | ResultMessage::Editor(result) => result,
            ResultMessage::ExternalMerge { repository, result } => result.map(|watch| {
                self.tasks.external_merge_watchers.push((
                    repository,
                    crate::app::tasks::TaskHandle::from_join(watch.receiver, watch.worker),
                ));
            }),
            ResultMessage::Open(result) => result.map(|snapshot| {
                crate::logging::record(
                    crate::logging::Level::Info,
                    format_args!("Repository opened"),
                );
                self.apply_snapshot(snapshot);
                self.workspace.history.reveal_head_on_reload();
                self.manager.dialog = None;
                self.workspace.status = "Repository opened".into();
            }),
            ResultMessage::Search(result) => result.map(|result| {
                self.manager.search_summary = format!(
                    "{} found; {} skipped{}",
                    result.repositories.len(),
                    result.skipped,
                    if result.limited {
                        "; search limit reached"
                    } else {
                        ""
                    }
                );
                self.manager.found = result
                    .repositories
                    .into_iter()
                    .map(|r| (r.name, r.path, true))
                    .collect();
            }),
            ResultMessage::Worktrees { result, snapshot } => {
                let changed = snapshot.is_some();
                if let Some(snapshot) = snapshot {
                    self.manager.worktree_availability = None;
                    self.apply_repository_snapshot(snapshot, result.is_ok());
                }
                result.map(|trees| {
                    self.manager.worktrees = trees;
                    self.manager.confirm_remove = false;
                    self.manager.prune_preview = None;
                    if changed {
                        self.manager.dialog = None;
                        self.workspace.status = "Worktrees updated".into();
                    }
                })
            }
            ResultMessage::Prune(result) => {
                result.map(|preview| self.manager.prune_preview = Some(preview))
            }
            ResultMessage::Submodules {
                result,
                snapshot,
                status,
                clear_form,
            } => {
                let changed = snapshot.is_some();
                if let Some(snapshot) = snapshot {
                    self.apply_repository_snapshot(snapshot, result.is_ok());
                }
                result.map(|entries| {
                    self.manager.submodules_loaded = true;
                    let keep_selection = self
                        .manager
                        .selected_submodule
                        .as_deref()
                        .is_some_and(|selected| entries.iter().any(|entry| entry.path == selected));
                    if !keep_selection {
                        self.manager.selected_submodule =
                            entries.first().map(|entry| entry.path.clone());
                    }
                    self.manager.submodules = entries;
                    self.manager.confirm_reset_submodule = false;
                    if clear_form {
                        self.manager.submodule_url.clear();
                        self.manager.submodule_path.clear();
                        self.manager.submodule_branch.clear();
                    }
                    if changed {
                        self.manager.dialog = None;
                        if let Some(message) = status {
                            self.workspace.status = message.into();
                        }
                    }
                })
            }
            ResultMessage::Lfs {
                result,
                snapshot,
                status,
                clear_input,
            } => {
                let changed = snapshot.is_some();
                if let Some(snapshot) = snapshot {
                    self.apply_repository_snapshot(snapshot, result.is_ok());
                }
                self.manager.lfs_loaded = true;
                result.map(|overview| {
                    if let Some(repository) = self
                        .repository_list
                        .repositories
                        .get(self.repository_list.selected_repository)
                    {
                        self.manager.lfs_availability = Some((
                            repository.path.clone(),
                            LfsAvailability {
                                cli_installed: overview.installed,
                                repo_configured: overview.repo_configured,
                                locked_paths: overview
                                    .locks
                                    .iter()
                                    .map(|lock| lock.path.clone())
                                    .collect(),
                            },
                        ));
                        self.manager.lfs_availability_checked = Some(Instant::now());
                    }
                    let keep_selection =
                        self.manager
                            .selected_lfs_pattern
                            .as_deref()
                            .is_some_and(|selected| {
                                overview
                                    .tracked_patterns
                                    .iter()
                                    .any(|rule| rule.pattern == selected)
                            });
                    if !keep_selection {
                        self.manager.selected_lfs_pattern = overview
                            .tracked_patterns
                            .first()
                            .map(|rule| rule.pattern.clone());
                    }
                    self.manager.lfs_overview = Some(overview);
                    if clear_input {
                        self.manager.lfs_pattern_input.clear();
                    }
                    if changed {
                        self.manager.dialog = None;
                        if let Some(message) = status {
                            self.workspace.status = message.into();
                        }
                    }
                })
            }
            ResultMessage::LfsLock {
                result,
                locked,
                availability,
                snapshot,
            } => {
                if let Some(snapshot) = snapshot {
                    self.apply_repository_snapshot(snapshot, result.is_ok());
                }
                if let (Some(repository), Some(availability)) = (
                    self.repository_list
                        .repositories
                        .get(self.repository_list.selected_repository),
                    availability,
                ) {
                    self.manager.lfs_availability = Some((repository.path.clone(), availability));
                    self.manager.lfs_availability_checked = Some(Instant::now());
                }
                result.map(|count| {
                    self.workspace.status = match (locked, count) {
                        (true, 1) => crate::i18n::tr_msg("Git LFS file locked"),
                        (true, count) => crate::i18n::tr_args(
                            "Locked %{count} files in Git LFS",
                            &[("count", &count.to_string())],
                        ),
                        (false, 1) => crate::i18n::tr_msg("Git LFS file unlocked"),
                        (false, count) => crate::i18n::tr_args(
                            "Unlocked %{count} files in Git LFS",
                            &[("count", &count.to_string())],
                        ),
                    };
                })
            }
            ResultMessage::LfsPrunePreview(result) => {
                self.manager.lfs_prune_loaded = true;
                result.map(|preview| {
                    self.manager.lfs_prune_preview = Some(preview);
                })
            }
            ResultMessage::LfsPruned(result) => result.map(|output| {
                self.manager.dialog = None;
                self.manager.lfs_prune_preview = Some(output);
                self.workspace.status = "Git LFS objects pruned".into();
            }),
            ResultMessage::GitFlow {
                result,
                snapshot,
                status,
                clear_inputs,
            } => {
                let changed = snapshot.is_some();
                if let Some(snapshot) = snapshot {
                    self.apply_repository_snapshot(snapshot, result.is_ok());
                }
                result.map(|state| {
                    let state = *state;
                    if let Some(repository) = self
                        .repository_list
                        .repositories
                        .get(self.repository_list.selected_repository)
                    {
                        self.manager.gitflow_availability =
                            Some((repository.path.clone(), state.clone()));
                        self.manager.gitflow_availability_checked = Some(Instant::now());
                    }
                    self.manager.gitflow_loaded = true;
                    self.manager.gitflow_config_draft = state.config.clone();
                    if self.manager.gitflow_support_base.trim().is_empty() {
                        self.manager.gitflow_support_base = state.config.master.clone();
                    }
                    let filter_kind = match self.manager.dialog {
                        Some(Dialog::GitFlow(GitFlowDialogKind::Finish(kind))) => Some(kind),
                        _ => None,
                    };
                    let keep_selection = self
                        .manager
                        .gitflow_selected_branch
                        .as_deref()
                        .is_some_and(|selected| {
                            state.active_branches.iter().any(|branch| {
                                branch.full_branch == selected
                                    && filter_kind.is_none_or(|kind| branch.kind == kind)
                            })
                        });
                    if !keep_selection {
                        self.manager.gitflow_selected_branch = state
                            .active_branches
                            .iter()
                            .filter(|branch| filter_kind.is_none_or(|kind| branch.kind == kind))
                            .find(|branch| branch.current)
                            .or_else(|| {
                                state.active_branches.iter().find(|branch| {
                                    filter_kind.is_none_or(|kind| branch.kind == kind)
                                })
                            })
                            .map(|branch| branch.full_branch.clone());
                    }
                    if self.manager.dialog == Some(Dialog::GitFlow(GitFlowDialogKind::Overview))
                        && !state.initialized
                    {
                        self.manager.dialog = Some(Dialog::GitFlow(GitFlowDialogKind::Configure));
                    }
                    self.manager.gitflow_state = Some(state);
                    if clear_inputs {
                        self.manager.gitflow_start_name.clear();
                        self.manager.gitflow_finish_tag_name.clear();
                    }
                    if changed {
                        self.manager.dialog = None;
                        if let Some(message) = status {
                            self.workspace.status = message;
                        }
                    }
                })
            }
            ResultMessage::Settings { result, saved } => result.map(|settings| {
                self.manager.settings = Some(settings);
                if saved {
                    self.workspace.history.reveal_head();
                    self.manager.dialog = None;
                    self.workspace.status = "Repository settings saved".into();
                }
            }),
        };
        if let Err(error) = outcome {
            self.workspace.error = Some(error);
            self.workspace.status =
                "Operation failed; inspect the current state before retrying".into();
        }
        if keep_generation_status && self.workspace.commit.generating_message {
            self.workspace.status = "Generating commit message…".into();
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

    fn apply_repository_snapshot(
        &mut self,
        snapshot: Result<git::Snapshot, String>,
        reveal_head: bool,
    ) {
        match snapshot {
            Ok(snapshot) => {
                self.apply_snapshot(snapshot);
                if reveal_head {
                    self.workspace.history.reveal_head_on_reload();
                }
            }
            Err(error) => {
                self.set_view_current(false);
                self.workspace.error = Some(format!("Refresh required: {error}"));
            }
        }
    }

    pub fn add_group(&mut self) {
        let name = self.manager.group_name.trim();
        if name.is_empty()
            || name.len() > 128
            || self
                .manager
                .preferences
                .groups
                .iter()
                .any(|g| g.name == name)
        {
            self.workspace.error = Some("Enter a unique group name (1–128 bytes).".into());
            return;
        }
        self.manager
            .preferences
            .groups
            .push(repository::RepositoryGroup {
                name: name.into(),
                paths: Vec::new(),
            });
        self.manager.preferences.selected_group = Some(name.into());
        self.manager.group_name.clear();
        self.manager.dialog = None;
        self.workspace.error = None;
        self.workspace.status = "Group added".into();
    }

    pub fn open_add_group(&mut self) {
        if self.busy() {
            return;
        }
        self.manager.group_name.clear();
        self.manager.group_rename_from = None;
        self.workspace.error = None;
        self.manager.dialog = Some(Dialog::Group);
    }

    pub fn open_rename_group(&mut self, name: String) {
        if self.busy()
            || !self
                .manager
                .preferences
                .groups
                .iter()
                .any(|group| group.name == name)
        {
            return;
        }
        self.manager.group_name = name.clone();
        self.manager.group_rename_from = Some(name);
        self.workspace.error = None;
        self.manager.dialog = Some(Dialog::RenameGroup);
    }

    pub fn confirm_rename_group(&mut self) {
        if self.busy() || self.manager.dialog != Some(Dialog::RenameGroup) {
            return;
        }
        let Some(from) = self.manager.group_rename_from.clone() else {
            return;
        };
        let name = match bookmark_label(&self.manager.group_name) {
            Ok(name) => name.to_owned(),
            Err(error) => {
                self.workspace.error = Some(error.into());
                return;
            }
        };
        if name != from
            && self
                .manager
                .preferences
                .groups
                .iter()
                .any(|group| group.name == name)
        {
            self.workspace.error = Some("Enter a unique group name (1–128 bytes).".into());
            return;
        }
        if let Some(group) = self
            .manager
            .preferences
            .groups
            .iter_mut()
            .find(|group| group.name == from)
        {
            group.name = name.clone();
        }
        if self.manager.preferences.selected_group.as_deref() == Some(from.as_str()) {
            self.manager.preferences.selected_group = Some(name);
        }
        self.manager.group_name.clear();
        self.manager.group_rename_from = None;
        self.manager.dialog = None;
        self.workspace.error = None;
        self.workspace.status = "Group renamed".into();
    }

    pub fn open_delete_group(&mut self, name: String) {
        if self.busy()
            || !self
                .manager
                .preferences
                .groups
                .iter()
                .any(|group| group.name == name)
        {
            return;
        }
        self.manager.group_rename_from = Some(name);
        self.workspace.error = None;
        self.manager.dialog = Some(Dialog::DeleteGroup);
    }

    pub fn confirm_delete_group(&mut self) {
        if self.busy() || self.manager.dialog != Some(Dialog::DeleteGroup) {
            return;
        }
        let Some(name) = self.manager.group_rename_from.take() else {
            return;
        };
        self.manager
            .preferences
            .groups
            .retain(|group| group.name != name);
        if self.manager.preferences.selected_group.as_deref() == Some(name.as_str()) {
            self.manager.preferences.selected_group = None;
        }
        self.manager.dialog = None;
        self.workspace.error = None;
        self.workspace.status = "Group deleted".into();
    }

    pub fn move_group(&mut self, name: &str, delta: isize) -> bool {
        if self.busy() || delta == 0 {
            return false;
        }
        let groups = &mut self.manager.preferences.groups;
        let Some(from) = groups.iter().position(|group| group.name == name) else {
            return false;
        };
        let Some(dest) = from.checked_add_signed(delta) else {
            return false;
        };
        if dest >= groups.len() || dest == from {
            return false;
        }
        let group = groups.remove(from);
        groups.insert(dest, group);
        self.workspace.error = None;
        self.workspace.status = "Group order updated".into();
        true
    }

    pub fn reorder_group(&mut self, name: &str, target: &str, before: bool) -> bool {
        if self.busy() || name == target {
            return false;
        }
        let groups = &mut self.manager.preferences.groups;
        let Some(from) = groups.iter().position(|group| group.name == name) else {
            return false;
        };
        let Some(target_at) = groups.iter().position(|group| group.name == target) else {
            return false;
        };
        let mut dest = if before { target_at } else { target_at + 1 };
        if from < dest {
            dest -= 1;
        }
        if from == dest {
            return false;
        }
        let group = groups.remove(from);
        groups.insert(dest, group);
        self.workspace.error = None;
        self.workspace.status = "Group order updated".into();
        true
    }

    pub fn toggle_favorite(&mut self, path: &str) {
        if !self
            .repository_list
            .repositories
            .iter()
            .any(|repository| repository::same_path(&repository.path, path))
        {
            return;
        }
        if let Some(index) = self
            .manager
            .preferences
            .favorites
            .iter()
            .position(|favorite| repository::same_path(favorite, path))
        {
            self.manager.preferences.favorites.remove(index);
            self.workspace.status = "Repository unmarked as a favorite".into();
        } else {
            self.manager.preferences.favorites.push(path.to_owned());
            self.workspace.status = "Repository marked as a favorite".into();
        }
    }

    pub fn open_rename_repository(&mut self, path: String) {
        if self.busy() {
            return;
        }
        let Some(repository) = self
            .repository_list
            .repositories
            .iter()
            .find(|repository| repository::same_path(&repository.path, &path))
        else {
            return;
        };
        self.manager.bookmark_name = self
            .manager
            .preferences
            .names
            .get(&path)
            .cloned()
            .unwrap_or_else(|| repository.name.clone());
        self.manager.repository_rename_path = Some(path);
        self.workspace.error = None;
        self.manager.dialog = Some(Dialog::RenameRepository);
    }

    pub fn confirm_rename_repository(&mut self) {
        if self.busy() || self.manager.dialog != Some(Dialog::RenameRepository) {
            return;
        }
        let Some(path) = self.manager.repository_rename_path.clone() else {
            return;
        };
        let name = match bookmark_label(&self.manager.bookmark_name) {
            Ok(name) => name.to_owned(),
            Err(error) => {
                self.workspace.error = Some(error.into());
                return;
            }
        };
        let Some(repository) = self
            .repository_list
            .repositories
            .iter_mut()
            .find(|repository| repository::same_path(&repository.path, &path))
        else {
            return;
        };
        repository.name.clone_from(&name);
        self.manager.preferences.names.insert(path, name);
        self.manager.bookmark_name.clear();
        self.manager.repository_rename_path = None;
        self.manager.dialog = None;
        self.workspace.error = None;
        self.workspace.status = "Repository renamed".into();
    }

    pub(crate) fn apply_bookmark_names(&mut self) {
        for repository in &mut self.repository_list.repositories {
            if let Some(name) = self.manager.preferences.names.get(&repository.path) {
                repository.name.clone_from(name);
            }
        }
    }

    pub fn assign_group(&mut self, path: &str, group: Option<String>) {
        for entry in &mut self.manager.preferences.groups {
            entry.paths.retain(|p| !repository::same_path(p, path));
        }
        if let Some(group) = group {
            if let Some(entry) = self
                .manager
                .preferences
                .groups
                .iter_mut()
                .find(|g| g.name == group)
            {
                entry.paths.push(path.into());
            }
        }
    }

    pub fn add_found_repositories(&mut self) {
        let paths: Vec<_> = self
            .manager
            .found
            .iter()
            .filter(|r| r.2)
            .map(|r| (r.0.clone(), r.1.clone()))
            .collect();
        for (name, path) in paths {
            if !self
                .repository_list
                .repositories
                .iter()
                .any(|r| repository::same_path(&r.path, &path))
            {
                self.repository_list
                    .repositories
                    .push(crate::models::Repository {
                        name,
                        path: path.clone(),
                    });
            }
            self.assign_group(&path, self.manager.preferences.selected_group.clone());
        }
        self.manager.dialog = None;
        self.workspace.error = None;
        self.workspace.status = "Repositories added".into();
    }

    pub fn request_remove_repository(&mut self, path: String) {
        if self.busy()
            || !self
                .repository_list
                .repositories
                .iter()
                .any(|r| repository::same_path(&r.path, &path))
        {
            return;
        }
        self.manager.repository_to_remove = Some(path);
        self.manager.dialog = Some(Dialog::RemoveRepository);
    }

    pub fn confirm_remove_repository(&mut self) {
        if self.busy() || self.manager.dialog != Some(Dialog::RemoveRepository) {
            return;
        }
        let Some(path) = self.manager.repository_to_remove.take() else {
            return;
        };
        self.manager.dialog = None;
        let Some(index) = self
            .repository_list
            .repositories
            .iter()
            .position(|r| repository::same_path(&r.path, &path))
        else {
            return;
        };
        if self.repository_list.selected_repository == index {
            self.close_repository(true);
        } else if self.repository_list.selected_repository != usize::MAX
            && self.repository_list.selected_repository > index
        {
            self.repository_list.selected_repository -= 1;
        }
        self.repository_list.repositories.remove(index);
        self.assign_group(&path, None);
        self.manager
            .preferences
            .favorites
            .retain(|favorite| !repository::same_path(favorite, &path));
        self.manager.preferences.names.remove(&path);
        self.workspace.commit.commit_drafts.remove(&path);
        self.manager.hosting.remove(&path);
        self.manager.hosting_checked.remove(&path);
        self.manager.repository_branches.remove(&path);
        self.manager.repository_branch_generation.remove(&path);
        self.manager.repository_branches_checked.remove(&path);
        self.manager.preferences.branches.remove(&path);
        self.manager.preferences.icons.remove(&path);
        if self.manager.highlighted_repository.as_deref() == Some(&path) {
            self.manager.highlighted_repository = None;
        }
        self.workspace.status = "Repository removed from the list".into();
    }

    pub fn close_repository(&mut self, discard_draft: bool) {
        if self.busy() {
            return;
        }
        if !discard_draft
            && ((!self.workspace.commit.message.is_empty()
                && self.workspace.commit.merge_default_message.as_ref()
                    != Some(&self.workspace.commit.message))
                || self
                    .workspace
                    .commit
                    .amend_draft
                    .as_ref()
                    .is_some_and(|draft| !draft.is_empty()))
        {
            self.manager.dialog = Some(Dialog::CloseRepository);
            return;
        }
        if let Some(repository) = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
        {
            self.workspace.commit.commit_drafts.remove(&repository.path);
        }
        self.workspace.commit.amend = false;
        self.workspace.commit.amend_head = None;
        self.workspace.commit.amend_draft = None;
        self.repository_list.open_dialog = false;
        self.repository_list.selected_repository = usize::MAX;
        self.close_tag_log();
        self.invalidate_view_reads();
        self.tracking.invalidate();
        self.workspace.selection.active = usize::MAX;
        self.workspace.selection.paths.clear();
        self.workspace.selection.anchor = None;
        self.branches.current_branch.clear();
        self.workspace.changes.clear();
        self.reset_for_repository_change();
        self.workspace.history.history_loading = false;
        self.workspace.history.history_pending = false;
        self.workspace.history.history_error = None;
        self.branches.current = false;
        self.branches.worker = None;
        self.branches.loading = false;
        self.branches.pending = false;
        self.branches.error = None;
        self.workspace.loaded_diff = None;
        self.workspace.diff_preview = None;
        self.set_view_current(false);
        self.workspace.commit.message.clear();
        self.workspace.commit.merge_default_message = None;
        self.workspace.merging = false;
        self.workspace.sequencing = git::Sequencing::None;
        self.workspace.error = None;
        self.workspace.status = "Ready".into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::SYSTEM_GIT;
    use crate::theme::ThemeChoice;
    #[cfg(test)]
    use std::sync::mpsc;
    use std::{collections::HashMap, path::Path};

    #[test]
    fn worktree_menu_actions_require_current_repository_availability() {
        use crate::menu::MenuAction;
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.repository_list.repositories = crate::mock_data::repositories();
        app.repository_list.selected_repository = 0;
        let path = app.repository_list.repositories[0].path.clone();
        for (cached, remove, prune) in [
            (None, false, false),
            (Some((path.clone(), false, false)), false, false),
            (Some((path.clone(), true, false)), true, false),
            (Some((path.clone(), false, true)), false, true),
            (Some(("other repository".into(), true, true)), false, false),
        ] {
            app.manager.worktree_availability = cached;
            assert_eq!(app.menu_action_enabled(MenuAction::RemoveWorktree), remove);
            assert_eq!(app.menu_action_enabled(MenuAction::PruneWorktrees), prune);
        }
        app.manager.worktree_availability = Some((path, true, true));
        let (_sender, receiver) = mpsc::channel();
        app.tasks.worker = Some(receiver.into());
        assert!(!app.menu_action_enabled(MenuAction::RemoveWorktree));
        assert!(!app.menu_action_enabled(MenuAction::PruneWorktrees));
    }

    #[test]
    fn hosting_updates_inactive_repositories_and_retains_icons_on_errors() {
        let repo = crate::test_support::TempRepo::new();
        repo.git(&["remote", "add", "origin", "git@github.com:owner/repo.git"]);
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        let path = repo.0.to_string_lossy().into_owned();
        app.repository_list.repositories = vec![crate::models::Repository {
            name: "Test".into(),
            path: path.clone(),
        }];
        app.repository_list.selected_repository = usize::MAX;
        let context = eframe::egui::Context::default();
        app.update_repository_hosting(&context);
        assert!(!app.busy());
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.manager.hosting_receiver.is_some() {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(10));
            app.update_repository_hosting(&context);
        }
        assert_eq!(
            app.manager.hosting.get(&path),
            Some(&crate::clone_source::Provider::GitHub)
        );
        assert_eq!(
            app.manager.preferences.icons.get(&path).copied(),
            Some(repository::RepositoryIcon::GitHub)
        );
        for (provider, expected) in [
            (
                Err("Read failed".into()),
                Some(crate::clone_source::Provider::GitHub),
            ),
            (Ok(None), None),
            (
                Ok(Some(crate::clone_source::Provider::GitHubEnterprise)),
                Some(crate::clone_source::Provider::GitHubEnterprise),
            ),
        ] {
            let (sender, receiver) = mpsc::channel();
            sender
                .send(HostingUpdate {
                    path: path.clone(),
                    provider,
                })
                .unwrap();
            app.manager.hosting_receiver = Some(receiver.into());
            app.update_repository_hosting(&context);
            assert_eq!(app.manager.hosting.get(&path).copied(), expected);
            assert_eq!(
                app.manager.preferences.icons.get(&path).copied(),
                expected.and_then(repository::RepositoryIcon::from_provider)
            );
        }
        assert_eq!(app.repository_list.selected_repository, usize::MAX);
    }

    #[test]
    fn repository_branches_refresh_in_the_background_without_clobbering_a_newer_checkout() {
        let repo = crate::test_support::TempRepo::new();
        repo.git(&["commit", "--allow-empty", "-m", "start"]);
        repo.git(&["checkout", "-b", "feature"]);
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        let path = repo.0.to_string_lossy().into_owned();
        app.repository_list.repositories = vec![crate::models::Repository {
            name: "Test".into(),
            path: path.clone(),
        }];
        app.repository_list.selected_repository = usize::MAX;
        let context = eframe::egui::Context::default();
        app.update_repository_branches(&context);
        assert!(app.manager.repository_branches_receiver.is_some());
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.manager.repository_branches_receiver.is_some() {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(10));
            app.update_repository_branches(&context);
        }
        assert_eq!(
            app.manager
                .repository_branches
                .get(&path)
                .map(String::as_str),
            Some("feature")
        );
        assert_eq!(
            app.manager
                .preferences
                .branches
                .get(&path)
                .map(String::as_str),
            Some("feature")
        );

        app.remember_repository_branch(&path, "release");
        app.repository_list.selected_repository = 0;
        app.branches.current_branch = "release".into();
        let (sender, receiver) = mpsc::channel();
        sender
            .send(vec![BranchRead {
                path: path.clone(),
                generation: 0,
                branch: Ok("feature".into()),
            }])
            .unwrap();
        app.manager.repository_branches_receiver = Some(receiver.into());
        app.update_repository_branches(&context);
        assert_eq!(
            app.manager
                .repository_branches
                .get(&path)
                .map(String::as_str),
            Some("release")
        );
        assert_eq!(
            app.manager
                .preferences
                .branches
                .get(&path)
                .map(String::as_str),
            Some("release")
        );

        let (sender, receiver) = mpsc::channel();
        sender
            .send(vec![BranchRead {
                path: path.clone(),
                generation: app.manager.repository_branch_generation[&path],
                branch: Ok("stale".into()),
            }])
            .unwrap();
        app.manager.repository_branches_receiver = Some(receiver.into());
        app.update_repository_branches(&context);
        assert_eq!(
            app.manager
                .repository_branches
                .get(&path)
                .map(String::as_str),
            Some("release")
        );
    }

    #[test]
    fn saved_repository_icons_restore_before_hosting_is_read() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.repository_list
            .repositories
            .push(crate::models::Repository {
                name: "SannyGit".into(),
                path: "/repo".into(),
            });
        app.manager
            .preferences
            .icons
            .insert("/repo".into(), repository::RepositoryIcon::GitHub);
        app.manager
            .preferences
            .icons
            .insert("/missing".into(), repository::RepositoryIcon::GitLab);
        app.restore_repository_icons();
        assert_eq!(
            app.manager.hosting.get("/repo").copied(),
            Some(crate::clone_source::Provider::GitHub)
        );
        assert!(!app.manager.hosting.contains_key("/missing"));

        let mut storage = Storage::default();
        eframe::App::save(&mut app, &mut storage);
        let prefs: BookmarkPreferences =
            crate::persistence::get_value(&storage, "sannygit.repository_preferences").unwrap();
        assert_eq!(
            prefs.icons.get("/repo").copied(),
            Some(repository::RepositoryIcon::GitHub)
        );
        let legacy: BookmarkPreferences = serde_json::from_str(r#"{"groups":[]}"#).unwrap();
        assert!(legacy.icons.is_empty());

        app.request_remove_repository("/repo".into());
        app.confirm_remove_repository();
        assert!(!app.manager.preferences.icons.contains_key("/repo"));
        assert!(!app.manager.hosting.contains_key("/repo"));
        assert_eq!(
            app.manager.preferences.icons.get("/missing").copied(),
            Some(repository::RepositoryIcon::GitLab)
        );
    }

    #[test]
    fn saved_repository_branches_restore_without_reading_git() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.repository_list
            .repositories
            .push(crate::models::Repository {
                name: "SannyGit".into(),
                path: "/repo".into(),
            });
        app.manager
            .preferences
            .branches
            .insert("/repo".into(), "main".into());
        app.manager
            .preferences
            .branches
            .insert("/missing".into(), "dev".into());
        app.restore_repository_branches();
        assert_eq!(
            app.manager
                .repository_branches
                .get("/repo")
                .map(String::as_str),
            Some("main")
        );
        assert!(!app.manager.repository_branches.contains_key("/missing"));
        let context = eframe::egui::Context::default();
        app.update_repository_branches(&context);
        assert!(app.manager.repository_branches_receiver.is_none());

        app.remember_repository_branch("/repo", "release");
        assert_eq!(
            app.manager
                .preferences
                .branches
                .get("/repo")
                .map(String::as_str),
            Some("release")
        );

        let mut storage = Storage::default();
        eframe::App::save(&mut app, &mut storage);
        let prefs: BookmarkPreferences =
            crate::persistence::get_value(&storage, "sannygit.repository_preferences").unwrap();
        assert_eq!(
            prefs.branches.get("/repo").map(String::as_str),
            Some("release")
        );
        let legacy: BookmarkPreferences = serde_json::from_str(r#"{"groups":[]}"#).unwrap();
        assert!(legacy.branches.is_empty());

        app.request_remove_repository("/repo".into());
        app.confirm_remove_repository();
        assert!(!app.manager.preferences.branches.contains_key("/repo"));
        assert!(!app.manager.repository_branches.contains_key("/repo"));
        assert_eq!(
            app.manager
                .preferences
                .branches
                .get("/missing")
                .map(String::as_str),
            Some("dev")
        );
    }

    #[derive(Default)]
    struct Storage(HashMap<String, String>);
    impl eframe::Storage for Storage {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.into(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
        fn flush(&mut self) {}
    }

    fn finish_restore(app: &mut SannyGitApp) {
        // Parallel integration tests can delay Git process startup on Windows CI.
        // Return as soon as the worker finishes, but allow for a loaded runner.
        let deadline = Instant::now() + Duration::from_secs(30);
        while app.busy() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
            app.poll_worker();
        }
        assert!(!app.busy(), "Repository restore did not finish");
    }

    #[test]
    fn clone_form_inspects_branches_and_opens_the_finished_clone() {
        let repo = crate::test_support::TempRepo::new();
        repo.write("file", "clone fixture\n");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-m", "fixture"]);
        // Keep the source compatible with Git for Windows clone protection.
        repo.git(&["config", "--local", "--unset", "core.hooksPath"]);
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.manager.dialog = Some(Dialog::Clone);
        *app.manager.clone_form.input() = repo.0.to_string_lossy().into_owned();
        app.manager.clone_source = app.manager.clone_form.resolve().unwrap();
        app.run_repository_job(Job::InspectClone(app.manager.clone_source.clone()));
        finish_restore(&mut app);
        assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
        assert_eq!(app.manager.clone_step, 1);
        assert_eq!(app.manager.clone_branches, vec!["main"]);
        let destination = repo.0.join("finished-clone");
        app.run_repository_job(Job::Clone {
            source: app.manager.clone_source.clone(),
            destination: destination.to_string_lossy().into_owned(),
            options: app.manager.clone_options.clone(),
        });
        finish_restore(&mut app);
        assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
        assert_eq!(app.manager.dialog, None);
        assert_eq!(
            std::fs::read_to_string(destination.join("file"))
                .unwrap()
                .replace("\r\n", "\n"),
            "clone fixture\n"
        );
        assert_eq!(
            PathBuf::from(
                &app.repository_list.repositories[app.repository_list.selected_repository].path
            )
            .canonicalize()
            .unwrap(),
            destination.canonicalize().unwrap()
        );
    }

    #[test]
    fn repository_llm_settings_persist_without_secrets_and_inherit_global_defaults() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.settings.llm_config.instructions = "Global instructions".into();
        let custom = crate::llm::Config {
            endpoint: "http://localhost:1234/v1".into(),
            model: "local-model".into(),
            instructions: "Repository instructions".into(),
            api_key: "private-key".into(),
            ..Default::default()
        };
        app.settings
            .repository_llm_configs
            .insert("/first".into(), custom.clone());
        assert_eq!(app.effective_llm_config("/first"), &custom);
        assert_eq!(
            app.effective_llm_config("/second"),
            &app.settings.llm_config
        );
        app.settings.llm_config.instructions = "Updated global instructions".into();
        assert_eq!(
            app.effective_llm_config("/first").instructions,
            "Repository instructions"
        );
        assert_eq!(
            app.effective_llm_config("/second").instructions,
            "Updated global instructions"
        );

        let mut storage = Storage::default();
        app.settings
            .repository_llm_instructions
            .insert("/second".into(), "Independent prompt".into());
        eframe::App::save(&mut app, &mut storage);
        let saved_instructions: std::collections::BTreeMap<String, String> =
            crate::persistence::get_value(&storage, "sannygit.repository_llm_instructions")
                .unwrap();
        assert_eq!(saved_instructions["/second"], "Independent prompt");
        let mut restored = SannyGitApp::with_theme(ThemeChoice::Light);
        restored.settings.repository_llm_instructions = saved_instructions;
        assert_eq!(
            restored.effective_generation_config("/second").instructions,
            "Independent prompt"
        );
        restored.settings.llm_config =
            crate::persistence::get_value(&storage, "sannygit.llm").unwrap();
        restored.settings.repository_llm_configs =
            crate::persistence::get_value(&storage, "sannygit.repository_llm").unwrap();
        let config = restored.effective_llm_config("/first");
        assert_eq!(config.endpoint, custom.endpoint);
        assert_eq!(config.model, custom.model);
        assert_eq!(config.instructions, custom.instructions);
        assert!(config.api_key.is_empty());
        assert!(!storage
            .0
            .values()
            .any(|value| value.contains("private-key")));
        restored.settings.repository_llm_configs.remove("/first");
        assert_eq!(
            restored.effective_llm_config("/first"),
            &restored.settings.llm_config
        );
    }

    #[test]
    fn active_repository_restores_by_path_and_explicit_close_clears_it() {
        let repo = crate::test_support::TempRepo::new();
        let path = repo.0.canonicalize().unwrap().to_str().unwrap().to_owned();
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.repository_list.repositories = vec![
            crate::models::Repository {
                name: "Other".into(),
                path: "/other".into(),
            },
            crate::models::Repository {
                name: "Selected".into(),
                path: path.clone(),
            },
        ];
        app.repository_list.selected_repository = 1;
        // Highlighting an inactive row must not change the restored repository.
        app.manager.highlighted_repository = Some("/other".into());
        let mut storage = Storage::default();
        eframe::App::save(&mut app, &mut storage);
        let saved: Option<String> =
            crate::persistence::get_value(&storage, "sannygit.active_repository").unwrap();
        assert_eq!(saved.as_deref(), Some(path.as_str()));
        let mut restored = SannyGitApp::with_theme(ThemeChoice::Light);
        restored.repository_list.repositories = app.repository_list.repositories;
        restored.repository_list.repositories.reverse();
        if let Some(Some(path)) =
            crate::persistence::get_value::<Option<String>>(&storage, "sannygit.active_repository")
        {
            restored.restore_active_repository(path);
        }
        assert!(restored.busy());
        finish_restore(&mut restored);
        assert!(restored.workspace.error.is_none());
        assert_eq!(
            Path::new(
                &restored.repository_list.repositories
                    [restored.repository_list.selected_repository]
                    .path
            )
            .canonicalize()
            .unwrap(),
            Path::new(&path).canonicalize().unwrap()
        );
        assert_eq!(restored.repository_list.selected_repository, 0);
        assert_eq!(restored.repository_list.repositories.len(), 2);
        restored.close_repository(true);
        eframe::App::save(&mut restored, &mut storage);
        let saved: Option<String> =
            crate::persistence::get_value(&storage, "sannygit.active_repository").unwrap();
        assert_eq!(saved, None);
        assert!(!restored.busy());
        assert_eq!(restored.repository_list.selected_repository, usize::MAX);
    }

    #[test]
    fn opening_an_equivalent_path_reuses_the_bookmark_and_its_settings() {
        let repo = crate::test_support::TempRepo::new();
        let stored_path = repo
            .0
            .canonicalize()
            .unwrap()
            .join(".")
            .to_str()
            .unwrap()
            .to_owned();
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.repository_list
            .repositories
            .push(crate::models::Repository {
                name: "Saved name".into(),
                path: stored_path.clone(),
            });
        app.settings
            .repository_llm_configs
            .insert(stored_path.clone(), crate::llm::Config::default());
        app.manager
            .preferences
            .groups
            .push(repository::RepositoryGroup {
                name: "Saved group".into(),
                paths: vec![stored_path.clone()],
            });
        app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
        assert_eq!(app.repository_list.repositories.len(), 1);
        assert_eq!(app.repository_list.selected_repository, 0);
        assert_eq!(app.repository_list.repositories[0].name, "Saved name");
        assert_eq!(app.repository_list.repositories[0].path, stored_path);
        assert!(app
            .settings
            .repository_llm_configs
            .contains_key(&stored_path));
        assert_eq!(app.manager.preferences.groups[0].paths, [stored_path]);
    }

    #[test]
    fn restore_missing_repository_reports_error_without_removing_bookmark() {
        let repo = crate::test_support::TempRepo::new();
        let path = repo.0.join("missing").to_str().unwrap().to_owned();
        let mut storage = Storage::default();
        crate::persistence::set_value(&mut storage, "sannygit.active_repository", &Some(&path));
        let mut app = SannyGitApp::with_theme(ThemeChoice::Dark);
        app.repository_list
            .repositories
            .push(crate::models::Repository {
                name: "Missing".into(),
                path: path.clone(),
            });
        app.restore_active_repository(path.clone());
        finish_restore(&mut app);
        assert!(app.workspace.error.is_some());
        assert_eq!(app.repository_list.selected_repository, usize::MAX);
        assert_eq!(app.repository_list.repositories[0].path, path);
        crate::persistence::set_value(
            &mut storage,
            "sannygit.active_repository",
            &Some("/not-bookmarked"),
        );
        assert!(!app.busy());
    }

    #[test]
    fn bookmarks_remember_favorites_names_and_group_edits() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.repository_list
            .repositories
            .push(crate::models::Repository {
                name: "folder".into(),
                path: "/repo".into(),
            });
        app.toggle_favorite("/missing");
        assert!(app.manager.preferences.favorites.is_empty());
        app.toggle_favorite("/repo");
        app.toggle_favorite("/repo");
        assert!(app.manager.preferences.favorites.is_empty());
        app.toggle_favorite("/repo");
        assert_eq!(app.manager.preferences.favorites, ["/repo"]);

        app.open_rename_repository("/repo".into());
        app.manager.bookmark_name = " \n".into();
        app.confirm_rename_repository();
        assert!(app.workspace.error.is_some());
        assert_eq!(app.repository_list.repositories[0].name, "folder");
        app.manager.bookmark_name = "  My Repo  ".into();
        app.confirm_rename_repository();
        assert_eq!(app.repository_list.repositories[0].name, "My Repo");
        assert_eq!(
            app.manager
                .preferences
                .names
                .get("/repo")
                .map(String::as_str),
            Some("My Repo")
        );
        assert!(app.manager.dialog.is_none());

        app.manager.group_name = "Work".into();
        app.add_group();
        app.assign_group("/repo", Some("Work".into()));
        app.open_rename_group("Work".into());
        app.manager.group_name = "Office".into();
        app.confirm_rename_group();
        assert_eq!(app.manager.preferences.groups[0].name, "Office");
        assert_eq!(app.manager.preferences.groups[0].paths, ["/repo"]);
        assert_eq!(
            app.manager.preferences.selected_group.as_deref(),
            Some("Office")
        );
        app.manager.group_name = "Office".into();
        app.open_rename_group("Office".into());
        app.confirm_rename_group();
        assert!(app.workspace.error.is_none());

        app.open_delete_group("Office".into());
        app.confirm_delete_group();
        assert!(app.manager.preferences.groups.is_empty());
        assert!(app.manager.preferences.selected_group.is_none());
        assert_eq!(app.repository_list.repositories[0].path, "/repo");

        app.repository_list.repositories[0].name = "folder".into();
        app.apply_bookmark_names();
        assert_eq!(app.repository_list.repositories[0].name, "My Repo");

        let mut storage = Storage::default();
        eframe::App::save(&mut app, &mut storage);
        let prefs: BookmarkPreferences =
            crate::persistence::get_value(&storage, "sannygit.repository_preferences").unwrap();
        assert_eq!(prefs.favorites, ["/repo"]);
        assert_eq!(
            prefs.names.get("/repo").map(String::as_str),
            Some("My Repo")
        );

        app.request_remove_repository("/repo".into());
        app.confirm_remove_repository();
        assert!(app.manager.preferences.favorites.is_empty());
        assert!(app.manager.preferences.names.is_empty());
    }

    #[test]
    fn groups_move_repositories_without_duplicates_and_persist() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        for name in ["Work", "Personal"] {
            app.manager.group_name = name.into();
            app.add_group();
        }
        app.assign_group("/repo", Some("Work".into()));
        app.assign_group("/repo", Some("Work".into()));
        assert_eq!(app.manager.preferences.groups[0].paths, vec!["/repo"]);
        app.assign_group("/repo", Some("Personal".into()));
        assert!(app.manager.preferences.groups[0].paths.is_empty());
        assert_eq!(app.manager.preferences.groups[1].paths, vec!["/repo"]);
        app.manager.group_name = "Work".into();
        app.add_group();
        assert!(app.workspace.error.is_some());
        assert_eq!(app.manager.preferences.groups.len(), 2);
        let mut storage = Storage::default();
        eframe::App::save(&mut app, &mut storage);
        let prefs: BookmarkPreferences =
            crate::persistence::get_value(&storage, "sannygit.repository_preferences").unwrap();
        assert_eq!(prefs.groups[1].paths, vec!["/repo"]);
        assert_eq!(prefs.selected_group.as_deref(), Some("Personal"));
        app.assign_group("/repo", None);
        assert!(app
            .manager
            .preferences
            .groups
            .iter()
            .all(|g| g.paths.is_empty()));
    }

    #[test]
    fn groups_reorder_preserves_members_selection_and_persists() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        for name in ["Work", "Personal", "Archive"] {
            app.manager.group_name = name.into();
            app.add_group();
        }
        app.assign_group("/work", Some("Work".into()));
        app.assign_group("/personal", Some("Personal".into()));
        app.assign_group("/archive", Some("Archive".into()));
        app.manager.preferences.selected_group = Some("Personal".into());

        fn names(app: &SannyGitApp) -> Vec<&str> {
            app.manager
                .preferences
                .groups
                .iter()
                .map(|group| group.name.as_str())
                .collect()
        }

        assert!(!app.move_group("Work", -1));
        assert!(!app.move_group("Archive", 1));
        assert!(!app.move_group("Missing", 1));
        assert!(app.move_group("Work", 1));
        assert_eq!(names(&app), ["Personal", "Work", "Archive"]);
        assert_eq!(app.workspace.status, "Group order updated");

        assert!(app.move_group("Archive", -1));
        assert_eq!(names(&app), ["Personal", "Archive", "Work"]);

        assert!(!app.reorder_group("Personal", "Personal", true));
        assert!(!app.reorder_group("Personal", "Archive", true));
        assert!(app.reorder_group("Work", "Personal", true));
        assert_eq!(names(&app), ["Work", "Personal", "Archive"]);
        assert!(app.reorder_group("Work", "Archive", false));
        assert_eq!(names(&app), ["Personal", "Archive", "Work"]);

        assert_eq!(app.manager.preferences.groups[0].paths, ["/personal"]);
        assert_eq!(app.manager.preferences.groups[1].paths, ["/archive"]);
        assert_eq!(app.manager.preferences.groups[2].paths, ["/work"]);
        assert_eq!(
            app.manager.preferences.selected_group.as_deref(),
            Some("Personal")
        );

        let mut storage = Storage::default();
        eframe::App::save(&mut app, &mut storage);
        let prefs: BookmarkPreferences =
            crate::persistence::get_value(&storage, "sannygit.repository_preferences").unwrap();
        let saved_names: Vec<_> = prefs
            .groups
            .iter()
            .map(|group| group.name.as_str())
            .collect();
        assert_eq!(saved_names, ["Personal", "Archive", "Work"]);
        assert_eq!(prefs.groups[2].paths, ["/work"]);
    }

    #[test]
    fn drafts_survive_repository_switch_restart_amend_and_failed_open() {
        let first = crate::test_support::TempRepo::new();
        first.write("file", "base\n");
        git::commit(&SYSTEM_GIT, &first.0, "Base", git::CommitContents::All).unwrap();
        let second = crate::test_support::TempRepo::new();
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.apply_snapshot(git::load(&SYSTEM_GIT, &first.0).unwrap());
        app.workspace.commit.message = "Normal draft\n\nBody".into();
        app.apply_snapshot(git::load(&SYSTEM_GIT, &second.0).unwrap());
        assert!(app.workspace.commit.message.is_empty());
        app.workspace.commit.message = "Other repository".into();
        app.apply_snapshot(git::load(&SYSTEM_GIT, &first.0).unwrap());
        assert_eq!(app.workspace.commit.message, "Normal draft\n\nBody");
        let (head, _) = git::amend_message(&SYSTEM_GIT, &first.0).unwrap();
        app.workspace.commit.amend = true;
        app.workspace.commit.amend_head = Some(head.clone());
        app.workspace.commit.amend_draft = Some(std::mem::replace(
            &mut app.workspace.commit.message,
            "Edited amend".into(),
        ));
        app.apply_snapshot(git::load(&SYSTEM_GIT, &second.0).unwrap());
        app.apply_snapshot(git::load(&SYSTEM_GIT, &first.0).unwrap());
        assert!(app.workspace.commit.amend);
        assert_eq!(app.workspace.commit.message, "Edited amend");
        let mut storage = Storage::default();
        eframe::App::save(&mut app, &mut storage);
        let mut restored = SannyGitApp::with_theme(ThemeChoice::Dark);
        restored.repository_list.repositories = app.repository_list.repositories;
        let saved = crate::persistence::load(Some(&storage)).unwrap();
        restored.workspace.commit.commit_drafts = saved.commit_drafts;
        if let Some(path) = saved.active_repository {
            restored.restore_active_repository(path);
        }
        finish_restore(&mut restored);
        assert!(restored.workspace.commit.amend);
        assert_eq!(
            restored.workspace.commit.amend_head.as_deref(),
            Some(head.as_str())
        );
        assert_eq!(restored.workspace.commit.message, "Edited amend");
        restored.open_repository(first.0.join("missing").to_string_lossy().into_owned());
        finish_restore(&mut restored);
        assert!(restored.workspace.error.is_some());
        assert_eq!(restored.workspace.commit.message, "Edited amend");
        restored.set_amend(false);
        assert_eq!(restored.workspace.commit.message, "Normal draft\n\nBody");
        restored.apply_snapshot(git::load(&SYSTEM_GIT, &second.0).unwrap());
        assert_eq!(restored.workspace.commit.message, "Other repository");
        restored.close_repository(true);
        restored.apply_snapshot(git::load(&SYSTEM_GIT, &second.0).unwrap());
        assert!(restored.workspace.commit.message.is_empty());
        assert!(!restored.workspace.commit.amend);
        restored.apply_snapshot(git::load(&SYSTEM_GIT, &first.0).unwrap());
        assert_eq!(restored.workspace.commit.message, "Normal draft\n\nBody");
    }

    #[test]
    fn restored_amend_rejects_changed_head_and_keeps_drafts_until_success() {
        let repo = crate::test_support::TempRepo::new();
        repo.write("file", "base\n");
        git::commit(&SYSTEM_GIT, &repo.0, "Base", git::CommitContents::All).unwrap();
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
        app.workspace.commit.message = "Amend draft".into();
        app.workspace.commit.amend = true;
        app.workspace.commit.amend_head = Some(git::amend_message(&SYSTEM_GIT, &repo.0).unwrap().0);
        app.workspace.commit.amend_draft = Some("Normal draft".into());
        let mut storage = Storage::default();
        eframe::App::save(&mut app, &mut storage);
        repo.write("file", "external commit\n");
        git::commit(&SYSTEM_GIT, &repo.0, "External", git::CommitContents::All).unwrap();
        repo.write("file", "keep unstaged\n");
        let mut restored = SannyGitApp::with_theme(ThemeChoice::Dark);
        restored.repository_list.repositories = app.repository_list.repositories;
        let saved = crate::persistence::load(Some(&storage)).unwrap();
        restored.workspace.commit.commit_drafts = saved.commit_drafts;
        if let Some(path) = saved.active_repository {
            restored.restore_active_repository(path);
        }
        finish_restore(&mut restored);
        restored.create_commit();
        finish_restore(&mut restored);
        assert!(restored
            .workspace
            .error
            .as_deref()
            .unwrap()
            .contains("HEAD has changed"));
        assert_eq!(restored.workspace.commit.message, "Amend draft");
        assert!(restored.workspace.commit.amend);
        assert!(repo.git(&["diff", "--cached", "--name-only"]).is_empty());
        assert_eq!(repo.git(&["log", "-1", "--format=%s"]).trim(), "External");
        restored.set_amend(false);
        assert_eq!(restored.workspace.commit.message, "Normal draft");
        restored.create_commit();
        finish_restore(&mut restored);
        assert!(restored.workspace.error.is_none());
        assert!(restored.workspace.commit.message.is_empty());
        eframe::App::save(&mut restored, &mut storage);
        let saved = crate::persistence::load(Some(&storage)).unwrap();
        restored.workspace.commit.commit_drafts = saved.commit_drafts;
        restored.load_commit_draft();
        assert!(restored.workspace.commit.message.is_empty());
        assert!(restored.workspace.commit.commit_drafts.is_empty());
        assert_eq!(
            repo.git(&["log", "-1", "--format=%s"]).trim(),
            "Normal draft"
        );
    }

    #[test]
    fn removing_active_repository_keeps_files_and_persists_the_removal() {
        let repo = crate::test_support::TempRepo::new();
        repo.write("keep.txt", "local changes");
        let path = repo.0.to_string_lossy().into_owned();
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.repository_list.repositories = vec![crate::models::Repository {
            name: "Test".into(),
            path: path.clone(),
        }];
        app.repository_list.selected_repository = 0;
        app.workspace.changes = crate::mock_data::changes();
        app.workspace.history.commits = crate::mock_data::commits();
        app.branches.entries = crate::mock_data::refs();
        app.workspace.commit.message = "Draft".into();
        app.manager.group_name = "Work".into();
        app.add_group();
        app.assign_group(&path, Some("Work".into()));
        app.manager.highlighted_repository = Some(path.clone());
        app.request_remove_repository(path.clone());
        assert_eq!(app.manager.dialog, Some(Dialog::RemoveRepository));
        assert_eq!(app.repository_list.repositories.len(), 1);
        assert_eq!(app.workspace.commit.message, "Draft");
        app.confirm_remove_repository();
        assert!(app.repository_list.repositories.is_empty());
        assert_eq!(app.repository_list.selected_repository, usize::MAX);
        assert!(
            app.workspace.changes.is_empty()
                && app.workspace.history.commits.is_empty()
                && app.branches.entries.is_empty()
        );
        assert!(app.workspace.commit.message.is_empty());
        assert!(app.manager.preferences.groups[0].paths.is_empty());
        assert!(app.manager.highlighted_repository.is_none());
        assert!(repo.0.join(".git").is_dir());
        assert_eq!(
            std::fs::read_to_string(repo.0.join("keep.txt")).unwrap(),
            "local changes"
        );
        let mut storage = Storage::default();
        eframe::App::save(&mut app, &mut storage);
        assert!(
            crate::persistence::get_value::<Vec<String>>(&storage, "sannygit.repositories")
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            crate::persistence::get_value::<Option<String>>(&storage, "sannygit.active_repository"),
            Some(None)
        );
    }

    #[test]
    fn removing_inactive_repository_preserves_active_selection_and_draft() {
        for selected in [0, 2, usize::MAX] {
            let mut app = SannyGitApp::with_theme(ThemeChoice::Dark);
            app.repository_list.repositories = crate::mock_data::repositories();
            app.repository_list.selected_repository = selected;
            let active_path = app
                .repository_list
                .repositories
                .get(selected)
                .map(|r| r.path.clone());
            app.workspace.commit.message = "Keep this draft".into();
            let path = app.repository_list.repositories[1].path.clone();
            app.workspace.commit.commit_drafts.insert(
                path.clone(),
                crate::app::PersistedCommitDraft {
                    message: "Inactive draft".into(),
                    ..Default::default()
                },
            );
            app.request_remove_repository(path.clone());
            app.confirm_remove_repository();
            assert_eq!(
                app.repository_list
                    .repositories
                    .get(app.repository_list.selected_repository)
                    .map(|r| r.path.clone()),
                active_path
            );
            assert_eq!(app.workspace.commit.message, "Keep this draft");
            assert!(!app.workspace.commit.commit_drafts.contains_key(&path));
            assert!(!app
                .repository_list
                .repositories
                .iter()
                .any(|r| repository::same_path(&r.path, &path)));
        }
    }

    #[test]
    fn removal_requires_a_pending_confirmation_and_an_idle_worker() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Dark);
        app.repository_list.repositories = crate::mock_data::repositories();
        let path = app.repository_list.repositories[0].path.clone();
        app.request_remove_repository(path.clone());
        app.manager.dialog = None; // Cancelled confirmation.
        app.confirm_remove_repository();
        assert_eq!(app.repository_list.repositories.len(), 4);
        app.request_remove_repository(path);
        let (_sender, receiver) = mpsc::channel();
        app.tasks.worker = Some(receiver.into());
        app.confirm_remove_repository();
        assert_eq!(app.repository_list.repositories.len(), 4);
        assert_eq!(app.manager.dialog, Some(Dialog::RemoveRepository));
    }

    #[test]
    fn repository_change_drops_scoped_dialogs_and_keeps_them_on_refresh() {
        let first = crate::test_support::TempRepo::new();
        let second = crate::test_support::TempRepo::new();
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.apply_snapshot(git::load(&SYSTEM_GIT, &first.0).unwrap());
        app.workspace.commit.message = "Keep".into();
        open_scoped_dialogs(&mut app);
        app.apply_snapshot(git::load(&SYSTEM_GIT, &first.0).unwrap());
        assert!(app.dialogs.push_up_to.is_some());
        assert!(app.dialogs.ignore_dialog.is_some());
        assert!(app.dialogs.merge_dialog.is_some());
        assert!(app.dialogs.revert_merge_dialog.is_some());
        assert_eq!(app.branches.new_branch_name, "feature");
        assert_eq!(app.workspace.commit.message, "Keep");
        app.apply_snapshot(git::load(&SYSTEM_GIT, &second.0).unwrap());
        assert_scoped_dialogs_closed(&app);
        assert!(app.workspace.commit.message.is_empty());
        app.apply_snapshot(git::load(&SYSTEM_GIT, &first.0).unwrap());
        assert_eq!(app.workspace.commit.message, "Keep");
        open_scoped_dialogs(&mut app);
        app.close_repository(true);
        assert_scoped_dialogs_closed(&app);
        assert_eq!(app.repository_list.selected_repository, usize::MAX);
        assert!(app.workspace.commit.message.is_empty());
    }

    fn open_scoped_dialogs(app: &mut SannyGitApp) {
        app.dialogs.push_up_to = Some(super::super::push_up_to::Dialog {
            root: "old".into(),
            commit: "abc".into(),
            subject: "Subject".into(),
            branch_name: "main".into(),
            upstream: "origin/main".into(),
            force_with_lease: false,
            preview: None,
            error: None,
        });
        app.dialogs.ignore_dialog = Some(super::super::file_selection::IgnoreDialog {
            root: "old".into(),
            paths: vec!["new.txt".into()],
            parent: None,
            use_parent: false,
            use_pattern: false,
            pattern: String::new(),
        });
        app.dialogs.merge_dialog = Some(super::super::merge::Dialog {
            operation: super::super::merge::Operation::Merge,
            root: "old".into(),
            snapshot: None,
            tag: None,
            fast_forward_only: false,
            selected: None,
            shown: Default::default(),
            filter: String::new(),
            branches_open: false,
            include_tracked: true,
            include_head: true,
        });
        app.dialogs.revert_merge_dialog = Some(super::super::commit_ops::RevertMergeDialog {
            root: "old".into(),
            commit: "abc".into(),
            parents: vec!["one".into(), "two".into()],
            expected_head: "abc".into(),
            expected_branch: "main".into(),
        });
        app.branches.new_branch_name = "feature".into();
    }

    fn assert_scoped_dialogs_closed(app: &SannyGitApp) {
        assert!(app.dialogs.push_up_to.is_none());
        assert!(app.dialogs.ignore_dialog.is_none());
        assert!(app.dialogs.merge_dialog.is_none());
        assert!(app.dialogs.revert_merge_dialog.is_none());
        assert!(app.branches.new_branch_name.is_empty());
    }

    #[test]
    fn closing_keeps_bookmarks_and_groups_and_requires_draft_confirmation() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Dark);
        app.repository_list.repositories = crate::mock_data::repositories();
        app.repository_list.selected_repository = 0;
        app.workspace.changes = crate::mock_data::changes();
        app.workspace.history.commits = crate::mock_data::commits();
        app.branches.entries = crate::mock_data::refs();
        app.branches.current_branch = "main".into();
        app.manager.group_name = "Work".into();
        app.add_group();
        let path = app.repository_list.repositories[0].path.clone();
        app.assign_group(&path, Some("Work".into()));
        app.workspace.commit.message = "Unsaved message".into();
        let (sender, receiver) = mpsc::channel();
        app.branches.worker = Some(receiver.into());
        app.close_repository(false);
        assert_eq!(app.manager.dialog, Some(Dialog::CloseRepository));
        assert_eq!(app.repository_list.selected_repository, 0);
        assert!(!app.workspace.changes.is_empty());
        assert!(app.branches.worker.is_some());
        app.close_repository(true);
        assert!(app.branches.worker.is_none());
        assert!(sender
            .send(WorkerResult::Refs {
                path: path.clone(),
                result: Err("Late read".into()),
            })
            .is_err());
        assert_eq!(app.repository_list.selected_repository, usize::MAX);
        assert!(
            app.workspace.changes.is_empty()
                && app.branches.entries.is_empty()
                && app.workspace.history.commits.is_empty()
        );
        assert!(!app.workspace.history.history_pending && !app.branches.pending);
        assert!(!app.view_is_current());
        assert!(app.workspace.commit.message.is_empty());
        assert_eq!(app.repository_list.repositories.len(), 4);
        assert_eq!(app.manager.preferences.groups[0].paths, vec![path]);
    }

    #[test]
    fn open_in_terminal_runs_during_generation_and_reports_missing_folder_errors() {
        let repo = crate::test_support::TempRepo::new();
        let missing = repo.0.join("removed-worktree");
        let missing_text = missing.to_string_lossy().into_owned();

        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.workspace.commit.generating_message = true;
        assert!(app.view_job_during_generation(&Job::OpenInTerminal(missing_text.clone())));
        app.run_repository_job(Job::OpenInTerminal(missing_text));
        assert_eq!(app.workspace.status, "Opening terminal…");
        assert!(app.tasks.worker.is_none());
        let receiver = app
            .tasks
            .external_reader
            .take()
            .expect("OpenInTerminal during generation should use the external reader");
        let WorkerResult::RepositoryTask(message) =
            receiver.recv_timeout(Duration::from_secs(5)).unwrap()
        else {
            panic!("expected repository task result");
        };
        app.apply_repository_result(*message);
        let error = app
            .workspace
            .error
            .as_deref()
            .expect("missing repository folder should surface a modal error");
        assert!(error.contains("Cannot open terminal"), "{error}");
        assert!(app.modal_dialog_open());
        assert_eq!(app.workspace.status, "Generating commit message…");
    }

    #[test]
    fn external_diff_runs_during_generation_and_reports_unconfigured_error() {
        let repo = crate::test_support::TempRepo::new();
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.repository_list.repositories = vec![crate::models::Repository {
            name: "Temp".into(),
            path: repo.0.to_string_lossy().into_owned(),
        }];
        app.repository_list.selected_repository = 0;
        app.workspace.commit.generating_message = true;

        let target = DiffTarget {
            path: "file.txt".into(),
            original_path: None,
            kind: crate::models::ChangeKind::Modified,
        };
        assert!(app.view_job_during_generation(&Job::ExternalDiff(target.clone())));
        app.run_repository_job(Job::ExternalDiff(target));
        assert_eq!(app.workspace.status, "Opening external diff tool…");
        assert!(app.tasks.worker.is_none());

        let receiver = app
            .tasks
            .external_reader
            .take()
            .expect("ExternalDiff during generation should use the external reader");
        let WorkerResult::RepositoryTask(message) =
            receiver.recv_timeout(Duration::from_secs(5)).unwrap()
        else {
            panic!("expected repository task result");
        };
        app.apply_repository_result(*message);
        let error = app
            .workspace
            .error
            .as_deref()
            .expect("unconfigured external diff tool should surface a modal error");
        assert!(
            error.contains("External diff tool is not configured"),
            "{error}"
        );
        assert!(app.modal_dialog_open());
        assert_eq!(app.workspace.status, "Generating commit message…");
    }

    #[test]
    fn lfs_menu_actions_follow_smartgit_enablement_rules() {
        use crate::{
            menu::MenuAction,
            models::{ChangeFile, ChangeKind, Repository},
        };
        use std::collections::HashSet;

        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.repository_list.repositories = vec![Repository {
            name: "Demo".into(),
            path: "/tmp/demo-lfs".into(),
        }];
        app.repository_list.selected_repository = 0;
        app.set_view_current(true);
        app.workspace.changes = vec![ChangeFile {
            path: "assets/hero.psd".into(),
            original_path: None,
            kind: ChangeKind::Modified,
            conflict_status: None,
            staged: false,
            unstaged: true,
            diff: String::new(),
        }];
        app.workspace.selection.active = 0;
        app.workspace
            .selection
            .paths
            .insert("assets/hero.psd".into());

        // Plain repository without LFS configured: only Install… is enabled.
        app.manager.lfs_availability = Some((
            "/tmp/demo-lfs".into(),
            LfsAvailability {
                cli_installed: true,
                repo_configured: false,
                locked_paths: HashSet::new(),
            },
        ));
        assert!(app.menu_action_enabled(MenuAction::LfsInstall));
        assert!(!app.menu_action_enabled(MenuAction::LfsTrack));
        assert!(!app.menu_action_enabled(MenuAction::LfsLock));
        assert!(!app.menu_action_enabled(MenuAction::LfsUnlock));
        assert!(!app.menu_action_enabled(MenuAction::LfsPrune));

        // After LFS is configured with an unlocked modified file selected: all 5 are enabled.
        app.manager.lfs_availability = Some((
            "/tmp/demo-lfs".into(),
            LfsAvailability {
                cli_installed: true,
                repo_configured: true,
                locked_paths: HashSet::new(),
            },
        ));
        assert!(app.menu_action_enabled(MenuAction::LfsInstall));
        assert!(app.menu_action_enabled(MenuAction::LfsTrack));
        assert!(app.menu_action_enabled(MenuAction::LfsLock));
        assert!(app.menu_action_enabled(MenuAction::LfsUnlock));
        assert!(app.menu_action_enabled(MenuAction::LfsPrune));

        // When all selected files are already locked: Lock disables while Unlock stays enabled.
        app.manager.lfs_availability = Some((
            "/tmp/demo-lfs".into(),
            LfsAvailability {
                cli_installed: true,
                repo_configured: true,
                locked_paths: HashSet::from(["assets/hero.psd".into()]),
            },
        ));
        assert!(!app.menu_action_enabled(MenuAction::LfsLock));
        assert!(app.menu_action_enabled(MenuAction::LfsUnlock));

        // With no selected files: Track… and Prune… remain enabled, Lock and Unlock disable.
        app.workspace.changes.clear();
        app.workspace.selection.paths.clear();
        assert!(app.menu_action_enabled(MenuAction::LfsTrack));
        assert!(app.menu_action_enabled(MenuAction::LfsPrune));
        assert!(!app.menu_action_enabled(MenuAction::LfsLock));
        assert!(!app.menu_action_enabled(MenuAction::LfsUnlock));
    }
}
