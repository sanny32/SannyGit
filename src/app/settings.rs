//! Apply settings and credential changes independently of rendering.
use super::{SannyGitApp, SettingsPage};
use crate::logging::{self, Category, Event, Level, Outcome};

#[derive(Debug)]
pub(crate) enum SettingsError {
    Credential(String),
    Logging(String),
    Proxy(String),
    Hosting(String),
}

impl SannyGitApp {
    pub(crate) fn apply_settings(&mut self) -> Result<(), SettingsError> {
        let operation = self.active_or_new_operation_context();
        let _scope = logging::enter_operation(operation.clone());
        let scope_label = if self.settings.settings_window.llm_repository.is_some() {
            "repository"
        } else {
            "application"
        };
        if let Some(path) = &self.settings.settings_window.llm_repository {
            self.settings
                .settings_window
                .llm
                .save_secret(&self.settings.llm_config, None)
                .map_err(SettingsError::Credential)?;
            self.settings.llm_config = self.settings.settings_window.llm.config.clone();
            for config in self.settings.repository_llm_configs.values_mut() {
                SannyGitApp::strip_repository_connection_mode(config, &self.settings.llm_config);
            }
            let global = &self.settings.llm_config;
            if let Some(draft) = self.settings.settings_window.llm_repositories.get(path) {
                let previous = self
                    .settings
                    .repository_llm_configs
                    .get(path)
                    .unwrap_or(global);
                let mut config = draft.config.clone();
                SannyGitApp::strip_repository_connection_mode(&mut config, global);
                let store_override = !SannyGitApp::repository_model_matches_global(&config, global)
                    || draft.secret_changed(previous);
                if store_override {
                    draft
                        .save_secret(previous, Some(path))
                        .map_err(SettingsError::Credential)?;
                    self.settings
                        .repository_llm_configs
                        .insert(path.clone(), config);
                } else {
                    self.settings.repository_llm_configs.remove(path);
                }
            } else {
                self.settings.repository_llm_configs.remove(path);
            }
            let global_instructions = &self.settings.settings_window.llm.config.instructions;
            match self.settings.settings_window.llm_instructions.get(path) {
                Some(instructions) if instructions != global_instructions => {
                    self.settings
                        .repository_llm_instructions
                        .insert(path.clone(), instructions.clone());
                }
                _ => {
                    self.settings.repository_llm_instructions.remove(path);
                }
            }
            if self.settings.settings_window.clear_token_usage {
                let path = path.clone();
                self.clear_repository_token_usage(&path);
                self.settings.settings_window.clear_token_usage = false;
                logging::emit(
                    Event::new(Level::Info, Category::Ui, "settings.token_usage_cleared")
                        .context(&operation)
                        .outcome(Outcome::Ok)
                        .field("scope", "repository"),
                );
            }
        } else {
            self.settings
                .settings_window
                .preferences
                .proxy
                .validate()
                .map_err(SettingsError::Proxy)?;
            crate::hosting::validate_servers(
                &self.settings.settings_window.preferences.hosting_servers,
            )
            .map_err(SettingsError::Hosting)?;
            for server in &mut self.settings.settings_window.preferences.hosting_servers {
                server.name = server.name.trim().to_owned();
                server.username = server.username.trim().to_owned();
                if let Ok(normalized) = server.normalized_base_url() {
                    server.base_url = normalized;
                }
            }
            for server in &self.settings.settings_window.preferences.hosting_servers {
                if let Some(draft) = self.settings.settings_window.hosting_tokens.get(&server.id) {
                    if draft.dirty {
                        let token = (!draft.clear).then_some(draft.input.as_str());
                        crate::hosting::save_server_token(&server.id, token)
                            .map_err(|err| SettingsError::Hosting(crate::i18n::tr_key(&err)))?;
                    }
                }
            }
            for previous in &self.settings.preferences.hosting_servers {
                let still_present = self
                    .settings
                    .settings_window
                    .preferences
                    .hosting_servers
                    .iter()
                    .any(|server| server.id == previous.id);
                if !still_present {
                    let _ = crate::hosting::save_server_token(&previous.id, None);
                }
            }
            self.settings
                .settings_window
                .llm
                .save_secret(&self.settings.llm_config, None)
                .map_err(SettingsError::Credential)?;
            let log_level = self.settings.settings_window.preferences.log_level;
            if log_level != self.settings.preferences.log_level {
                logging::configure(log_level).map_err(SettingsError::Logging)?;
                logging::emit(
                    Event::new(Level::Info, Category::Ui, "settings.log_level")
                        .context(&operation)
                        .outcome(Outcome::Ok)
                        .field("level", log_level.tag()),
                );
            }
            self.settings.theme = self.settings.settings_window.theme;
            if self.settings.settings_window.restore_all_confirmations {
                self.settings.settings_window.skip_push_confirmation = false;
                self.settings
                    .settings_window
                    .preferences
                    .skip_sync_confirmation = false;
            }
            let clone_parent_directory = self.settings.preferences.clone_parent_directory.clone();
            let last_update_check_unix = self.settings.preferences.last_update_check_unix;
            let current_font_family = self.settings.preferences.ui_font_family;
            let previous_git = self.settings.preferences.git_executable.clone();
            let hosting_changed = self.settings.preferences.hosting_servers
                != self.settings.settings_window.preferences.hosting_servers;
            self.settings.preferences = self.settings.settings_window.preferences.clone();
            if hosting_changed {
                self.invalidate_all_repository_hosting();
            }
            if self.settings.preferences.git_executable != previous_git {
                self.recover_automatic_status();
            }
            self.settings.preferences.clone_parent_directory = clone_parent_directory;
            self.settings.preferences.last_update_check_unix = last_update_check_unix;
            let font_family = self.settings.preferences.ui_font_family;
            if let Some(context) = self
                .tasks
                .index_repaint
                .as_ref()
                .filter(|_| font_family != current_font_family)
            {
                crate::theme::install_fonts_for(context, font_family);
            }
            crate::i18n::activate(self.settings.preferences.language);
            self.settings.interface_style = self.settings.settings_window.interface_style;
            self.settings.skip_push_confirmation =
                self.settings.settings_window.skip_push_confirmation;
            self.tracking
                .set_auto_fetch(self.settings.settings_window.auto_fetch);
            self.inactive_tracking
                .set_auto_fetch(self.settings.preferences.auto_fetch_inactive_repositories);
            self.settings.llm_config = self.settings.settings_window.llm.config.clone();
            for config in self.settings.repository_llm_configs.values_mut() {
                SannyGitApp::strip_repository_connection_mode(config, &self.settings.llm_config);
            }
            if self.settings.settings_window.clear_token_usage {
                self.clear_all_token_usage();
                self.settings.settings_window.clear_token_usage = false;
                logging::emit(
                    Event::new(Level::Info, Category::Ui, "settings.token_usage_cleared")
                        .context(&operation)
                        .outcome(Outcome::Ok)
                        .field("scope", "application"),
                );
            }
        }
        logging::emit(
            Event::new(Level::Info, Category::Ui, "settings.applied")
                .context(&operation)
                .outcome(Outcome::Ok)
                .field("scope", scope_label),
        );
        Ok(())
    }

