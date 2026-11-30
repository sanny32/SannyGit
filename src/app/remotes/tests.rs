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
