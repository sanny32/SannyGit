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
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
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
fn sync_applies_saved_pull_tag_settings_only_for_the_selected_remote() {
    let source = crate::test_support::TempRepo::new();
    source.git(&["commit", "--allow-empty", "-m", "Initial"]);
    source.git(&["tag", "obsolete"]);
    let repo = crate::test_support::TempRepo::new();
    repo.git(&["remote", "add", "origin", source.0.to_str().unwrap()]);
    repo.git(&["pull", "--ff-only", "--tags", "origin", "main"]);
    repo.git(&["branch", "--set-upstream-to=origin/main"]);
    source.git(&["tag", "-d", "obsolete"]);
    source.git(&["tag", "release"]);
    let path = repo.0.to_string_lossy().into_owned();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list
        .repositories
        .push(crate::models::Repository {
            name: "Test".into(),
            path: path.clone(),
        });
    app.apply_snapshot(crate::git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.settings.preferences.skip_sync_confirmation = true;
    for (remote, update_tags, prune_tags, expected) in [
        ("team", true, true, "obsolete"),
        ("origin", false, true, "obsolete"),
        ("origin", true, false, "obsolete\nrelease"),
        ("origin", true, true, "release"),
    ] {
        app.manager.preferences.pull_defaults.insert(
            path.clone(),
            crate::repository::PullDefaults {
                remote: remote.into(),
                update_tags,
                prune_tags,
                rebase: false,
            },
        );
        app.open_remote(Operation::Sync);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while app.busy() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
            app.poll_worker();
        }
        assert_eq!(
            app.workspace.status, "Sync complete",
            "{:?}",
            app.workspace.error
        );
        assert_eq!(repo.git(&["tag", "--list"]).trim(), expected);
    }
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
            prune_tags: true,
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
    assert!(app.dialogs.network_dialog.as_ref().unwrap().pull.prune_tags);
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
fn fetch_skips_confirmation_only_for_the_single_configured_remote() {
    let mut dialog = RemoteDialog {
        operation: Operation::Fetch,
        state: Some(State {
            remotes: vec!["origin".into()],
            ..Default::default()
        }),
        remote: "origin".into(),
        branch: String::new(),
        set_upstream: false,
        force_with_lease: false,
        dont_show_again: false,
        sync_order: Default::default(),
        pull: Default::default(),
        depth: Default::default(),
    };
    assert!(dialog.can_skip_confirmation());
    dialog.remote = "other".into();
    assert!(!dialog.can_skip_confirmation());
    dialog.remote = "origin".into();
    dialog.state.as_mut().unwrap().remotes.push("team".into());
    assert!(!dialog.can_skip_confirmation());
    dialog.state.as_mut().unwrap().remotes.clear();
    assert!(!dialog.can_skip_confirmation());
    dialog.state = None;
    assert!(!dialog.can_skip_confirmation());
}

#[test]
fn fetch_with_one_remote_starts_immediately_and_several_remotes_keep_the_dialog() {
    let source = crate::test_support::TempRepo::new();
    source.git(&["commit", "--allow-empty", "-m", "Initial commit"]);
    let repo = crate::test_support::TempRepo::new();
    let source_path = source.0.to_str().unwrap();
    repo.git(&["remote", "add", "origin", source_path]);

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(crate::git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.open_remote(Operation::Fetch);
    assert!(app.busy());
    assert!(app.remote_confirmation_hidden());
    assert!(!app.modal_dialog_open());
    assert!(app.workspace.status.contains("Fetch"));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while app.busy() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.poll_worker();
    }
    assert!(app.dialogs.network_dialog.is_none());
    assert!(app.workspace.error.is_none());
    assert_eq!(app.workspace.status, "Fetch complete");

    repo.git(&["remote", "add", "team", source_path]);
    app.open_remote(Operation::Fetch);
    assert!(!app.remote_confirmation_hidden());
    while app.busy() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.poll_worker();
    }
    let dialog = app.dialogs.network_dialog.as_ref().unwrap();
    assert_eq!(dialog.operation, Operation::Fetch);
    assert_eq!(dialog.state.as_ref().unwrap().remotes.len(), 2);
    assert!(!dialog.can_skip_confirmation());
    assert_eq!(app.workspace.status, "Ready");

    app.dialogs.network_dialog = Some(RemoteDialog {
        operation: Operation::Fetch,
        state: None,
        remote: String::new(),
        branch: String::new(),
        set_upstream: false,
        force_with_lease: false,
        dont_show_again: false,
        sync_order: Default::default(),
        pull: Default::default(),
        depth: Default::default(),
    });
    app.apply_remote_info(
        Operation::Fetch,
        Ok(State {
            remotes: vec!["origin".into()],
            ..Default::default()
        }),
    );
    assert!(app.busy());
    assert!(app.remote_confirmation_hidden());
    while app.busy() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.poll_worker();
    }
    assert!(app.dialogs.network_dialog.is_none());
    assert_eq!(app.workspace.status, "Fetch complete");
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
        sync_order: Default::default(),
        pull: Default::default(),
        depth: Default::default(),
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
        sync_order: Default::default(),
        pull: Default::default(),
        depth: Default::default(),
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
        sync_order: Default::default(),
        pull: Default::default(),
        depth: Default::default(),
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
        sync_order: Default::default(),
        pull: Default::default(),
        depth: Default::default(),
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
        sync_order: Default::default(),
        pull: Default::default(),
        depth: Default::default(),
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

