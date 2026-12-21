mod bisect;
pub(crate) mod blame;
mod branches;
mod case_change;
mod clean_working_tree;
pub(crate) mod clipboard;
pub(crate) mod clone_wizard;
mod commit;
pub(crate) mod commit_actions;
mod commit_ops;
mod commit_preview;
mod compare;
pub mod conflict;
pub mod diff_actions;
pub mod discard;
mod edit_author;
mod edit_message;
mod errors;
pub(crate) mod file_selection;
mod frame;
mod garbage_collection;
mod history;
mod inactive_tracking;
pub(crate) mod index_editor;
mod index_flags;
pub(crate) mod interactive_rebase;
pub(crate) mod investigate;
mod line_endings;
mod llm_actions;
mod llm_models;
#[cfg(windows)]
pub(crate) mod main_windows;
mod menu_actions;
pub mod merge;
mod notes;
mod operation;
mod push_up_to;
pub mod ref_management;
mod remotes;
pub(crate) use remotes::configured_remote_url;
mod repositories;
pub(crate) mod review;
pub(crate) mod review_board;
mod runtime;
mod sequencer;
pub(crate) mod settings;
mod settings_window;
mod snapshot;
pub(crate) mod standard_window;
pub mod stash;
mod state;
mod submodule_changes;
mod tag_actions;
mod tag_suggestion;
mod tasks;
pub(crate) mod tools;
mod tracking;
pub(crate) mod updates;
mod worker;
mod working_tree;

pub use branches::{RemoteCheckoutDialog, RenameBranchDialog, WorktreeCheckoutDialog};
pub use llm_models::ModelCatalog;
pub(crate) use llm_models::STORAGE_KEY as LLM_MODELS_STORAGE_KEY;
pub use remotes::RemoteDialog;
pub use repositories::{
    Dialog as RepositoryDialog, GitFlowDialogKind, Job as RepositoryJob, LfsDialogKind,
    LfsTrackMode, RepositoryManager, SubmoduleForm, SubtreeDialogKind, SubtreeForm,
};
pub use settings_window::{
    AiConnectionStatus, LlmSettings, SettingsPage, SettingsWindow, ShortcutConflict,
};
pub(crate) use state::Action;

use worker::WorkerResult;

use crate::{
    git, logging,
    models::Repository,
    theme::{Palette, ThemeChoice},
};
#[cfg(test)]
use crate::{theme::InterfaceStyle, ui};
use std::path::PathBuf;
#[cfg(test)]
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};

