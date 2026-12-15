use super::super::{AiConnectionStatus, SannyGitApp};
use crate::logging;

impl SannyGitApp {
    pub(in crate::app) fn reset_ai_connection_sessions(&mut self) {
        if matches!(
            self.settings.settings_window.chatgpt_status,
            AiConnectionStatus::ChangingSession { .. }
        ) {
            self.settings.settings_window.chatgpt_status = AiConnectionStatus::Unknown;
        }
        if matches!(
            self.settings.settings_window.copilot_status,
            AiConnectionStatus::ChangingSession { .. }
        ) {
            self.settings.settings_window.copilot_status = AiConnectionStatus::Unknown;
        }
    }

    pub(in crate::app) fn apply_commit_message_result(
        &mut self,
        result: Result<crate::llm::GenerationResult, String>,
        config: crate::llm::Config,
        repository: Option<String>,
        repository_path: Option<String>,
        duration_ms: Option<u128>,
    ) {
        self.workspace.commit.generating_message = false;
        self.workspace.commit.generation_cancel = None;
        self.cache_unlocked_llm_key(&config, repository.as_deref());
        match result {
            Ok(generation) => {
                let mut event = self.timed_event(
                    logging::Level::Info,
                    logging::Category::Llm,
                    "llm.generate_finished",
                    logging::Outcome::Ok,
                    duration_ms,
                );
                if let Some(usage) = generation.usage {
                    event = event.field("tokens", usage.total);
                }
                logging::emit(event);
                if let Some(usage) = generation.usage {
                    let usage_repo = repository_path
                        .or(repository)
                        .or_else(|| self.current_repo_path().map(str::to_owned));
                    self.record_llm_token_usage(
                        usage,
                        &config,
                        generation.model.as_deref(),
                        usage_repo.as_deref(),
                    );
                }
                self.workspace.commit.message = generation.message;
                self.workspace.status = "Commit message generated".into();
            }
            Err(error) => {
                logging::emit(
                    self.timed_event(
                        logging::Level::Error,
                        logging::Category::Llm,
                        "llm.generate_finished",
                        logging::Outcome::Err,
                        duration_ms,
                    )
                    .detail(error.lines().next().unwrap_or(&error)),
                );
                self.workspace.error = Some(error);
                self.workspace.status = "Could not generate commit message".into();
            }
        }
    }

    pub(in crate::app) fn apply_ai_connection_result(
        &mut self,
        sign_in: bool,
        result: Result<String, String>,
    ) {
        match result {
            Ok(status) => {
                self.settings.settings_window.chatgpt_models.clear();
                self.settings.settings_window.chatgpt_status = if sign_in {
                    AiConnectionStatus::Connected
                } else {
                    AiConnectionStatus::SignedOut
                };
                self.workspace.status = status;
            }
            Err(error) => {
                self.settings.settings_window.chatgpt_status = AiConnectionStatus::Unknown;
                self.workspace.error = Some(error);
                self.workspace.status = "AI connection failed".into();
            }
        }
    }

    pub(in crate::app) fn apply_copilot_connection_result(
        &mut self,
        sign_in: bool,
        result: Result<String, String>,
    ) {
        match result {
            Ok(status) => {
                self.settings.settings_window.copilot_status = if sign_in {
                    AiConnectionStatus::Connected
                } else {
                    AiConnectionStatus::SignedOut
                };
                self.workspace.status = status;
            }
            Err(error) => {
                self.settings.settings_window.copilot_status = AiConnectionStatus::Unknown;
                self.workspace.error = Some(error);
                self.workspace.status = "GitHub Copilot connection failed".into();
            }
        }
    }
}