#[test]
fn fetch_more_and_set_depth_dialogs_update_shallow_repository_and_refresh_history() {
    use crate::test_support::{TempRepo, SYSTEM_GIT};
    use std::time::{Duration, Instant};

    let temp = TempRepo::new();
    let bare = temp.0.join("remote.git");
    let source = temp.0.join("source");
    let shallow = temp.0.join("shallow");
    let run = |dir: &std::path::Path, args: &[&str]| {
        crate::git::run(&SYSTEM_GIT, dir, args).unwrap();
    };
    run(
        &temp.0,
        &[
            "init",
            "--bare",
            "--initial-branch=main",
            bare.to_str().unwrap(),
        ],
    );
    run(
        &temp.0,
        &[
            "clone",
            "--",
            bare.to_str().unwrap(),
            source.to_str().unwrap(),
        ],
    );
    run(&source, &["config", "user.name", "Depth Test"]);
    run(&source, &["config", "user.email", "depth@example.invalid"]);
    for i in 1..=4 {
        std::fs::write(source.join("f.txt"), format!("v{i}\n")).unwrap();
        run(&source, &["add", "f.txt"]);
        run(&source, &["commit", "-m", &format!("c{i}")]);
    }
    run(&source, &["push", "-u", "origin", "main"]);
    run(
        &temp.0,
        &[
            "clone",
            "--no-local",
            "--depth=1",
            "--",
            bare.to_str().unwrap(),
            shallow.to_str().unwrap(),
        ],
    );

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(crate::git::load(&SYSTEM_GIT, &shallow).unwrap());
    let wait_worker = |app: &mut SannyGitApp| {
        let deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < deadline {
            app.poll_worker();
            if !app.busy() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("timed out waiting for worker");
    };
    let wait_history = |app: &mut SannyGitApp| {
        let deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < deadline {
            app.poll_worker();
            app.poll_view_reads();
            app.load_history();
            if !app.busy()
                && !app.workspace.history.history_loading
                && !app.workspace.history.history_pending
                && app.workspace.history.history_worker.is_none()
            {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!(
            "timed out waiting for history (busy={}, loading={}, pending={}, worker={})",
            app.busy(),
            app.workspace.history.history_loading,
            app.workspace.history.history_pending,
            app.workspace.history.history_worker.is_some()
        );
    };
    wait_history(&mut app);
    assert_eq!(app.workspace.history.commits.len(), 1);

    // Fetch More: deepen by 2 -> 3 commits in history.
    app.open_remote(Operation::FetchMore);
    wait_worker(&mut app);
    {
        let dialog = app.dialogs.network_dialog.as_mut().unwrap();
        assert!(dialog.state.as_ref().unwrap().is_shallow);
        dialog.depth.commits = "2".into();
        dialog.depth.unshallow = false;
    }
    app.run_remote();
    assert!(app.dialogs.network_dialog.is_none());
    assert!(app.busy());
    wait_history(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert_eq!(app.workspace.history.commits.len(), 3);

    // Set Depth: shorten to 2 commits -> 2 commits in history.
    app.open_remote(Operation::SetDepth);
    wait_worker(&mut app);
    {
        let dialog = app.dialogs.network_dialog.as_mut().unwrap();
        assert_eq!(dialog.depth.commits, "3");
        dialog.depth.commits = "2".into();
        dialog.depth.unshallow = false;
    }
    app.run_remote();
    assert!(app.dialogs.network_dialog.is_none());
    wait_history(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert_eq!(app.workspace.history.commits.len(), 2);

    // Set Depth: unshallow -> all 4 commits in history.
    app.open_remote(Operation::SetDepth);
    wait_worker(&mut app);
    {
        let dialog = app.dialogs.network_dialog.as_mut().unwrap();
        dialog.depth.unshallow = true;
    }
    app.run_remote();
    wait_history(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert_eq!(app.workspace.history.commits.len(), 4);
}

#[test]
fn pull_refreshes_remote_branches_list_in_app() {
    let source = crate::test_support::TempRepo::new();
    source.git(&["commit", "--allow-empty", "-m", "Initial commit"]);
    source.git(&["branch", "stale-branch"]);
    let repo = crate::test_support::TempRepo::new();
    repo.git(&["remote", "add", "origin", source.0.to_str().unwrap()]);
    repo.git(&["fetch", "origin"]);
    repo.git(&["checkout", "-b", "main", "--track", "origin/main"]);
    repo.git(&["config", "fetch.prune", "true"]);

    source.git(&["branch", "-D", "stale-branch"]);
    source.git(&["branch", "feature/from-remote"]);

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list
        .repositories
        .push(crate::models::Repository {
            name: "Test".into(),
            path: repo.0.to_string_lossy().into_owned(),
        });
    app.apply_snapshot(crate::git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.open_remote(Operation::Pull);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while app.busy() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.poll_worker();
    }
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
    let remote_branches: Vec<_> = app
        .branches
        .entries
        .iter()
        .filter(|entry| entry.kind == crate::models::RefKind::Remote)
        .map(|entry| entry.name.as_str())
        .collect();
    assert!(
        remote_branches.contains(&"origin/main"),
        "expected origin/main in {remote_branches:?}"
    );
    assert!(
        remote_branches.contains(&"origin/feature/from-remote"),
        "expected origin/feature/from-remote in {remote_branches:?}"
    );
    assert!(
        !remote_branches.contains(&"origin/stale-branch"),
        "expected origin/stale-branch to be pruned from {remote_branches:?}"
    );
}

#[test]
fn pull_prunes_deleted_tags_and_refreshes_tag_list_in_app() {
    check_repository_tag_pruning(Operation::Pull, "Pull complete");
}

#[test]
fn sync_prunes_deleted_tags_from_repository_settings_without_remembered_pull_options() {
    check_repository_tag_pruning(Operation::Sync, "Sync complete");
}

fn check_repository_tag_pruning(operation: Operation, expected_status: &str) {
    let source = crate::test_support::TempRepo::new();
    source.git(&["commit", "--allow-empty", "-m", "Initial commit"]);
    source.git(&["tag", "stale-tag"]);
    source.git(&["tag", "kept-tag"]);
    let repo = crate::test_support::TempRepo::new();
    repo.git(&["remote", "add", "origin", source.0.to_str().unwrap()]);
    repo.git(&["fetch", "origin", "--tags"]);
    repo.git(&["checkout", "-b", "main", "--track", "origin/main"]);
    repo.git(&["config", "fetch.pruneTags", "true"]);
    repo.git(&["config", "fetch.prune", "false"]);

    source.git(&["tag", "-d", "stale-tag"]);
    source.git(&["tag", "new-tag"]);

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list
        .repositories
        .push(crate::models::Repository {
            name: "Test".into(),
            path: repo.0.to_string_lossy().into_owned(),
        });
    app.apply_snapshot(crate::git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.open_remote(operation);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while app.busy() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.poll_worker();
    }
    if operation == Operation::Pull {
        let dialog = app.dialogs.network_dialog.as_ref().unwrap();
        assert!(dialog.pull.update_tags);
        assert!(dialog.pull.prune_tags);
    }
    app.run_remote();
    while app.busy() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.poll_worker();
    }
    assert_eq!(app.workspace.status, expected_status);
    assert!(repo.git(&["tag", "--list", "stale-tag"]).is_empty());
    assert!(app.branches.pending);
    app.load_history();
    app.load_refs();
    while app.branches.loading {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.poll_refs();
    }
    assert!(app.branches.current);
    let tags: Vec<_> = app
        .branches
        .entries
        .iter()
        .filter(|entry| entry.kind == crate::models::RefKind::Tag)
        .map(|entry| entry.name.as_str())
        .collect();
    assert!(tags.contains(&"kept-tag"), "expected kept-tag in {tags:?}");
    assert!(tags.contains(&"new-tag"), "expected new-tag in {tags:?}");
    assert!(
        !tags.contains(&"stale-tag"),
        "expected stale-tag to be pruned from {tags:?}"
    );
}