pub(crate) type PersistedCommitDraft = commit::CommitDraft;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeFilter {
    All,
    Modified,
    Added,
    Deleted,
    Conflicted,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum WelcomeAction {
    Add,
    Clone,
    Reopen,
}

pub struct SannyGitApp {
    #[cfg(windows)]
    window_requests: Vec<Option<String>>,
    pub manager: RepositoryManager,
    pub tracking: tracking::Monitor,
    pub inactive_tracking: inactive_tracking::InactiveMonitor,
    #[cfg(target_os = "macos")]
    native_menu: Option<crate::native_menu::NativeMenu>,
    pub branches: ref_management::BranchState,
    pub(crate) workspace: state::WorkspaceState,
    pub(crate) dialogs: state::DialogsState,
    pub(crate) settings: state::SettingsState,
    pub(crate) repository_list: state::RepositoryListState,
    /// Commit-message generation stays on [`TasksState::generation_worker`] so
    /// it does not take the mutation worker or cancel diff and history reads.
    tasks: state::TasksState,
}

pub(crate) fn clipboard_message(message: String) -> String {
    #[cfg(windows)]
    {
        message.replace("\r\n", "\n").replace('\n', "\r\n")
    }
    #[cfg(not(windows))]
    {
        message
    }
}

pub(crate) fn copy_to_clipboard(ctx: &eframe::egui::Context, message: String) {
    let message = clipboard_message(message);
    if !message.is_empty() {
        ctx.copy_text(message);
    }
}

impl SannyGitApp {
    pub fn new(creation_context: &eframe::CreationContext<'_>) -> Self {
        crate::theme::typography::read_system_typography(&creation_context.egui_ctx);
        egui_extras::install_image_loaders(&creation_context.egui_ctx);
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        crate::native_window::install_system_theme(&creation_context.egui_ctx);
        let system_theme = if creation_context.egui_ctx.global_style().visuals.dark_mode {
            ThemeChoice::Dark
        } else {
            ThemeChoice::Light
        };
        let (saved, persistence_error) = match crate::persistence::load(creation_context.storage) {
            Ok(saved) => (saved, None),
            Err(error) => (crate::persistence::Loaded::default(), Some(error)),
        };
        let saved_theme = saved.saved_theme;
        let preferences = saved.preferences;
        crate::theme::install_fonts_for(&creation_context.egui_ctx, preferences.ui_font_family);
        let theme = if preferences.follow_system_theme {
            system_theme
        } else {
            saved_theme.unwrap_or(system_theme)
        };
        let interface_style = saved.interface_style;
        interface_style.apply(&creation_context.egui_ctx);
        crate::theme::typography::apply(&creation_context.egui_ctx, preferences.ui_font_size);
        theme.select(&creation_context.egui_ctx, preferences.follow_system_theme);

        let mut app = Self::with_theme(theme);
        app.tasks.index_repaint = Some(creation_context.egui_ctx.clone());
        app.settings.preferences = preferences;
        crate::i18n::activate(app.settings.preferences.language);
        if let Err(error) = logging::configure(app.settings.preferences.log_level) {
            app.workspace.error = Some(error);
        }
        if let Some(error) = persistence_error {
            app.settings.persistence_load_failed = true;
            logging::emit(
                logging::Event::new(
                    logging::Level::Error,
                    logging::Category::Persistence,
                    "persistence.load_failed",
                )
                .outcome(logging::Outcome::Err)
                .detail(&error),
            );
            app.workspace.error_dialogs.pending.push_back(format!(
                "{error}\nSettings will not be saved in this session to preserve the existing files. Repair the settings file and restart SannyGit."
            ));
        }
        logging::emit(
            logging::Event::new(logging::Level::Info, logging::Category::App, "app.started")
                .outcome(logging::Outcome::Ok)
                .field("version", crate::branding::APP_VERSION)
                .field("prefs_version", crate::preferences::SCHEMA_VERSION)
                .field("os", std::env::consts::OS)
                .field("arch", std::env::consts::ARCH)
                .field("lang", app.settings.preferences.language.locale())
                .field("theme", format!("{theme:?}"))
                .field("style", format!("{interface_style:?}"))
                .field("log_level", app.settings.preferences.log_level.tag())
                .field("auto_fetch", saved.auto_fetch)
                .field("repos", saved.repository_paths.len()),
        );
        app.dialogs.welcome_pending = app.settings.preferences.show_welcome;
        app.prefill_clone_parent();
        app.settings.interface_style = interface_style;
        app.settings.applied_interface_style = interface_style;
        app.settings.skip_push_confirmation = saved.skip_push_confirmation;
        app.branches.last_reset_strategy = saved.reset_strategy;
        app.tracking.auto_fetch = saved.auto_fetch;
        app.settings.llm_config = saved.llm_config;
        app.settings.repository_llm_configs = saved.repository_llm_configs;
        app.settings.repository_llm_instructions = saved.repository_llm_instructions;
        app.settings.llm_models = saved.llm_models;
        app.settings.llm_usage = saved.llm_usage;
        app.workspace.commit.commit_drafts = saved.commit_drafts;
        app.settings.window_sizes = saved.window_sizes;
        app.refresh_llm_models(&creation_context.egui_ctx);
        #[cfg(target_os = "macos")]
        {
            app.native_menu = crate::native_menu::NativeMenu::new(
                &creation_context.egui_ctx,
                app.settings.preferences.language,
            );
        }
        if !saved.repository_paths.is_empty() {
            app.repository_list.repositories = saved
                .repository_paths
                .into_iter()
                .map(|path| Repository {
                    name: PathBuf::from(&path)
                        .file_name()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.clone()),
                    path,
                })
                .collect();
        }
        if saved.repository_preferences != crate::repository::BookmarkPreferences::default() {
            app.manager.preferences = saved.repository_preferences;
            app.apply_bookmark_names();
            app.restore_repository_icons();
            app.restore_repository_branches();
        }
        if let Some(path) = std::env::var_os("SANNYGIT_OPEN_REPOSITORY") {
            app.open_repository(PathBuf::from(path).to_string_lossy().into_owned());
        } else if let Some(path) = saved.active_repository {
            app.restore_active_repository(path);
        }
        app
    }

    fn remember_commit_draft(&mut self) {
        if let Some(repo) = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
        {
            self.workspace.commit.remember(&repo.path);
        }
    }

    fn load_commit_draft(&mut self) {
        let path = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .map(|repo| repo.path.as_str());
        self.workspace.commit.load(path);
    }

    fn restore_active_repository(&mut self, path: String) {
        if self
            .repository_list
            .repositories
            .iter()
            .any(|repository| crate::repository::same_path(&repository.path, &path))
        {
            self.open_repository_with_origin(path, true);
        }
    }

    pub(crate) fn with_theme(theme: ThemeChoice) -> Self {
        let app = Self {
            #[cfg(windows)]
            window_requests: Vec::new(),
            manager: RepositoryManager::default(),
            tracking: tracking::Monitor::default(),
            inactive_tracking: inactive_tracking::InactiveMonitor::default(),
            #[cfg(target_os = "macos")]
            native_menu: None,
            branches: Default::default(),
            workspace: state::WorkspaceState::new(),
            dialogs: state::DialogsState::new(),
            settings: state::SettingsState::new(theme),
            repository_list: state::RepositoryListState::new(),
            tasks: state::TasksState::default(),
        };
        crate::i18n::activate(app.settings.preferences.language);
        app
    }

    pub fn selected_diff(&self) -> Option<&crate::models::DiffPreview> {
        (self.workspace.loaded_diff == Some(self.workspace.selection.active))
            .then_some(self.workspace.diff_preview.as_ref())
            .flatten()
    }

    #[cfg(test)]
    pub(crate) fn show_diff_preview_for_test(&mut self, preview: crate::models::DiffPreview) {
        self.workspace.loaded_diff = Some(self.workspace.selection.active);
        self.workspace.diff_preview = Some(preview);
    }

    pub(crate) fn view_is_current(&self) -> bool {
        self.workspace.view_readiness.is_current()
    }

    pub(crate) fn set_view_current(&mut self, current: bool) {
        self.workspace.view_readiness = state::ViewReadiness::from_current(current);
    }

    pub(crate) fn readiness(&self) -> state::Readiness {
        let generating = self.workspace.commit.generating_message
            || self.tasks.conflict_ai_worker.is_some()
            || self.branches.suggesting_tag;
        let worker = self.tasks.worker.is_some()
            || self
                .workspace
                .submodule_action
                .as_ref()
                .is_some_and(|session| session.app.busy());
        if self.view_is_current() {
            state::Readiness::Current { generating, worker }
        } else {
            state::Readiness::Stale { generating, worker }
        }
    }

    pub(crate) fn repository_open(&self) -> bool {
        self.repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .is_some()
    }

    /// One place for the combinations of freshness, the mutation worker and generation.
    pub(crate) fn allows(&self, action: Action) -> bool {
        let readiness = self.readiness();
        let open = self.repository_open();
        let idle = !readiness.is_busy();
        let read = !readiness.blocks_reads();
        let current = readiness.is_current();
        let refs = self.branches.current;
        match action {
            Action::Idle => idle,
            Action::MutateCurrent => idle && current,
            Action::MutateOpen => idle && current && open,
            Action::RefsCurrent => idle && current && refs,
            Action::RefsReady => idle && current && refs && open,
            Action::ViewsReady => read && current && refs && open,
            Action::Refresh => read && open,
        }
    }

    pub fn busy(&self) -> bool {
        self.readiness().is_busy()
    }

    /// A mutation owns the main worker. Commit-message generation does not
    /// block actions that only read files, diffs, or history.
    pub fn blocks_reads(&self) -> bool {
        self.readiness().blocks_reads()
    }

    /// A modal dialog owns interaction with the main window. Secondary windows
    /// like commit details and Conflict Solver remain independent. Configure
    /// opened from the Pull Requests window blocks that window only.
    pub fn modal_dialog_open(&self) -> bool {
        self.workspace
            .submodule_action
            .as_ref()
            .is_some_and(|session| session.has_ui())
            || self.settings.settings_window.open
            || self.dialogs.welcome_open
            || self.review_dialog_blocks_main()
            || self.dialogs.about_dialog
            || self.dialogs.update_dialog.is_some()
            || self.dialogs.tool_output.is_some()
            || (!self.workspace.background_progress_only && self.operation_dialog_open())
            || self.workspace.error.is_some()
            || !self.workspace.error_dialogs.pending.is_empty()
    }

    fn operation_dialog_open(&self) -> bool {
        self.repository_list.open_dialog
            || self.manager.dialog.is_some()
            || self.dialogs.has_operation_dialog(
                self.dialogs.network_dialog.is_some() && !self.remote_confirmation_hidden(),
                self.dialogs
                    .conflict_dialog
                    .as_ref()
                    .is_some_and(|dialog| dialog.action != crate::conflict::Action::Edit),
                self.edit_message_dialog_open() || self.edit_author_dialog_open(),
            )
            || self.branches.has_open_dialog()
    }

    pub(super) fn tracking_blocked_by_dialog(&self) -> bool {
        self.repository_list.open_dialog
            || self.dialogs.welcome_open
            || self.review_dialog_blocks_main()
            || self.manager.dialog.is_some()
            || self.dialogs.has_operation_dialog(
                self.dialogs.network_dialog.is_some(),
                self.dialogs.conflict_dialog.is_some(),
                self.edit_message_dialog_open() || self.edit_author_dialog_open(),
            )
            || self.branches.has_open_dialog()
    }

    pub(crate) fn open_add_repository_dialog(&mut self) {
        self.repository_list.add_group = None;
        self.repository_list.open_dialog = true;
    }

    pub fn open_repository(&mut self, path: String) {
        self.open_repository_with_origin(path, false);
    }

    fn open_repository_with_origin(&mut self, path: String, automatic: bool) {
        if self.busy() {
            if !self
                .current_repo_path()
                .is_some_and(|current| crate::repository::same_path(current, &path))
            {
                self.run_repository_job(RepositoryJob::NewRepositoryWindow(path));
            }
            return;
        }
        let launch = self.mark_operation("Loading repository…", false);
        let started = self.start_worker(move |git| {
            WorkerResult::Repository(git::load(git, &PathBuf::from(path)))
        });
        if automatic {
            self.tasks.restoring_repository = started;
            if !started {
                // The worker launcher already logged the spawn failure.
                self.workspace.error = None;
                self.workspace.status = "Could not load repository; previous view retained".into();
            }
        }
        self.finish_operation_launch(launch, started);
    }

    pub fn trust_repository(&mut self, directory: String) {
        if self.busy() {
            return;
        }
        self.dismiss_error();
        let launch = self.mark_operation("Trusting repository…", false);
        let started = self.start_worker(move |git| {
            let result = crate::repository::add_safe_directory(git, &directory)
                .and_then(|()| git::load(git, &PathBuf::from(&directory)));
            WorkerResult::Repository(result)
        });
        self.finish_operation_launch(launch, started);
    }

    fn finish_startup(&mut self) {
        if self.dialogs.welcome_pending && !self.busy() && self.workspace.error.is_none() {
            self.dialogs.welcome_open = self.settings.preferences.show_welcome
                && self
                    .repository_list
                    .repositories
                    .get(self.repository_list.selected_repository)
                    .is_none();
            self.dialogs.welcome_pending = false;
        }
    }

    pub fn palette(&self) -> Palette {
        self.settings.interface_style.palette(self.settings.theme)
    }
}

#[cfg(test)]
mod tests;
