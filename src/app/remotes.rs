use super::{SannyGitApp, WorkerResult};
use crate::remotes::{self, Operation, State};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{atomic::AtomicBool, Arc},
};

pub struct RemoteDialog {
    pub operation: Operation,
    pub state: Option<State>,
    pub remote: String,
    pub branch: String,
    pub set_upstream: bool,
    pub force_with_lease: bool,
    pub dont_show_again: bool,
    pub pull: PullDialog,
}

#[derive(Default)]
pub struct PullDialog {
    pub more_options: bool,
    pub update_tags: bool,
    pub remember: bool,
    pub rebase: bool,
}

impl RemoteDialog {
    pub fn can_skip_confirmation(&self) -> bool {
        matches!(self.operation, Operation::Push | Operation::Sync)
            && !self.force_with_lease
            && self.state.as_ref().is_some_and(|state| {
                state.branch.is_some()
                    && state.remotes.contains(&self.remote)
                    && state.upstream_remote.as_deref() == Some(self.remote.as_str())
                    && state.upstream_ref.as_deref() == Some(self.branch.as_str())
                    && crate::branches::name_hint(&self.branch).is_none()
                    && (self.operation != Operation::Push
                        || state.force_push_lease(&self.remote, &self.branch).is_none())
            })
    }
}

impl SannyGitApp {
    pub fn remote_confirmation_hidden(&self) -> bool {
        self.dialogs.network_dialog.as_ref().is_some_and(|dialog| {
            self.skip_remote_confirmation(dialog.operation)
                && (dialog.state.is_none() || dialog.can_skip_confirmation())
        })
    }

    fn skip_remote_confirmation(&self, operation: Operation) -> bool {
        match operation {
            Operation::Push => self.settings.skip_push_confirmation,
            Operation::Sync => self.settings.preferences.skip_sync_confirmation,
            _ => false,
        }
    }

    pub(super) fn finish_hidden_remote(&mut self) {
        self.dialogs.network_dialog = None;
    }

    pub fn remote_allowed(&self) -> bool {
        self.allows(super::Action::MutateOpen)
    }

    pub fn open_remote(&mut self, operation: Operation) {
        if !self.remote_allowed() {
            return;
        }
        let root = PathBuf::from(
            &self.repository_list.repositories[self.repository_list.selected_repository].path,
        );
        let defaults =
            self.manager.preferences.pull_defaults.get(
                &self.repository_list.repositories[self.repository_list.selected_repository].path,
            );
        let mut dialog = RemoteDialog {
            operation,
            state: None,
            remote: String::new(),
            branch: String::new(),
            set_upstream: false,
            force_with_lease: false,
            dont_show_again: false,
            pull: PullDialog {
                update_tags: operation == Operation::Pull
                    && defaults.is_none_or(|defaults| defaults.update_tags),
                rebase: operation == Operation::Pull
                    && defaults.is_some_and(|defaults| defaults.rebase),
                remember: defaults.is_some(),
                more_options: false,
            },
        };
        if let Some(state) = self.known_remote_state(&root) {
            fill_remote_dialog(&mut dialog, state, defaults);
        }
        self.dialogs.network_dialog = Some(dialog);
        self.workspace.error = None;
        self.workspace.status = "Loading remotes…".into();
        if !self.start_worker(move |git| WorkerResult::RemoteInfo {
            operation,
            result: remotes::load(git, &root),
        }) && self.remote_confirmation_hidden()
        {
            self.finish_hidden_remote();
        }
    }

    pub(super) fn apply_remote_info(
        &mut self,
        operation: Operation,
        result: Result<State, String>,
    ) {
        self.workspace.status = "Ready".into();
        let skip = self.skip_remote_confirmation(operation);
        match result {
            Ok(state) => {
                if let Some(dialog) = self
                    .dialogs
                    .network_dialog
                    .as_mut()
                    .filter(|d| d.operation == operation)
                {
                    let defaults = self
                        .repository_list
                        .repositories
                        .get(self.repository_list.selected_repository)
                        .and_then(|repository| {
                            self.manager.preferences.pull_defaults.get(&repository.path)
                        });
                    fill_remote_dialog(dialog, state, defaults);
                    if skip && dialog.can_skip_confirmation() {
                        self.run_remote();
                    }
                }
            }
            Err(error) => {
                self.workspace.error = Some(error);
                if self.remote_confirmation_hidden() {
                    self.finish_hidden_remote();
                }
            }
        }
    }

