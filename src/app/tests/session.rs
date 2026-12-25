use super::*;

#[test]
fn session_dialogs_tracking_startup_and_model_cache() {
    revert_preparation_failure_preserves_view_and_reports_the_revert_operation();
    tracking_badge_survives_same_branch_refresh_but_not_repository_switch();
    modal_dialog_open_tracks_dialog_states_but_not_the_history_window();
    startup_keeps_remote_model_cache_without_requesting_models_when_keys_are_missing();
    startup_refreshes_cached_models_and_keeps_failures_out_of_error_dialogs();
    repository_error_retains_view_and_refresh_preserves_selection();
    welcome_waits_for_restore_and_only_opens_without_an_active_repository();
    readers_capture_the_git_executable_at_launch();
}

#[test]
fn session_ai_connections_and_subscription_state() {
    subscription_sign_in_and_sign_out_record_the_session_state();
    ai_connection_jobs_keep_preferences_and_drafts_open();
    finishing_ai_connection_does_not_reapply_a_cancelled_settings_draft();
}

#[test]
fn session_worktree_switch_commit_confirmation_and_tracking_sync() {
    switching_to_branch_checked_out_in_another_worktree_offers_to_open_it();
    commit_confirmation_defers_cherry_pick_and_revert_until_accepted();
    tracking_blocked_and_reset_stay_in_sync_for_operation_and_branch_dialogs();
}

