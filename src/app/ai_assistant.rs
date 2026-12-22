//! Background AI assistant tasks: commit reword, commit/diff explanation, and stash description.
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    time::Instant,
};

use super::SannyGitApp;
use crate::{
    git::{self, GitContext},
    llm::{self, AssistantResult, TokenUsage},
    logging,
    models::DiffPreview,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AssistantKind {
    Reword,
    ExplainCommit,
    ExplainDiff,
    StashDescription,
}

pub(crate) struct ExplainDialog {
    pub title: String,
    pub subtitle: String,
    pub loading: bool,
    pub content: String,
    pub error: Option<String>,
    pub tokens: Option<TokenUsage>,
    pub viewport: eframe::egui::ViewportId,
}

struct AssistantMessage {
    generation: u64,
    kind: AssistantKind,
    result: Result<AssistantResult, String>,
    config: llm::Config,
    repository_scope: Option<String>,
    repository_path: String,
    duration_ms: u128,
}

#[derive(Default)]
pub(crate) struct AiAssistantState {
    generation: u64,
    active: Option<AssistantKind>,
    cancel: Option<Arc<AtomicBool>>,
    receiver: Option<mpsc::Receiver<AssistantMessage>>,
    pub explain_dialog: Option<ExplainDialog>,
}

impl AiAssistantState {
    pub(crate) fn is_running(&self, kind: AssistantKind) -> bool {
        self.active == Some(kind)
    }

    pub(crate) fn busy(&self) -> bool {
        self.active.is_some()
    }

    pub(crate) fn cancel(&mut self) {
        if let Some(flag) = self.cancel.take() {
            flag.store(true, Ordering::Release);
        }
        self.active = None;
        self.receiver = None;
        self.generation = self.generation.wrapping_add(1);
    }
}

impl SannyGitApp {
    pub(crate) fn ai_reword_blocker(&self) -> Option<&'static str> {
        let dialog = self.dialogs.edit_message.as_ref()?;
        if self.ai_assistant.busy() {
            return Some("Wait for the current AI request to finish");
        }
        if dialog.message.trim().is_empty() {
            return Some("Enter a commit message to reword");
        }
        let repo_path = self.current_repo_path()?;
        self.ai_provider_blocker(repo_path)
    }

    pub(crate) fn ai_explain_commit_blocker(&self, hash: &str) -> Option<&'static str> {
        if self.ai_assistant.busy() {
            return Some("Wait for the current AI request to finish");
        }
        if !git::is_object_id(hash) {
            return Some("Select a commit first");
        }
        let Some(repo_path) = self.current_repo_path() else {
            return Some("Open a repository first");
        };
        self.ai_provider_blocker(repo_path)
    }

    pub(crate) fn ai_explain_diff_blocker(&self) -> Option<&'static str> {
        if self.ai_assistant.busy() {
            return Some("Wait for the current AI request to finish");
        }
        let Some(repo_path) = self.current_repo_path() else {
            return Some("Open a repository first");
        };
        let Some(diff) = self.selected_diff() else {
            return Some("Select a file with a loaded diff first");
        };
        if diff.lines.is_empty() {
            return Some("There is no diff content to explain");
        }
        self.ai_provider_blocker(repo_path)
    }

    pub(crate) fn ai_stash_description_blocker(&self) -> Option<&'static str> {
        if self.ai_assistant.busy() {
            return Some("Wait for the current AI request to finish");
        }
        let Some(repo_path) = self.current_repo_path() else {
            return Some("Open a repository first");
        };
        if self.workspace.changes.is_empty() {
            return Some("There are no changes to describe");
        }
        self.ai_provider_blocker(repo_path)
    }

    pub(crate) fn cancel_ai_assistant(&mut self) {
        self.ai_assistant.cancel();
        if let Some(dialog) = self.ai_assistant.explain_dialog.as_mut() {
            if dialog.loading {
                dialog.loading = false;
                dialog.error = Some("AI request cancelled.".into());
            }
        }
        self.workspace.status = "AI request cancelled".into();
    }

    pub(crate) fn start_ai_reword(&mut self) {
        if self.ai_reword_blocker().is_some() {
            return;
        }
        let Some((commit, current_message)) = self
            .dialogs
            .edit_message
            .as_ref()
            .map(|dialog| (dialog.commit.clone(), dialog.message.clone()))
        else {
            return;
        };
        let branch = self.current_branch_name().map(str::to_owned);
        self.spawn_ai_assistant(
            AssistantKind::Reword,
            "Rewording commit message with AI…",
            move |git, root, config, cancel| {
                let patch = git::run(
                    &git,
                    &root,
                    &["show", "--no-ext-diff", "--stat", "--patch", &commit],
                )
                .ok()
                .map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
                llm::reword_commit_message(
                    config,
                    &current_message,
                    patch.as_deref(),
                    branch.as_deref(),
                    cancel,
                )
            },
        );
    }

    pub(crate) fn start_ai_explain_commit(&mut self, ctx: &eframe::egui::Context, hash: String) {
        if self.ai_explain_commit_blocker(&hash).is_some() {
            return;
        }
        let short = &hash[..hash.len().min(7)];
        let language = self.settings.preferences.language.label().to_owned();
        self.ai_assistant.explain_dialog = Some(ExplainDialog {
            title: crate::i18n::tr_args("AI Explain Commit (%{id})", &[("id", short)]),
            subtitle: crate::i18n::tr_msg("Summary of commit changes generated by AI."),
            loading: true,
            content: String::new(),
            error: None,
            tokens: None,
            viewport: ctx.viewport_id(),
        });
        self.spawn_ai_assistant(
            AssistantKind::ExplainCommit,
            "Explaining commit with AI…",
            move |git, root, config, cancel| {
                let bytes = git::run(
                    &git,
                    &root,
                    &["show", "--no-ext-diff", "--stat", "--patch", &hash],
                )?;
                let patch = String::from_utf8_lossy(&bytes);
                llm::explain_commit(config, &hash, &patch, &language, cancel)
            },
        );
    }

    pub(crate) fn start_ai_explain_diff(&mut self, ctx: &eframe::egui::Context, path: String) {
        if self.ai_explain_diff_blocker().is_some() {
            return;
        }
        let Some(patch) = self.selected_diff().map(format_diff_preview) else {
            return;
        };
        let language = self.settings.preferences.language.label().to_owned();
        self.ai_assistant.explain_dialog = Some(ExplainDialog {
            title: crate::i18n::tr_args("AI Explain Diff (%{path})", &[("path", &path)]),
            subtitle: crate::i18n::tr_msg("Summary of file diff generated by AI."),
            loading: true,
            content: String::new(),
            error: None,
            tokens: None,
            viewport: ctx.viewport_id(),
        });
        self.spawn_ai_assistant(
            AssistantKind::ExplainDiff,
            "Explaining diff with AI…",
            move |_git, _root, config, cancel| {
                llm::explain_diff(config, &path, &patch, &language, cancel)
            },
        );
    }

    pub(crate) fn start_ai_stash_description(&mut self) {
        if self.ai_stash_description_blocker().is_some() {
            return;
        }
        let Some((paths, include_untracked)) = self
            .dialogs
            .stash_dialog
            .as_ref()
            .map(|dialog| (dialog.paths.clone(), dialog.include_untracked))
        else {
            return;
        };
        let branch = self.current_branch_name().map(str::to_owned);
        self.spawn_ai_assistant(
            AssistantKind::StashDescription,
            "Generating stash description with AI…",
            move |git, root, config, cancel| {
                let patch = build_stash_patch(&git, &root, &paths, include_untracked)?;
                llm::generate_stash_description(config, &patch, branch.as_deref(), cancel)
            },
        );
    }

    fn spawn_ai_assistant(
        &mut self,
        kind: AssistantKind,
        status: &str,
        task: impl FnOnce(
                GitContext,
                PathBuf,
                &llm::Config,
                &AtomicBool,
            ) -> Result<AssistantResult, String>
            + Send
            + 'static,
    ) {
        let Some(repo_path) = self.current_repo_path().map(str::to_owned) else {
            return;
        };
        let repository_scope = self
            .settings
            .repository_llm_configs
            .contains_key(&repo_path)
            .then_some(repo_path.clone());
        let mut config = self.effective_generation_config(&repo_path);
        if !config.chatgpt_subscription {
            if let Err(error) = llm::request_endpoint(&config) {
                self.workspace.error = Some(error);
                return;
            }
        }
        let git = GitContext::new(self.settings.preferences.git_executable.clone())
            .with_proxy(self.settings.preferences.proxy.clone());
        let root = PathBuf::from(&repo_path);
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_worker = Arc::clone(&cancel);
        let generation = self.ai_assistant.generation.wrapping_add(1);
        let (tx, rx) = mpsc::channel();
        let repaint = self.tasks.index_repaint.clone();
        self.ai_assistant.generation = generation;
        self.ai_assistant.active = Some(kind);
        self.ai_assistant.cancel = Some(cancel);
        self.ai_assistant.receiver = Some(rx);
        self.workspace.status = status.into();
        let scope_for_key = repository_scope.clone();
        let _ = std::thread::Builder::new()
            .name("sannygit-ai-assistant".into())
            .spawn(move || {
                let started = Instant::now();
                let result = llm::load_api_key_if_needed(&mut config, scope_for_key.as_deref())
                    .and_then(|()| task(git, root, &config, &cancel_worker));
                let _ = tx.send(AssistantMessage {
                    generation,
                    kind,
                    result,
                    config,
                    repository_scope,
                    repository_path: repo_path,
                    duration_ms: started.elapsed().as_millis(),
                });
                if let Some(ctx) = repaint {
                    ctx.request_repaint();
                }
            });
    }

    pub(super) fn poll_ai_assistant(&mut self) {
        let received = match self.ai_assistant.receiver.as_ref() {
            Some(rx) => match rx.try_recv() {
                Ok(message) => Some(Ok(message)),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => Some(Err(())),
            },
            None => None,
        };
        let Some(received) = received else {
            return;
        };
        self.ai_assistant.receiver = None;
        self.ai_assistant.active = None;
        self.ai_assistant.cancel = None;
        let Ok(message) = received else {
            if let Some(dialog) = self.ai_assistant.explain_dialog.as_mut() {
                dialog.loading = false;
                dialog.error = Some("AI request stopped unexpectedly.".into());
            }
            return;
        };
        if message.generation != self.ai_assistant.generation {
            return;
        }
        self.cache_unlocked_llm_key(&message.config, message.repository_scope.as_deref());
        match message.result {
            Ok(outcome) => {
                if let Some(usage) = outcome.usage {
                    self.record_llm_token_usage(
                        usage,
                        &message.config,
                        outcome.model.as_deref(),
                        Some(message.repository_path.as_str()),
                    );
                }
                logging::emit(self.timed_event(
                    logging::Level::Info,
                    logging::Category::Llm,
                    "llm.assistant_finished",
                    logging::Outcome::Ok,
                    Some(message.duration_ms),
                ));
                match message.kind {
                    AssistantKind::Reword => {
                        if let Some(dialog) = self.dialogs.edit_message.as_mut() {
                            dialog.message = outcome.text;
                        }
                        self.workspace.status = "Commit message reworded".into();
                    }
                    AssistantKind::ExplainCommit | AssistantKind::ExplainDiff => {
                        if let Some(dialog) = self.ai_assistant.explain_dialog.as_mut() {
                            dialog.loading = false;
                            dialog.content = outcome.text;
                            dialog.tokens = outcome.usage;
                            dialog.error = None;
                        }
                        self.workspace.status = "Ready".into();
                    }
                    AssistantKind::StashDescription => {
                        if let Some(dialog) = self.dialogs.stash_dialog.as_mut() {
                            dialog.message = outcome.text;
                        }
                        self.workspace.status = "Stash description generated".into();
                    }
                }
            }
            Err(error) => {
                logging::emit(
                    self.timed_event(
                        logging::Level::Error,
                        logging::Category::Llm,
                        "llm.assistant_finished",
                        logging::Outcome::Err,
                        Some(message.duration_ms),
                    )
                    .detail(&error),
                );
                match message.kind {
                    AssistantKind::ExplainCommit | AssistantKind::ExplainDiff => {
                        if let Some(dialog) = self.ai_assistant.explain_dialog.as_mut() {
                            dialog.loading = false;
                            dialog.error = Some(error);
                        }
                        self.workspace.status = "Ready".into();
                    }
                    AssistantKind::Reword | AssistantKind::StashDescription => {
                        self.workspace.error = Some(error);
                        self.workspace.status = "AI request failed".into();
                    }
                }
            }
        }
    }
}