    pub fn run_remote(&mut self) {
        self.run_remote_action(false);
    }

    pub fn run_pull_fetch_only(&mut self) {
        if self
            .dialogs
            .network_dialog
            .as_ref()
            .is_some_and(|dialog| dialog.operation == Operation::Pull)
        {
            self.run_remote_action(true);
        }
    }

    fn run_remote_action(&mut self, fetch_only: bool) {
        if !self.remote_allowed() {
            return;
        }
        let Some(dialog) = &self.dialogs.network_dialog else {
            return;
        };
        let Some(state) = &dialog.state else {
            return;
        };
        let skip_confirmation = dialog.dont_show_again && dialog.can_skip_confirmation();
        let operation = if fetch_only {
            Operation::Fetch
        } else {
            dialog.operation
        };
        let update_tags = dialog.operation == Operation::Pull && dialog.pull.update_tags;
        let tag_policy = (dialog.operation == Operation::Pull).then_some(dialog.pull.update_tags);
        let pull_strategy =
            (dialog.operation == Operation::Pull).then_some(if dialog.pull.rebase {
                remotes::PullStrategy::Rebase
            } else {
                remotes::PullStrategy::FastForward
            });
        let remote = dialog.remote.clone();
        let target = dialog.branch.clone();
        let expected_branch = state.branch.clone();
        let set_upstream = operation == Operation::Push && dialog.set_upstream;
        let force_push = if operation == Operation::Push && dialog.force_with_lease {
            let Some(lease) = state.force_push_lease(&remote, &target) else {
                return;
            };
            let Some(expected_local_oid) = state.branch_oid.clone() else {
                return;
            };
            Some(remotes::ReviewedForcePush {
                lease,
                expected_local_oid,
            })
        } else {
            None
        };
        if dialog.operation == Operation::Pull {
            let path = self.repository_list.repositories[self.repository_list.selected_repository]
                .path
                .clone();
            if dialog.pull.remember {
                self.manager.preferences.pull_defaults.insert(
                    path,
                    crate::repository::PullDefaults {
                        remote: remote.clone(),
                        update_tags,
                        rebase: dialog.pull.rebase,
                    },
                );
            } else {
                self.manager.preferences.pull_defaults.remove(&path);
            }
        }
        let cancel = Arc::new(AtomicBool::new(false));
        if skip_confirmation {
            match operation {
                Operation::Push => self.settings.skip_push_confirmation = true,
                Operation::Sync => self.settings.preferences.skip_sync_confirmation = true,
                _ => {}
            }
        }
        let Some(launch) = self.begin_operation(
            crate::i18n::tr_args(
                "%{operation} in progress…",
                &[("operation", &crate::i18n::tr_msg(operation.label()))],
            ),
            true,
        ) else {
            return;
        };
        let root = launch.root.clone();
        self.manager.cancel = Some(cancel.clone());
        if !self.start_background_operation(move |git| {
            let outcome = remotes::run_with_options(
                git,
                &root,
                operation,
                &remote,
                &target,
                expected_branch.as_deref(),
                &cancel,
                tag_policy,
                pull_strategy,
                force_push.as_ref(),
            )
            .and_then(|()| {
                if set_upstream {
                    remotes::set_upstream(
                        git,
                        &root,
                        expected_branch.as_deref().unwrap_or(""),
                        &remote,
                        &target,
                    )
                    .map_err(|error| {
                        format!("Push completed, but upstream could not be set: {error}")
                    })
                } else {
                    Ok(())
                }
            });
            WorkerResult::Operation {
                committed: false,
                kind: operation.into(),
                outcome,
                snapshot: crate::git::load(git, &root),
            }
        }) {
            self.finish_operation_launch(launch, false);
            if self.remote_confirmation_hidden() {
                self.finish_hidden_remote();
            }
        } else {
            self.finish_operation_launch(launch, true);
            if operation == Operation::Pull {
                self.dialogs.network_dialog = None;
            }
        }
    }

