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
    pub(crate) bisect: Option<crate::bisect::BisectState>,
    pub(crate) bisect_message: Option<String>,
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
            bisect: None,
            bisect_message: None,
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
    pub(crate) rebase_to_head: Option<super::interactive_rebase::RebaseToHeadDialog>,
    pub(crate) bisect_start: Option<super::bisect::StartDialog>,
    pub(crate) edit_message: Option<super::edit_message::Dialog>,
    pub(crate) edit_author: Option<super::edit_author::Dialog>,
    pub(crate) git_note: Option<super::notes::Dialog>,
    pub(crate) interactive_rebase: Option<super::interactive_rebase::InteractiveRebaseDialog>,
    pub(crate) squash: Option<super::interactive_rebase::SquashDialog>,
    pub(crate) modify_split: Option<super::interactive_rebase::ModifySplitDialog>,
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
    pub(crate) blame: Option<super::blame::BlameWindow>,
    pub(crate) investigate: Option<super::investigate::InvestigateWindow>,
    pub(crate) review_board: Option<super::review_board::ReviewBoardWindow>,
    pub(crate) standard_window: Option<super::standard_window::StandardWindow>,
    pub(crate) diff_discard: Option<crate::hunk::Request>,
    pub(crate) reveal_commit: Option<super::history::RevealCommitDialog>,
    pub(crate) graph_drop: Option<super::history::GraphDropDialog>,
    pub(crate) about_dialog: bool,
    pub(crate) update_dialog: Option<super::updates::UpdateDialog>,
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
            rebase_to_head: None,
            bisect_start: None,
            edit_message: None,
            edit_author: None,
            git_note: None,
            interactive_rebase: None,
            squash: None,
            modify_split: None,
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
            blame: None,
            investigate: None,
            review_board: None,
            standard_window: None,
            diff_discard: None,
            reveal_commit: None,
            graph_drop: None,
            about_dialog: false,
            update_dialog: None,
            tool_output: None,
            pending_apply_patch: None,
            welcome_open: false,
            welcome_action: WelcomeAction::Reopen,
            welcome_repository: None,
            welcome_pending: false,
        }
    }

    /// Returns whether any repository operation dialog is active.
    ///
    /// Exhaustively destructures `Self` so adding a new dialog field requires
    /// deciding whether it counts as an operation dialog.
    pub(super) fn has_operation_dialog(
        &self,
        network_open: bool,
        conflict_open: bool,
        edit_message_open: bool,
    ) -> bool {
        let Self {
            network_dialog: _,
            stash_dialog,
            ignore_dialog,
            discard_dialog,
            merge_dialog,
            rebase_to_head,
            bisect_start,
            edit_message: _,
            edit_author: _,
            git_note: _,
            interactive_rebase: _,
            squash: _,
            modify_split: _,
            push_up_to,
            conflict_dialog: _,
            abort_merge_dialog,
            commit_confirmation,
            revert_merge_dialog,
            rename_dialog,
            line_endings,
            clean_working_tree,
            garbage_collection,
            case_change,
            diff_discard,
            reveal_commit,
            graph_drop,
            // Handled separately in `modal_dialog_open` or independent windows/workflows.
            review: _,
            index_editor: _,
            blame: _,
            investigate: _,
            review_board: _,
            standard_window: _,
            about_dialog: _,
            update_dialog: _,
            tool_output: _,
            pending_apply_patch: _,
            welcome_open: _,
            welcome_action: _,
            welcome_repository: _,
            welcome_pending: _,
        } = self;

        network_open
            || stash_dialog.is_some()
            || ignore_dialog.is_some()
            || discard_dialog.is_some()
            || merge_dialog.is_some()
            || rebase_to_head.is_some()
            || bisect_start.is_some()
            || edit_message_open
            || push_up_to.is_some()
            || conflict_open
            || abort_merge_dialog.is_some()
            || commit_confirmation.is_some()
            || revert_merge_dialog.is_some()
            || rename_dialog.is_some()
            || line_endings.is_some()
            || clean_working_tree.is_some()
            || garbage_collection.is_some()
            || case_change.is_some()
            || diff_discard.is_some()
            || reveal_commit.is_some()
            || graph_drop.is_some()
    }

    /// Clears repository-scoped operation dialogs when switching repositories.
    ///
    /// Exhaustively destructures `Self` so new dialog fields are not forgotten.
    pub(super) fn clear_for_repository_change(&mut self, keep_conflict_solver: bool) {
        let Self {
            network_dialog,
            stash_dialog,
            ignore_dialog,
            discard_dialog,
            merge_dialog,
            rebase_to_head,
            bisect_start,
            edit_message,
            edit_author,
            git_note,
            interactive_rebase,
            squash,
            modify_split,
            push_up_to,
            conflict_dialog,
            abort_merge_dialog,
            commit_confirmation,
            revert_merge_dialog,
            rename_dialog,
            line_endings,
            clean_working_tree,
            garbage_collection,
            case_change,
            diff_discard,
            reveal_commit,
            graph_drop,
            blame,
            investigate,
            review_board,
            standard_window,
            // Closed separately or independent of repository switches.
            // Configure owned by the Pull Requests window closes with that window.
            review,
            index_editor: _,
            about_dialog: _,
            update_dialog: _,
            tool_output: _,
            pending_apply_patch: _,
            welcome_open: _,
            welcome_action: _,
            welcome_repository: _,
            welcome_pending: _,
        } = self;

        *network_dialog = None;
        *stash_dialog = None;
        *ignore_dialog = None;
        *discard_dialog = None;
        *merge_dialog = None;
        *rebase_to_head = None;
        *bisect_start = None;
        *edit_message = None;
        *edit_author = None;
        *git_note = None;
        *interactive_rebase = None;
        *squash = None;
        *modify_split = None;
        *push_up_to = None;
        if !keep_conflict_solver {
            *conflict_dialog = None;
        }
        *abort_merge_dialog = None;
        *commit_confirmation = None;
        *revert_merge_dialog = None;
        *rename_dialog = None;
        *line_endings = None;
        *clean_working_tree = None;
        *garbage_collection = None;
        *case_change = None;
        *diff_discard = None;
        *reveal_commit = None;
        *graph_drop = None;
        *blame = None;
        *investigate = None;
        *review_board = None;
        *standard_window = None;
        if review
            .as_ref()
            .is_some_and(|form| form.host == super::review::ReviewDialogHost::ReviewBoard)
        {
            *review = None;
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
    pub(crate) window_sizes: crate::window_size::WindowSizes,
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
            window_sizes: crate::window_size::WindowSizes::new(),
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
    pub(super) tag_suggestion_worker:
        Option<TaskHandle<super::tag_suggestion::TagSuggestionMessage>>,
    pub(super) tag_suggestion_operation: Option<ActiveOperation>,
    pub(super) external_reader: Option<TaskHandle<WorkerResult>>,
    pub(super) external_merge_watchers: Vec<(String, TaskHandle<()>)>,
    pub(super) index_repaint: Option<eframe::egui::Context>,
    pub(super) diff_worker: Option<TaskHandle<WorkerResult>>,
    pub(super) update_check_worker: Option<TaskHandle<super::updates::CheckMessage>>,
    pub(super) update_download_worker: Option<TaskHandle<super::updates::DownloadMessage>>,
    pub(super) available_update: Option<crate::updates::ReleaseInfo>,
    pub(super) auto_update_checked: bool,
    pub(super) diff_refresh_pending: bool,
    pub(super) explicit_diff_pending: bool,
    pub(super) explicit_diff_read: bool,
    pub(super) restoring_repository: bool,
}