fn format_diff_preview(preview: &DiffPreview) -> String {
    let mut out = String::new();
    for line in &preview.lines {
        out.push_str(&line.text);
        out.push('\n');
    }
    out
}

fn build_stash_patch(
    git: &GitContext,
    root: &Path,
    paths: &[String],
    include_untracked: bool,
) -> Result<String, String> {
    let mut args = vec!["diff", "--no-ext-diff", "HEAD", "--"];
    let path_refs: Vec<&str> = paths.iter().map(String::as_str).collect();
    args.extend(path_refs.iter().copied());
    let mut patch = match git::run(git, root, &args) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(_) => {
            let mut fallback = vec!["diff", "--no-ext-diff", "--"];
            fallback.extend(path_refs.iter().copied());
            git::run(git, root, &fallback)
                .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                .unwrap_or_default()
        }
    };
    if include_untracked {
        let mut ls_args = vec!["ls-files", "--others", "--exclude-standard", "--"];
        ls_args.extend(path_refs.iter().copied());
        if let Ok(bytes) = git::run(git, root, &ls_args) {
            let files = String::from_utf8_lossy(&bytes);
            if !files.trim().is_empty() {
                if !patch.is_empty() {
                    patch.push_str("\n\n");
                }
                patch.push_str("Untracked files:\n");
                patch.push_str(&files);
            }
        }
    }
    if patch.trim().is_empty() {
        return Err("There are no changes to describe for the stash.".into());
    }
    Ok(patch)
}