    /// Remote names and fetch URLs already stored in the repository config, plus
    /// the branch and upstream the window has already loaded. This fills the
    /// dialog on the opening frame; the background read still replaces it.
    fn known_remote_state(&self, root: &Path) -> Option<State> {
        let (remotes, remote_urls) = local_remote_urls(root);
        if remotes.is_empty() {
            return None;
        }
        let mut branch = if self.branches.current_branch.is_empty() {
            None
        } else {
            Some(self.branches.current_branch.clone())
        };
        let mut upstream_remote = None;
        let mut upstream_ref = None;
        if let Some(status) = &self.tracking.status {
            let same_branch = branch.as_deref().is_none_or(|name| name == status.branch);
            if same_branch {
                if branch.is_none() && !status.branch.is_empty() {
                    branch = Some(status.branch.clone());
                }
                if status
                    .remote
                    .as_ref()
                    .is_some_and(|remote| remotes.iter().any(|name| name == remote))
                {
                    upstream_remote = status.remote.clone();
                    upstream_ref = status
                        .remote_ref
                        .as_ref()
                        .and_then(|name| name.strip_prefix("refs/heads/").map(str::to_owned));
                }
            }
        }
        if upstream_remote.is_none() {
            if let Some(name) = &branch {
                if let Some(upstream) = self
                    .branches
                    .entries
                    .iter()
                    .find(|entry| {
                        entry.kind == crate::models::RefKind::Local && entry.name == *name
                    })
                    .and_then(|entry| entry.upstream.as_deref())
                {
                    if let Some(remote) = remotes
                        .iter()
                        .filter(|remote| {
                            upstream == remote.as_str()
                                || upstream.starts_with(&format!("{remote}/"))
                        })
                        .max_by_key(|remote| remote.len())
                    {
                        upstream_ref = upstream
                            .strip_prefix(&format!("{remote}/"))
                            .map(str::to_owned);
                        upstream_remote = Some(remote.clone());
                    }
                }
            }
        }
        Some(State {
            remotes,
            remote_urls,
            branch,
            upstream_remote,
            upstream_ref,
            ..Default::default()
        })
    }
}

fn fill_remote_dialog(
    dialog: &mut RemoteDialog,
    state: State,
    defaults: Option<&crate::repository::PullDefaults>,
) {
    dialog.remote = state
        .upstream_or_origin()
        .or_else(|| state.remotes.first().map(String::as_str))
        .unwrap_or_default()
        .to_owned();
    if dialog.operation == Operation::Pull {
        if let Some(defaults) = defaults.filter(|defaults| state.remotes.contains(&defaults.remote))
        {
            dialog.remote = defaults.remote.clone();
            dialog.pull.update_tags = defaults.update_tags;
            dialog.pull.rebase = defaults.rebase;
        }
    }
    dialog.branch = state
        .upstream_ref
        .clone()
        .or_else(|| state.branch.clone())
        .unwrap_or_default();
    dialog.set_upstream = dialog.operation == Operation::Push && state.upstream_remote.is_none();
    dialog.force_with_lease = false;
    dialog.state = Some(state);
}