fn revert_preparation_failure_preserves_view_and_reports_the_revert_operation() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.workspace.status = "Checking revert".into();
    app.workspace.commit.message = "Retain draft".into();
    let error = "Could not read the selected commit";
    deliver(
        &mut app,
        WorkerResult::RevertMergeParents(Err(error.into())),
    );
    assert_eq!(app.workspace.status, "Could not prepare revert");
    assert_eq!(app.workspace.error.as_deref(), Some(error));
    assert_eq!(app.workspace.commit.message, "Retain draft");
}
fn tracking_badge_survives_same_branch_refresh_but_not_repository_switch() {
    let first = crate::test_support::TempRepo::new();
    let second = crate::test_support::TempRepo::new();
    first.git(&["commit", "--allow-empty", "-m", "first"]);
    second.git(&["commit", "--allow-empty", "-m", "second"]);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &first.0).unwrap());
    app.tracking.status = Some(crate::tracking::Status {
        branch: "main".into(),
        upstream: Some("origin/main".into()),
        ahead: Some(1),
        behind: Some(0),
        ..Default::default()
    });
    app.tracking.checked = true;
    app.apply_snapshot(git::load(&SYSTEM_GIT, &first.0).unwrap());
    assert_eq!(app.tracking.badge(), "↑1 ↓0");
    app.apply_snapshot(git::load(&SYSTEM_GIT, &second.0).unwrap());
    assert!(app.tracking.status.is_none());
    assert!(!app.tracking.checked);
}
fn modal_dialog_open_tracks_dialog_states_but_not_the_history_window() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    assert!(!app.modal_dialog_open());
    app.dialogs.about_dialog = true;
    assert!(app.modal_dialog_open());
    app.dialogs.about_dialog = false;
    app.settings.settings_window.open = true;
    assert!(app.modal_dialog_open());
    app.settings.settings_window.open = false;
    app.repository_list.open_dialog = true;
    assert!(app.modal_dialog_open());
    app.repository_list.open_dialog = false;
    app.dialogs.welcome_open = true;
    assert!(app.modal_dialog_open());
    app.dialogs.welcome_open = false;
    app.branches.branch_dialog_open = true;
    assert!(app.modal_dialog_open());
    app.branches.branch_dialog_open = false;
    app.branches.worktree_checkout = Some(WorktreeCheckoutDialog {
        branch: "topic".into(),
        path: "/tmp/topic".into(),
    });
    assert!(app.modal_dialog_open());
    app.branches.worktree_checkout = None;
    app.workspace.error = Some("Failure".into());
    assert!(app.modal_dialog_open());
    app.workspace.error = None;
    // The commit details history window is non-modal and must not dim the workspace.
    app.workspace.history.commit_details_open = true;
    assert!(!app.modal_dialog_open());
    // Errors hosted by a secondary window dim that window, not the main window.
    app.workspace.error = Some("History failure".into());
    assert!(!app.main_modal_dialog_open(false));
    assert!(app.main_modal_dialog_open(true));
    assert!(app.history_window_modal_open(egui::ViewportId::from_hash_of("history")));
    app.workspace.error = None;
    app.workspace.history.commit_details_open = false;
    // Viewport-scoped modals opened on a secondary viewport dim only that viewport.
    let secondary = egui::ViewportId::from_hash_of("history-secondary");
    app.dialogs.git_note = Some(crate::app::notes::Dialog::for_viewport(secondary));
    assert!(!app.main_modal_dialog_open(false));
    assert!(app.history_window_modal_open(secondary));
    assert!(!app.history_window_modal_open(egui::ViewportId::ROOT));
    app.dialogs.git_note = None;
}
fn startup_keeps_remote_model_cache_without_requesting_models_when_keys_are_missing() {
    let context = egui::Context::default();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.settings.llm_config.api_key = "  ".into();
    app.settings
        .repository_llm_configs
        .insert("/repo".into(), app.settings.llm_config.clone());
    for scope in [None, Some("/repo")] {
        app.settings
            .llm_models
            .entry(&app.settings.llm_config, scope)
            .options = vec!["cached-model".into()];
    }
    app.refresh_llm_models(&context);
    for scope in [None, Some("/repo")] {
        let models = app
            .settings
            .llm_models
            .entry(&app.settings.llm_config, scope);
        assert_eq!(models.options, ["cached-model"]);
        assert!(!models.attempted);
        assert!(!models.loading());
        assert!(models.error.is_none());
    }
}
fn startup_refreshes_cached_models_and_keeps_failures_out_of_error_dialogs() {
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        time::{Duration, Instant},
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    listener.set_nonblocking(true).unwrap();
    let server = std::thread::spawn(move || {
        for request in 0..6 {
            let deadline = Instant::now() + Duration::from_secs(5);
            let mut socket = loop {
                match listener.accept() {
                    Ok((socket, _)) => break socket,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(Instant::now() < deadline, "Startup did not request models");
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Err(error) => panic!("Cannot accept test request: {error}"),
                }
            };
            socket.set_nonblocking(false).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut reader = BufReader::new(&mut socket);
            loop {
                let mut line = String::new();
                assert!(reader.read_line(&mut line).unwrap() > 0);
                if line == "\r\n" {
                    break;
                }
                assert!(!line.to_ascii_lowercase().starts_with("authorization:"));
            }
            let body = format!(r#"{{"data":[{{"id":"model-{}"}}]}}"#, request / 2);
            let status = if request < 4 {
                "200 OK"
            } else {
                "503 Service Unavailable"
            };
            write!(
                socket,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    let context = egui::Context::default();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.settings.llm_config = crate::llm::Config {
        endpoint: format!("http://{address}/v1"),
        model: "my-custom-model".into(),
        store_api_key: true,
        ..Default::default()
    };
    app.settings
        .repository_llm_configs
        .insert("/repo".into(), app.settings.llm_config.clone());
    for launch in 0..3 {
        if launch == 1 {
            let saved = serde_json::to_string(&app.settings.llm_models).unwrap();
            app.settings.llm_models = serde_json::from_str(&saved).unwrap();
            assert_eq!(
                app.settings
                    .llm_models
                    .entry(&app.settings.llm_config, None)
                    .options,
                ["model-0"]
            );
        }
        app.refresh_llm_models(&context);
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            app.settings.llm_models.update();
            let loading = [None, Some("/repo")].into_iter().any(|scope| {
                app.settings
                    .llm_models
                    .entry(&app.settings.llm_config, scope)
                    .loading()
            });
            if !loading {
                break;
            }
            assert!(Instant::now() < deadline, "Model refresh did not finish");
            std::thread::sleep(Duration::from_millis(5));
        }
        for scope in [None, Some("/repo")] {
            let models = app
                .settings
                .llm_models
                .entry(&app.settings.llm_config, scope);
            assert_eq!(models.error.is_some(), launch == 2, "{:?}", models.error);
            assert_eq!(models.options, [format!("model-{}", launch.min(1))]);
        }
        app.collect_errors();
        assert!(app.workspace.error_dialogs.pending.is_empty());
        assert_eq!(app.settings.llm_config.model, "my-custom-model");
        assert_eq!(
            app.settings.repository_llm_configs["/repo"].model,
            "my-custom-model"
        );
    }
    server.join().unwrap();
}
fn repository_error_retains_view_and_refresh_preserves_selection() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = crate::mock_data::repositories();
    app.workspace.changes = crate::mock_data::changes();
    app.repository_list.selected_repository = 0;
    app.workspace.selection.active = 2;
    let selected = app.workspace.changes[2].path.clone();
    deliver(
        &mut app,
        WorkerResult::Repository(Err("Cannot read repository".into())),
    );
    assert_eq!(
        app.workspace.changes[app.workspace.selection.active].path,
        selected
    );
    assert!(app.workspace.error.is_some());
    let mut changes = crate::mock_data::changes();
    changes.reverse();
    let snapshot = git::Snapshot {
        repository: Repository {
            name: app.repository_list.repositories[0].name.clone(),
            path: app.repository_list.repositories[0].path.clone(),
        },
        resolved_path: String::new(),
        branch: "real-branch".into(),
        head: String::new(),
        changes,
        sequencing: Default::default(),
        merging: false,
        merge_message: None,
        bisect: None,
        rebase_progress: None,
    };
    deliver(&mut app, WorkerResult::Repository(Ok(snapshot)));
    assert_eq!(
        app.workspace.changes[app.workspace.selection.active].path,
        selected
    );
    assert_eq!(app.branches.current_branch, "real-branch");
    assert!(app.workspace.history.commits.is_empty());
}
fn welcome_waits_for_restore_and_only_opens_without_an_active_repository() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.dialogs.welcome_pending = true;
    let (_sender, receiver) = mpsc::channel();
    app.tasks.worker = Some(receiver.into());
    app.finish_startup();
    assert!(app.dialogs.welcome_pending);
    assert!(!app.dialogs.welcome_open);
    app.tasks.worker = None;
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.finish_startup();
    assert!(!app.dialogs.welcome_open);
    app.dialogs.welcome_pending = true;
    app.repository_list.selected_repository = usize::MAX;
    app.finish_startup();
    assert!(app.dialogs.welcome_open);
    app.dialogs.welcome_open = false;
    app.finish_startup();
    assert!(
        !app.dialogs.welcome_open,
        "Welcome must not reopen after closing"
    );
    app.dialogs.welcome_pending = true;
    app.settings.preferences.show_welcome = false;
    app.finish_startup();
    assert!(!app.dialogs.welcome_open);
}
fn readers_capture_the_git_executable_at_launch() {
    let repo = crate::test_support::TempRepo::new();
    let missing = repo.0.join("missing git").to_string_lossy().into_owned();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let start = |app: &SannyGitApp| {
        let path = repo.0.clone();
        app.spawn_reader(None, move |git| {
            WorkerResult::Repository(git::load(git, &path))
        })
        .unwrap()
    };
    app.settings.preferences.git_executable.clone_from(&missing);
    let configured = start(&app);
    app.settings.preferences.git_executable.clear();
    let system = start(&app);
    assert!(matches!(
        system.recv().unwrap(),
        WorkerResult::Repository(Ok(_))
    ));
    assert!(
        matches!(configured.recv().unwrap(), WorkerResult::Repository(Err(error)) if error.contains(&missing))
    );
}
fn subscription_sign_in_and_sign_out_record_the_session_state() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.settings.settings_window.copilot_status =
        AiConnectionStatus::ChangingSession { sign_in: false };
    app.apply_worker_result(WorkerResult::CopilotConnection {
        sign_in: false,
        result: Ok("GitHub Copilot disconnected".into()),
    });
    assert!(matches!(
        app.settings.settings_window.copilot_status,
        AiConnectionStatus::SignedOut
    ));
    assert_eq!(app.workspace.status, "GitHub Copilot disconnected");

    app.settings.settings_window.copilot_status =
        AiConnectionStatus::ChangingSession { sign_in: true };
    app.settings.settings_window.copilot_device_prompt = Some(crate::llm::copilot::DevicePrompt {
        user_code: "WDJB-MJHT".into(),
        verification_uri: "https://github.com/login/device".into(),
    });
    app.apply_worker_result(WorkerResult::CopilotConnection {
        sign_in: true,
        result: Err(crate::llm::copilot::SIGN_IN_CANCELED.into()),
    });
    assert!(matches!(
        app.settings.settings_window.copilot_status,
        AiConnectionStatus::SignedOut
    ));
    assert!(app.settings.settings_window.copilot_device_prompt.is_none());
    assert!(app.workspace.error.is_none());
    assert_eq!(app.workspace.status, crate::llm::copilot::SIGN_IN_CANCELED);

    app.settings.settings_window.copilot_status =
        AiConnectionStatus::ChangingSession { sign_in: true };
    app.apply_worker_result(WorkerResult::CopilotConnection {
        sign_in: true,
        result: Ok("GitHub Copilot connected".into()),
    });
    assert!(matches!(
        app.settings.settings_window.copilot_status,
        AiConnectionStatus::Connected
    ));

    app.settings.settings_window.chatgpt_status =
        AiConnectionStatus::ChangingSession { sign_in: false };
    app.apply_worker_result(WorkerResult::AiConnection {
        sign_in: false,
        result: Ok("ChatGPT disconnected".into()),
    });
    assert!(matches!(
        app.settings.settings_window.chatgpt_status,
        AiConnectionStatus::SignedOut
    ));
    assert!(matches!(
        app.settings.settings_window.copilot_status,
        AiConnectionStatus::Connected
    ));
}
fn ai_connection_jobs_keep_preferences_and_drafts_open() {
    use crate::llm::SubscriptionProvider::{ChatGpt, Copilot};

    for provider in [ChatGpt, Copilot] {
        for sign_in in [true, false] {
            for result in [
                Ok("Connection changed".to_owned()),
                Err("OAuth failed".to_owned()),
            ] {
                let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
                app.open_settings();
                let window = &mut app.settings.settings_window;
                window.page = SettingsPage::Llm;
                window.llm.config.model = "unsaved-model".into();
                window.llm.config.instructions = "unsaved instructions".into();
                window.needs_reveal = false;
                let expected_status = if result.is_err() {
                    AiConnectionStatus::Unknown
                } else if sign_in {
                    AiConnectionStatus::Connected
                } else {
                    AiConnectionStatus::SignedOut
                };
                let expected_error = result.as_ref().err().cloned();
                app.start_ai_connection(&egui::Context::default(), provider, sign_in, move || {
                    result
                });
                let status = |app: &SannyGitApp| match provider {
                    ChatGpt => app.settings.settings_window.chatgpt_status,
                    Copilot => app.settings.settings_window.copilot_status,
                };
                assert!(status(&app) == (AiConnectionStatus::ChangingSession { sign_in }));
                assert!(app.settings.settings_window.open);
                assert!(!app.settings.settings_window.needs_reveal);
                let worker = app.tasks.worker.take().unwrap();
                let result = worker
                    .recv_timeout(std::time::Duration::from_secs(5))
                    .unwrap();
                deliver(&mut app, result);
                let window = &app.settings.settings_window;
                assert!(window.open);
                assert!(!window.needs_reveal);
                assert!(window.page == SettingsPage::Llm);
                assert_eq!(window.llm.config.model, "unsaved-model");
                assert_eq!(window.llm.config.instructions, "unsaved instructions");
                assert!(status(&app) == expected_status);
                assert_eq!(app.workspace.error, expected_error);
            }
        }
    }
}

fn finishing_ai_connection_does_not_reapply_a_cancelled_settings_draft() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.open_settings();
    app.settings.settings_window.llm.config.chatgpt_subscription = true;
    app.sync_global_ai_connection_from_draft();
    assert!(app.settings.llm_config.chatgpt_subscription);
    app.discard_unsaved_global_ai_connection();
    app.settings.settings_window.open = false;

    deliver(
        &mut app,
        WorkerResult::AiConnection {
            sign_in: true,
            result: Ok("ChatGPT connected".into()),
        },
    );
    assert!(!app.settings.settings_window.open);
    assert!(!app.settings.llm_config.chatgpt_subscription);
    assert!(app.settings.settings_window.chatgpt_status == AiConnectionStatus::Connected);
}

