//! Grouped application state. UI still reads these fields; repository commands
//! combine freshness and background work through [`Action`].
use std::collections::{BTreeMap, BTreeSet};

use super::tasks::TaskHandle;
use super::{ChangeFilter, SettingsWindow, WelcomeAction, WorkerResult};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ViewReadiness {
    Stale,
    Current,
}

impl ViewReadiness {
    pub(crate) fn is_current(self) -> bool {
        matches!(self, Self::Current)
    }

    pub(crate) fn from_current(current: bool) -> Self {
        if current {
            Self::Current
        } else {
            Self::Stale
        }
    }
}

/// Snapshot freshness together with the main worker and message generation.
///
/// A current snapshot can still have a worker: callers decide whether that
/// worker blocks the command. Generation blocks mutations and leaves reads open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Readiness {
    Current { generating: bool, worker: bool },
    Stale { generating: bool, worker: bool },
}

impl Readiness {
    pub(crate) fn is_current(self) -> bool {
        matches!(self, Self::Current { .. })
    }

    pub(crate) fn is_busy(self) -> bool {
        let (generating, worker) = match self {
            Self::Current {
                generating, worker, ..
            }
            | Self::Stale {
                generating, worker, ..
            } => (generating, worker),
        };
        worker || generating
    }

    pub(crate) fn blocks_reads(self) -> bool {
        match self {
            Self::Current { worker, .. } | Self::Stale { worker, .. } => worker,
        }
    }
}

/// Shared answers for commands that used to recombine `busy`, reads and freshness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    /// No mutation worker and no commit-message generation.
    Idle,
    /// Idle, with a current working-tree snapshot.
    MutateCurrent,
    /// [`MutateCurrent`](Self::MutateCurrent) and a selected repository.
    MutateOpen,
    /// Idle, current snapshot, and current branch data.
    RefsCurrent,
    /// [`RefsCurrent`](Self::RefsCurrent) and a selected repository.
    RefsReady,
    /// Reads allowed, current snapshot, current branches, and a selected repository.
    ViewsReady,
    /// Reads allowed and a selected repository.
    Refresh,
}

pub(crate) struct WorkspaceState {
    pub(crate) changes: Vec<crate::models::ChangeFile>,
    pub(crate) index_files: crate::git::index_files::IndexFiles,
    pub(crate) history: super::history::View,
    pub(crate) tag_log: Option<super::history::View>,
    pub(crate) selection: super::file_selection::FileSelection,
    pub(crate) change_filter: ChangeFilter,
    pub(crate) file_filter: String,
    pub(crate) file_filter_open: bool,
    pub(crate) commit: super::commit::CommitState,
    pub(crate) error: Option<String>,
    pub(crate) error_dialogs: super::errors::ErrorDialogs,
    pub(crate) status: String,
    pub(crate) diff_preview: Option<crate::models::DiffPreview>,
    pub(crate) diff_line_selection: BTreeSet<usize>,
    pub(crate) diff_fragment: Option<crate::diff_edit::Fragment>,
    pub(crate) loaded_diff: Option<usize>,
    pub(crate) submodule_changes: super::submodule_changes::View,
    pub(crate) submodule_action: Option<Box<super::submodule_changes::actions::Session>>,
    pub(super) working_tree: super::working_tree::Monitor,
    pub(crate) view_readiness: ViewReadiness,
    pub(crate) merging: bool,
    pub(crate) sequencing: crate::git::Sequencing,
    pub(crate) background_progress_only: bool,
}

impl WorkspaceState {
    pub(crate) fn clear_diff_selection(&mut self) {
        self.diff_line_selection.clear();
        self.diff_fragment = None;
    }

    pub(super) fn new() -> Self {
        Self {
            changes: Vec::new(),
            index_files: Default::default(),
            history: super::history::View::default(),
            tag_log: None,
            selection: super::file_selection::FileSelection::default(),
            change_filter: ChangeFilter::All,
            file_filter: String::new(),
            file_filter_open: false,
            commit: super::commit::CommitState::default(),
            error: None,
            error_dialogs: super::errors::ErrorDialogs::default(),
            status: "Ready".into(),
            diff_preview: None,
            diff_line_selection: BTreeSet::new(),
            diff_fragment: None,
            loaded_diff: None,
            submodule_changes: Default::default(),
            submodule_action: None,
            working_tree: super::working_tree::Monitor::default(),
            view_readiness: ViewReadiness::Stale,
            merging: false,
            sequencing: crate::git::Sequencing::None,
            background_progress_only: false,
        }
    }
}

