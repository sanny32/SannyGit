mod results;

use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

use super::{AiConnectionStatus, SannyGitApp, WorkerResult};
use crate::git;

impl SannyGitApp {
    pub(super) fn refresh_llm_models(&mut self, context: &eframe::egui::Context) {
        // Cloud endpoints usually require authentication. Keep their cached
        // models until a key is available, without reading the OS key store.
        if !self.settings.llm_config.chatgpt_subscription
            && (self.settings.llm_config.is_local()
                || !self.settings.llm_config.api_key.trim().is_empty())
        {
            self.settings
                .llm_models
                .load_at_startup(&self.settings.llm_config, None, context);
        }
        for (path, config) in &self.settings.repository_llm_configs {
            if !config.chatgpt_subscription
                && (config.is_local() || !config.api_key.trim().is_empty())
            {
                self.settings
                    .llm_models
                    .load_at_startup(config, Some(path), context);
            }
        }
    }

    pub fn generate_commit_message_blocker(&self) -> Option<&'static str> {
        if self.busy() {
            Some("Wait for the current operation to finish")
        } else if self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .is_none()
        {
            Some("Open a repository first")
        } else if !self.view_is_current() {
            Some("Refresh the repository before generating a message")
        } else if self.workspace.commit.amend && self.workspace.commit.amend_head.is_none() {
            Some("Load the last commit before generating a message")
        } else if self.workspace.commit.contents == git::CommitContents::Staged
            && !self.workspace.changes.iter().any(|c| c.staged)
        {
            Some("There are no staged changes to describe")
        } else if self.workspace.changes.is_empty() {
            Some("There are no changes to describe")
        } else {
            None
        }
    }

    pub fn effective_llm_config(&self, path: &str) -> &crate::llm::Config {
        self.settings
            .repository_llm_configs
            .get(path)
            .unwrap_or(&self.settings.llm_config)
    }

    pub fn effective_generation_config(&self, path: &str) -> crate::llm::Config {
        let mut config = self.effective_llm_config(path).clone();
        if let Some(instructions) = self.settings.repository_llm_instructions.get(path) {
            config.instructions.clone_from(instructions);
        }
        config.chatgpt_subscription = self.settings.llm_config.chatgpt_subscription;
        config.subscription_provider = self.settings.llm_config.subscription_provider;
        if config.chatgpt_subscription {
            if config.subscription_models.is_empty() {
                config
                    .subscription_models
                    .clone_from(&self.settings.llm_config.subscription_models);
            }
        } else {
            config.subscription_models.clear();
        }
        config
    }

    pub fn generate_commit_message(&mut self) {
        if self.generate_commit_message_blocker().is_some() {
            return;
        }
        let root = PathBuf::from(
            &self.repository_list.repositories[self.repository_list.selected_repository].path,
        );
        let path = self.repository_list.repositories[self.repository_list.selected_repository]
            .path
            .clone();
        let repository_scope = self
            .settings
            .repository_llm_configs
            .contains_key(&path)
            .then_some(path.clone());
        let mut config = self.effective_generation_config(&path);
        let endpoint = (!config.chatgpt_subscription)
            .then(|| crate::llm::request_endpoint(&config))
            .transpose();
        if let Err(error) = endpoint {
            self.workspace.error = Some(error);
            return;
        }
        let panel_contents = self.workspace.commit.contents;
        let contents = config.generation_scope.resolve(panel_contents);
        let head = self
            .workspace
            .commit
            .amend_head
            .clone()
            .filter(|_| self.workspace.commit.amend);
        let patch_options = git::CommitPatchOptions::from(&config);
        let include_branch = config.include_branch_in_prompt;
        self.workspace.error = None;
        self.workspace.status = "Generating commit message…".into();
        let cancel = Arc::new(AtomicBool::new(false));
        self.workspace.commit.generation_cancel = Some(cancel.clone());
        let operation = self.active_or_new_operation_context();
        let provider = if config.chatgpt_subscription {
            match config.subscription_provider {
                crate::llm::SubscriptionProvider::ChatGpt => "chatgpt_subscription",
                crate::llm::SubscriptionProvider::Copilot => "copilot_subscription",
            }
        } else if config.is_local() {
            "local"
        } else {
            "openai_compatible"
        };
        crate::logging::emit(
            crate::logging::Event::new(
                crate::logging::Level::Info,
                crate::logging::Category::Llm,
                "llm.generate_started",
            )
            .context(&operation)
            .field("provider", provider),
        );
        let spawn_result = {
            let _scope = crate::logging::enter_operation(operation.clone());
            self.spawn_reader_with_cancel(
                None,
                self.workspace.commit.generation_cancel.clone(),
                move |git| {
                    let branch = if include_branch {
                        git::run(git, &root, &["branch", "--show-current"])
                            .ok()
                            .and_then(|bytes| git::text(bytes).ok())
                            .map(|name| name.trim().to_owned())
                            .filter(|name| !name.is_empty())
                    } else {
                        None
                    };
                    let branch = branch.as_deref();
                    let result =
                        git::commit_patch(git, &root, contents, head.as_deref(), patch_options)
                            .and_then(git::limit_diff)
                            .and_then(|patch| {
                                if patch.trim().is_empty() {
                                    return Err("The commit diff is empty".into());
                                }
                                if cancel.load(Ordering::Relaxed) {
                                    return Err("Commit message generation cancelled".into());
                                }
                                crate::llm::load_api_key_if_needed(
                                    &mut config,
                                    repository_scope.as_deref(),
                                )?;
                                config.validate()?;
                                crate::llm::generate(&config, &patch, branch, &cancel)
                            });
                    WorkerResult::CommitMessage {
                        result,
                        config,
                        repository: repository_scope,
                        repository_path: Some(path),
                    }
                },
            )
        };
        match spawn_result {
            Ok(receiver) => {
                self.tasks.generation_worker = Some(receiver);
                self.tasks.generation_operation = Some(super::state::ActiveOperation {
                    context: operation,
                    started: std::time::Instant::now(),
                });
                self.workspace.commit.generating_message = true;
            }
            Err(error) => {
                crate::logging::emit(
                    crate::logging::Event::new(
                        crate::logging::Level::Error,
                        crate::logging::Category::Llm,
                        "llm.generate_finished",
                    )
                    .context(&operation)
                    .outcome(crate::logging::Outcome::StartFailed)
                    .detail(&error),
                );
                self.workspace.commit.generation_cancel = None;
                self.workspace.error = Some(error);
                self.workspace.status = "Could not generate commit message".into();
            }
        }
    }

    pub(crate) fn session_generation_tokens(&self) -> u64 {
        self.settings.llm_session_usage.total.total
    }

    pub(crate) fn record_llm_token_usage(
        &mut self,
        usage: crate::llm::TokenUsage,
        config: &crate::llm::Config,
        reported_model: Option<&str>,
        repository_path: Option<&str>,
    ) {
        self.workspace.commit.last_generation_tokens = Some(usage);
        self.record_llm_usage_totals(usage, config, reported_model, repository_path);
    }

    pub(super) fn record_llm_usage_totals(
        &mut self,
        usage: crate::llm::TokenUsage,
        config: &crate::llm::Config,
        reported_model: Option<&str>,
        repository_path: Option<&str>,
    ) {
        let provider = crate::llm::provider_usage_key(config);
        let model = crate::llm::model_usage_key(config, reported_model);
        self.settings
            .llm_session_usage
            .record(usage, &model, repository_path);
        self.settings
            .llm_usage
            .record(usage, &provider, &model, repository_path);
    }

    pub(super) fn cache_unlocked_llm_key(
        &mut self,
        config: &crate::llm::Config,
        repository: Option<&str>,
    ) {
        let current = match repository {
            Some(path) => self.settings.repository_llm_configs.get_mut(path),
            None => Some(&mut self.settings.llm_config),
        };
        if let Some(current) = current {
            // Keep an unlocked key for this session, including after network
            // errors. Never overwrite a newer key or a different endpoint.
            if current.endpoint == config.endpoint
                && current.store_api_key
                && current.api_key.is_empty()
                && !config.api_key.is_empty()
            {
                current.api_key = config.api_key.clone();
                if current.model.trim().is_empty() {
                    current.model = config.model.clone();
                }
            }
        }
    }

    pub(crate) fn clear_all_token_usage(&mut self) {
        self.workspace.commit.last_generation_tokens = None;
        if let Some(dialog) = &mut self.dialogs.conflict_dialog {
            dialog.last_ai_tokens = None;
        }
        self.settings.llm_session_usage.clear();
        self.settings.llm_usage.clear();
    }

    pub(crate) fn clear_repository_token_usage(&mut self, path: &str) {
        if let Some(dialog) = &mut self.dialogs.conflict_dialog {
            if crate::repository::same_path(&dialog.root.to_string_lossy(), path) {
                dialog.last_ai_tokens = None;
            }
        }
        self.settings.llm_session_usage.clear_repository(path);
        self.settings.llm_usage.clear_repository(path);
    }

    pub fn change_copilot_connection(&mut self, ctx: &eframe::egui::Context, sign_in: bool) {
        let job = if sign_in {
            crate::llm::copilot::sign_in
        } else {
            crate::llm::copilot::sign_out
        };
        self.start_ai_connection(ctx, crate::llm::SubscriptionProvider::Copilot, sign_in, job);
    }

    pub fn change_chatgpt_connection(&mut self, ctx: &eframe::egui::Context, sign_in: bool) {
        let job = if sign_in {
            crate::llm::chatgpt::sign_in
        } else {
            crate::llm::chatgpt::sign_out
        };
        self.start_ai_connection(ctx, crate::llm::SubscriptionProvider::ChatGpt, sign_in, job);
    }

    pub(super) fn start_ai_connection(
        &mut self,
        ctx: &eframe::egui::Context,
        provider: crate::llm::SubscriptionProvider,
        sign_in: bool,
        job: impl FnOnce() -> Result<String, String> + Send + 'static,
    ) {
        use crate::llm::SubscriptionProvider::{ChatGpt, Copilot};

        if self.busy() {
            return;
        }
        let ctx = ctx.clone();
        if self.start_worker(move |_| {
            let result = job();
            ctx.request_repaint();
            match provider {
                ChatGpt => WorkerResult::AiConnection { sign_in, result },
                Copilot => WorkerResult::CopilotConnection { sign_in, result },
            }
        }) {
            let window = &mut self.settings.settings_window;
            let changing = AiConnectionStatus::ChangingSession { sign_in };
            match provider {
                ChatGpt => {
                    window.chatgpt_status_reader = None;
                    window.chatgpt_models_reader = None;
                    window.chatgpt_models_attempted = false;
                    window.chatgpt_status = changing;
                }
                Copilot => {
                    window.copilot_status_reader = None;
                    window.copilot_status = changing;
                }
            }
            self.workspace.status = match (provider, sign_in) {
                (ChatGpt, true) => "Complete ChatGPT sign-in in your browser",
                (ChatGpt, false) => "Disconnecting ChatGPT…",
                (Copilot, true) => "Complete GitHub Copilot sign-in in your browser",
                (Copilot, false) => "Disconnecting GitHub Copilot…",
            }
            .into();
        }
    }

    /// Start one background session check when the saved subscription mode has
    /// not been confirmed yet. Later frames only collect that result.
    pub(super) fn refresh_visible_subscription_session(&mut self, ctx: &eframe::egui::Context) {
        if !self.settings.llm_config.chatgpt_subscription {
            return;
        }
        self.update_ai_connection_status(ctx, self.settings.llm_config.subscription_provider);
    }

    pub fn update_ai_connection_status(
        &mut self,
        ctx: &eframe::egui::Context,
        provider: crate::llm::SubscriptionProvider,
    ) {
        use crate::llm::SubscriptionProvider::{ChatGpt, Copilot};
        let check: fn() -> Result<bool, String> = match provider {
            ChatGpt => crate::llm::chatgpt::has_saved_session,
            Copilot => crate::llm::copilot::has_saved_session,
        };
        let started = matches!(
            match provider {
                ChatGpt => self.settings.settings_window.chatgpt_status,
                Copilot => self.settings.settings_window.copilot_status,
            },
            AiConnectionStatus::Unknown
        )
        .then(|| self.spawn_reader(Some(ctx.clone()), move |_| check()));
        let window = &mut self.settings.settings_window;
        let (status, reader) = match provider {
            ChatGpt => (
                &mut window.chatgpt_status,
                &mut window.chatgpt_status_reader,
            ),
            Copilot => (
                &mut window.copilot_status,
                &mut window.copilot_status_reader,
            ),
        };
        let result = match started {
            Some(Ok(started)) => {
                *reader = Some(started);
                *status = AiConnectionStatus::Checking;
                return;
            }
            Some(Err(error)) => Err(error),
            None if *status == AiConnectionStatus::Checking => {
                let Some(reader) = reader else {
                    return;
                };
                match reader.poll_next() {
                    Some(Ok(result)) => result,
                    None => return,
                    Some(Err(())) => Err("Could not check the saved AI provider session".into()),
                }
            }
            None => return,
        };
        *reader = None;
        *status = match result {
            Ok(true) => AiConnectionStatus::Connected,
            Ok(false) => AiConnectionStatus::SignedOut,
            Err(error) => {
                self.workspace.error = Some(error);
                AiConnectionStatus::Failed
            }
        };
    }

    pub fn update_chatgpt_models(&mut self, ctx: &eframe::egui::Context) {
        self.update_ai_connection_status(ctx, crate::llm::SubscriptionProvider::ChatGpt);
        if self.settings.settings_window.chatgpt_status != AiConnectionStatus::Connected {
            return;
        }
        if let Some(reader) = &self.settings.settings_window.chatgpt_models_reader {
            let result = match reader.poll_next() {
                Some(Ok(result)) => result,
                None => return,
                Some(Err(())) => Err("Could not load ChatGPT models".into()),
            };
            self.settings.settings_window.chatgpt_models_reader = None;
            match result {
                Ok(models) => self.settings.settings_window.chatgpt_models = models,
                Err(error) => self.workspace.error = Some(error),
            }
        } else if !self.settings.settings_window.chatgpt_models_attempted {
            let Some(token) = crate::llm::chatgpt::cached_access_token() else {
                return;
            };
            self.settings.settings_window.chatgpt_models_attempted = true;
            match self.spawn_reader(Some(ctx.clone()), move |_| {
                crate::llm::chatgpt::list_models(&token)
            }) {
                Ok(reader) => self.settings.settings_window.chatgpt_models_reader = Some(reader),
                Err(error) => self.workspace.error = Some(error),
            }
        }
    }

    pub fn cancel_commit_message_generation(&mut self) {
        if !self.workspace.commit.generating_message {
            return;
        }
        if let Some(cancel) = self.workspace.commit.generation_cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        // Discard the receiver as well: a completed or late response from this
        // generation must never overwrite the draft or a subsequent operation.
        self.tasks.generation_worker = None;
        self.workspace.commit.generating_message = false;
        self.workspace.status = "Commit message generation cancelled".into();
    }
}

#[cfg(test)]
mod tests;
