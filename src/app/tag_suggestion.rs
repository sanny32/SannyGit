use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

use super::{state::ActiveOperation, SannyGitApp};
use crate::logging;

pub(in crate::app) struct TagSuggestionMessage {
    result: Result<crate::llm::TagSuggestion, String>,
    config: crate::llm::Config,
    repository: Option<String>,
    repository_path: String,
    epoch: u64,
}

impl SannyGitApp {
    pub fn suggest_tag_blocker(&self) -> Option<&'static str> {
        if self.branches.suggesting_tag {
            return None;
        }
        if self.busy() {
            Some("Wait for the current operation to finish")
        } else if !self.repository_open() {
            Some("Open a repository first")
        } else if !self.view_is_current() || !self.branches.current {
            Some("Refresh the repository before suggesting a tag")
        } else if !self.branches.branch_head_exists && self.branches.tag_from_commit.is_none() {
            Some("Create the first commit before suggesting a tag")
        } else if self
            .branches
            .tag_from_commit
            .as_deref()
            .is_some_and(|id| !crate::branches::is_commit_id(id))
        {
            Some("Refresh history to load the full commit id")
        } else {
            None
        }
    }

    pub fn suggest_tag(&mut self) {
        if self.suggest_tag_blocker().is_some() || !self.branches.tag_dialog_open {
            return;
        }
        let repository =
            &self.repository_list.repositories[self.repository_list.selected_repository];
        let root = PathBuf::from(&repository.path);
        let path = repository.path.clone();
        let repository_scope = self
            .settings
            .repository_llm_configs
            .contains_key(&path)
            .then_some(path.clone());
        let mut config = self.effective_generation_config(&path);
        if let Err(error) = (!config.chatgpt_subscription)
            .then(|| crate::llm::request_endpoint(&config))
            .transpose()
        {
            self.workspace.error = Some(error);
            return;
        }
        let target = self.branches.tag_from_commit.clone();
        let epoch = self.branches.tag_suggestion_epoch;
        self.workspace.error = None;
        self.workspace.status = "Suggesting a tag…".into();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        let operation = self.active_or_new_operation_context();
        logging::emit(
            logging::Event::new(
                logging::Level::Info,
                logging::Category::Llm,
                "llm.tag_suggest_started",
            )
            .context(&operation)
            .field("provider", provider_tag(&config)),
        );
        let spawn_result = {
            let _scope = logging::enter_operation(operation.clone());
            self.spawn_reader_with_cancel(
                self.tasks.index_repaint.clone(),
                Some(cancel),
                move |git| {
                    let result = if worker_cancel.load(Ordering::Relaxed) {
                        Err("Tag suggestion cancelled".into())
                    } else {
                        crate::llm::load_api_key_if_needed(&mut config, repository_scope.as_deref())
                            .and_then(|()| {
                                let source = crate::branches::load_tag_suggestion_source(
                                    git,
                                    &root,
                                    target.as_deref(),
                                )?;
                                let language =
                                    config.selected_commit_message_language().label().to_owned();
                                let prompt = crate::llm::tag_suggestion_prompt(&source, &language);
                                if worker_cancel.load(Ordering::Relaxed) {
                                    return Err("Tag suggestion cancelled".into());
                                }
                                crate::llm::suggest_tag(&config, &prompt, &worker_cancel)
                            })
                    };
                    TagSuggestionMessage {
                        result,
                        config,
                        repository: repository_scope,
                        repository_path: path,
                        epoch,
                    }
                },
            )
        };
        match spawn_result {
            Ok(receiver) => {
                self.tasks.tag_suggestion_worker = Some(receiver);
                self.tasks.tag_suggestion_operation = Some(ActiveOperation {
                    context: operation,
                    started: std::time::Instant::now(),
                });
                self.branches.suggesting_tag = true;
            }
            Err(error) => {
                logging::emit(
                    logging::Event::new(
                        logging::Level::Error,
                        logging::Category::Llm,
                        "llm.tag_suggest_finished",
                    )
                    .context(&operation)
                    .outcome(logging::Outcome::StartFailed)
                    .detail(&error),
                );
                self.workspace.error = Some(error);
                self.workspace.status = "Could not suggest a tag".into();
            }
        }
    }

    pub fn cancel_tag_suggestion(&mut self) {
        let Some(worker) = self.tasks.tag_suggestion_worker.take() else {
            self.branches.suggesting_tag = false;
            return;
        };
        worker.cancel();
        self.branches.suggesting_tag = false;
        self.branches.tag_suggestion_epoch = self.branches.tag_suggestion_epoch.wrapping_add(1);
        let active = self.tasks.tag_suggestion_operation.take();
        let duration_ms = active.as_ref().map(|op| op.started.elapsed().as_millis());
        let _scope = active.map(|op| logging::enter_operation(op.context));
        logging::emit(self.timed_event(
            logging::Level::Info,
            logging::Category::Llm,
            "llm.tag_suggest_finished",
            logging::Outcome::Cancelled,
            duration_ms,
        ));
        self.workspace.status = "Tag suggestion cancelled".into();
    }

    pub(in crate::app) fn poll_tag_suggestion(&mut self) {
        let Some(result) = Self::poll_reader(&mut self.tasks.tag_suggestion_worker) else {
            return;
        };
        self.branches.suggesting_tag = false;
        let active = self.tasks.tag_suggestion_operation.take();
        let duration_ms = active.as_ref().map(|op| op.started.elapsed().as_millis());
        let _scope = active.map(|op| logging::enter_operation(op.context));
        let message = match result {
            Ok(message) => message,
            Err(error) => {
                logging::emit(
                    self.timed_event(
                        logging::Level::Error,
                        logging::Category::Llm,
                        "llm.tag_suggest_finished",
                        logging::Outcome::WorkerError,
                        duration_ms,
                    )
                    .detail(&error),
                );
                self.workspace.error = Some(error);
                self.workspace.status = "Could not suggest a tag".into();
                return;
            }
        };
        self.cache_unlocked_llm_key(&message.config, message.repository.as_deref());
        let current =
            message.epoch == self.branches.tag_suggestion_epoch && self.branches.tag_dialog_open;
        match message.result {
            Ok(suggestion) => {
                let mut event = self.timed_event(
                    logging::Level::Info,
                    logging::Category::Llm,
                    "llm.tag_suggest_finished",
                    logging::Outcome::Ok,
                    duration_ms,
                );
                if let Some(usage) = suggestion.usage {
                    event = event.field("tokens", usage.total);
                }
                logging::emit(event);
                if let Some(usage) = suggestion.usage {
                    self.record_llm_usage_totals(
                        usage,
                        &message.config,
                        suggestion.model.as_deref(),
                        Some(message.repository_path.as_str()),
                    );
                }
                if current {
                    self.branches.new_tag_name = suggestion.name;
                    self.branches.new_tag_message = suggestion.message;
                    self.workspace.status = "Tag name and message suggested".into();
                } else if self.workspace.status == "Suggesting a tag…" {
                    self.workspace.status = "Ready".into();
                }
            }
            Err(error) => {
                logging::emit(
                    self.timed_event(
                        logging::Level::Error,
                        logging::Category::Llm,
                        "llm.tag_suggest_finished",
                        logging::Outcome::Err,
                        duration_ms,
                    )
                    .detail(error.lines().next().unwrap_or(&error)),
                );
                if current || self.workspace.status == "Suggesting a tag…" {
                    self.workspace.error = Some(error);
                    self.workspace.status = "Could not suggest a tag".into();
                }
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
mod tests {
    use super::*;
    use crate::theme::ThemeChoice;
    use std::sync::mpsc;

    fn suggestion(name: &str, message: &str) -> crate::llm::TagSuggestion {
        crate::llm::TagSuggestion {
            name: name.into(),
            message: message.into(),
            usage: None,
            model: None,
        }
    }

    fn message(
        epoch: u64,
        result: Result<crate::llm::TagSuggestion, String>,
    ) -> TagSuggestionMessage {
        TagSuggestionMessage {
            result,
            config: crate::llm::Config::default(),
            repository: None,
            repository_path: "D:/repo".into(),
            epoch,
        }
    }

    #[test]
    fn suggestion_fills_the_open_dialog_and_ignores_a_closed_one() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.branches.tag_dialog_open = true;
        app.branches.suggesting_tag = true;
        app.branches.tag_suggestion_epoch = 3;
        let (sender, receiver) = mpsc::channel();
        app.tasks.tag_suggestion_worker = Some(receiver.into());
        sender
            .send(message(3, Ok(suggestion("2026.12.15", "Зимний выпуск"))))
            .unwrap();
        app.poll_tag_suggestion();
        assert_eq!(app.branches.new_tag_name, "2026.12.15");
        assert_eq!(app.branches.new_tag_message, "Зимний выпуск");
        assert!(!app.branches.suggesting_tag);
        assert_eq!(app.workspace.status, "Tag name and message suggested");

        app.branches.tag_dialog_open = false;
        app.branches.suggesting_tag = true;
        app.branches.new_tag_name.clear();
        app.branches.new_tag_message.clear();
        app.workspace.status = "Suggesting a tag…".into();
        let (sender, receiver) = mpsc::channel();
        app.tasks.tag_suggestion_worker = Some(receiver.into());
        sender
            .send(message(3, Ok(suggestion("ignored", "ignored"))))
            .unwrap();
        app.poll_tag_suggestion();
        assert!(app.branches.new_tag_name.is_empty());
        assert!(app.branches.new_tag_message.is_empty());
        assert_eq!(app.workspace.status, "Ready");
    }

    #[test]
    fn cancelling_discards_a_late_suggestion() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.branches.tag_dialog_open = true;
        app.branches.suggesting_tag = true;
        app.branches.new_tag_name = "kept".into();
        let (sender, receiver) = mpsc::channel();
        app.tasks.tag_suggestion_worker = Some(receiver.into());
        app.cancel_tag_suggestion();
        assert!(!app.branches.suggesting_tag);
        assert!(!app.busy());
        assert_eq!(app.workspace.status, "Tag suggestion cancelled");
        assert_eq!(app.branches.new_tag_name, "kept");
        assert!(sender
            .send(message(0, Ok(suggestion("late", "late"))))
            .is_err());

        // Cover provider_tag variants, suggest_tag_blocker branches, error/usage polling, and invalid endpoint.
        let mut cfg = crate::llm::Config {
            chatgpt_subscription: true,
            subscription_provider: crate::llm::SubscriptionProvider::ChatGpt,
            ..Default::default()
        };
        assert_eq!(provider_tag(&cfg), "chatgpt_subscription");
        cfg.subscription_provider = crate::llm::SubscriptionProvider::Copilot;
        assert_eq!(provider_tag(&cfg), "copilot_subscription");
        cfg.chatgpt_subscription = false;
        cfg.endpoint = "http://127.0.0.1:11434/v1".into();
        assert_eq!(provider_tag(&cfg), "local");
        cfg.endpoint = "https://api.openai.com/v1".into();
        assert_eq!(provider_tag(&cfg), "openai_compatible");

        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        assert_eq!(app.suggest_tag_blocker(), Some("Open a repository first"));
        app.repository_list.repositories = vec![crate::models::Repository {
            name: "demo".into(),
            path: "D:/repo".into(),
        }];
        app.repository_list.selected_repository = 0;
        assert_eq!(
            app.suggest_tag_blocker(),
            Some("Refresh the repository before suggesting a tag")
        );
        app.set_view_current(true);
        app.branches.current = true;
        assert_eq!(
            app.suggest_tag_blocker(),
            Some("Create the first commit before suggesting a tag")
        );
        app.branches.branch_head_exists = true;
        app.branches.tag_from_commit = Some("not-a-commit".into());
        assert_eq!(
            app.suggest_tag_blocker(),
            Some("Refresh history to load the full commit id")
        );
        app.branches.tag_from_commit = None;
        assert_eq!(app.suggest_tag_blocker(), None);

        // Invalid endpoint reports error without spawning worker.
        app.branches.tag_dialog_open = true;
        app.settings.llm_config.chatgpt_subscription = false;
        app.settings.llm_config.endpoint = "not a url".into();
        app.suggest_tag();
        assert!(app.workspace.error.is_some());

        // Error result & disconnected worker handling in poll_tag_suggestion.
        app.workspace.error = None;
        app.branches.suggesting_tag = true;
        let (sender, receiver) = mpsc::channel();
        app.tasks.tag_suggestion_worker = Some(receiver.into());
        sender.send(message(0, Err("llm failed".into()))).unwrap();
        app.poll_tag_suggestion();
        assert_eq!(app.workspace.error.as_deref(), Some("llm failed"));

        app.workspace.error = None;
        app.branches.suggesting_tag = true;
        let (sender, receiver) = mpsc::channel::<TagSuggestionMessage>();
        app.tasks.tag_suggestion_worker = Some(receiver.into());
        drop(sender);
        app.poll_tag_suggestion();
        assert!(app.workspace.error.is_some());

        // Suggestion with usage totals records usage.
        app.workspace.error = None;
        app.branches.suggesting_tag = true;
        let (sender, receiver) = mpsc::channel();
        app.tasks.tag_suggestion_worker = Some(receiver.into());
        let mut s = suggestion("v2.0.0", "Release 2.0");
        s.usage = Some(crate::llm::TokenUsage {
            input: 10,
            output: 5,
            total: 15,
        });
        s.model = Some("gpt-5".into());
        sender.send(message(0, Ok(s))).unwrap();
        app.poll_tag_suggestion();
        assert_eq!(app.branches.new_tag_name, "v2.0.0");
    }
}
