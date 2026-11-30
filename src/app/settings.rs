//! Apply settings and credential changes independently of rendering.
use super::{SannyGitApp, SettingsPage};
use crate::logging::{self, Level};

#[derive(Debug)]
pub(crate) enum SettingsError {
    Credential(String),
    Logging(String),
}

impl SannyGitApp {
    pub(crate) fn apply_settings(&mut self) -> Result<(), SettingsError> {
        if let Some(path) = &self.settings_window.llm_repository {
            self.settings_window
                .llm
                .save_secret(&self.llm_config, None)
                .map_err(SettingsError::Credential)?;
            self.llm_config = self.settings_window.llm.config.clone();
            for config in self.repository_llm_configs.values_mut() {
                SannyGitApp::strip_repository_connection_mode(config, &self.llm_config);
            }
            let global = &self.llm_config;
            if let Some(draft) = self.settings_window.llm_repositories.get(path) {
                let previous = self.repository_llm_configs.get(path).unwrap_or(global);
                let mut config = draft.config.clone();
                SannyGitApp::strip_repository_connection_mode(&mut config, global);
                let store_override = !SannyGitApp::repository_model_matches_global(&config, global)
                    || draft.secret_changed(previous);
                if store_override {
                    draft
                        .save_secret(previous, Some(path))
                        .map_err(SettingsError::Credential)?;
                    self.repository_llm_configs.insert(path.clone(), config);
                } else {
                    self.repository_llm_configs.remove(path);
                }
            } else {
                self.repository_llm_configs.remove(path);
            }
            let global_instructions = &self.settings_window.llm.config.instructions;
            match self.settings_window.llm_instructions.get(path) {
                Some(instructions) if instructions != global_instructions => {
                    self.repository_llm_instructions
                        .insert(path.clone(), instructions.clone());
                }
                _ => {
                    self.repository_llm_instructions.remove(path);
                }
            }
        } else {
            self.settings_window
                .llm
                .save_secret(&self.llm_config, None)
                .map_err(SettingsError::Credential)?;
            let log_level = self.settings_window.preferences.log_level;
            if log_level != self.preferences.log_level {
                logging::configure(log_level).map_err(SettingsError::Logging)?;
                logging::record(
                    Level::Info,
                    format_args!("Log level set to {}", log_level.label()),
                );
            }
            self.theme = self.settings_window.theme;
            if self.settings_window.restore_all_confirmations {
                self.settings_window.skip_push_confirmation = false;
                self.settings_window.preferences.skip_sync_confirmation = false;
            }
            self.preferences = self.settings_window.preferences.clone();
            crate::i18n::activate(self.preferences.language);
            self.interface_style = self.settings_window.interface_style;
            self.skip_push_confirmation = self.settings_window.skip_push_confirmation;
            self.tracking
                .set_auto_fetch(self.settings_window.auto_fetch);
            self.llm_config = self.settings_window.llm.config.clone();
            for config in self.repository_llm_configs.values_mut() {
                SannyGitApp::strip_repository_connection_mode(config, &self.llm_config);
            }
        }
        Ok(())
    }

    pub(crate) fn report_settings_error(&mut self, error: SettingsError) {
        let error = match error {
            SettingsError::Credential(error) => error,
            SettingsError::Logging(error) => {
                self.settings_window.page = SettingsPage::Logging;
                self.error = Some(error);
                return;
            }
        };
        self.settings_window.page = SettingsPage::Llm;
        let draft = match self.settings_window.llm_repository.as_deref() {
            Some(path) => self.settings_window.llm_repositories.get_mut(path),
            None => Some(&mut self.settings_window.llm),
        };
        if let Some(draft) = draft {
            draft.secret_error = Some(error);
        }
    }
}
