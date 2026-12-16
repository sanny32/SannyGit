use std::path::PathBuf;

use super::{SannyGitApp, WorkerResult};
use crate::{
    clone_source::Provider,
    i18n,
    menu::MenuAction,
    review::{self, Target},
};

pub(crate) struct Configuration {
    pub(crate) target: Option<Target>,
    pub(crate) has_token: bool,
    pub(crate) token: String,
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
        if self.busy() || self.modal_dialog_open() {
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
        if action == MenuAction::ReviewSync
            && !matches!(provider, Provider::GitHub | Provider::GitLab)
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

    pub(super) fn run_review(&mut self, action: MenuAction) {
        let Some(root) = self.current_repo_path().map(PathBuf::from) else {
            return;
        };
        self.workspace.status = match action {
            MenuAction::ReviewSync => "review.syncing",
            MenuAction::ReviewConfigure => "review.loading",
            _ => "review.opening",
        }
        .into();
        self.start_background_operation(move |git| {
            WorkerResult::Review((|| {
                let target = Target::discover(git, &root);
                if action == MenuAction::ReviewConfigure {
                    let target = match target {
                        Ok(target) => Some(target),
                        Err(error) if error == review::UNSUPPORTED => None,
                        Err(error) => return Err(error),
                    };
                    let has_token = target
                        .as_ref()
                        .map(review::load_token)
                        .transpose()?
                        .flatten()
                        .is_some();
                    return Ok(Outcome::Configure(Configuration {
                        target,
                        has_token,
                        token: String::new(),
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
            has_token: form.has_token,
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
            Ok(Outcome::Configure(form)) => {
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
