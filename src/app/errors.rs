use super::SannyGitApp;
use crate::logging::{self, Category, Event, Level, Outcome};
use std::collections::{BTreeMap, VecDeque};

#[derive(Default)]
pub struct ErrorDialogs {
    pub pending: VecDeque<String>,
    pub(crate) switch_details_open: bool,
    observed: BTreeMap<String, String>,
    quiet: BTreeMap<String, String>,
}

impl ErrorDialogs {
    fn observe(
        &mut self,
        current: BTreeMap<String, String>,
        repo: Option<&str>,
        branch: Option<&str>,
    ) {
        for (source, error) in &current {
            if self.observed.get(source) != Some(error) && !self.pending.contains(error) {
                let source = if source.starts_with("settings:") {
                    "repository_settings"
                } else {
                    source.as_str()
                };
                let summary = error.lines().next().unwrap_or(error);
                logging::emit(
                    Event::new(Level::Error, Category::Ui, "ui.error")
                        .repo_opt(repo)
                        .branch_opt(branch)
                        .outcome(Outcome::Err)
                        .field("source", source)
                        .detail(summary),
                );
                self.pending.push_back(error.clone());
            }
        }
        self.observed = current;
    }

    /// Forget a source so the next identical diagnostic is shown again.
    pub(crate) fn reopen_source(&mut self, source: &str) {
        self.observed.remove(source);
    }
}

impl SannyGitApp {
    /// Retain diagnostics used for retry state, but present each new error once.
    pub fn collect_errors(&mut self) {
        if let Some(error) = logging::take_error() {
            if !self.workspace.error_dialogs.pending.contains(&error) {
                self.workspace.error_dialogs.pending.push_back(error);
            }
        }
        let mut current = BTreeMap::new();
        let mut quiet = BTreeMap::new();
        for (source, error) in [
            ("application", self.workspace.error.as_deref()),
            ("branches", self.branches.error.as_deref()),
            ("history", self.workspace.history.history_error.as_deref()),
            (
                "commit diff",
                self.workspace.history.commit_preview_error.as_deref(),
            ),
            (
                "tag history",
                self.workspace
                    .tag_log
                    .as_ref()
                    .and_then(|view| view.history_error.as_deref()),
            ),
            (
                "tag commit diff",
                self.workspace
                    .tag_log
                    .as_ref()
                    .and_then(|view| view.commit_preview_error.as_deref()),
            ),
            // Periodic background fetch failures stay in the tracking monitor:
            // they surface as the "?" badge and its tooltip, not as a modal.
            // Automatic working-tree failures are logged and kept on the row.
            ("working tree", self.workspace.working_tree.error.as_deref()),
            (
                "rename",
                self.dialogs
                    .rename_dialog
                    .as_ref()
                    .and_then(|dialog| dialog.error.as_deref()),
            ),
            (
                "discard",
                self.dialogs
                    .discard_dialog
                    .as_ref()
                    .and_then(|d| d.error.as_deref()),
            ),
            (
                "stash",
                self.dialogs
                    .stash_dialog
                    .as_ref()
                    .and_then(|d| d.error.as_deref()),
            ),
            (
                "refs",
                self.branches
                    .ref_dialog
                    .as_ref()
                    .and_then(|d| d.error.as_deref()),
            ),
            (
                "settings",
                self.settings.settings_window.llm.secret_error.as_deref(),
            ),
        ] {
            if let Some(error) = error {
                let automatic = match source {
                    "branches" => self.branches.automatic_read,
                    "history" => self.workspace.history.automatic_read,
                    "tag history" => self
                        .workspace
                        .tag_log
                        .as_ref()
                        .is_some_and(|view| view.automatic_read),
                    "commit diff" => self.workspace.history.automatic_preview,
                    "tag commit diff" => self
                        .workspace
                        .tag_log
                        .as_ref()
                        .is_some_and(|view| view.automatic_preview),
                    "working tree" => super::working_tree::is_automatic_refresh_failure(error),
                    _ => false,
                };
                if automatic {
                    quiet.insert(source.to_owned(), error.to_owned());
                } else {
                    current.insert(source.to_owned(), error.to_owned());
                }
            }
        }
        for (path, draft) in &self.settings.settings_window.llm_repositories {
            if let Some(error) = &draft.secret_error {
                current.insert(format!("settings:{path}"), error.clone());
            }
        }
        let repo = self.current_repo_path().map(str::to_owned);
        let branch = self.current_branch_name().map(str::to_owned);
        let dialogs = &mut self.workspace.error_dialogs;
        for (source, error) in &quiet {
            if source != "working tree" && dialogs.quiet.get(source) != Some(error) {
                logging::emit(
                    Event::new(Level::Warn, Category::Git, "git.background_read_failed")
                        .repo_opt(repo.as_deref())
                        .branch_opt(branch.as_deref())
                        .outcome(Outcome::Err)
                        .field("source", source),
                );
            }
        }
        dialogs.quiet = quiet;
        dialogs.observe(current, repo.as_deref(), branch.as_deref());
    }

