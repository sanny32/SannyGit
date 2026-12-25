use std::collections::BTreeMap;

use super::tasks::TaskHandle;
use super::SannyGitApp;
use crate::{
    git,
    theme::{InterfaceStyle, ThemeChoice},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsPage {
    General,
    Appearance,
    DateTime,
    Logging,
    Git,
    Remote,
    Hosting,
    Proxy,
    ExternalTools,
    Llm,
    Timeouts,
    CommitMessages,
    CommitContext,
    AiUsage,
    KeyboardShortcuts,
}

#[derive(Clone, Default)]
pub struct HostingServerTokenDraft {
    pub input: String,
    pub dirty: bool,
    pub clear: bool,
}

#[derive(Clone)]
pub struct HostingServerDialog {
    pub editing_index: Option<usize>,
    pub server: crate::hosting::HostingServer,
    pub has_saved_token: bool,
    pub token: HostingServerTokenDraft,
}

#[derive(Clone, Default)]
pub struct LlmSettings {
    pub config: crate::llm::Config,
    pub api_key_dirty: bool,
    pub secret_error: Option<String>,
}

impl LlmSettings {
    pub fn save_secret(
        &self,
        previous: &crate::llm::Config,
        repository: Option<&str>,
    ) -> Result<(), String> {
        if self.secret_changed(previous) {
            crate::llm::save_api_key(&self.config, repository)?;
        }
        Ok(())
    }

    pub(crate) fn secret_changed(&self, previous: &crate::llm::Config) -> bool {
        let config = &self.config;
        // An unloaded key is empty in the draft. Preserve it when only the
        // model, endpoint or other preferences change; never read it to save.
        self.api_key_dirty
            || (!config.store_api_key && previous.store_api_key)
            || (!config.api_key.is_empty()
                && (config.store_api_key != previous.store_api_key
                    || config.endpoint != previous.endpoint
                    || config.model != previous.model))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AiConnectionStatus {
    Unknown,
    Checking,
    SignedOut,
    ChangingSession { sign_in: bool },
    Connected,
    Failed,
}

#[derive(Clone)]
pub(super) struct GlobalAiConnectionSnapshot {
    pub(super) chatgpt_subscription: bool,
    pub(super) subscription_provider: crate::llm::SubscriptionProvider,
    pub(super) subscription_models:
        std::collections::BTreeMap<String, crate::llm::SubscriptionModelSettings>,
}

impl From<&crate::llm::Config> for GlobalAiConnectionSnapshot {
    fn from(config: &crate::llm::Config) -> Self {
        Self {
            chatgpt_subscription: config.chatgpt_subscription,
            subscription_provider: config.subscription_provider,
            subscription_models: config.subscription_models.clone(),
        }
    }
}

pub struct SettingsWindow {
    pub open: bool,
    pub(super) global_ai_connection_snapshot: Option<GlobalAiConnectionSnapshot>,
    pub initial_position_set: bool,
    pub initial_position: Option<eframe::egui::Pos2>,
    pub initial_size: Option<eframe::egui::Vec2>,
    pub needs_reveal: bool,
    pub page: SettingsPage,
    pub theme: ThemeChoice,
    pub preferences: crate::preferences::Preferences,
    pub interface_style: InterfaceStyle,
    pub auto_fetch: bool,
    pub skip_push_confirmation: bool,
    pub restore_all_confirmations: bool,
    pub clear_token_usage: bool,
    pub llm: LlmSettings,
    pub llm_repositories: BTreeMap<String, LlmSettings>,
    pub llm_instructions: BTreeMap<String, String>,
    pub llm_repository: Option<String>,
    pub chatgpt_status: AiConnectionStatus,
    pub(super) chatgpt_status_reader: Option<TaskHandle<Result<bool, String>>>,
    pub copilot_status: AiConnectionStatus,
    pub(super) copilot_status_reader: Option<TaskHandle<Result<bool, String>>>,
    pub copilot_device_prompt: Option<crate::llm::copilot::DevicePrompt>,
    pub(super) copilot_device_prompt_rx:
        Option<std::sync::mpsc::Receiver<crate::llm::copilot::DevicePrompt>>,
    pub(super) copilot_sign_in_cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub copilot_sign_in_canceling: bool,
    pub copilot_code_copied: bool,
    pub chatgpt_models: Vec<crate::llm::chatgpt::Model>,
    pub(super) chatgpt_models_reader:
        Option<TaskHandle<Result<Vec<crate::llm::chatgpt::Model>, String>>>,
    pub chatgpt_models_attempted: bool,
    pub shortcut_filter: String,
    pub shortcut_selected: Option<String>,
    pub shortcut_assign_text: String,
    pub shortcut_pending: Option<eframe::egui::KeyboardShortcut>,
    pub shortcut_conflict: Option<ShortcutConflict>,
    pub hosting_selected: Option<usize>,
    pub hosting_dialog: Option<HostingServerDialog>,
    pub hosting_tokens: BTreeMap<String, HostingServerTokenDraft>,
    pub hosting_testing_id: Option<String>,
    pub hosting_test_ok: Option<(String, String)>,
    pub(super) hosting_test_reader: Option<TaskHandle<(String, Result<String, String>)>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShortcutConflict {
    pub command_id: String,
    pub shortcut: eframe::egui::KeyboardShortcut,
    pub others: Vec<String>,
}

impl SettingsWindow {
    pub(super) fn new(theme: ThemeChoice) -> Self {
        Self {
            open: false,
            global_ai_connection_snapshot: None,
            initial_position_set: false,
            initial_position: None,
            initial_size: None,
            needs_reveal: false,
            page: SettingsPage::Appearance,
            theme,
            preferences: crate::preferences::Preferences {
                follow_system_theme: false,
                ..Default::default()
            },
            interface_style: InterfaceStyle::default(),
            auto_fetch: true,
            skip_push_confirmation: false,
            restore_all_confirmations: false,
            clear_token_usage: false,
            llm: LlmSettings::default(),
            llm_repositories: BTreeMap::new(),
            llm_instructions: BTreeMap::new(),
            llm_repository: None,
            chatgpt_status: AiConnectionStatus::Unknown,
            chatgpt_status_reader: None,
            copilot_status: AiConnectionStatus::Unknown,
            copilot_status_reader: None,
            copilot_device_prompt: None,
            copilot_device_prompt_rx: None,
            copilot_sign_in_cancel: None,
            copilot_sign_in_canceling: false,
            copilot_code_copied: false,
            chatgpt_models: Vec::new(),
            chatgpt_models_reader: None,
            chatgpt_models_attempted: false,
            shortcut_filter: String::new(),
            shortcut_selected: None,
            shortcut_assign_text: String::new(),
            shortcut_pending: None,
            shortcut_conflict: None,
            hosting_selected: None,
            hosting_dialog: None,
            hosting_tokens: BTreeMap::new(),
            hosting_testing_id: None,
            hosting_test_ok: None,
            hosting_test_reader: None,
        }
    }
}

impl SannyGitApp {
    pub fn open_settings(&mut self) {
        if self
            .settings
            .settings_window
            .chatgpt_models_reader
            .is_none()
        {
            self.settings.settings_window.chatgpt_models_attempted = false;
        }
        self.load_settings_draft();
        self.settings.settings_window.llm_repository = None;
        self.settings.settings_window.initial_position_set = false;
        self.settings.settings_window.initial_position = None;
        self.settings.settings_window.initial_size = None;
        self.settings.settings_window.needs_reveal = true;
        self.settings.settings_window.open = true;
    }

    fn load_settings_draft(&mut self) {
        self.settings.settings_window.shortcut_filter.clear();
        self.settings.settings_window.shortcut_selected = None;
        self.settings.settings_window.shortcut_assign_text.clear();
        self.settings.settings_window.shortcut_pending = None;
        self.settings.settings_window.shortcut_conflict = None;
        self.settings.settings_window.hosting_selected =
            (!self.settings.preferences.hosting_servers.is_empty()).then_some(0);
        self.settings.settings_window.hosting_dialog = None;
        self.settings.settings_window.hosting_tokens.clear();
        self.settings.settings_window.hosting_testing_id = None;
        self.settings.settings_window.hosting_test_ok = None;
        self.settings.settings_window.hosting_test_reader = None;
        self.settings.settings_window.preferences = self.settings.preferences.clone();
        if self
            .settings
            .settings_window
            .preferences
            .git_executable
            .is_empty()
        {
            if let Some(path) = git::find_executable() {
                self.settings.settings_window.preferences.git_executable =
                    path.to_string_lossy().into_owned();
            }
        }
        self.settings.settings_window.interface_style = self.settings.interface_style;
        self.settings.settings_window.theme = self.settings.theme;
        self.settings.settings_window.auto_fetch = self.tracking.auto_fetch;
        self.settings.settings_window.skip_push_confirmation = self.settings.skip_push_confirmation;
        self.settings.settings_window.restore_all_confirmations = false;
        self.settings.settings_window.clear_token_usage = false;
        self.settings.settings_window.llm = LlmSettings {
            config: self.settings.llm_config.clone(),
            ..Default::default()
        };
        self.settings.settings_window.llm_repositories = self
            .settings
            .repository_llm_configs
            .iter()
            .map(|(path, config)| {
                (
                    path.clone(),
                    LlmSettings {
                        config: config.clone(),
                        ..Default::default()
                    },
                )
            })
            .collect();
        self.settings.settings_window.llm_instructions =
            self.settings.repository_llm_instructions.clone();
        // The prompt tab tracks overrides by their dedicated map entry; mirror
        // per-repository configs saved before the instructions were split out.
        for (path, config) in &self.settings.repository_llm_configs {
            if config.instructions != self.settings.llm_config.instructions {
                self.settings
                    .settings_window
                    .llm_instructions
                    .entry(path.clone())
                    .or_insert_with(|| config.instructions.clone());
            }
        }
        self.settings.settings_window.global_ai_connection_snapshot =
            Some((&self.settings.llm_config).into());
    }

    pub(crate) fn strip_repository_connection_mode(
        config: &mut crate::llm::Config,
        global: &crate::llm::Config,
    ) {
        config.chatgpt_subscription = false;
        if !global.chatgpt_subscription {
            config.subscription_models.clear();
        }
    }

    pub(crate) fn repository_model_matches_global(
        repo: &crate::llm::Config,
        global: &crate::llm::Config,
    ) -> bool {
        let mut repo = repo.clone();
        Self::strip_repository_connection_mode(&mut repo, global);
        let models = if global.chatgpt_subscription {
            repo.subscription_models == global.subscription_models
        } else {
            repo.endpoint == global.endpoint
                && repo.model == global.model
                && repo.store_api_key == global.store_api_key
        };
        models
            && repo.connect_timeout() == global.connect_timeout()
            && repo.response_timeout() == global.response_timeout()
            && repo.commit_context_matches(global)
    }

    pub(crate) fn sync_global_ai_connection_from_draft(&mut self) {
        let draft = &self.settings.settings_window.llm.config;
        self.settings.llm_config.chatgpt_subscription = draft.chatgpt_subscription;
        self.settings.llm_config.subscription_provider = draft.subscription_provider;
        if draft.chatgpt_subscription {
            self.settings
                .llm_config
                .subscription_models
                .clone_from(&draft.subscription_models);
        }
        for config in self.settings.repository_llm_configs.values_mut() {
            Self::strip_repository_connection_mode(config, &self.settings.llm_config);
        }
    }

    pub(crate) fn revert_global_ai_connection(&mut self) {
        let Some(snapshot) = self
            .settings
            .settings_window
            .global_ai_connection_snapshot
            .clone()
        else {
            return;
        };
        self.settings.llm_config.chatgpt_subscription = snapshot.chatgpt_subscription;
        self.settings.llm_config.subscription_provider = snapshot.subscription_provider;
        self.settings.llm_config.subscription_models = snapshot.subscription_models;
        for config in self.settings.repository_llm_configs.values_mut() {
            Self::strip_repository_connection_mode(config, &self.settings.llm_config);
        }
    }

    pub(crate) fn discard_unsaved_global_ai_connection(&mut self) {
        self.revert_global_ai_connection();
        self.settings.settings_window.global_ai_connection_snapshot = None;
    }

    pub(crate) fn commit_global_ai_connection_session(&mut self) {
        self.settings.settings_window.global_ai_connection_snapshot = None;
    }

    /// Subscription mode captured when settings opened. While this is set, the
    /// live config may already follow the dialog draft.
    pub(crate) fn applied_ai_connection(&self) -> Option<(bool, crate::llm::SubscriptionProvider)> {
        self.settings
            .settings_window
            .global_ai_connection_snapshot
            .as_ref()
            .map(|snapshot| {
                (
                    snapshot.chatgpt_subscription,
                    snapshot.subscription_provider,
                )
            })
    }

    pub fn open_repository_llm_settings(&mut self) {
        let Some(path) = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .map(|repository| repository.path.clone())
        else {
            return;
        };
        self.open_settings();
        self.settings.settings_window.page = SettingsPage::Llm;
        self.settings.settings_window.llm_repository = Some(path);
    }

    pub(crate) fn start_hosting_connection_test(
        &mut self,
        ctx: &eframe::egui::Context,
        server: crate::hosting::HostingServer,
        draft: Option<HostingServerTokenDraft>,
    ) {
        let window = &mut self.settings.settings_window;
        if window.hosting_test_reader.is_some() {
            return;
        }
        if let Err(error) = server.normalized_base_url() {
            self.workspace.error = Some(error);
            return;
        }
        let server_id = server.id.clone();
        window.hosting_testing_id = Some(server_id.clone());
        window.hosting_test_ok = None;
        match TaskHandle::spawn(
            "sannygit-hosting-test",
            Some(ctx.clone()),
            None,
            move |_| {
                let token = match draft {
                    Some(d) if d.dirty => {
                        if d.clear {
                            None
                        } else {
                            let trimmed = d.input.trim();
                            (!trimmed.is_empty()).then(|| trimmed.to_owned())
                        }
                    }
                    _ => match crate::hosting::load_server_token(&server.id) {
                        Ok(tok) => tok,
                        Err(err) => return (server_id, Err(err)),
                    },
                };
                let result = crate::hosting::test_connection(&server, token.as_deref());
                (server_id, result)
            },
        ) {
            Ok(handle) => {
                self.settings.settings_window.hosting_test_reader = Some(handle);
            }
            Err(error) => {
                self.settings.settings_window.hosting_testing_id = None;
                self.workspace.error = Some(error.to_string());
            }
        }
    }

    pub(super) fn poll_hosting_connection_test(&mut self) {
        let Some(res) = TaskHandle::poll(&mut self.settings.settings_window.hosting_test_reader)
        else {
            return;
        };
        self.settings.settings_window.hosting_testing_id = None;
        match res {
            Ok((server_id, Ok(user))) => {
                self.settings.settings_window.hosting_test_ok = Some((server_id, user));
            }
            Ok((_, Err(error))) => {
                let message = if error.starts_with("hosting.") || error.starts_with("review.") {
                    crate::i18n::tr_key(&error)
                } else {
                    error
                };
                self.workspace.error = Some(message);
            }
            Err(error) => {
                self.workspace.error = Some(error);
            }
        }
    }
}