fn switching_to_branch_checked_out_in_another_worktree_offers_to_open_it() {
    let repo = crate::test_support::TempRepo::new();
    repo.write("file", "fixture\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "fixture"]);
    let linked = repo.0.join("linked-topic");
    crate::repository::add_worktree(
        &SYSTEM_GIT,
        &repo.0,
        &linked,
        "topic",
        true,
        &std::sync::atomic::AtomicBool::new(false),
    )
    .unwrap();
    repo.git(&[
        "config",
        "remote.origin.url",
        "https://example.invalid/repo",
    ]);
    repo.git(&[
        "config",
        "remote.origin.fetch",
        "+refs/heads/*:refs/remotes/origin/*",
    ]);
    repo.git(&["update-ref", "refs/remotes/origin/topic", "HEAD"]);

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let snapshot = git::load(&SYSTEM_GIT, &repo.0).unwrap();
    let repo_path = snapshot.repository.path.clone();
    let refs = crate::branches::load(&SYSTEM_GIT, &repo.0).unwrap();
    app.apply_snapshot(snapshot);
    app.apply_refs(repo_path, Ok(refs));

    // Selecting the local branch checked out in the linked worktree blocks delete and opens the dialog on switch.
    app.branches.selected_branch = "refs/heads/topic".into();
    assert_eq!(
        app.delete_branch_blocker(),
        Some("This branch is checked out in another worktree and cannot be deleted.")
    );
    app.switch_branch();
    assert!(!app.busy());
    let dialog = app
        .branches
        .worktree_checkout
        .clone()
        .expect("switching to a worktree branch should open the worktree checkout dialog");
    assert_eq!(dialog.branch, "topic");
    assert_eq!(
        std::path::Path::new(&dialog.path).canonicalize().unwrap(),
        linked.canonicalize().unwrap()
    );

    // Switching to a remote branch whose matching local branch is in another worktree also opens the dialog.
    app.branches.worktree_checkout = None;
    app.branches.selected_branch = "refs/remotes/origin/topic".into();
    app.switch_branch();
    assert!(!app.busy());
    assert_eq!(
        app.branches
            .worktree_checkout
            .as_ref()
            .map(|d| d.branch.as_str()),
        Some("topic")
    );

    // Selecting that local branch in RemoteCheckoutDialog hands off to the worktree dialog.
    app.branches.worktree_checkout = None;
    app.branches.remote_checkout = Some(RemoteCheckoutDialog {
        remote: "refs/remotes/origin/topic".into(),
        local: "refs/heads/topic".into(),
        new_name: "topic-copy".into(),
        mode: 0,
    });
    app.checkout_remote(
        "refs/remotes/origin/topic".into(),
        crate::branches::RemoteChoice::Local("refs/heads/topic".into()),
    );
    assert!(app.branches.remote_checkout.is_none());
    assert!(!app.busy());
    assert_eq!(
        app.branches
            .worktree_checkout
            .as_ref()
            .map(|d| d.branch.as_str()),
        Some("topic")
    );

    // Confirming "Open Worktree" closes the dialog immediately and opens the linked worktree in-place.
    app.open_checked_out_worktree(false);
    assert!(app.branches.worktree_checkout.is_none());
    let result = app
        .tasks
        .worker
        .as_ref()
        .expect("opening the worktree should start a repository load worker")
        .recv_timeout(std::time::Duration::from_secs(10))
        .unwrap();
    deliver(&mut app, result);
    assert!(app.workspace.error.is_none());
    let active = &app.repository_list.repositories[app.repository_list.selected_repository];
    assert_eq!(
        std::path::Path::new(&active.path).canonicalize().unwrap(),
        linked.canonicalize().unwrap()
    );
    assert_eq!(app.branches.current_branch, "topic");
}

fn commit_confirmation_defers_cherry_pick_and_revert_until_accepted() {
    use crate::app::commit_ops::PickOrRevert;
    use crate::test_support::TempRepo;
    use std::time::{Duration, Instant};

    let repo = TempRepo::new();
    repo.git(&["commit", "--allow-empty", "-m", "base"]);
    repo.git(&["checkout", "-b", "topic"]);
    repo.write("change", "content\n");
    repo.git(&["add", "change"]);
    repo.git(&["commit", "-m", "topic change"]);
    let topic = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&["checkout", "main"]);
    let original = repo.git(&["rev-parse", "HEAD"]);

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.settings.preferences.confirm_pick_or_revert = true;
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.branches.current = true;
    app.branches.branch_head_exists = true;
    app.cherry_pick_commit(topic.clone());
    assert!(matches!(
        app.dialogs
            .commit_confirmation
            .as_ref()
            .map(|dialog| dialog.operation),
        Some(PickOrRevert::CherryPick)
    ));
    assert!(app.modal_dialog_open());
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        app.settings.theme = theme;
        let context = egui::Context::default();
        context.set_theme(match theme {
            ThemeChoice::Light => egui::Theme::Light,
            ThemeChoice::Dark => egui::Theme::Dark,
        });
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(1100.0, 700.0),
            )),
            ..Default::default()
        };
        context
            .run_ui(input.clone(), |ui| crate::ui::show(ui, &mut app))
            .textures_delta
            .clear();
        let mut output = context.run_ui(input, |ui| crate::ui::show(ui, &mut app));
        output.textures_delta.clear();
        assert!(visible_text(
            &output.shapes,
            "Apply this operation to the current branch?"
        ));
        assert!(visible_text(&output.shapes, "Cancel"));
    }
    assert!(!app.busy());
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), original);
    app.dialogs.commit_confirmation = None;
    app.confirm_commit_operation();
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), original);

    let wait = |app: &mut SannyGitApp| {
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.busy() {
            assert!(Instant::now() < deadline);
            app.poll_worker();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    };
    app.cherry_pick_commit(topic);
    app.confirm_commit_operation();
    wait(&mut app);
    assert!(repo.0.join("change").is_file());

    let picked = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    app.branches.current = true;
    app.revert_commit(picked.clone());
    wait(&mut app);
    assert!(matches!(
        app.dialogs
            .commit_confirmation
            .as_ref()
            .map(|dialog| dialog.operation),
        Some(PickOrRevert::Revert)
    ));
    assert_eq!(repo.git(&["rev-parse", "HEAD"]).trim(), picked);
    app.confirm_commit_operation();
    wait(&mut app);
    assert!(!repo.0.join("change").exists());
    assert!(app.dialogs.commit_confirmation.is_none());
}

fn tracking_blocked_and_reset_stay_in_sync_for_operation_and_branch_dialogs() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    assert!(!app.tracking_blocked_by_dialog());

    app.branches.branch_dialog_open = true;
    assert!(app.modal_dialog_open());
    assert!(app.tracking_blocked_by_dialog());

    app.branches.tag_dialog_open = true;
    app.dialogs.commit_confirmation = Some(crate::app::commit_ops::CommitConfirmation {
        operation: crate::app::commit_ops::PickOrRevert::CherryPick,
        target: crate::app::commit_ops::RevertMergeDialog {
            root: "repo".into(),
            commit: "0".repeat(40),
            parents: Vec::new(),
            expected_head: "1".repeat(40),
            expected_branch: "main".into(),
        },
    });
    assert!(app.modal_dialog_open());
    assert!(app.tracking_blocked_by_dialog());

    app.reset_for_repository_change();
    assert!(!app.branches.branch_dialog_open);
    assert!(!app.branches.tag_dialog_open);
    assert!(app.dialogs.commit_confirmation.is_none());
    assert!(!app.tracking_blocked_by_dialog());
}
