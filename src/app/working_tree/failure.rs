//! Automatic working-tree failures stay in the log and on the repository row.
use super::SannyGitApp;
use crate::logging::{self, Category, Event, Level, Outcome};

/// Prefix of a background working-tree failure. Explicit Refresh uses "Refresh failed".
pub(super) const AUTOMATIC_REFRESH_FAILURE: &str = "Automatic refresh failed";

pub(in crate::app) fn is_automatic_refresh_failure(message: &str) -> bool {
    message.starts_with(AUTOMATIC_REFRESH_FAILURE)
}

impl SannyGitApp {
    pub(super) fn working_tree_error(&mut self, error: String, explicit: bool) {
        let detail = error
            .lines()
            .find(|line| !line.trim().is_empty())
            .unwrap_or(error.as_str())
            .to_owned();
        let operation = if explicit {
            "Refresh"
        } else {
            "Automatic refresh"
        };
        let error = format!("{operation} failed; previous view retained: {error}");
        let path = self.current_repo_path().map(str::to_owned);
        if let Some(path) = &path {
            self.mark_status_degraded(path, &error);
        }
        let previous = self.workspace.working_tree.error.clone();
        let changed = previous.as_deref() != Some(error.as_str());
        self.workspace.working_tree.error = Some(error.clone());
        if explicit {
            // Replace only an empty slot or the refresh failure already on screen.
            let showing_refresh = self.workspace.error.as_deref() == previous.as_deref()
                || self
                    .workspace
                    .error
                    .as_deref()
                    .is_some_and(is_automatic_refresh_failure);
            if self.workspace.error.is_none() || showing_refresh {
                self.workspace.error = Some(error.clone());
            }
            self.workspace.error_dialogs.reopen_source("working tree");
            if self.workspace.error.as_deref() == Some(error.as_str()) {
                self.workspace.error_dialogs.reopen_source("application");
            }
        } else if changed {
            // Same failure every poll tick stays on the row and in the log once.
            let branch = self.current_branch_name().map(str::to_owned);
            logging::emit(
                Event::new(Level::Warn, Category::Git, "git.auto_refresh_failed")
                    .repo_opt(path.as_deref())
                    .branch_opt(branch.as_deref())
                    .outcome(Outcome::Err)
                    .detail(detail),
            );
            if matches!(
                self.workspace.status.as_str(),
                "Ready" | "Working tree clean"
            ) {
                self.workspace.status = AUTOMATIC_REFRESH_FAILURE.into();
            }
        }
    }
}