pub(crate) struct DialogsState {
    pub(crate) review: Option<super::review::Configuration>,
    pub(crate) network_dialog: Option<super::remotes::RemoteDialog>,
    pub(crate) stash_dialog: Option<super::stash::Dialog>,
    pub(crate) ignore_dialog: Option<super::file_selection::IgnoreDialog>,
    pub(crate) discard_dialog: Option<super::discard::Dialog>,
    pub(crate) merge_dialog: Option<super::merge::Dialog>,
    pub(crate) edit_message: Option<super::edit_message::Dialog>,
    pub(crate) push_up_to: Option<super::push_up_to::Dialog>,
    pub(crate) conflict_dialog: Option<super::conflict::Dialog>,
    pub(crate) abort_merge_dialog: Option<String>,
    pub(crate) commit_confirmation: Option<super::commit_ops::CommitConfirmation>,
    pub(crate) revert_merge_dialog: Option<super::commit_ops::RevertMergeDialog>,
    pub(crate) rename_dialog: Option<super::diff_actions::RenamePathDialog>,
    pub(crate) line_endings: Option<super::line_endings::Dialog>,
    pub(crate) clean_working_tree: Option<super::clean_working_tree::Dialog>,
    pub(crate) garbage_collection: Option<super::garbage_collection::Dialog>,
    pub(crate) case_change: Option<super::case_change::Dialog>,
    pub(crate) index_editor: Option<super::index_editor::Editor>,
    pub(crate) diff_discard: Option<crate::hunk::Request>,
    pub(crate) about_dialog: bool,
    pub(crate) tool_output: Option<super::tools::ToolOutputDialog>,
    pub(crate) pending_apply_patch: Option<super::tools::PendingApplyPatch>,
    pub(crate) welcome_open: bool,
    pub(crate) welcome_action: WelcomeAction,
    pub(crate) welcome_repository: Option<String>,
    pub(crate) welcome_pending: bool,
}

impl DialogsState {
    pub(super) fn new() -> Self {
        Self {
            review: None,
            network_dialog: None,
            stash_dialog: None,
            ignore_dialog: None,
            discard_dialog: None,
            merge_dialog: None,
            edit_message: None,
            push_up_to: None,
            conflict_dialog: None,
            abort_merge_dialog: None,
            commit_confirmation: None,
            revert_merge_dialog: None,
            rename_dialog: None,
            line_endings: None,
            case_change: None,
            garbage_collection: None,
            clean_working_tree: None,
            index_editor: None,
            diff_discard: None,
            about_dialog: false,
            tool_output: None,
            pending_apply_patch: None,
            welcome_open: false,
            welcome_action: WelcomeAction::Reopen,
            welcome_repository: None,
            welcome_pending: false,
        }
    }
}

pub(crate) struct SettingsState {
    pub(crate) theme: crate::theme::ThemeChoice,
    pub(crate) preferences: crate::preferences::Preferences,
    pub(crate) interface_style: crate::theme::InterfaceStyle,
    pub(crate) applied_interface_style: crate::theme::InterfaceStyle,
    pub(crate) settings_window: SettingsWindow,
    pub(crate) llm_config: crate::llm::Config,
    pub(crate) repository_llm_configs: BTreeMap<String, crate::llm::Config>,
    pub(crate) repository_llm_instructions: BTreeMap<String, String>,
    pub(crate) llm_models: super::ModelCatalog,
    pub(crate) llm_usage: crate::llm::TokenUsageStats,
    pub(crate) llm_session_usage: crate::llm::SessionTokenUsage,
    pub(crate) skip_push_confirmation: bool,
    pub(super) persistence_load_failed: bool,
}

impl SettingsState {
    pub(super) fn new(theme: crate::theme::ThemeChoice) -> Self {
        Self {
            theme,
            preferences: crate::preferences::Preferences {
                follow_system_theme: false,
                ..Default::default()
            },
            interface_style: crate::theme::InterfaceStyle::default(),
            applied_interface_style: crate::theme::InterfaceStyle::default(),
            settings_window: SettingsWindow::new(theme),
            llm_config: crate::llm::Config::default(),
            repository_llm_configs: BTreeMap::new(),
            repository_llm_instructions: BTreeMap::new(),
            llm_models: super::ModelCatalog::default(),
            llm_usage: crate::llm::TokenUsageStats::default(),
            llm_session_usage: crate::llm::SessionTokenUsage::default(),
            skip_push_confirmation: false,
            persistence_load_failed: false,
        }
    }
}

pub(crate) struct RepositoryListState {
    pub(crate) repositories: Vec<crate::models::Repository>,
    pub(crate) selected_repository: usize,
    pub(crate) repository_path: String,
    pub(crate) add_group: Option<String>,
    pub(crate) open_dialog: bool,
    /// Automatic status refresh failed for these repositories. Polling stays
    /// paused until a user action reloads that repository successfully.
    pub(crate) status_degraded: Vec<DegradedRepository>,
}

pub(crate) struct DegradedRepository {
    pub(crate) path: String,
    pub(crate) summary: String,
}

impl RepositoryListState {
    pub(super) fn new() -> Self {
        Self {
            repositories: Vec::new(),
            selected_repository: usize::MAX,
            repository_path: String::new(),
            add_group: None,
            open_dialog: false,
            status_degraded: Vec::new(),
        }
    }
}

pub(super) struct ActiveOperation {
    pub(super) context: crate::logging::OperationContext,
    pub(super) started: std::time::Instant,
}

#[derive(Default)]
pub(super) struct TasksState {
    pub(super) worker: Option<TaskHandle<WorkerResult>>,
    pub(super) worker_operation: Option<ActiveOperation>,
    pub(super) generation_worker: Option<TaskHandle<WorkerResult>>,
    pub(super) generation_operation: Option<ActiveOperation>,
    pub(super) conflict_ai_worker: Option<TaskHandle<super::conflict::AiSolveMessage>>,
    pub(super) conflict_ai_operation: Option<ActiveOperation>,
    pub(super) external_reader: Option<TaskHandle<WorkerResult>>,
    pub(super) external_merge_watchers: Vec<(String, TaskHandle<()>)>,
    pub(super) index_repaint: Option<eframe::egui::Context>,
    pub(super) diff_worker: Option<TaskHandle<WorkerResult>>,
    pub(super) diff_refresh_pending: bool,
}
