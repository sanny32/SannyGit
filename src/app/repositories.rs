mod submodule_workflow;
pub use submodule_workflow::SubmoduleForm;
mod subtree_workflow;
pub use subtree_workflow::{SubtreeDialogKind, SubtreeForm};
mod availability;
mod bookmarks;
mod dialogs;
mod hosting;
mod job_runner;
mod jobs;
mod pending_clone;
mod results;

#[cfg(test)]
use super::SannyGitApp;
use crate::app::tasks::TaskHandle;
use crate::{
    external_tools::DiffTarget,
    git,
    gitflow::{FinishOptions, FlowKind, GitFlowConfig, GitFlowState},
    lfs::{InstallOptions, LfsAvailability, LfsOverview, PruneOptions, TrackOptions},
    repository::{self, BookmarkPreferences, SearchResult, Settings, Worktree},
    submodules::Submodule,
    subtree::SubtreeContext,
};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{atomic::AtomicBool, Arc, Mutex},
    time::{Duration, Instant},
};

pub(crate) type CloneProgressSlot = Arc<Mutex<Option<repository::CloneProgress>>>;

struct HostingUpdate {
    path: String,
    provider: Result<Option<crate::clone_source::Provider>, String>,
    probed_hosts: Vec<(String, crate::hosting::probe::ProbeCacheEntry)>,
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

struct SubtreeAvailability {
    path: String,
    result: Result<bool, String>,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CloneSslPrompt {
    pub step: usize,
    pub source: String,
    pub error: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialog {
    Group,
    RenameGroup,
    DeleteGroup,
    RenameRepository,
    Clone,
    Search,
    Obsolete,
    Worktrees,
    AddWorktree,
    Prune,
    Submodules,
    Subtree(SubtreeDialogKind),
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
    subtree_availability_receiver: Option<TaskHandle<SubtreeAvailability>>,
    subtree_availability_checked: Option<Instant>,
    pub subtree_availability: Option<(String, bool)>,
    pub hosting: HashMap<String, crate::clone_source::Provider>,
    hosting_checked: HashMap<String, Instant>,
    hosting_probe_cache: HashMap<String, (crate::hosting::probe::ProbeCacheEntry, Instant)>,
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
    pub(crate) clone_group: Option<String>,
    pub(crate) clone_retry_error: Option<String>,
    pub(crate) clone_ssl_prompt: Option<CloneSslPrompt>,
    pub(crate) pending_clone_path: Option<String>,
    pub(crate) external_pending_clones: Vec<String>,
    pub(crate) pending_clone_previous_selection: Option<usize>,
    pub(crate) pending_clone_added_repository: bool,
    pub group_name: String,
    pub group_rename_from: Option<String>,
    pub bookmark_name: String,
    pub repository_rename_path: Option<String>,
    pub clone_source: String,
    pub clone_form: crate::clone_source::Form,
    pub(crate) clone_clipboard_checked: bool,
    pub(crate) clone_clipboard_read: super::clipboard::ClipboardRead,
    pub destination: String,
    pub search_root: String,
    pub search_depth: usize,
    pub found: Vec<(String, String, bool)>,
    pub obsolete_entries: Vec<(String, String, bool)>,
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
    pub submodule_form: SubmoduleForm,
    pub selected_submodule: Option<String>,
    pub submodule_url: String,
    pub submodule_path: String,
    pub submodule_branch: String,
    pub confirm_reset_submodule: bool,
    pub subtree_form: SubtreeForm,
    pub subtree_context: SubtreeContext,
    pub subtree_loaded: bool,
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
    pub(crate) clone_progress: Option<CloneProgressSlot>,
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
            subtree_availability_receiver: None,
            subtree_availability_checked: None,
            subtree_availability: None,
            hosting: HashMap::new(),
            hosting_checked: HashMap::new(),
            hosting_probe_cache: HashMap::new(),
            hosting_receiver: None,
            repository_branches: HashMap::new(),
            repository_branch_generation: HashMap::new(),
            repository_branches_checked: HashMap::new(),
            repository_branches_receiver: None,
            preferences: BookmarkPreferences::default(),
            dialog: None,
            highlighted_repository: None,
            repository_to_remove: None,
            obsolete_entries: Vec::new(),
            clone_step: 0,
            clone_options: repository::CloneOptions::default(),
            clone_branches: Vec::new(),
            clone_parent: "~".into(),
            clone_name: String::new(),
            clone_group: None,
            clone_retry_error: None,
            clone_ssl_prompt: None,
            pending_clone_path: None,
            external_pending_clones: Vec::new(),
            pending_clone_previous_selection: None,
            pending_clone_added_repository: false,
            group_name: String::new(),
            group_rename_from: None,
            bookmark_name: String::new(),
            repository_rename_path: None,
            clone_source: String::new(),
            clone_form: crate::clone_source::Form::default(),
            clone_clipboard_checked: false,
            clone_clipboard_read: super::clipboard::ClipboardRead::default(),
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
            submodule_form: SubmoduleForm::default(),
            selected_submodule: None,
            submodule_url: String::new(),
            submodule_path: String::new(),
            submodule_branch: String::new(),
            confirm_reset_submodule: false,
            subtree_form: SubtreeForm::default(),
            subtree_context: SubtreeContext::default(),
            subtree_loaded: false,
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
            clone_progress: None,
        }
    }
}

pub enum Job {
    NewWindow,
    NewRepositoryWindow(String),
    Reveal(String),
    OpenInTerminal(String),
    OpenInVsCode(String),
    OpenInGitShell(String),
    OpenFile(PathBuf),
    EditFile(PathBuf),
    RevealFile(PathBuf),
    SetExecutableFlag {
        paths: Vec<String>,
        executable: bool,
    },
    ApplyPatch(PathBuf),
    VerifyDatabase,
    GitVersion,
    GitLfsVersion,
    GitConfig,
    ExternalDiff(DiffTarget),
    ExternalMerge(String),
    AddOrCreate {
        path: String,
        group: Option<String>,
    },
    InspectClone {
        source: String,
        disable_ssl_verify: bool,
        trusted_ssl_ca: Option<(String, String)>,
    },
    Clone {
        source: String,
        parent: String,
        destination: String,
        group: Option<String>,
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
    SubmoduleWorkflow(SubmoduleForm),
    InspectSubtrees,
    SubtreeWorkflow(SubtreeForm),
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
    EditIgnoreFile,
}

pub enum ResultMessage {
    WorktreeBranches(Result<Vec<String>, String>),
    CloneBranches {
        source: String,
        result: Result<Vec<String>, String>,
    },
    Window(Result<(), String>),
    Open {
        group: Option<String>,
        result: Result<git::Snapshot, String>,
    },
    Cloned {
        parent: String,
        group: Option<String>,
        result: Result<git::Snapshot, String>,
    },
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
    Subtrees(Result<SubtreeContext, String>),
    SubtreeCompleted {
        result: Result<String, String>,
        snapshot: Result<git::Snapshot, String>,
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
    ToolOutput {
        title_key: &'static str,
        description_key: &'static str,
        empty_message: Option<&'static str>,
        cancelled: bool,
        result: Result<String, String>,
    },
    ToolMutation {
        status: &'static str,
        result: Result<(), String>,
        snapshot: Result<git::Snapshot, String>,
    },
    ExternalMerge {
        repository: String,
        result: Result<crate::external_tools::MergeWatch, String>,
    },
}

#[cfg(test)]
mod tests;
