use std::path::PathBuf;

use super::{SannyGitApp, WorkerResult};
use crate::{
    i18n,
    menu::MenuAction,
    review::{self, Target},
};

/// Which window owns the Configure dialog. The dialog blocks that window only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum ReviewDialogHost {
    #[default]
    Main,
    ReviewBoard,
}

pub(crate) struct Configuration {
    pub(crate) target: Option<Target>,
    pub(crate) token_source: review::TokenSource,
    pub(crate) token: String,
    pub(crate) host: ReviewDialogHost,
}

pub(super) enum Outcome {
    Configure(Configuration),
    TokenUpdated,
    TokenError(Configuration, String),
    BrowserOpened,
    Synced(review::Summary),
}

impl SannyGitApp {
    pub(crate) fn review_blocker(&self, action: MenuAction) -> Option<&'static str> {
        if !matches!(
            action,
            MenuAction::ReviewConfigure
                | MenuAction::ReviewCreatePullRequest
                | MenuAction::ReviewSync
                | MenuAction::ReviewPullRequests
        ) {
            return None;
        }
        if self.dialogs.review.is_some() || self.busy() || self.modal_dialog_open() {
            return Some("review.busy");
        }
        let Some(root) = self.current_repo_path() else {
            return Some("review.select_repository");
        };
        if action == MenuAction::ReviewConfigure {
            return None;
        }
        let Some(provider) = self.manager.hosting.get(root) else {
            return Some(review::UNSUPPORTED);
        };
        if action == MenuAction::ReviewPullRequests {
            return None;
        }
        if action == MenuAction::ReviewSync && !review::provider_supports_integrated_api(*provider)
        {
            return Some("review.api_browser_only");
        }
        if !self.allows(super::Action::RefsReady)
            || !self.branches.branch_head_exists
            || self
                .current_branch_name()
                .is_none_or(|branch| branch.starts_with("Detached at "))
        {
            return Some("review.select_branch");
        }
        None
    }

    /// Configure opened from the Pull Requests window blocks that window, not the main one.
    pub(super) fn review_dialog_blocks_main(&self) -> bool {
        self.dialogs
            .review
            .as_ref()
            .is_some_and(|form| form.host == ReviewDialogHost::Main)
    }

    pub(super) fn run_review(&mut self, action: MenuAction, host: ReviewDialogHost) {
        let Some(root) = self.current_repo_path().map(PathBuf::from) else {
            return;
        };
        self.workspace.status = match action {
            MenuAction::ReviewSync => "review.syncing",
            MenuAction::ReviewConfigure => "review.loading",
            _ => "review.opening",
        }
        .into();
        let servers = self.settings.preferences.hosting_servers.clone();
        self.start_background_operation(move |git| {
            WorkerResult::Review((|| {
                let target = Target::discover_with_servers(git, &root, &servers);
                if action == MenuAction::ReviewConfigure {
                    let target = match target {
                        Ok(target) => Some(target),
                        Err(error) if error == review::UNSUPPORTED => None,
                        Err(error) => return Err(error),
                    };
                    let token_source = target
                        .as_ref()
                        .map(review::token_source)
                        .transpose()?
                        .unwrap_or_default();
                    return Ok(Outcome::Configure(Configuration {
                        target,
                        token_source,
                        token: String::new(),
                        host,
                    }));
                }
                let target = target?;
                let branch =
                    crate::git::head_branch_name(git, &root)?.ok_or("review.select_branch")?;
                if action == MenuAction::ReviewSync {
                    target.sync(&branch).map(Outcome::Synced)
                } else {
                    target.open_pull_request(&branch)?;
                    Ok(Outcome::BrowserOpened)
                }
            })())
        });
    }

    pub(crate) fn save_review_token(&mut self, remove: bool) {
        if self.busy() {
            return;
        }
        let Some(form) = self.dialogs.review.as_ref() else {
            return;
        };
        let Some(target) = form.target.as_ref().cloned() else {
            return;
        };
        if !remove && form.token.trim().is_empty() {
            return;
        }
        let Some(form) = self.dialogs.review.take() else {
            return;
        };
        let draft = Configuration {
            token: form.token.clone(),
            target: form.target.clone(),
            token_source: form.token_source,
            host: form.host,
        };
        self.workspace.status = "review.saving".into();
        let started = self.start_background_operation(move |_| {
            let token = (!remove).then(|| form.token.trim());
            WorkerResult::Review(Ok(match review::update_token(&target, token) {
                Ok(()) => Outcome::TokenUpdated,
                Err(error) => Outcome::TokenError(form, error),
            }))
        });
        if !started {
            self.dialogs.review = Some(draft);
        }
    }

    pub(super) fn finish_review(&mut self, result: Result<Outcome, String>) {
        self.workspace.status = match result {
            Ok(Outcome::Configure(mut form)) => {
                if form.host == ReviewDialogHost::ReviewBoard && self.dialogs.review_board.is_none()
                {
                    form.host = ReviewDialogHost::Main;
                }
                self.dialogs.review = Some(form);
                "Idle".into()
            }
            Ok(Outcome::TokenUpdated) => "review.saved".into(),
            Ok(Outcome::BrowserOpened) => "review.opened".into(),
            Ok(Outcome::Synced(summary)) => i18n::tr_args(
                "review.summary",
                &[
                    (
                        "pull",
                        &i18n::tr_key(if summary.has_pull {
                            "review.pull_open"
                        } else {
                            "review.pull_none"
                        }),
                    ),
                    ("ci", &i18n::tr_key(summary.workflow)),
                ],
            ),
            Ok(Outcome::TokenError(form, error)) => {
                self.dialogs.review = Some(form);
                self.workspace.error = Some(error);
                "Operation failed".into()
            }
            Err(error) => {
                self.workspace.error = Some(error);
                "Operation failed".into()
            }
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{clone_source::Provider, menu::MenuAction, theme::ThemeChoice};

    fn form(host: ReviewDialogHost) -> Configuration {
        Configuration {
            target: None,
            token_source: review::TokenSource::None,
            token: String::new(),
            host,
        }
    }

    #[test]
    fn configure_on_the_pull_request_window_leaves_the_main_window_usable() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.dialogs.review = Some(form(ReviewDialogHost::ReviewBoard));
        assert!(!app.modal_dialog_open());
        assert!(!app.tracking_blocked_by_dialog());
        assert_eq!(
            app.review_blocker(MenuAction::ReviewConfigure),
            Some("review.busy")
        );

        app.dialogs.review = Some(form(ReviewDialogHost::Main));
        assert!(app.modal_dialog_open());
        assert!(app.tracking_blocked_by_dialog());
    }

    #[test]
    fn closing_the_pull_request_window_closes_only_its_configure_dialog() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.dialogs.review = Some(form(ReviewDialogHost::ReviewBoard));
        app.close_review_board();
        assert!(app.dialogs.review.is_none());

        app.dialogs.review = Some(form(ReviewDialogHost::Main));
        app.close_review_board();
        assert_eq!(
            app.dialogs.review.as_ref().map(|form| form.host),
            Some(ReviewDialogHost::Main)
        );
    }

    #[test]
    fn configure_opened_for_a_closed_board_falls_back_to_the_main_window() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.finish_review(Ok(Outcome::Configure(form(ReviewDialogHost::ReviewBoard))));
        assert_eq!(
            app.dialogs.review.as_ref().map(|form| form.host),
            Some(ReviewDialogHost::Main)
        );
    }

    #[test]
    fn review_blocker_outcomes_and_token_guards_cover_all_paths() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        // Non-review action has no review blocker.
        assert_eq!(app.review_blocker(MenuAction::About), None);
        // No repository open.
        assert_eq!(
            app.review_blocker(MenuAction::ReviewConfigure),
            Some("review.select_repository")
        );

        let repo = crate::test_support::TempRepo::new();
        let root = repo.0.to_string_lossy().into_owned();
        app.repository_list.repositories = vec![crate::models::Repository {
            name: "demo".into(),
            path: root.clone(),
        }];
        app.repository_list.selected_repository = 0;
        assert_eq!(app.review_blocker(MenuAction::ReviewConfigure), None);
        assert_eq!(
            app.review_blocker(MenuAction::ReviewPullRequests),
            Some(review::UNSUPPORTED)
        );

        app.manager.hosting.insert(root.clone(), Provider::Azure);
        assert_eq!(app.review_blocker(MenuAction::ReviewPullRequests), None);
        assert_eq!(
            app.review_blocker(MenuAction::ReviewSync),
            Some("review.api_browser_only")
        );
        assert_eq!(
            app.review_blocker(MenuAction::ReviewCreatePullRequest),
            Some("review.select_branch")
        );

        app.manager.hosting.insert(root, Provider::GitHub);
        app.set_view_current(true);
        app.branches.current = true;
        app.branches.branch_head_exists = true;
        app.branches.current_branch = "main".into();
        assert_eq!(app.review_blocker(MenuAction::ReviewSync), None);

        // finish_review covers every Outcome variant.
        app.finish_review(Ok(Outcome::TokenUpdated));
        assert_eq!(app.workspace.status, "review.saved");
        app.finish_review(Ok(Outcome::BrowserOpened));
        assert_eq!(app.workspace.status, "review.opened");
        for has_pull in [true, false] {
            app.finish_review(Ok(Outcome::Synced(review::Summary {
                has_pull,
                workflow: "review.ci_success",
            })));
            assert!(!app.workspace.status.is_empty());
        }
        app.finish_review(Ok(Outcome::TokenError(
            form(ReviewDialogHost::Main),
            "save failed".into(),
        )));
        assert_eq!(app.workspace.error.as_deref(), Some("save failed"));
        assert!(app.dialogs.review.is_some());
        app.finish_review(Err("network failed".into()));
        assert_eq!(app.workspace.error.as_deref(), Some("network failed"));

        // save_review_token guards when target is None or token is blank.
        app.save_review_token(false);
        assert!(!app.busy());
        app.dialogs.review.as_mut().unwrap().target = Some(Target {
            provider: Provider::GitHub,
            owner: "org".into(),
            repo: "repo".into(),
            base_url: None,
            server_id: None,
            username: None,
        });
        app.save_review_token(false);
        assert!(!app.busy());

        // run_review(ReviewConfigure) on repo with no remote resolves to Configure(target: None).
        app.dialogs.review = None;
        app.run_review(MenuAction::ReviewConfigure, ReviewDialogHost::Main);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while app.busy() && std::time::Instant::now() < deadline {
            app.poll_worker();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(app.dialogs.review.is_some());
    }
}