    pub(super) fn report_git_read_error(
        &mut self,
        automatic: bool,
        source: &'static str,
        error: String,
    ) {
        if automatic {
            logging::emit(
                self.timed_event(
                    Level::Warn,
                    Category::Git,
                    "git.background_read_failed",
                    Outcome::Err,
                    None,
                )
                .field("source", source),
            );
        } else {
            self.workspace.error = Some(error);
        }
    }

    pub fn dismiss_error(&mut self) {
        if let Some(error) = self.workspace.error_dialogs.pending.pop_front() {
            self.workspace.error_dialogs.switch_details_open = false;
            if self.manager.clone_retry_error.as_ref() == Some(&error) {
                self.manager.clone_retry_error = None;
            }
            if self.workspace.error.as_ref() == Some(&error) {
                self.workspace.error = None;
                self.workspace.error_dialogs.observed.remove("application");
            }
            // Credential diagnostics are transient; clearing them lets a failed
            // synchronous retry report the same message again.
            if self.settings.settings_window.llm.secret_error.as_ref() == Some(&error) {
                self.settings.settings_window.llm.secret_error = None;
            }
            for draft in self.settings.settings_window.llm_repositories.values_mut() {
                if draft.secret_error.as_ref() == Some(&error) {
                    draft.secret_error = None;
                }
            }
            self.workspace
                .error_dialogs
                .observed
                .retain(|source, message| !(source.starts_with("settings") && message == &error));
            // A failed delete preview keeps its reason on the dialog status
            // line. Leaving `error` set queues the same modal again.
            if self.branches.ref_dialog.as_ref().is_some_and(|dialog| {
                matches!(dialog.kind, super::ref_management::Kind::Delete { .. })
                    && dialog.error.as_ref() == Some(&error)
            }) {
                if let Some(dialog) = &mut self.branches.ref_dialog {
                    dialog.error = None;
                }
                self.workspace.error_dialogs.observed.remove("refs");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeChoice;

    #[test]
    fn rename_validation_errors_use_the_modal_queue_and_preserve_the_draft() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.dialogs.rename_dialog = Some(super::super::diff_actions::RenamePathDialog {
            root: "test".into(),
            from: "old".into(),
            to: "../invalid".into(),
            error: Some("Enter a relative path inside the repository.".into()),
        });
        app.collect_errors();
        assert_eq!(app.workspace.error_dialogs.pending.len(), 1);
        app.dismiss_error();
        app.collect_errors();
        assert!(app.workspace.error_dialogs.pending.is_empty());
        assert_eq!(app.dialogs.rename_dialog.as_ref().unwrap().to, "../invalid");
    }

    #[test]
    fn simultaneous_errors_are_queued_deduplicated_and_retained_until_dismissed() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.workspace.error = Some("Operation failed".into());
        app.workspace.history.history_error = app.workspace.error.clone();
        app.branches.error = Some("Cannot load branches".into());
        app.collect_errors();
        assert_eq!(app.workspace.error_dialogs.pending.len(), 2);
        app.workspace.error = None;
        app.branches.error = None;
        app.collect_errors();
        assert_eq!(app.workspace.error_dialogs.pending.len(), 2);
        app.dismiss_error();
        app.dismiss_error();
        app.collect_errors();
        assert!(app.workspace.error_dialogs.pending.is_empty());
        assert!(app.workspace.history.history_error.is_some());
        app.workspace.history.history_error = None;
        app.collect_errors();
        app.workspace.history.history_error = Some("Operation failed".into());
        app.collect_errors();
        assert_eq!(app.workspace.error_dialogs.pending.len(), 1);
    }

    #[test]
    fn settings_and_preview_errors_reach_the_queue_without_model_list_errors() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Dark);
        app.settings.settings_window.llm.secret_error = Some("Credential access failed".into());
        app.workspace.history.commit_preview_error = Some("Commit diff failed".into());
        app.settings
            .llm_models
            .entry(&app.settings.llm_config, None)
            .error = Some("Model list failed".into());
        app.collect_errors();
        assert_eq!(app.workspace.error_dialogs.pending.len(), 2);
        app.collect_errors();
        assert_eq!(app.workspace.error_dialogs.pending.len(), 2);
        app.settings.settings_window.llm.secret_error = Some("Another credential error".into());
        app.collect_errors();
        assert_eq!(app.workspace.error_dialogs.pending.len(), 3);
    }

    #[test]
    fn degraded_repository_keeps_background_errors_out_of_the_dialog() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.repository_list.repositories = vec![crate::models::Repository {
            name: "repo".into(),
            path: "/repo".into(),
        }];
        app.repository_list.selected_repository = 0;
        app.mark_status_degraded("/repo", "Automatic refresh failed");
        app.branches.automatic_read = true;
        app.workspace.history.automatic_read = true;
        app.branches.error = Some("Cannot load branches".into());
        app.workspace.history.history_error = Some("Cannot load history".into());
        app.workspace.working_tree.error = Some("Automatic refresh failed".into());
        app.collect_errors();
        assert!(app.workspace.error_dialogs.pending.is_empty());
        app.clear_status_degraded("/repo");
        app.collect_errors();
        assert!(
            app.workspace.error_dialogs.pending.is_empty(),
            "recovery must not open the errors that were kept quiet"
        );
        app.branches.automatic_read = false;
        app.collect_errors();
        assert_eq!(app.workspace.error_dialogs.pending.len(), 1);
    }

    #[test]
    fn automatic_working_tree_failures_stay_out_of_the_dialog() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.workspace.working_tree.error =
            Some("Automatic refresh failed; previous view retained: missing git".into());
        app.collect_errors();
        assert!(app.workspace.error_dialogs.pending.is_empty());
        app.workspace.working_tree.error =
            Some("Refresh failed; previous view retained: missing git".into());
        app.collect_errors();
        assert_eq!(app.workspace.error_dialogs.pending.len(), 1);
    }

    #[test]
    fn periodic_background_fetch_errors_stay_in_the_monitor_not_in_dialogs() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Dark);
        app.tracking.error = Some("Git fetch failed".into());
        app.collect_errors();
        assert!(app.workspace.error_dialogs.pending.is_empty());
        assert!(app.tracking.error.is_some(), "retry state must be retained");
    }

    #[test]
    fn dismissing_a_credential_error_allows_an_identical_synchronous_retry() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.settings.settings_window.llm.secret_error = Some("Cannot save key".into());
        app.collect_errors();
        app.dismiss_error();
        app.settings.settings_window.llm.secret_error = Some("Cannot save key".into());
        app.collect_errors();
        assert_eq!(app.workspace.error_dialogs.pending.len(), 1);
    }
}