    pub(crate) fn report_settings_error(&mut self, error: SettingsError) {
        let (kind, error) = match error {
            SettingsError::Credential(error) => ("credential", error),
            SettingsError::Logging(error) => {
                logging::emit(
                    Event::new(Level::Error, Category::Ui, "settings.apply_failed")
                        .repo_opt(self.current_repo_path())
                        .branch_opt(self.current_branch_name())
                        .outcome(Outcome::Err)
                        .field("kind", "logging")
                        .detail(&error),
                );
                self.settings.settings_window.page = SettingsPage::Logging;
                self.workspace.error = Some(error);
                return;
            }
            SettingsError::Proxy(error) => {
                logging::emit(
                    Event::new(Level::Error, Category::Ui, "settings.apply_failed")
                        .repo_opt(self.current_repo_path())
                        .branch_opt(self.current_branch_name())
                        .outcome(Outcome::Err)
                        .field("kind", "proxy")
                        .detail(&error),
                );
                self.settings.settings_window.page = SettingsPage::Proxy;
                self.workspace.error = Some(error);
                return;
            }
            SettingsError::Hosting(error) => {
                logging::emit(
                    Event::new(Level::Error, Category::Ui, "settings.apply_failed")
                        .repo_opt(self.current_repo_path())
                        .branch_opt(self.current_branch_name())
                        .outcome(Outcome::Err)
                        .field("kind", "hosting")
                        .detail(&error),
                );
                self.settings.settings_window.page = SettingsPage::Hosting;
                self.workspace.error = Some(error);
                return;
            }
        };
        logging::emit(
            Event::new(Level::Error, Category::Ui, "settings.apply_failed")
                .repo_opt(self.current_repo_path())
                .branch_opt(self.current_branch_name())
                .outcome(Outcome::Err)
                .field("kind", kind)
                .detail(&error),
        );
        self.settings.settings_window.page = SettingsPage::Llm;
        let draft = match self.settings.settings_window.llm_repository.as_deref() {
            Some(path) => self.settings.settings_window.llm_repositories.get_mut(path),
            None => Some(&mut self.settings.settings_window.llm),
        };
        if let Some(draft) = draft {
            draft.secret_error = Some(error);
        }
    }

    pub fn open_log_file(&mut self, path: std::path::PathBuf) {
        let context = self.new_operation_context();
        let _scope = logging::enter_operation(context.clone());
        logging::emit(
            logging::Event::new(logging::Level::Info, logging::Category::Ui, "ui.action")
                .context(&context)
                .field("action", "settings.open_log_file"),
        );
        self.run_repository_job(crate::app::repositories::Job::OpenFile(path));
    }
}
