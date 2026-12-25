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
                    .detail(&error),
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

    pub fn change_copilot_connection(&mut self, ctx: &eframe::egui::Context, sign_in: bool) {
        if !sign_in {
            self.start_ai_connection(
                ctx,
                crate::llm::SubscriptionProvider::Copilot,
                false,
                crate::llm::copilot::sign_out,
            );
            return;
        }
        let (prompt_tx, prompt_rx) = std::sync::mpsc::channel();
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        let prompt_ctx = ctx.clone();
        let job = move || {
            crate::llm::copilot::sign_in(
                move |prompt| {
                    let _ = prompt_tx.send(prompt);
                    prompt_ctx.request_repaint();
                },
                worker_cancel,
            )
        };
        if self.start_ai_connection(ctx, crate::llm::SubscriptionProvider::Copilot, true, job) {
            let window = &mut self.settings.settings_window;
            window.copilot_device_prompt = None;
            window.copilot_device_prompt_rx = Some(prompt_rx);
            window.copilot_sign_in_cancel = Some(cancel);
            window.copilot_sign_in_canceling = false;
            window.copilot_code_copied = false;
        }
    }

    pub fn cancel_copilot_sign_in(&mut self) {
        let window = &mut self.settings.settings_window;
        if let Some(cancel) = window.copilot_sign_in_cancel.take() {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        window.copilot_device_prompt = None;
        window.copilot_device_prompt_rx = None;
        window.copilot_sign_in_canceling = true;
        window.copilot_code_copied = false;
    }

    pub fn poll_copilot_device_prompt(&mut self) {
        let window = &mut self.settings.settings_window;
        let Some(rx) = window.copilot_device_prompt_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(prompt) => {
                window.copilot_device_prompt = Some(prompt);
                window.copilot_device_prompt_rx = None;
                window.copilot_code_copied = false;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                window.copilot_device_prompt_rx = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
    }

    pub(in crate::app) fn apply_copilot_connection_result(
        &mut self,
        sign_in: bool,
        result: Result<String, String>,
    ) {
        let window = &mut self.settings.settings_window;
        window.copilot_device_prompt = None;
        window.copilot_device_prompt_rx = None;
        window.copilot_sign_in_cancel = None;
        window.copilot_sign_in_canceling = false;
        window.copilot_code_copied = false;
        match result {
            Ok(status) => {
                window.copilot_status = if sign_in {
                    AiConnectionStatus::Connected
                } else {
                    AiConnectionStatus::SignedOut
                };
                self.workspace.status = status;
            }
            Err(error) if sign_in && error == crate::llm::copilot::SIGN_IN_CANCELED => {
                window.copilot_status = AiConnectionStatus::SignedOut;
                self.workspace.status = error;
            }
            Err(error) => {
                window.copilot_status = AiConnectionStatus::Unknown;
                self.workspace.error = Some(error);
                self.workspace.status = "GitHub Copilot connection failed".into();
            }
        }
    }
}
