use std::{
    ops::Range,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

use crate::{
    app::{state::ActiveOperation, AiConnectionStatus, SannyGitApp},
    conflict::Action,
    logging,
};

pub(in crate::app) struct AiSolveMessage {
    result: Result<crate::llm::ConflictSolveResult, String>,
    config: crate::llm::Config,
    repository: Option<String>,
    repository_path: String,
    root: PathBuf,
    path: String,
}

impl SannyGitApp {
    pub fn conflict_ai_solver_blocker(&self) -> Option<&'static str> {
        if self.busy() {
            return Some("Wait for the current operation to finish");
        }
        let Some(dialog) = &self.dialogs.conflict_dialog else {
            return Some("Open Conflict Solver first.");
        };
        if dialog.action != Action::Edit {
            return Some("Open Conflict Solver first.");
        }
        let Some(repository) = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
        else {
            return Some("Open a repository first");
        };
        if !dialog
            .root
            .to_str()
            .is_some_and(|root| crate::repository::same_path(root, &repository.path))
        {
            return Some("Switch back to this file's repository to use AI Solver.");
        }
        let Some(review) = &dialog.review else {
            return Some("Loading conflict...");
        };
        if review.text.is_none() {
            return Some("AI Solver is available only for editable text conflicts.");
        }
        if dialog.show_base {
            return Some("Return from Base Changes before running AI Solver.");
        }
        if !dialog.has_resolvable_conflict() {
            return Some("No unresolved conflicts remain.");
        }
        self.conflict_ai_provider_blocker(&repository.path)
    }

    fn conflict_ai_provider_blocker(&self, repository_path: &str) -> Option<&'static str> {
        let mut config = self.effective_generation_config(repository_path);
        if let Some((subscription, provider)) = self.applied_ai_connection() {
            config.chatgpt_subscription = subscription;
            config.subscription_provider = provider;
        }
        if config.chatgpt_subscription {
            let status = match config.subscription_provider {
                crate::llm::SubscriptionProvider::ChatGpt => {
                    self.settings.settings_window.chatgpt_status
                }
                crate::llm::SubscriptionProvider::Copilot => {
                    self.settings.settings_window.copilot_status
                }
            };
            match status {
                AiConnectionStatus::Connected => None,
                AiConnectionStatus::Unknown
                | AiConnectionStatus::Checking
                | AiConnectionStatus::ChangingSession { .. } => Some("Checking AI connection…"),
                AiConnectionStatus::SignedOut | AiConnectionStatus::Failed => {
                    Some("Configure an AI provider in Settings → AI.")
                }
            }
        } else if crate::llm::request_endpoint(&config).is_err()
            || config.model.trim().is_empty()
            || (!config.is_local()
                && !config.store_api_key
                && config.api_key.trim().is_empty()
                && std::env::var_os("SANNYGIT_LLM_API_KEY").is_none())
        {
            Some("Configure an AI provider in Settings → AI.")
        } else {
            None
        }
    }

    pub fn solve_conflict_with_ai(&mut self) {
        if self.conflict_ai_solver_blocker().is_some() {
            return;
        }
        let (repo_path, repository_scope, mut config) = {
            let Some(repository) = self
                .repository_list
                .repositories
                .get(self.repository_list.selected_repository)
            else {
                return;
            };
            let repo_path = repository.path.clone();
            let repository_scope = self
                .settings
                .repository_llm_configs
                .contains_key(&repo_path)
                .then_some(repo_path.clone());
            let config = self.effective_generation_config(&repo_path);
            (repo_path, repository_scope, config)
        };
        if !config.chatgpt_subscription {
            if let Err(error) = crate::llm::request_endpoint(&config) {
                self.workspace.error = Some(error);
                return;
            }
        }
        let (root, path, review, current_text, recovered_spans, allow_full_file) = {
            let Some(dialog) = &self.dialogs.conflict_dialog else {
                return;
            };
            let Some(review) = dialog.review.clone() else {
                return;
            };
            let current_text = if let Some(draft) = &dialog.draft {
                draft.clone()
            } else if let Some(comparison) = &dialog.comparison {
                comparison.result.clone()
            } else if let Some(text) = &review.text {
                text.clone()
            } else {
                return;
            };
            let recovered_spans: Vec<Option<Range<usize>>> = if dialog.draft.is_some() {
                dialog.draft_recovered_spans.clone()
            } else if review.has_recovered_conflicts() {
                dialog
                    .comparison
                    .as_ref()
                    .map(|comparison| {
                        comparison
                            .conflict_spans
                            .iter()
                            .cloned()
                            .map(Some)
                            .collect()
                    })
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            (
                dialog.root.clone(),
                dialog.path.clone(),
                review,
                current_text,
                recovered_spans,
                !dialog.dirty(),
            )
        };
        let branch = config
            .include_branch_in_prompt
            .then(|| self.branches.current_branch.trim().to_owned())
            .filter(|name| !name.is_empty() && !name.starts_with('('));
        let request = match crate::conflict::build_request(
            &path,
            &current_text,
            &review,
            &recovered_spans,
            allow_full_file,
            branch,
            config.max_patch_bytes(),
        ) {
            Ok(request) => request,
            Err(error) => {
                self.workspace.error = Some(error);
                return;
            }
        };

        let operation = self.active_or_new_operation_context();
        let provider = provider_tag(&config);
        logging::emit(
            logging::Event::new(
                logging::Level::Info,
                logging::Category::Llm,
                "llm.conflict_solve_started",
            )
            .context(&operation)
            .field("provider", provider)
            .field("mode", request.mode_tag())
            .field("blocks", request.block_count()),
        );
        self.workspace.error = None;
        self.workspace.status = "Resolving conflict with AI…".into();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        let worker_repo_path = repo_path.clone();
        let worker_root = root.clone();
        let worker_path = path.clone();
        let spawn_result = {
            let _scope = logging::enter_operation(operation.clone());
            self.spawn_reader_with_cancel(
                self.tasks.index_repaint.clone(),
                Some(cancel),
                move |_git| {
                    let result = if worker_cancel.load(Ordering::Relaxed) {
                        Err("AI conflict resolution cancelled".into())
                    } else {
                        crate::llm::load_api_key_if_needed(&mut config, repository_scope.as_deref())
                            .and_then(|()| {
                                crate::llm::solve_conflict(
                                    &config,
                                    &current_text,
                                    &request,
                                    &review,
                                    &worker_cancel,
                                )
                            })
                    };
                    AiSolveMessage {
                        result,
                        config,
                        repository: repository_scope,
                        repository_path: worker_repo_path,
                        root: worker_root,
                        path: worker_path,
                    }
                },
            )
        };
        match spawn_result {
            Ok(receiver) => {
                self.tasks.conflict_ai_worker = Some(receiver);
                self.tasks.conflict_ai_operation = Some(ActiveOperation {
                    context: operation,
                    started: std::time::Instant::now(),
                });
                if let Some(dialog) = &mut self.dialogs.conflict_dialog {
                    dialog.ai_solving = true;
                    dialog.ai_status = None;
                    dialog.last_ai_tokens = None;
                }
            }
            Err(error) => {
                logging::emit(
                    logging::Event::new(
                        logging::Level::Error,
                        logging::Category::Llm,
                        "llm.conflict_solve_finished",
                    )
                    .context(&operation)
                    .outcome(logging::Outcome::StartFailed)
                    .detail(&error),
                );
                self.workspace.error = Some(error);
                self.workspace.status = "Could not resolve conflict with AI".into();
            }
        }
    }

    pub fn cancel_conflict_ai_solver(&mut self) {
        let Some(worker) = self.tasks.conflict_ai_worker.take() else {
            return;
        };
        worker.cancel();
        let active = self.tasks.conflict_ai_operation.take();
        let duration_ms = active.as_ref().map(|op| op.started.elapsed().as_millis());
        let _scope = active.map(|op| logging::enter_operation(op.context));
        logging::emit(self.timed_event(
            logging::Level::Info,
            logging::Category::Llm,
            "llm.conflict_solve_finished",
            logging::Outcome::Cancelled,
            duration_ms,
        ));
        if let Some(dialog) = &mut self.dialogs.conflict_dialog {
            dialog.ai_solving = false;
            dialog.ai_status = None;
        }
        self.workspace.status = "AI conflict resolution cancelled".into();
    }

    pub(in crate::app) fn poll_conflict_ai(&mut self) {
        let Some(result) = Self::poll_reader(&mut self.tasks.conflict_ai_worker) else {
            return;
        };
        let active = self.tasks.conflict_ai_operation.take();
        let duration_ms = active.as_ref().map(|op| op.started.elapsed().as_millis());
        let _scope = active.map(|op| logging::enter_operation(op.context));
        if let Some(dialog) = &mut self.dialogs.conflict_dialog {
            dialog.ai_solving = false;
        }
        match result {
            Ok(message) => {
                self.cache_unlocked_llm_key(&message.config, message.repository.as_deref());
                match message.result {
                    Ok(solved) => {
                        let mut event = self.timed_event(
                            logging::Level::Info,
                            logging::Category::Llm,
                            "llm.conflict_solve_finished",
                            logging::Outcome::Ok,
                            duration_ms,
                        );
                        if let Some(usage) = solved.usage {
                            event = event.field("tokens", usage.total);
                        }
                        logging::emit(event);
                        if let Some(usage) = solved.usage {
                            self.record_llm_usage_totals(
                                usage,
                                &message.config,
                                solved.model.as_deref(),
                                Some(message.repository_path.as_str()),
                            );
                        }
                        if let Some(dialog) = &mut self.dialogs.conflict_dialog {
                            if dialog.root == message.root && dialog.path == message.path {
                                dialog.apply_ai_draft(solved.draft);
                                dialog.last_ai_tokens = solved.usage;
                            }
                        }
                        self.workspace.status = "Conflict draft proposed by AI".into();
                    }
                    Err(error) => {
                        logging::emit(
                            self.timed_event(
                                logging::Level::Error,
                                logging::Category::Llm,
                                "llm.conflict_solve_finished",
                                logging::Outcome::Err,
                                duration_ms,
                            )
                            .detail(error.lines().next().unwrap_or(&error)),
                        );
                        self.workspace.error = Some(error);
                        self.workspace.status = "Could not resolve conflict with AI".into();
                    }
                }
            }
            Err(error) => {
                logging::emit(
                    self.timed_event(
                        logging::Level::Error,
                        logging::Category::Llm,
                        "llm.conflict_solve_finished",
                        logging::Outcome::WorkerError,
                        duration_ms,
                    )
                    .detail(&error),
                );
                self.workspace.error = Some(error);
                self.workspace.status = "Could not resolve conflict with AI".into();
            }
        }
    }
}

fn provider_tag(config: &crate::llm::Config) -> &'static str {
    if config.chatgpt_subscription {
        match config.subscription_provider {
            crate::llm::SubscriptionProvider::ChatGpt => "chatgpt_subscription",
            crate::llm::SubscriptionProvider::Copilot => "copilot_subscription",
        }
    } else if config.is_local() {
        "local"
    } else {
        "openai_compatible"
    }
}

#[cfg(test)]
mod tests;