fn local_remote_urls(root: &Path) -> (Vec<String>, BTreeMap<String, String>) {
    let Some(path) = git_config_file(root) else {
        return (Vec::new(), BTreeMap::new());
    };
    let Ok(metadata) = std::fs::metadata(&path) else {
        return (Vec::new(), BTreeMap::new());
    };
    if metadata.len() > 1024 * 1024 {
        return (Vec::new(), BTreeMap::new());
    }
    let Ok(text) = std::fs::read_to_string(path) else {
        return (Vec::new(), BTreeMap::new());
    };
    let mut remotes = Vec::new();
    let mut urls: BTreeMap<String, String> = BTreeMap::new();
    let mut section = None;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(['#', ';']) {
            continue;
        }
        if let Some(header) = trimmed
            .strip_prefix('[')
            .and_then(|line| line.strip_suffix(']'))
        {
            section = remote_section_name(header).map(str::to_owned);
            continue;
        }
        let Some(name) = section.as_deref() else {
            continue;
        };
        if crate::remote_config::name_hint(name).is_some() {
            continue;
        }
        let Some((key, value)) = trimmed.split_once('=') else {
            continue;
        };
        if key.trim() != "url" {
            continue;
        }
        let url = crate::remote_config::redact_url(&unquote_config(value.trim()));
        if !remotes.iter().any(|remote: &String| remote == name) {
            remotes.push(name.to_owned());
        }
        urls.entry(name.to_owned())
            .and_modify(|existing| {
                existing.push_str("; ");
                existing.push_str(&url);
            })
            .or_insert(url);
    }
    (remotes, urls)
}

fn git_config_file(root: &Path) -> Option<PathBuf> {
    let dot = root.join(".git");
    let git_dir = if dot.is_dir() {
        dot
    } else {
        let text = std::fs::read_to_string(&dot).ok()?;
        let spec = text.trim().strip_prefix("gitdir:")?.trim();
        let dir = PathBuf::from(spec);
        if dir.is_absolute() {
            dir
        } else {
            root.join(dir)
        }
    };
    let config_dir = if let Ok(common) = std::fs::read_to_string(git_dir.join("commondir")) {
        let common = common.trim();
        let path = PathBuf::from(common);
        if path.is_absolute() {
            path
        } else {
            git_dir.join(path)
        }
    } else {
        git_dir
    };
    Some(config_dir.join("config"))
}

fn remote_section_name(header: &str) -> Option<&str> {
    let name = header.trim().strip_prefix("remote ")?.trim();
    name.strip_prefix('"')?
        .strip_suffix('"')
        .filter(|name| !name.is_empty())
}

fn unquote_config(value: &str) -> String {
    let Some(inner) = value
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
    else {
        return value.to_owned();
    };
    let mut decoded = String::new();
    let mut chars = inner.chars();
    while let Some(character) = chars.next() {
        if character == '\\' {
            match chars.next() {
                Some('n') => decoded.push('\n'),
                Some('t') => decoded.push('\t'),
                Some(other) => decoded.push(other),
                None => decoded.push('\\'),
            }
        } else {
            decoded.push(character);
        }
    }
    decoded
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::SYSTEM_GIT;
    use crate::theme::ThemeChoice;

    #[test]
    fn pull_fetches_tags_and_refreshes_the_list_without_a_branch_update() {
        let source = crate::test_support::TempRepo::new();
        source.git(&["commit", "--allow-empty", "-m", "Initial commit"]);
        let repo = crate::test_support::TempRepo::new();
        repo.git(&["remote", "add", "origin", source.0.to_str().unwrap()]);
        repo.git(&["pull", "--ff-only", "origin", "main"]);
        source.git(&["tag", "release"]);

        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.repository_list
            .repositories
            .push(crate::models::Repository {
                name: "Test".into(),
                path: repo.0.to_string_lossy().into_owned(),
            });
        app.apply_snapshot(crate::git::load(&SYSTEM_GIT, &repo.0).unwrap());
        app.open_remote(Operation::Pull);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app.busy() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
            app.poll_worker();
        }
        assert!(
            app.dialogs
                .network_dialog
                .as_ref()
                .unwrap()
                .pull
                .update_tags
        );
        app.run_remote();
        while app.busy() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
            app.poll_worker();
        }
        assert_eq!(app.workspace.status, "Pull complete");
        assert!(app.branches.pending);
        app.load_history();
        app.load_refs();
        while app.branches.loading {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
            app.poll_refs();
        }
        assert!(app.branches.current);
        assert!(app
            .branches
            .entries
            .iter()
            .any(|tag| tag.full_name == "refs/tags/release"));
    }

    #[test]
    fn pull_defaults_survive_restart_and_restore_the_remote_without_starting_an_operation() {
        let repo = crate::test_support::TempRepo::new();
        repo.git(&["remote", "add", "origin", "https://example.test/repo"]);
        repo.git(&["remote", "add", "team", "https://example.test/team"]);
        let path = repo.0.to_string_lossy().into_owned();
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.repository_list
            .repositories
            .push(crate::models::Repository {
                name: "Test".into(),
                path: path.clone(),
            });
        app.repository_list.selected_repository = 0;
        app.set_view_current(true);
        app.manager.preferences.pull_defaults.insert(
            path.clone(),
            crate::repository::PullDefaults {
                remote: "team".into(),
                update_tags: false,
                rebase: false,
            },
        );
        let saved = serde_json::to_string(&app.manager.preferences).unwrap();
        app.manager.preferences = serde_json::from_str(&saved).unwrap();
        app.open_remote(Operation::Pull);
        assert_eq!(app.dialogs.network_dialog.as_ref().unwrap().remote, "team");
        assert!(app.dialogs.network_dialog.as_ref().unwrap().state.is_some());
        assert!(
            !app.dialogs
                .network_dialog
                .as_ref()
                .unwrap()
                .pull
                .update_tags
        );
        assert!(app.dialogs.network_dialog.as_ref().unwrap().pull.remember);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while app.busy() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
            app.poll_worker();
        }
        let dialog = app.dialogs.network_dialog.as_ref().unwrap();
        assert_eq!(dialog.remote, "team");
        assert!(!dialog.pull.more_options);
        assert!(app.view_is_current());
        let legacy: crate::repository::BookmarkPreferences =
            serde_json::from_str(r#"{"groups":[],"selected_group":null}"#).unwrap();
        assert!(legacy.pull_defaults.is_empty());
    }

    #[test]
    fn skip_confirmation_requires_the_current_branch_upstream() {
        let mut dialog = RemoteDialog {
            operation: Operation::Push,
            state: Some(State {
                remotes: vec!["origin".into()],
                branch: Some("main".into()),
                upstream_remote: Some("origin".into()),
                upstream_ref: Some("published".into()),
                ..Default::default()
            }),
            remote: "origin".into(),
            branch: "published".into(),
            set_upstream: false,
            force_with_lease: false,
            dont_show_again: false,
            pull: Default::default(),
        };
        assert!(dialog.can_skip_confirmation());
        dialog.branch = "other".into();
        assert!(!dialog.can_skip_confirmation());
        dialog.branch = "published".into();
        dialog.remote = "other".into();
        assert!(!dialog.can_skip_confirmation());
        dialog.remote = "origin".into();
        dialog.state.as_mut().unwrap().upstream_remote = None;
        assert!(!dialog.can_skip_confirmation());
        dialog.state.as_mut().unwrap().upstream_remote = Some("origin".into());
        dialog.state.as_mut().unwrap().branch = None;
        assert!(!dialog.can_skip_confirmation());
        dialog.state = None;
        assert!(!dialog.can_skip_confirmation());
    }

    #[test]
    fn non_fast_forward_push_cannot_skip_confirmation() {
        let mut remote_tips = BTreeMap::new();
        remote_tips.insert(
            "refs/remotes/origin/published".into(),
            crate::remotes::RemoteTip {
                oid: "11".repeat(20),
                merged_into_source: false,
            },
        );
        let state = State {
            remotes: vec!["origin".into()],
            branch: Some("main".into()),
            branch_oid: Some("22".repeat(20)),
            upstream_remote: Some("origin".into()),
            upstream_ref: Some("published".into()),
            upstream_tracking_ref: Some("refs/remotes/origin/published".into()),
            remote_tips,
            standard_fetch_remotes: std::collections::BTreeSet::from(["origin".into()]),
            ..Default::default()
        };
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.settings.skip_push_confirmation = true;
        app.dialogs.network_dialog = Some(RemoteDialog {
            operation: Operation::Push,
            state: None,
            remote: String::new(),
            branch: String::new(),
            set_upstream: false,
            force_with_lease: false,
            dont_show_again: false,
            pull: Default::default(),
        });
        assert!(app.remote_confirmation_hidden());
        app.apply_remote_info(Operation::Push, Ok(state));
        assert!(!app.busy());
        assert!(!app.remote_confirmation_hidden());
        let dialog = app.dialogs.network_dialog.as_ref().unwrap();
        assert!(!dialog.can_skip_confirmation());
        assert!(!dialog.force_with_lease);
    }

    #[test]
    fn skipped_push_hides_loading_and_preserves_configuration_error_for_modal() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.settings.skip_push_confirmation = true;
        app.dialogs.network_dialog = Some(RemoteDialog {
            operation: Operation::Push,
            state: None,
            remote: String::new(),
            branch: String::new(),
            set_upstream: false,
            force_with_lease: false,
            dont_show_again: false,
            pull: Default::default(),
        });
        assert!(app.remote_confirmation_hidden());
        assert!(!app.modal_dialog_open());
        app.apply_remote_info(Operation::Push, Err("Cannot read configuration".into()));
        assert!(app.dialogs.network_dialog.is_none());
        assert_eq!(
            app.workspace.error.as_deref(),
            Some("Cannot read configuration")
        );
        assert!(app.modal_dialog_open());
    }

    #[test]
    fn sync_skip_is_independent_and_requires_upstream() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Dark);
        app.settings.skip_push_confirmation = true;
        app.dialogs.network_dialog = Some(RemoteDialog {
            operation: Operation::Sync,
            state: None,
            remote: String::new(),
            branch: String::new(),
            set_upstream: false,
            force_with_lease: false,
            dont_show_again: false,
            pull: Default::default(),
        });
        assert!(!app.remote_confirmation_hidden());
        app.settings.preferences.skip_sync_confirmation = true;
        assert!(app.remote_confirmation_hidden());
        app.apply_remote_info(
            Operation::Sync,
            Ok(State {
                remotes: vec!["origin".into()],
                branch: Some("main".into()),
                ..Default::default()
            }),
        );
        assert!(!app.remote_confirmation_hidden());
        assert!(!app
            .dialogs
            .network_dialog
            .as_ref()
            .unwrap()
            .can_skip_confirmation());
        app.dialogs.network_dialog.as_mut().unwrap().state = None;
        app.apply_remote_info(Operation::Sync, Err("Cannot read configuration".into()));
        assert!(app.dialogs.network_dialog.is_none());
        assert_eq!(
            app.workspace.error.as_deref(),
            Some("Cannot read configuration")
        );
    }

    #[test]
    fn remote_dialog_defaults_to_upstream_and_ignores_results_after_cancel() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.dialogs.network_dialog = Some(RemoteDialog {
            operation: Operation::Push,
            state: None,
            remote: String::new(),
            branch: String::new(),
            set_upstream: false,
            force_with_lease: false,
            dont_show_again: false,
            pull: Default::default(),
        });
        app.apply_remote_info(
            Operation::Push,
            Ok(State {
                remotes: vec!["origin".into(), "team".into()],
                branch: Some("local-name".into()),
                upstream_remote: Some("team".into()),
                upstream_ref: Some("remote-name".into()),
                ..Default::default()
            }),
        );
        let dialog = app.dialogs.network_dialog.as_ref().unwrap();
        assert_eq!(dialog.remote, "team");
        assert_eq!(dialog.branch, "remote-name");
        app.dialogs.network_dialog = None;
        app.apply_remote_info(Operation::Push, Ok(State::default()));
        assert!(app.dialogs.network_dialog.is_none());
        app.apply_remote_info(Operation::Fetch, Err("Cannot read configuration".into()));
        assert!(app.workspace.error.is_some());
        assert!(!app.busy());
    }
}
