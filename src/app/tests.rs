use super::*;
use crate::app::operation::OperationKind;
use crate::test_support::SYSTEM_GIT;
use eframe::egui::{self, epaint::ClippedShape, Rect, Vec2};

#[test]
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

#[test]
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

#[cfg(not(target_os = "macos"))]
fn shortcut_frame(
    app: &mut SannyGitApp,
    context: &egui::Context,
    key: egui::Key,
    modifiers: egui::Modifiers,
    repeat: bool,
) {
    let mut output = context.run_ui(egui::RawInput::default(), |ui| {
        // Inject after egui's input preprocessing, which derives repeat from held keys.
        ui.input_mut(|input| {
            input.events.push(egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat,
                modifiers,
            });
        });
        app.handle_shortcuts(ui.ctx());
        let id = egui::Id::unique("commit.message");
        if ui.memory(|memory| memory.focused() == Some(id)) {
            ui.add(egui::TextEdit::multiline(&mut app.workspace.commit.message).id(id));
        }
    });
    output.textures_delta.clear();
}

#[cfg(not(target_os = "macos"))]
#[test]
fn shortcuts_match_exact_modifiers_ignore_repeats_and_respect_disabled_actions() {
    use egui::{Key, Modifiers};
    for (modifiers, repeat, open, clone) in [
        (Modifiers::CTRL, false, true, false),
        (Modifiers::CTRL.plus(Modifiers::SHIFT), false, false, true),
        (Modifiers::CTRL.plus(Modifiers::ALT), false, false, false),
        (Modifiers::CTRL, true, false, false),
    ] {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        shortcut_frame(
            &mut app,
            &egui::Context::default(),
            Key::O,
            modifiers,
            repeat,
        );
        assert_eq!(app.repository_list.open_dialog, open);
        assert_eq!(app.manager.dialog == Some(RepositoryDialog::Clone), clone);
    }
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let (_sender, receiver) = mpsc::channel();
    app.tasks.worker = Some(receiver.into());
    shortcut_frame(
        &mut app,
        &egui::Context::default(),
        Key::O,
        Modifiers::CTRL.plus(Modifiers::SHIFT),
        false,
    );
    assert!(app.manager.dialog.is_none());
}

#[cfg(not(target_os = "macos"))]
#[test]
fn shortcuts_do_not_escape_dialogs_or_text_editors() {
    for blocker in 0..4 {
        let context = egui::Context::default();
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        match blocker {
            0 => app.manager.dialog = Some(RepositoryDialog::Group),
            1 => app.settings.settings_window.open = true,
            2 => app
                .workspace
                .error_dialogs
                .pending
                .push_back("Failure".into()),
            _ => {
                let mut text = String::new();
                let id = egui::Id::unique("shortcut.text");
                let mut output = context.run_ui(egui::RawInput::default(), |ui| {
                    ui.memory_mut(|memory| memory.request_focus(id));
                    ui.add(egui::TextEdit::singleline(&mut text).id(id));
                });
                output.textures_delta.clear();
                assert!(context.text_edit_focused());
            }
        }
        shortcut_frame(
            &mut app,
            &context,
            egui::Key::O,
            egui::Modifiers::CTRL,
            false,
        );
        assert!(!app.repository_list.open_dialog, "blocker {blocker}");
    }
}

#[test]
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
}

#[cfg(not(target_os = "macos"))]
#[test]
fn commit_shortcut_works_from_message_editor_without_repeating() {
    let repo = crate::test_support::TempRepo::new();
    repo.write("file", "shortcut commit\n");
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.workspace.commit.message = "Commit using keyboard".into();
    let context = egui::Context::default();
    let mut output = context.run_ui(egui::RawInput::default(), |ui| {
        let id = egui::Id::unique("commit.message");
        ui.memory_mut(|memory| memory.request_focus(id));
        ui.add(egui::TextEdit::multiline(&mut app.workspace.commit.message).id(id));
    });
    output.textures_delta.clear();
    assert!(context.text_edit_focused());
    shortcut_frame(
        &mut app,
        &context,
        egui::Key::K,
        egui::Modifiers::CTRL,
        true,
    );
    assert!(!app.busy());
    shortcut_frame(
        &mut app,
        &context,
        egui::Key::K,
        egui::Modifiers::CTRL,
        false,
    );
    assert!(app.busy());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while app.busy() {
        assert!(std::time::Instant::now() < deadline);
        app.poll_worker();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert_eq!(
        repo.git(&["log", "-1", "--format=%s"]).trim(),
        "Commit using keyboard"
    );
}

#[test]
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

#[test]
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

fn deliver(app: &mut SannyGitApp, result: WorkerResult) {
    let (sender, receiver) = mpsc::channel();
    app.tasks.worker = Some(receiver.into());
    sender.send(result).ok().unwrap();
    app.poll_worker();
}

#[test]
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
        branch: "real-branch".into(),
        head: String::new(),
        changes,
        sequencing: Default::default(),
        merging: false,
        merge_message: None,
    };
    deliver(&mut app, WorkerResult::Repository(Ok(snapshot)));
    assert_eq!(
        app.workspace.changes[app.workspace.selection.active].path,
        selected
    );
    assert_eq!(app.branches.current_branch, "real-branch");
    assert!(app.workspace.history.commits.is_empty());
}

#[test]
fn changing_selection_hides_previous_diff_and_discards_late_result() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Dark);
    app.workspace.changes = crate::mock_data::changes();
    app.workspace.selection.active = 0;
    app.workspace.loaded_diff = Some(0);
    app.workspace.diff_preview = Some(crate::models::DiffPreview::new("+old"));
    assert!(app.selected_diff().is_some());
    app.workspace.selection.active = 1;
    assert!(app.selected_diff().is_none());
    deliver(
        &mut app,
        WorkerResult::Diff {
            index: 0,
            result: Err("stale error".into()),
        },
    );
    assert!(app.workspace.error.is_none());
    assert!(app.selected_diff().is_none());
}

#[test]
fn cancelling_generation_preserves_draft_and_discards_late_results() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.workspace.commit.message = "Existing draft".into();
    let cancel = Arc::new(AtomicBool::new(false));
    app.workspace.commit.generation_cancel = Some(cancel.clone());
    app.workspace.commit.generating_message = true;
    let (sender, receiver) = mpsc::channel();
    app.tasks.generation_worker = Some(receiver.into());
    sender
        .send(commit_message_result(Ok("Already queued response".into())))
        .unwrap();
    app.cancel_commit_message_generation();
    assert!(cancel.load(Ordering::Relaxed));
    assert!(!app.busy());
    assert!(!app.workspace.commit.generating_message);
    assert!(app.workspace.commit.generation_cancel.is_none());
    assert_eq!(app.workspace.commit.message, "Existing draft");
    assert!(app.workspace.error.is_none());
    assert_eq!(app.workspace.status, "Commit message generation cancelled");
    assert!(sender
        .send(commit_message_result(Ok("Late response".into())))
        .is_err());

    // A new generation can finish normally; the old sender is isolated.
    app.workspace.commit.generating_message = true;
    deliver(&mut app, commit_message_result(Ok("New response".into())));
    assert_eq!(app.workspace.commit.message, "New response");
}

#[test]
fn cancelling_generation_does_not_cancel_other_workers() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let (_sender, receiver) = mpsc::channel();
    app.tasks.worker = Some(receiver.into());
    app.workspace.status = "Loading repository".into();
    app.cancel_commit_message_generation();
    assert!(app.busy());
    assert_eq!(app.workspace.status, "Loading repository");
}

#[test]
fn generated_commit_message_updates_draft_and_errors_preserve_it() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.workspace.commit.message = "Existing draft".into();
    app.workspace.commit.generating_message = true;
    deliver(
        &mut app,
        commit_message_result(Ok("Generated message".into())),
    );
    assert_eq!(app.workspace.commit.message, "Generated message");
    assert_eq!(app.workspace.status, "Commit message generated");
    assert!(!app.workspace.commit.generating_message);

    app.workspace.commit.generating_message = true;
    deliver(
        &mut app,
        commit_message_result(Err("Provider unavailable".into())),
    );
    assert_eq!(app.workspace.commit.message, "Generated message");
    assert_eq!(app.workspace.error.as_deref(), Some("Provider unavailable"));
    assert!(!app.workspace.commit.generating_message);
}

#[test]
fn staged_mode_gates_commit_preview_and_generation_but_allows_message_only_amend() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    assert_eq!(app.workspace.commit.contents, git::CommitContents::All);
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.workspace.commit.message = "Draft".into();
    app.workspace.changes = crate::mock_data::changes();
    for change in &mut app.workspace.changes {
        change.staged = false;
        change.kind = crate::models::ChangeKind::Modified;
    }
    app.workspace.commit.contents = git::CommitContents::Staged;
    assert!(app.commit_blocker().unwrap().contains("no staged"));
    assert!(app
        .generate_commit_message_blocker()
        .unwrap()
        .contains("no staged"));
    app.workspace.changes[0].staged = true;
    assert!(app.commit_blocker().is_none());
    assert!(app.generate_commit_message_blocker().is_none());
    app.workspace.changes.clear();
    app.workspace.commit.amend = true;
    app.workspace.commit.amend_head = Some("a".repeat(40));
    assert!(app.commit_blocker().is_none());
    assert!(app.generate_commit_message_blocker().is_some());
    assert_eq!(app.workspace.commit.message, "Draft");
}

#[test]
fn generation_requires_files_in_the_selected_mode_even_when_amending() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.workspace.commit.message = "Draft".into();
    for amend in [false, true] {
        app.workspace.commit.amend = amend;
        app.workspace.commit.amend_head = amend.then(|| "a".repeat(40));
        for mode in [git::CommitContents::All, git::CommitContents::Staged] {
            app.workspace.commit.contents = mode;
            app.workspace.changes.clear();
            assert!(app.generate_commit_message_blocker().is_some());
            app.generate_commit_message();
            assert!(!app.busy());
            assert!(!app.workspace.commit.generating_message);
            assert_eq!(app.workspace.commit.message, "Draft");

            app.workspace.changes = crate::mock_data::changes();
            for change in &mut app.workspace.changes {
                change.staged = false;
            }
            assert_eq!(
                app.generate_commit_message_blocker().is_none(),
                mode == git::CommitContents::All
            );
            app.workspace.changes[0].staged = true;
            assert!(app.generate_commit_message_blocker().is_none());
        }
    }
}

#[test]
fn commit_and_generation_accept_unstaged_and_untracked_files() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    assert!(app.commit_blocker().is_some());
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.workspace.changes = crate::mock_data::changes();
    app.workspace.commit.message = "Message".into();
    assert!(app.commit_blocker().unwrap().contains("Refresh"));
    app.set_view_current(true);
    for change in &mut app.workspace.changes {
        change.staged = false;
    }
    assert!(app.commit_blocker().is_none());
    assert!(app.generate_commit_message_blocker().is_none());
    for change in &mut app.workspace.changes {
        change.kind = crate::models::ChangeKind::Untracked;
    }
    assert!(app.commit_blocker().is_none());
    assert!(app.generate_commit_message_blocker().is_none());
    let changes = std::mem::take(&mut app.workspace.changes);
    assert!(app.commit_blocker().is_some());
    assert!(app.generate_commit_message_blocker().is_some());
    app.workspace.changes = changes;
    app.workspace.changes[0].kind = crate::models::ChangeKind::Modified;
    app.workspace.commit.message = " \n\t".into();
    assert!(app.commit_blocker().unwrap().contains("message"));
    app.create_commit();
    assert!(!app.busy());
    app.workspace.commit.message = "Valid message".into();
    assert!(app.commit_blocker().is_none());
    app.workspace.changes[0].staged = true;
    assert!(app.staging_allowed(0, false));
    app.workspace.changes[0].kind = crate::models::ChangeKind::Conflicted;
    assert!(app.commit_blocker().unwrap().contains("conflicts"));
    assert!(!app.staging_allowed(0, true));
    assert!(!app.staging_allowed(0, false));
}

#[test]
fn amend_loads_head_message_restores_draft_and_allows_rewording() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    assert!(app.amend_blocker().is_some());
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.branches.current = true;
    assert!(app.amend_blocker().unwrap().contains("no commit"));
    app.branches.branch_head_exists = true;
    assert!(app.amend_blocker().is_none());
    app.workspace.commit.message = "Draft".into();
    deliver(
        &mut app,
        WorkerResult::AmendMessage(Err("Cannot read HEAD".into())),
    );
    assert_eq!(app.workspace.commit.message, "Draft");
    assert!(!app.workspace.commit.amend);
    deliver(
        &mut app,
        WorkerResult::AmendMessage(Ok(("a".repeat(40), "Last message\n\nBody".into()))),
    );
    assert!(app.workspace.commit.amend);
    assert_eq!(app.workspace.commit.message, "Last message\n\nBody");
    assert!(app.workspace.changes.is_empty());
    assert!(app.commit_blocker().is_none());
    app.workspace.commit.message = "Edited message".into();
    app.set_amend(false);
    assert_eq!(app.workspace.commit.message, "Draft");
    assert!(!app.workspace.commit.amend);
    assert!(app.workspace.commit.amend_head.is_none());
    assert!(app.commit_blocker().unwrap().contains("no changes"));
}

#[test]
fn skipped_push_and_sync_preserve_errors_for_modal_reporting() {
    for operation in [
        crate::remotes::Operation::Push,
        crate::remotes::Operation::Sync,
    ] {
        for skip in [false, true] {
            for failed in [false, true] {
                for refresh_failed in [false, true] {
                    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
                    app.repository_list.repositories = vec![Repository {
                        name: "test".into(),
                        path: "/test".into(),
                    }];
                    app.repository_list.selected_repository = 0;
                    app.settings.skip_push_confirmation =
                        skip && operation == crate::remotes::Operation::Push;
                    app.settings.preferences.skip_sync_confirmation =
                        skip && operation == crate::remotes::Operation::Sync;
                    app.dialogs.network_dialog = Some(RemoteDialog {
                        operation,
                        state: Some(crate::remotes::State {
                            remotes: vec!["origin".into()],
                            branch: Some("main".into()),
                            upstream_remote: Some("origin".into()),
                            upstream_ref: Some("main".into()),
                            ..Default::default()
                        }),
                        remote: "origin".into(),
                        branch: "main".into(),
                        set_upstream: false,
                        force_with_lease: false,
                        dont_show_again: false,
                        pull: Default::default(),
                    });
                    assert_eq!(app.remote_confirmation_hidden(), skip);
                    app.set_view_current(true);
                    assert!(app.remote_allowed());
                    let (_sender, receiver) = mpsc::channel();
                    app.tasks.worker = Some(receiver.into());
                    assert_eq!(app.modal_dialog_open(), !skip);
                    assert!(!app.remote_allowed());
                    deliver(
                        &mut app,
                        WorkerResult::Operation {
                            committed: false,
                            kind: operation.into(),
                            outcome: if failed {
                                Err("Rejected".into())
                            } else {
                                Ok(())
                            },
                            snapshot: if refresh_failed {
                                Err("Refresh failed".into())
                            } else {
                                Ok(git::Snapshot {
                                    repository: Repository {
                                        name: "test".into(),
                                        path: "/test".into(),
                                    },
                                    branch: "main".into(),
                                    head: String::new(),
                                    changes: vec![],
                                    sequencing: Default::default(),
                                    merging: false,
                                    merge_message: None,
                                })
                            },
                        },
                    );
                    assert_eq!(app.dialogs.network_dialog.is_some(), !skip && failed);
                    assert_eq!(app.workspace.error.is_some(), failed || refresh_failed);
                    assert_eq!(app.modal_dialog_open(), failed || refresh_failed);
                    if !failed {
                        assert!(app
                            .workspace
                            .status
                            .starts_with(OperationKind::from(operation).message()));
                        assert!(!app.workspace.status.contains("Push failed"));
                    }
                }
            }
        }
    }
}

#[test]
fn network_dialogs_keep_geometry_through_loading_errors_retry_and_cancellation() {
    use eframe::egui::{Context, Id, Pos2, RawInput};
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for style in [InterfaceStyle::Classic, InterfaceStyle::Modern] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                for operation in [
                    crate::remotes::Operation::Sync,
                    crate::remotes::Operation::Fetch,
                    crate::remotes::Operation::Pull,
                    crate::remotes::Operation::Push,
                ] {
                    let ctx = Context::default();
                    crate::theme::install_fonts(&ctx);
                    egui_extras::install_image_loaders(&ctx);
                    theme.apply(&ctx);
                    let mut app = SannyGitApp::with_theme(theme);
                    app.settings.interface_style = style;
                    app.dialogs.network_dialog = Some(RemoteDialog {
                        operation,
                        state: None,
                        remote: String::new(),
                        branch: String::new(),
                        set_upstream: false,
                        force_with_lease: false,
                        dont_show_again: false,
                        pull: Default::default(),
                    });
                    let mut baseline = None;
                    let mut button_positions = None;
                    let (sender, receiver) = mpsc::channel();
                    app.tasks.worker = Some(receiver.into());
                    for stage in 0..6 {
                        match stage {
                            1 => {
                                app.tasks.worker = None;
                                let dialog = app.dialogs.network_dialog.as_mut().unwrap();
                                dialog.remote = "origin".into();
                                dialog.branch = "main".into();
                                dialog.state = Some(crate::remotes::State {
                                    remotes: vec!["origin".into()],
                                    branch: Some("main".into()),
                                    ..Default::default()
                                });
                            }
                            2 => {
                                app.workspace.error = Some("Network request failed. ".repeat(100));
                            }
                            3 => {
                                app.workspace.error = None;
                                let (_sender, receiver) = mpsc::channel();
                                app.tasks.worker = Some(receiver.into());
                                app.manager.cancel = Some(Arc::new(AtomicBool::new(false)));
                                app.workspace.status = "Network operation in progress…".into();
                            }
                            4 => {
                                app.cancel_repository_job();
                                assert!(app.busy());
                                assert!(!app.remote_allowed());
                                assert!(app
                                    .manager
                                    .cancel
                                    .as_ref()
                                    .unwrap()
                                    .load(Ordering::Relaxed));
                            }
                            5 => {
                                app.tasks.worker = None;
                                app.manager.cancel = None;
                                app.workspace.error = Some("Operation cancelled; verify local and remote state before retrying".into());
                            }
                            _ => {}
                        }
                        for frame in 0..4 {
                            let mut output = ctx.run_ui(
                                RawInput {
                                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                                    ..Default::default()
                                },
                                |ui| ui::show(ui, &mut app),
                            );
                            output.textures_delta.clear();
                            if frame < 3 {
                                continue;
                            }
                            if stage == 1 && operation == crate::remotes::Operation::Pull {
                                let labels = output
                                    .shapes
                                    .iter()
                                    .filter_map(|shape| match &shape.shape {
                                        egui::Shape::Text(text) => Some(text),
                                        _ => None,
                                    })
                                    .collect::<Vec<_>>();
                                for expected in [
                                    "Pull commits from a remote repository",
                                    "Fetch From:",
                                    "Options",
                                    "Fetch Only",
                                ] {
                                    assert!(
                                        labels.iter().any(|text| text.galley.job.text == expected),
                                        "Missing Pull control: {expected}"
                                    );
                                }
                                for removed in [
                                    "Local branch:",
                                    "Remote branch:",
                                    "Cancellation does not roll back",
                                ] {
                                    assert!(!labels.iter().any(|text| text
                                        .galley
                                        .job
                                        .text
                                        .contains(removed)));
                                }
                            }
                            let rect = ctx
                                .memory(|memory| memory.area_rect(Id::unique("remote.operation")))
                                .unwrap();
                            assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(rect));
                            if let Some(before) = baseline {
                                assert_eq!(rect, before, "Dialog changed at stage {stage}: {operation:?} {theme:?} {style:?} {size:?}");
                            } else {
                                baseline = Some(rect);
                            }
                            let buttons = output
                                .shapes
                                .iter()
                                .filter_map(|shape| match &shape.shape {
                                    egui::Shape::Text(text)
                                        if text.galley.job.text == "Cancel"
                                            || text.galley.job.text == operation.label() =>
                                    {
                                        Some((text.galley.job.text.clone(), text.pos))
                                    }
                                    _ => None,
                                })
                                .collect::<Vec<_>>();
                            if let Some(before) = &button_positions {
                                assert_eq!(
                                    &buttons, before,
                                    "Buttons moved at stage {stage}: {operation:?}"
                                );
                            } else {
                                button_positions = Some(buttons);
                            }
                        }
                    }
                    drop(sender);
                }
            }
        }
    }
}

#[test]
fn operation_outcomes_remain_distinct_from_refresh_and_cancellation() {
    for success in [
        OperationKind::CommitCreated,
        OperationKind::CommitAmended,
        OperationKind::Fetch,
        OperationKind::Pull,
        OperationKind::Push,
    ] {
        for failed in [false, true] {
            for refresh_failed in [false, true] {
                for cancelled in [false, true] {
                    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
                    app.repository_list.repositories = crate::mock_data::repositories();
                    app.repository_list.selected_repository = 0;
                    app.workspace.changes = crate::mock_data::changes();
                    app.workspace.selection.active = 2;
                    app.workspace.history.commits = crate::mock_data::commits();
                    app.workspace.history.selected_commit =
                        Some(app.workspace.history.commits[1].hash.clone());
                    let selected_commit = app.workspace.history.selected_commit.clone();
                    let selected_path = app.workspace.changes[2].path.clone();
                    app.workspace.commit.message = "Keep on failure".into();
                    app.set_view_current(false);
                    app.manager.cancel = Some(Arc::new(AtomicBool::new(false)));
                    if cancelled {
                        app.cancel_repository_job();
                    }
                    let snapshot = if refresh_failed {
                        Err("Refresh diagnostic".into())
                    } else {
                        Ok(git::Snapshot {
                            repository: Repository {
                                name: app.repository_list.repositories[0].name.clone(),
                                path: app.repository_list.repositories[0].path.clone(),
                            },
                            branch: "main".into(),
                            head: String::new(),
                            changes: crate::mock_data::changes(),
                            sequencing: Default::default(),
                            merging: false,
                            merge_message: None,
                        })
                    };
                    deliver(
                        &mut app,
                        WorkerResult::Operation {
                            committed: !failed
                                && matches!(
                                    success,
                                    OperationKind::CommitCreated | OperationKind::CommitAmended
                                ),
                            kind: success,
                            outcome: if failed {
                                Err("Operation diagnostic".into())
                            } else {
                                Ok(())
                            },
                            snapshot,
                        },
                    );
                    assert_eq!(app.view_is_current(), !refresh_failed);
                    assert_eq!(app.workspace.history.selected_commit, selected_commit);
                    assert_eq!(
                        app.workspace.changes[app.workspace.selection.active].path,
                        selected_path
                    );
                    assert_eq!(
                        app.workspace.commit.message.is_empty(),
                        !failed
                            && matches!(
                                success,
                                OperationKind::CommitCreated | OperationKind::CommitAmended
                            )
                    );
                    if failed {
                        assert!(app
                            .workspace
                            .error
                            .as_deref()
                            .unwrap()
                            .contains("Operation diagnostic"));
                        if cancelled {
                            assert!(app.workspace.status.starts_with("Cancellation requested"));
                            assert!(app
                                .workspace
                                .error
                                .as_deref()
                                .unwrap()
                                .contains("does not roll back"));
                        } else {
                            assert!(app.workspace.status.starts_with("Operation failed"));
                        }
                    } else {
                        assert!(app.workspace.status.starts_with(success.message()));
                    }
                    if refresh_failed {
                        assert!(app
                            .workspace
                            .error
                            .as_deref()
                            .unwrap()
                            .contains("Refresh diagnostic"));
                        assert!(app.workspace.status.contains("refresh required"));
                    } else if !failed {
                        assert!(app.workspace.error.is_none());
                    }
                }
            }
        }
    }
}

#[test]
fn operation_errors_keep_draft_and_success_restores_normal_draft_even_if_refresh_fails() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.workspace.commit.message = "Keep draft".into();
    app.workspace.commit.amend = true;
    app.workspace.commit.amend_head = Some("a".repeat(40));
    app.workspace.commit.amend_draft = Some("Original draft".into());
    app.set_view_current(false);
    deliver(
        &mut app,
        WorkerResult::Operation {
            committed: false,
            kind: OperationKind::IndexUpdated,
            outcome: Err("Hook rejected commit".into()),
            snapshot: Err("Refresh failed".into()),
        },
    );
    assert_eq!(app.workspace.commit.message, "Keep draft");
    assert!(app.workspace.commit.amend);
    assert!(app.workspace.commit.amend_head.is_some());
    assert!(app.workspace.error.as_deref().unwrap().contains("Hook"));
    assert!(!app.view_is_current());
    deliver(
        &mut app,
        WorkerResult::Operation {
            committed: true,
            kind: OperationKind::CommitCreated,
            outcome: Ok(()),
            snapshot: Err("Refresh failed".into()),
        },
    );
    assert_eq!(app.workspace.commit.message, "Original draft");
    assert!(!app.workspace.commit.amend);
    assert!(app.workspace.commit.amend_head.is_none());
    assert!(app.workspace.commit.amend_draft.is_none());
    assert!(app.workspace.error.as_deref().unwrap().contains("refresh"));
    assert!(!app.view_is_current());
    assert!(app.commit_blocker().is_some());
}

#[test]
fn history_errors_retain_rows_and_late_commit_previews_are_discarded() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.workspace.history.commits = crate::mock_data::commits();
    app.set_view_current(true);
    let selected = app.workspace.history.commits[0].hash.clone();
    app.select_commit(selected.clone());
    let path = app.repository_list.repositories[0].path.clone();
    let count = app.workspace.history.commits.len();
    let preview_path = app.repository_list.repositories[0].path.clone();
    let preview_generation = app.workspace.history.commit_preview_generation;
    app.workspace.history.selected_commit_file = Some("root".into());
    deliver(
        &mut app,
        WorkerResult::History {
            path: "other-repository".into(),
            all: false,
            generation: 0,
            append: false,
            result: Err("Late history result".into()),
        },
    );
    assert_eq!(app.workspace.history.commits.len(), count);
    deliver(
        &mut app,
        WorkerResult::History {
            path,
            all: false,
            generation: 0,
            append: false,
            result: Err("Cannot read history".into()),
        },
    );
    assert_eq!(app.workspace.history.commits.len(), count);
    assert!(app.workspace.history.history_error.is_some());
    assert!(app.view_is_current());
    deliver(
        &mut app,
        WorkerResult::CommitPatch {
            path: preview_path.clone(),
            file: "root".into(),
            generation: preview_generation,
            hash: "old selection".into(),
            result: Err("Stale preview".into()),
        },
    );
    assert!(app.workspace.history.commit_preview_error.is_none());
    assert!(app.workspace.history.commit_preview.is_none());
    deliver(
        &mut app,
        WorkerResult::CommitPatch {
            path: preview_path.clone(),
            file: "root".into(),
            generation: preview_generation,
            hash: selected,
            result: Ok(crate::models::DiffPreview::new(
                "@@ -0,0 +1 @@\n+commit preview",
            )),
        },
    );
    assert_eq!(
        app.workspace.history.commit_preview.as_ref().unwrap().added,
        1
    );
}

#[test]
fn rename_requires_fresh_local_target_and_retains_draft_on_failure() {
    use crate::menu::MenuAction;
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.branches.entries = crate::mock_data::refs();
    app.branches.selected_branch = "refs/heads/develop".into();
    app.set_view_current(true);
    assert!(!app.menu_action_enabled(MenuAction::RenameBranch));
    app.branches.current = true;
    assert!(app.menu_action_enabled(MenuAction::RenameBranch));
    app.open_rename_branch();
    assert!(app.rename_branch_blocker().is_some()); // unchanged name
    app.branches.rename_branch_dialog.as_mut().unwrap().name = "renamed".into();
    app.workspace.changes = crate::mock_data::changes();
    assert!(app.rename_branch_blocker().is_none()); // dirty files are allowed
    app.branches.selected_branch = "refs/tags/v1.0.0".into();
    assert!(!app.menu_action_enabled(MenuAction::RenameBranch));
    assert!(app.rename_branch_blocker().is_none()); // dialog keeps its source
    deliver(
        &mut app,
        WorkerResult::Operation {
            committed: false,
            kind: OperationKind::BranchRenamed,
            outcome: Err("Cannot rename".into()),
            snapshot: Err("Refresh failed".into()),
        },
    );
    assert_eq!(
        app.branches.rename_branch_dialog.as_ref().unwrap().name,
        "renamed"
    );
    assert!(app.rename_branch_blocker().is_some());
    deliver(
        &mut app,
        WorkerResult::Operation {
            committed: false,
            kind: OperationKind::BranchRenamed,
            outcome: Ok(()),
            snapshot: Err("Refresh failed".into()),
        },
    );
    assert!(app.branches.rename_branch_dialog.is_none());
    assert_eq!(app.branches.selected_branch, "refs/heads/renamed");
}

#[test]
fn tag_creation_requires_fresh_state_and_keeps_draft_on_failure() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.branches.new_tag_name = "release/new".into();
    app.branches.new_tag_message = "Release details".into();
    app.branches.tag_dialog_open = true;
    app.set_view_current(true);
    assert!(app.create_tag_blocker().is_some());
    app.branches.current = true;
    assert!(app.create_tag_blocker().is_some());
    app.branches.branch_head_exists = true;
    app.workspace.changes = crate::mock_data::changes();
    assert!(app.create_tag_blocker().is_none());
    deliver(
        &mut app,
        WorkerResult::Operation {
            committed: false,
            kind: OperationKind::TagCreated,
            outcome: Err("Tag exists".into()),
            snapshot: Err("Refresh failed".into()),
        },
    );
    assert!(app.branches.tag_dialog_open);
    assert_eq!(app.branches.new_tag_name, "release/new");
    assert_eq!(app.branches.new_tag_message, "Release details");
    assert!(app.create_tag_blocker().is_some());
    deliver(
        &mut app,
        WorkerResult::Operation {
            committed: false,
            kind: OperationKind::TagCreated,
            outcome: Ok(()),
            snapshot: Err("Refresh failed".into()),
        },
    );
    assert!(!app.branches.tag_dialog_open);
    assert!(app.branches.new_tag_name.is_empty());
    assert!(app.branches.new_tag_message.is_empty());
    assert_eq!(app.branches.selected_branch, "refs/tags/release/new");
}

#[test]
fn branch_actions_require_fresh_refs_and_allow_local_changes() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.branches.entries = crate::mock_data::refs();
    app.branches.selected_branch = "refs/heads/develop".into();
    app.set_view_current(true);
    app.branches.branch_head_exists = true;
    app.branches.new_branch_name = "feature/new".into();
    assert!(app.switch_branch_blocker().is_some());
    app.branches.current = true;
    assert!(app.switch_branch_blocker().is_none());
    assert!(app.create_branch_blocker().is_none());
    app.workspace.changes = crate::mock_data::changes();
    assert!(app.switch_branch_blocker().is_none());
    assert!(app.create_branch_blocker().is_none());
    assert!(app.branches.switch_to_new_branch);
    app.branches.branch_head_exists = false;
    assert!(app
        .create_branch_blocker()
        .unwrap()
        .contains("first commit"));
    app.workspace.changes.clear();
    app.branches.selected_branch = "refs/tags/v1.0.0".into();
    assert!(app.switch_branch_blocker().is_none());
}

#[test]
fn remote_checkout_uses_current_tracking_branch_or_shows_choices() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.branches.entries = crate::mock_data::refs();
    app.set_view_current(true);
    app.branches.current = true;
    let remote = app
        .branches
        .entries
        .iter()
        .find(|r| r.kind == crate::models::RefKind::Remote)
        .unwrap();
    let remote_name = remote.name.clone();
    app.branches.selected_branch = remote.full_name.clone();
    let local = app
        .branches
        .entries
        .iter_mut()
        .find(|r| r.kind == crate::models::RefKind::Local)
        .unwrap();
    local.upstream = Some(remote_name);
    local.current = true;
    let local_ref = local.full_name.clone();
    app.switch_branch();
    assert_eq!(app.branches.selected_branch, local_ref);
    assert!(app.branches.remote_checkout.is_none() && !app.busy());
    app.branches.selected_branch = "refs/remotes/origin/new-topic".into();
    app.branches.entries.push(crate::models::BranchRef {
        full_name: app.branches.selected_branch.clone(),
        tag_subject: None,
        name: "origin/new-topic".into(),
        hash: "a".repeat(40),
        upstream: None,
        upstream_remote: None,
        upstream_delta: None,
        upstream_gone: false,
        worktree_path: None,
        kind: crate::models::RefKind::Remote,
        current: false,
    });
    app.switch_branch();
    let dialog = app.branches.remote_checkout.as_ref().unwrap();
    assert_eq!(dialog.new_name, "new-topic");
    assert_eq!(dialog.mode, 1);
    assert!(!app.busy());
}

#[test]
fn branch_reload_keeps_controls_and_loaded_content_stable() {
    use crate::test_support::TempRepo;
    use std::time::{Duration, Instant};

    let repo = TempRepo::new();
    repo.write("file", "base\n");
    repo.git(&["add", "file"]);
    repo.git(&["commit", "-m", "base"]);
    repo.write("file", "changed\n");
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for style in [InterfaceStyle::Classic, InterfaceStyle::Modern] {
            for size in [Vec2::new(1100.0, 700.0), Vec2::new(1536.0, 1024.0)] {
                let mut app = SannyGitApp::with_theme(theme);
                app.settings.interface_style = style;
                app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
                app.workspace.history.history_pending = false;
                app.workspace.history.history_loading = false;
                app.branches.pending = false;
                app.branches.loading = false;
                app.branches.current = true;
                let refs = crate::branches::load(&SYSTEM_GIT, &repo.0).unwrap();
                app.branches.branch_head_exists = refs.has_head;
                app.branches.entries = refs.refs;
                app.workspace.loaded_diff = Some(app.workspace.selection.active);
                app.workspace.diff_preview = Some(crate::models::DiffPreview::new("+changed"));
                app.workspace.commit.message = "Keep this draft".into();
                let preview = app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr();
                let history_generation = app.workspace.history.history_session.generation;
                let ctx = egui::Context::default();
                crate::theme::install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                theme.apply_style(&ctx, style);
                let mut render = || {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| crate::ui::show(ui, &mut app),
                    );
                    output.textures_delta.clear();
                    output.shapes
                };
                render();
                let before = render();
                // Capture the same labels, positions and colors through the real read.
                let labels = |shapes: &[ClippedShape]| {
                    shapes
                        .iter()
                        .filter_map(|shape| match &shape.shape {
                            egui::Shape::Text(text) => {
                                Some((text.galley.job.text.clone(), text.pos, text.fallback_color))
                            }
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                };
                let before = labels(&before);
                app.reload_refs();
                app.load_refs();
                assert!(app.branches.worker.is_some());
                let deadline = Instant::now() + Duration::from_secs(10);
                loop {
                    assert!(!app.busy());
                    assert!(app.view_is_current() && app.branches.current);
                    assert!(
                        !app.workspace.history.history_pending
                            && !app.workspace.history.history_loading
                    );
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| crate::ui::show(ui, &mut app),
                    );
                    assert_eq!(labels(&output.shapes), before);
                    output.textures_delta.clear();
                    if app.branches.worker.is_none() {
                        break;
                    }
                    assert!(Instant::now() < deadline, "Ref reload timed out");
                    app.poll_refs();
                    std::thread::sleep(Duration::from_millis(10));
                }
                assert!(!app.branches.loading && !app.branches.pending);
                assert_eq!(app.workspace.commit.message, "Keep this draft");
                assert_eq!(
                    app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr(),
                    preview
                );
                assert_eq!(
                    app.workspace.history.history_session.generation,
                    history_generation
                );
            }
        }
    }
}

#[test]
fn disconnected_view_readers_keep_drafts_and_report_modal_errors() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.workspace.commit.message = "Keep draft".into();
    app.workspace.changes = crate::mock_data::changes();
    app.workspace.history.history_loading = true;
    for slot in [
        &mut app.workspace.history.history_worker,
        &mut app.tasks.diff_worker,
        &mut app.workspace.history.commit_preview_worker,
    ] {
        let (sender, receiver) = mpsc::channel();
        *slot = Some(receiver.into());
        drop(sender);
    }
    app.poll_view_reads();
    assert!(!app.workspace.history.history_loading && !app.busy());
    assert!(
        app.workspace.history.history_error.is_some()
            && app.workspace.history.commit_preview_error.is_some()
    );
    assert!(app.workspace.error.is_some());
    assert!(!app.workspace.changes.is_empty());
    assert_eq!(app.workspace.commit.message, "Keep draft");
    app.collect_errors();
    assert!(!app.workspace.error_dialogs.pending.is_empty());
}

#[test]
fn pull_keeps_the_selected_diff_visible_until_its_replacement_is_ready() {
    let repo = crate::test_support::TempRepo::new();
    repo.write("selected.txt", "old contents\n");
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    let ctx = egui::Context::default();

    app.load_selected_diff(&ctx);
    let first_result = app
        .tasks
        .diff_worker
        .take()
        .unwrap()
        .recv_timeout(std::time::Duration::from_secs(10))
        .unwrap();
    app.apply_worker_result(first_result);
    let old_preview = app.selected_diff().unwrap().lines.as_ptr();

    repo.write("selected.txt", "new contents\n");
    repo.write("earlier.txt", "another file\n");
    deliver(
        &mut app,
        WorkerResult::Operation {
            committed: false,
            kind: OperationKind::Pull,
            outcome: Ok(()),
            snapshot: git::load(&SYSTEM_GIT, &repo.0),
        },
    );
    assert_eq!(
        app.workspace.changes[app.workspace.selection.active].path,
        "selected.txt"
    );
    assert_eq!(app.selected_diff().unwrap().lines.as_ptr(), old_preview);

    app.load_selected_diff(&ctx);
    assert_eq!(app.workspace.status, "Pull complete");
    assert_eq!(app.selected_diff().unwrap().lines.as_ptr(), old_preview);
    let updated_result = app
        .tasks
        .diff_worker
        .take()
        .unwrap()
        .recv_timeout(std::time::Duration::from_secs(10))
        .unwrap();
    app.apply_worker_result(updated_result);
    assert!(app.selected_diff().is_some());
    assert!(app.workspace.changes[app.workspace.selection.active]
        .diff
        .contains("+new contents"));

    std::fs::remove_file(repo.0.join("selected.txt")).unwrap();
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    assert_eq!(
        app.workspace.changes[app.workspace.selection.active].path,
        "earlier.txt"
    );
    assert!(app.selected_diff().is_none());
}

#[test]
fn diff_reader_wakes_ui_after_publishing_result() {
    let app = SannyGitApp::with_theme(ThemeChoice::Light);
    let context = eframe::egui::Context::default();
    // Consume initial repaint requests so this wakeup comes from the reader.
    for _ in 0..3 {
        let mut output = context.run_ui(eframe::egui::RawInput::default(), |_| {});
        output.textures_delta.clear();
    }
    let (sender, wakeup) = mpsc::channel();
    context.set_request_repaint_callback(move |_| {
        let _ = sender.send(());
    });
    let receiver = app
        .spawn_reader(Some(context), |_| WorkerResult::Diff {
            index: 0,
            result: Ok(("+new".into(), crate::models::DiffPreview::new("+new"))),
        })
        .unwrap();
    wakeup
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap();
    assert!(matches!(
        receiver.try_recv(),
        Ok(WorkerResult::Diff {
            index: 0,
            result: Ok(_)
        })
    ));
}

#[test]
fn panel_reads_keep_repository_actions_available_and_reject_superseded_results() {
    use crate::{menu::MenuAction, test_support::TempRepo};
    use std::time::{Duration, Instant};

    let repo = TempRepo::new();
    repo.write("file", "base\n");
    repo.git(&["add", "file"]);
    repo.git(&["commit", "-m", "base"]);
    repo.write("file", "changed\n");
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for style in [InterfaceStyle::Classic, InterfaceStyle::Modern] {
            for size in [Vec2::new(1100.0, 700.0), Vec2::new(1536.0, 1024.0)] {
                let mut app = SannyGitApp::with_theme(theme);
                app.settings.interface_style = style;
                app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
                let refs = crate::branches::load(&SYSTEM_GIT, &repo.0).unwrap();
                app.branches.branch_head_exists = refs.has_head;
                app.branches.entries = refs.refs;
                app.branches.current = true;
                app.workspace.history.history_loading = false;
                app.workspace.history.history_pending = false;
                app.workspace.commit.message = "Keep draft".into();
                let actions = |app: &SannyGitApp| {
                    [
                        MenuAction::Stage,
                        MenuAction::Unstage,
                        MenuAction::Commit,
                        MenuAction::Fetch,
                        MenuAction::CreateBranch,
                        MenuAction::Open,
                    ]
                    .map(|action| app.menu_action_enabled(action))
                };
                let before = actions(&app);
                let ctx = egui::Context::default();
                crate::theme::install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                theme.apply_style(&ctx, style);
                let render = |app: &mut SannyGitApp| {
                    let mut toolbar_id = None;
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| {
                            toolbar_id = Some(
                                ui.scope_id()
                                    .with_salt(egui::IdSalt::new("working_tree.v3.toolbar")),
                            );
                            ui::show(ui, app);
                        },
                    );
                    output.textures_delta.clear();
                    let toolbar_rect = egui::PanelState::load(&ctx, toolbar_id.unwrap())
                        .expect("toolbar panel state")
                        .outer_rect;
                    output
                        .shapes
                        .into_iter()
                        .filter_map(|shape| match shape.shape {
                            egui::Shape::Text(text)
                                if toolbar_rect.contains(text.pos)
                                    && [
                                        "Pull", "Sync", "Push", "Stage", "Unstage", "Discard",
                                        "Stash", "Settings",
                                    ]
                                    .contains(&text.galley.job.text.as_str()) =>
                            {
                                Some((text.galley.job.text.clone(), text.pos, text.fallback_color))
                            }
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                };
                render(&mut app);
                let toolbar = render(&mut app);
                assert_eq!(toolbar.len(), 8);
                app.reload_history();
                app.load_history();
                app.load_selected_diff(&ctx);
                assert!(
                    app.workspace.history.history_worker.is_some()
                        && app.tasks.diff_worker.is_some()
                );
                let deadline = Instant::now() + Duration::from_secs(10);
                while app.workspace.history.history_worker.is_some()
                    || app.tasks.diff_worker.is_some()
                {
                    assert!(Instant::now() < deadline);
                    assert!(!app.busy());
                    assert_eq!(actions(&app), before);
                    assert_eq!(render(&mut app), toolbar);
                    app.poll_view_reads();
                    std::thread::sleep(Duration::from_millis(5));
                }
                assert!(app.selected_diff().unwrap().added > 0);
                assert!(app.workspace.changes[app.workspace.selection.active]
                    .diff
                    .contains("+changed"));
                app.select_commit(app.workspace.history.commits[0].hash.clone());
                for _ in 0..2 {
                    app.load_commit_preview();
                    assert!(app.workspace.history.commit_preview_worker.is_some());
                    while app.workspace.history.commit_preview_worker.is_some() {
                        assert!(Instant::now() < deadline);
                        assert!(!app.busy());
                        assert_eq!(actions(&app), before);
                        app.poll_view_reads();
                        std::thread::sleep(Duration::from_millis(5));
                    }
                }
                assert_eq!(
                    app.workspace.history.commit_files.as_ref().unwrap()[0].path,
                    "file"
                );
                assert!(app.workspace.history.commit_preview.as_ref().unwrap().added > 0);
                assert_eq!(app.workspace.commit.message, "Keep draft");

                app.reload_history();
                app.load_history();
                let cancel = app
                    .workspace
                    .history
                    .history_session
                    .cancel
                    .clone()
                    .unwrap();
                app.start_worker(|_| WorkerResult::Repository(Err("Read failed".into())));
                assert!(cancel.load(Ordering::Relaxed));
                assert!(
                    app.workspace.history.history_worker.is_none()
                        && app.workspace.history.history_pending
                );
                assert!(app.busy());
            }
        }
    }
}

#[test]
fn ref_reader_failure_and_superseding_operations_keep_previous_rows() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.branches.entries = crate::mock_data::refs();
    app.branches.current = true;
    let count = app.branches.entries.len();
    let (sender, receiver) = mpsc::channel();
    app.branches.worker = Some(receiver.into());
    app.branches.loading = true;
    drop(sender);
    app.poll_refs();
    assert!(!app.busy() && !app.branches.loading && !app.branches.current);
    assert!(app.branches.error.is_some());
    assert_eq!(app.branches.entries.len(), count);

    let (sender, receiver) = mpsc::channel();
    app.branches.worker = Some(receiver.into());
    assert!(app.start_worker(|_| WorkerResult::Repository(Err("Read failed".into()))));
    assert!(app.branches.worker.is_none() && app.branches.pending);
    assert!(sender
        .send(WorkerResult::Refs {
            path: app.repository_list.repositories[0].path.clone(),
            result: Err("Stale error".into()),
        })
        .is_err());
    assert_eq!(app.branches.entries.len(), count);
}

#[test]
fn branch_load_errors_keep_rows_but_disable_branch_actions() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.branches.entries = crate::mock_data::refs();
    app.set_view_current(true);
    app.branches.current = true;
    let count = app.branches.entries.len();
    deliver(
        &mut app,
        WorkerResult::Refs {
            path: "other repo".into(),
            result: Ok(crate::models::RefSnapshot {
                refs: Vec::new(),
                has_head: false,
            }),
        },
    );
    assert_eq!(app.branches.entries.len(), count);
    assert!(app.branches.current);
    let path = app.repository_list.repositories[0].path.clone();
    deliver(
        &mut app,
        WorkerResult::Refs {
            path,
            result: Err("Cannot read refs".into()),
        },
    );
    assert_eq!(app.branches.entries.len(), count);
    assert!(app.view_is_current());
    assert!(!app.branches.current);
    assert!(app.branches.error.is_some());
    assert!(app.switch_branch_blocker().is_some());
    assert!(app.create_branch_blocker().is_some());
}

fn visible_text_count(shapes: &[ClippedShape], expected: &str) -> usize {
    shapes
        .iter()
        .filter(|shape| {
            if let egui::Shape::Text(text) = &shape.shape {
                text.galley.job.text == expected
                    && shape
                        .clip_rect
                        .intersect(text.galley.rect.translate(text.pos.to_vec2()))
                        .height()
                        > 8.0
            } else {
                false
            }
        })
        .count()
}

fn visible_text(shapes: &[ClippedShape], expected: &str) -> bool {
    visible_text_count(shapes, expected) > 0
}

#[test]
fn pull_shows_progress_in_the_status_bar_without_a_progress_window() {
    let repo = crate::test_support::TempRepo::new();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list
        .repositories
        .push(crate::models::Repository {
            name: "Test".into(),
            path: repo.0.to_string_lossy().into_owned(),
        });
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.dialogs.network_dialog = Some(RemoteDialog {
        operation: crate::remotes::Operation::Pull,
        state: Some(crate::remotes::State {
            remotes: vec!["origin".into()],
            branch: Some("main".into()),
            ..Default::default()
        }),
        remote: "origin".into(),
        branch: "main".into(),
        set_upstream: false,
        force_with_lease: false,
        dont_show_again: false,
        pull: Default::default(),
    });
    app.run_remote();
    assert!(app.busy());
    assert!(app.dialogs.network_dialog.is_none());
    assert!(app.manager.cancel.is_some());

    let ctx = egui::Context::default();
    for frame in 0..4 {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(1100.0, 700.0),
                )),
                ..Default::default()
            },
            |ui| ui::show(ui, &mut app),
        );
        output.textures_delta.clear();
        if frame == 3 {
            assert!(!visible_text(&output.shapes, "Repository operation"));
            assert!(!visible_text(&output.shapes, "Cancel operation"));
            assert!(visible_text(&output.shapes, "Pull in progress…"));
        }
    }

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while app.busy() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.poll_worker();
    }
    assert!(!app.workspace.background_progress_only);
}

#[test]
fn tag_patch_export_reports_progress_and_path_in_the_status_bar() {
    for (theme, size) in [
        (ThemeChoice::Light, Vec2::new(1400.0, 900.0)),
        (ThemeChoice::Dark, Vec2::new(1100.0, 700.0)),
    ] {
        let mut app = SannyGitApp::with_theme(theme);
        let repository_path = PathBuf::from("workspace").join("repository");
        let repository_path = repository_path.to_string_lossy();
        app.repository_list
            .repositories
            .push(crate::models::Repository {
                name: "Test".into(),
                path: repository_path.to_string(),
            });
        app.repository_list.selected_repository = 0;
        let ctx = egui::Context::default();
        theme.apply(&ctx);
        let (sender, reader) = mpsc::channel();
        app.branches.tag_patch_reader = Some(reader.into());
        let shows = |app: &mut SannyGitApp, expected: &str| {
            let displayed = crate::i18n::tr_msg(expected);
            let mut visible = false;
            for _ in 0..4 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                        ..Default::default()
                    },
                    |ui| ui::show(ui, app),
                );
                output.textures_delta.clear();
                visible = visible_text(&output.shapes, &displayed);
                assert!(visible_text(&output.shapes, &repository_path));
            }
            assert!(visible, "{displayed}");
        };

        assert!(!app.busy() && !app.modal_dialog_open());
        shows(&mut app, "Exporting patch…");
        let path = PathBuf::from("output").join("0001-release.patch");
        sender.send(Ok(path.clone())).unwrap();
        app.poll_tag_patch();
        assert!(!app.tag_patch_pending() && !app.modal_dialog_open());
        let exported = app.workspace.status.clone();
        shows(&mut app, &exported);

        let (sender, reader) = mpsc::channel();
        app.branches.tag_patch_reader = Some(reader.into());
        sender.send(Err("Cannot save patch".into())).unwrap();
        app.poll_tag_patch();
        assert_eq!(app.workspace.error.as_deref(), Some("Cannot save patch"));
        assert!(app.modal_dialog_open());
    }
}

#[test]
fn adding_tags_closes_the_form_and_shows_progress_in_the_status_bar() {
    let repo = crate::test_support::TempRepo::new();
    let remote = crate::test_support::TempRepo::new();
    repo.git(&["commit", "--allow-empty", "-m", "Initial commit"]);
    repo.git(&["remote", "add", "origin", remote.0.to_str().unwrap()]);

    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [Vec2::new(1100.0, 700.0), Vec2::new(1536.0, 1024.0)] {
            for push in [false, true] {
                let mut app = SannyGitApp::with_theme(theme);
                app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
                app.branches.current = true;
                app.branches.branch_head_exists = true;
                app.branches.tag_dialog_open = true;
                let name = format!("release-{theme:?}-{}-{push}", size.x);
                app.branches.new_tag_name = name.clone();

                app.create_tag(push);
                assert!(app.busy());
                assert!(!app.modal_dialog_open());
                assert_eq!(app.manager.cancel.is_some(), push);
                let progress = if push {
                    "Creating and pushing tag…"
                } else {
                    "Creating tag…"
                };

                let ctx = egui::Context::default();
                theme.apply(&ctx);
                for frame in 0..4 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| ui::show(ui, &mut app),
                    );
                    output.textures_delta.clear();
                    if frame == 3 {
                        assert!(!visible_text(&output.shapes, "Repository operation"));
                        assert!(!visible_text(&output.shapes, "Cancel operation"));
                        assert_eq!(
                            visible_text_count(&output.shapes, &crate::i18n::tr_msg(progress),),
                            1,
                            "Tag progress should appear exactly once"
                        );
                        assert!(
                            output.shapes.iter().any(|shape| {
                                matches!(&shape.shape, egui::Shape::Text(text)
                                    if text.galley.job.text == progress
                                        && text.pos.y >= size.y - 26.0)
                            }),
                            "Tag progress should appear in the status bar"
                        );
                    }
                }

                let result = app
                    .tasks
                    .worker
                    .as_ref()
                    .unwrap()
                    .recv_timeout(std::time::Duration::from_secs(10))
                    .unwrap();
                deliver(&mut app, result);
                assert!(!app.workspace.background_progress_only);
                assert!(!app.modal_dialog_open());
                assert_eq!(repo.git(&["tag", "--list", &name]).trim(), name);
                assert_eq!(!remote.git(&["tag", "--list", &name]).is_empty(), push);
            }
        }
    }
}

#[test]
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

fn double_click_working_tree_file(
    app: &mut SannyGitApp,
    context: &egui::Context,
    path: &str,
    start: f64,
) {
    use egui::{Event, Modifiers, PointerButton};

    let render = |app: &mut SannyGitApp, time, events| {
        let mut output = context.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(1100.0, 700.0),
                )),
                time: Some(time),
                events,
                ..Default::default()
            },
            |ui| ui::show(ui, app),
        );
        output.textures_delta.clear();
        output
    };
    render(app, start - 0.5, vec![]);
    render(app, start - 0.4, vec![]);
    let output = render(app, start - 0.3, vec![]);
    let target = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.job.text == path => {
                Some(text.pos + text.galley.size() / 2.0)
            }
            _ => None,
        })
        .unwrap();
    for (step, pressed) in [true, false, true, false].into_iter().enumerate() {
        render(
            app,
            start + step as f64 * 0.05,
            vec![
                Event::PointerMoved(target),
                Event::PointerButton {
                    pos: target,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
}

#[test]
fn double_click_staging_setting_changes_only_the_index() {
    use crate::preferences::FileDoubleClick;
    for mode in [FileDoubleClick::ShowDiff, FileDoubleClick::ToggleStage] {
        let repo = crate::test_support::TempRepo::new();
        std::fs::write(repo.0.join("example.txt"), "Keep working-tree content\n").unwrap();
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
        app.settings.preferences.file_double_click = mode;
        let context = egui::Context::default();
        crate::theme::install_fonts(&context);
        egui_extras::install_image_loaders(&context);
        ThemeChoice::Light.apply(&context);
        for round in 0..2 {
            double_click_working_tree_file(&mut app, &context, "example.txt", 1.0 + round as f64);
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while app.busy() && std::time::Instant::now() < deadline {
                std::thread::sleep(std::time::Duration::from_millis(5));
                app.poll_worker();
            }
            assert!(!app.busy());
            assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
            let snapshot = git::load(&SYSTEM_GIT, &repo.0).unwrap();
            assert_eq!(
                snapshot.changes[0].staged,
                mode == FileDoubleClick::ToggleStage && round == 0
            );
            assert_eq!(
                std::fs::read_to_string(repo.0.join("example.txt")).unwrap(),
                "Keep working-tree content\n"
            );
        }
    }
}

#[test]
fn double_clicking_a_conflicted_file_opens_the_solver_in_both_modes() {
    use crate::preferences::FileDoubleClick;

    let repo = crate::test_support::TempRepo::new();
    repo.write("conflict.txt", "ours\n");
    let ours = repo.git(&["hash-object", "-w", "conflict.txt"]);
    repo.write("conflict.txt", "theirs\n");
    let theirs = repo.git(&["hash-object", "-w", "conflict.txt"]);
    let stages = format!(
        "100644 {} 2\tconflict.txt\n100644 {} 3\tconflict.txt\n",
        ours.trim(),
        theirs.trim()
    );
    git::run_with_input(
        &SYSTEM_GIT,
        &repo.0,
        &["update-index", "--index-info"],
        Some(stages.as_bytes()),
    )
    .unwrap();
    let working = "<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> incoming\n";
    repo.write("conflict.txt", working);
    repo.write("another.txt", "Keep this file unchanged\n");
    let index = git::run(&SYSTEM_GIT, &repo.0, &["ls-files", "--stage", "-z"]).unwrap();

    for mode in [FileDoubleClick::ShowDiff, FileDoubleClick::ToggleStage] {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
        let other = app
            .workspace
            .changes
            .iter()
            .position(|change| change.path == "another.txt")
            .unwrap();
        app.select_change(other, false, false, &[other]);
        app.settings.preferences.file_double_click = mode;
        let context = egui::Context::default();
        crate::theme::install_fonts(&context);
        egui_extras::install_image_loaders(&context);
        ThemeChoice::Light.apply(&context);
        double_click_working_tree_file(&mut app, &context, "conflict.txt", 1.0);
        let dialog = app
            .dialogs
            .conflict_dialog
            .as_ref()
            .expect("double-click must open Conflict Solver");
        assert!(dialog.action == crate::conflict::Action::Edit);
        assert_eq!(dialog.path, "conflict.txt");
        let result = app
            .tasks
            .worker
            .as_ref()
            .unwrap()
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap();
        app.tasks.worker = None;
        app.apply_worker_result(result);
        let dialog = app.dialogs.conflict_dialog.as_ref().unwrap();
        assert_eq!(dialog.review.as_ref().unwrap().conflicts.len(), 1);
        assert_eq!(
            git::run(&SYSTEM_GIT, &repo.0, &["ls-files", "--stage", "-z"]).unwrap(),
            index
        );
        assert_eq!(
            std::fs::read_to_string(repo.0.join("conflict.txt")).unwrap(),
            working
        );
    }
}
#[test]
fn modern_layout_fits_both_sizes_and_color_themes_without_loading_jumps() {
    for size in [Vec2::new(1100.0, 700.0), Vec2::new(1536.0, 1024.0)] {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            let context = egui::Context::default();
            crate::theme::install_fonts(&context);
            egui_extras::install_image_loaders(&context);
            theme.apply_style(&context, InterfaceStyle::Modern);
            let mut app = SannyGitApp::with_theme(theme);
            app.settings.interface_style = InterfaceStyle::Modern;
            app.repository_list.repositories = crate::mock_data::repositories();
            app.workspace.changes = crate::mock_data::changes();
            app.workspace.history.commits = crate::mock_data::commits();
            app.branches.entries = crate::mock_data::refs();
            app.branches.current_branch = "main".into();
            app.workspace.selection.active = 2;
            app.workspace.loaded_diff = Some(2);
            app.workspace.diff_preview = Some(crate::models::DiffPreview::new(
                &app.workspace.changes[2].diff,
            ));
            let render = |app: &mut SannyGitApp| {
                let mut output = context.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                        ..Default::default()
                    },
                    |ui| ui::show(ui, app),
                );
                output.textures_delta.clear();
                output
            };
            for _ in 0..3 {
                render(&mut app);
            }
            let output = render(&mut app);
            for label in [
                "Repositories",
                "Branches",
                "Settings",
                "Commit",
                "Journal",
                "diff_view.rs",
                "Initial commit",
            ] {
                assert!(
                    visible_text(&output.shapes, label),
                    "Missing {label} at {size:?} in {theme:?}"
                );
            }
            let label_rect = |label: &str| {
                output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.job.text == label => {
                            Some(text.galley.rect.translate(text.pos.to_vec2()))
                        }
                        _ => None,
                    })
                    .unwrap()
            };
            assert!(label_rect("diff_view.rs").left() > label_rect("File").right());
            assert!(label_rect("Journal").left() > label_rect("Commit").right());
            assert!(label_rect("Commit").top() > label_rect("File").bottom());
            let panels = || {
                context.data(|data| {
                    let mut rects: Vec<_> = data
                        .iter_temp_by_type::<egui::PanelState>()
                        .map(|panel| panel.outer_rect)
                        .collect();
                    rects.sort_by(|a, b| {
                        a.left()
                            .total_cmp(&b.left())
                            .then(a.top().total_cmp(&b.top()))
                    });
                    rects
                })
            };
            let before = panels();
            app.workspace.changes.clear();
            app.workspace.history.commits.clear();
            app.branches.loading = true;
            app.workspace.history.history_loading = true;
            for _ in 0..3 {
                render(&mut app);
            }
            let after = panels();
            assert_eq!(before.len(), after.len());
            for (expected, actual) in before.iter().zip(&after) {
                assert!(
                    (expected.min - actual.min).length() < 0.5
                        && (expected.max - actual.max).length() < 0.5,
                    "Loading moved panel from {expected:?} to {actual:?} at {size:?} in {theme:?}"
                );
            }
        }
    }
}

#[test]
fn empty_state_and_open_dialog_fit_in_both_themes() {
    for size in [Vec2::new(1100.0, 700.0), Vec2::new(1536.0, 1024.0)] {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            let context = egui::Context::default();
            crate::theme::install_fonts(&context);
            egui_extras::install_image_loaders(&context);
            theme.apply(&context);
            let mut app = SannyGitApp::with_theme(theme);
            app.repository_list.open_dialog = true;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let mut output = context.run_ui(input.clone(), |ui| ui::show(ui, &mut app));
            output.textures_delta.clear();
            for _ in 0..2 {
                output = context.run_ui(input.clone(), |ui| ui::show(ui, &mut app));
                output.textures_delta.clear();
            }
            for text in ["OK", "Settings", "Add existing or create new repository"] {
                assert!(
                    visible_text(&output.shapes, text),
                    "{text} clipped at {size:?} in {theme:?}"
                );
            }
            assert!(app.repository_list.repositories.is_empty());
            assert!(app.tasks.worker.is_none());
            let dialog = context
                .memory(|memory| memory.area_rect(egui::Id::unique("repository.add")))
                .unwrap();
            let buttons = |shapes: &[ClippedShape]| {
                shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        egui::Shape::Text(text)
                            if ["OK", "Cancel"].contains(&text.galley.job.text.as_str()) =>
                        {
                            Some((text.galley.job.text.clone(), text.pos))
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            };
            let before = buttons(&output.shapes);
            let (_sender, receiver) = mpsc::channel();
            app.tasks.worker = Some(receiver.into());
            app.workspace.status = "Loading repository ".repeat(40);
            for _ in 0..3 {
                output = context.run_ui(input.clone(), |ui| ui::show(ui, &mut app));
                output.textures_delta.clear();
            }
            assert_eq!(
                context
                    .memory(|memory| memory.area_rect(egui::Id::unique("repository.add")))
                    .unwrap(),
                dialog
            );
            assert_eq!(buttons(&output.shapes), before);
        }
    }
}

#[test]
fn all_changed_files_fit_at_reference_and_small_window_sizes() {
    for size in [
        Vec2::new(1536.0, 1024.0),
        Vec2::new(1244.0, 720.0),
        Vec2::new(1100.0, 700.0),
    ] {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            let context = egui::Context::default();
            crate::theme::install_fonts(&context);
            egui_extras::install_image_loaders(&context);
            theme.apply_style(&context, crate::theme::InterfaceStyle::Classic);
            let mut app = SannyGitApp::with_theme(theme);
            app.settings.interface_style = crate::theme::InterfaceStyle::Classic;
            app.repository_list.repositories = crate::mock_data::repositories();
            app.workspace.changes = crate::mock_data::changes();
            let history = crate::history::prepare(crate::mock_data::commits(), false);
            app.workspace.history.commits = history.commits;
            app.workspace.history.history_edges = history.edges;
            app.workspace.history.history_max_lane = history.max_lane;
            app.branches.entries = crate::mock_data::refs();
            app.branches.current = true;
            app.branches.branch_head_exists = true;
            app.repository_list.selected_repository = 0;
            app.set_view_current(true);
            app.workspace.commit.message = "Layout check".into();
            app.workspace.selection.active = 2;
            app.workspace.loaded_diff = Some(2);
            app.workspace.diff_preview = Some(crate::models::DiffPreview::new(
                &app.workspace.changes[2].diff,
            ));
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let mut output = context.run_ui(input.clone(), |ui| ui::show(ui, &mut app));
            // Headless layout checks do not upload textures to a renderer.
            output.textures_delta.clear();
            for _ in 0..2 {
                output = context.run_ui(input.clone(), |ui| ui::show(ui, &mut app));
                output.textures_delta.clear();
            }
            for file in &app.workspace.changes {
                assert!(
                    visible_text(&output.shapes, &file.path),
                    "File {} is clipped at {size:?} in {theme:?}",
                    file.path
                );
            }
            assert!(
                visible_text_count(&output.shapes, "Commit") >= 2,
                "Commit control is clipped at {size:?}"
            );
            assert!(
                visible_text(&output.shapes, "Initial commit"),
                "History is clipped at {size:?}"
            );
            app.select_commit(app.workspace.history.commits.last().unwrap().hash.clone());
            app.workspace.history.commit_preview = Some(crate::models::DiffPreview::new(
                "@@ -0,0 +1 @@\n+Read-only commit preview",
            ));
            for _ in 0..3 {
                output = context.run_ui(input.clone(), |ui| ui::show(ui, &mut app));
                output.textures_delta.clear();
            }
            for text in ["Repository history", "Changes", "Read-only commit preview"] {
                assert!(
                    visible_text(&output.shapes, text),
                    "Commit details {text} clipped at {size:?} in {theme:?}"
                );
            }
            assert!(
                app.tasks.worker.is_none(),
                "Rendering history must not run Git commands"
            );
            app.workspace.history.commit_details_open = false;
            app.branches.current_branch = "main".into();
            app.branches.branch_dialog_open = true;
            app.branches.new_branch_name = "feature/new-ui".into();
            for _ in 0..3 {
                output = context.run_ui(input.clone(), |ui| ui::show(ui, &mut app));
                output.textures_delta.clear();
            }
            for text in ["Create branch", "Switch to the new branch", "Create"] {
                assert!(
                    visible_text(&output.shapes, text),
                    "Branch control {text} clipped at {size:?} in {theme:?}"
                );
            }
            assert!(
                app.tasks.worker.is_none(),
                "Rendering branch controls must not run Git commands"
            );
            app.branches.branch_dialog_open = false;
            app.branches.remote_checkout = Some(RemoteCheckoutDialog {
                remote: "refs/remotes/origin/topic".into(),
                mode: 1,
                local: "refs/heads/main".into(),
                new_name: "topic".into(),
            });
            for _ in 0..3 {
                output = context.run_ui(input.clone(), |ui| ui::show(ui, &mut app));
                output.textures_delta.clear();
            }
            for label in [
                "Check out commit",
                "Checkout local branch:",
                "Create local branch:",
                "Checkout",
                "Cancel",
            ] {
                assert!(
                    visible_text(&output.shapes, label),
                    "Remote checkout {label} clipped at {size:?} in {theme:?}"
                );
            }
            app.branches.remote_checkout = None;
            for operation in [
                crate::remotes::Operation::Sync,
                crate::remotes::Operation::Fetch,
                crate::remotes::Operation::Pull,
                crate::remotes::Operation::Push,
            ] {
                app.dialogs.network_dialog = Some(remotes::RemoteDialog {
                    operation,
                    state: Some(crate::remotes::State {
                        remotes: vec!["origin".into()],
                        branch: Some("main".into()),
                        ..Default::default()
                    }),
                    remote: "origin".into(),
                    branch: "main".into(),
                    set_upstream: false,
                    force_with_lease: false,
                    dont_show_again: false,
                    pull: Default::default(),
                });
                for _ in 0..3 {
                    output = context.run_ui(input.clone(), |ui| ui::show(ui, &mut app));
                    output.textures_delta.clear();
                }
                let destination_label = if matches!(
                    operation,
                    crate::remotes::Operation::Push | crate::remotes::Operation::Sync
                ) {
                    "Options"
                } else if operation == crate::remotes::Operation::Pull {
                    "Fetch From:"
                } else {
                    "Remote:"
                };
                for label in [destination_label, "Cancel"] {
                    assert!(
                        visible_text(&output.shapes, label),
                        "Remote operation {label} clipped at {size:?} in {theme:?}"
                    );
                }
                if operation == crate::remotes::Operation::Pull {
                    assert!(visible_text(&output.shapes, "Fetch Only"));
                    assert!(visible_text(&output.shapes, "Options"));
                }
                assert!(app.tasks.worker.is_none());
            }
            app.dialogs.network_dialog = None;
            app.manager.settings = Some(crate::repository::Settings::default());
            app.manager.prune_preview = Some("Preview of obsolete metadata".into());
            app.manager.found = vec![("Found repo".into(), "/tmp/found-repo".into(), true)];
            app.manager.worktrees = vec![crate::repository::Worktree {
                path: "/tmp/linked-tree".into(),
                branch: Some("feature".into()),
                main: false,
                locked: false,
                prunable: false,
                bare: false,
            }];
            app.manager.selected_worktree = Some("/tmp/linked-tree".into());
            app.manager.confirm_remove = true;
            for (dialog, button) in [
                (RepositoryDialog::Group, "Add Group"),
                (RepositoryDialog::Clone, "Continue"),
                (RepositoryDialog::Search, "OK"),
                (RepositoryDialog::Worktrees, "Remove Worktree"),
                (RepositoryDialog::Prune, "Prune Obsolete Metadata"),
                (RepositoryDialog::Settings, "OK"),
                (RepositoryDialog::CloseRepository, "Close Repository"),
            ] {
                app.manager.dialog = Some(dialog);
                for _ in 0..3 {
                    output = context.run_ui(input.clone(), |ui| ui::show(ui, &mut app));
                    output.textures_delta.clear();
                }
                assert!(
                    visible_text(&output.shapes, button),
                    "Repository control {button} clipped at {size:?} in {theme:?}"
                );
                assert!(
                    app.tasks.worker.is_none(),
                    "Rendering repository dialogs must not execute Git operations"
                );
            }
            app.manager.dialog = Some(RepositoryDialog::Clone);
            app.manager.clone_branches = vec!["main".into(), "feature".into()];
            app.manager.clone_options.branch = "main".into();
            for (step, label) in [(1, "Check Out Branch:"), (2, "Finish")] {
                app.manager.clone_step = step;
                for _ in 0..3 {
                    output = context.run_ui(input.clone(), |ui| ui::show(ui, &mut app));
                    output.textures_delta.clear();
                }
                assert!(
                    visible_text(&output.shapes, label),
                    "Clone step {step} clipped at {size:?} in {theme:?}"
                );
                assert!(app.tasks.worker.is_none());
            }
        }
    }
}

#[test]
fn settings_preserve_unloaded_keys_and_only_write_explicit_secret_changes() {
    let previous = crate::llm::Config::default();
    let mut draft = LlmSettings {
        config: previous.clone(),
        ..Default::default()
    };
    assert!(!draft.secret_changed(&previous));
    draft.config.model = "new-model".into();
    draft.config.instructions = "New instructions".into();
    draft.config.endpoint = "https://other.example/v1".into();
    assert!(!draft.secret_changed(&previous));
    draft.save_secret(&previous, None).unwrap();

    draft.config.store_api_key = false;
    assert!(draft.secret_changed(&previous));
    let without_storage = draft.config.clone();
    draft.config.store_api_key = true;
    assert!(!draft.secret_changed(&without_storage));

    draft.config.api_key = "replacement".into();
    draft.api_key_dirty = true;
    assert!(draft.secret_changed(&previous));
    draft.config.api_key.clear();
    assert!(draft.secret_changed(&previous));
}

#[test]
fn commit_file_selection_retains_list_after_errors_and_rejects_stale_results() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.workspace.history.commits = crate::mock_data::commits();
    let hash = app.workspace.history.commits[0].hash.clone();
    app.select_commit(hash.clone());
    let path = app.repository_list.repositories[0].path.clone();
    let generation = app.workspace.history.commit_preview_generation;
    let list = vec![
        crate::history::CommitFile {
            status: "A".into(),
            path: "large".into(),
            original_path: None,
        },
        crate::history::CommitFile {
            status: "M".into(),
            path: "small".into(),
            original_path: None,
        },
    ];
    deliver(
        &mut app,
        WorkerResult::CommitFiles {
            path: path.clone(),
            hash: hash.clone(),
            generation,
            result: Ok(list.clone()),
        },
    );
    assert_eq!(
        app.workspace.history.selected_commit_file.as_deref(),
        Some("large")
    );
    deliver(
        &mut app,
        WorkerResult::CommitPatch {
            path: path.clone(),
            hash: hash.clone(),
            generation,
            file: "large".into(),
            result: Err("Diff exceeds limit".into()),
        },
    );
    app.collect_errors();
    assert_eq!(
        app.workspace.error_dialogs.pending.back().unwrap(),
        "Diff exceeds limit"
    );
    app.select_commit_file("small".into());
    assert_eq!(app.workspace.history.commit_files.as_ref().unwrap(), &list);
    assert!(app.workspace.history.commit_preview_error.is_none());
    let current = app.workspace.history.commit_preview_generation;
    for (worker_path, worker_generation, file) in [
        (path.clone(), generation, "large"),
        ("other repository".into(), current, "small"),
        (path.clone(), current, "large"),
    ] {
        deliver(
            &mut app,
            WorkerResult::CommitPatch {
                path: worker_path,
                hash: hash.clone(),
                generation: worker_generation,
                file: file.into(),
                result: Err("Stale diff".into()),
            },
        );
        assert!(app.workspace.history.commit_preview_error.is_none());
    }
    deliver(
        &mut app,
        WorkerResult::CommitPatch {
            path: path.clone(),
            hash: hash.clone(),
            generation: current,
            file: "small".into(),
            result: Ok(crate::models::DiffPreview::new("@@ -0,0 +1 @@\n+small")),
        },
    );
    assert_eq!(
        app.workspace.history.commit_preview.as_ref().unwrap().added,
        1
    );
    app.retry_commit_preview();
    assert_eq!(app.workspace.history.commit_files.as_ref().unwrap(), &list);
    assert!(app.workspace.history.commit_preview.is_some());
    app.select_commit(app.workspace.history.commits[1].hash.clone());
    deliver(
        &mut app,
        WorkerResult::CommitFiles {
            path,
            hash,
            generation: current,
            result: Ok(list),
        },
    );
    assert!(app.workspace.history.commit_files.is_none());
    assert!(app.workspace.history.commit_preview.is_none());
}

fn commit_message_result(result: Result<String, String>) -> WorkerResult {
    WorkerResult::CommitMessage {
        result: result.map(|message| crate::llm::GenerationResult {
            message,
            usage: None,
        }),
        config: crate::llm::Config::default(),
        repository: None,
    }
}

#[test]
fn unlocked_generation_key_is_reused_after_success_and_network_failure_without_persisting_it() {
    for result in [
        Ok("Generated message".into()),
        Err("Provider unavailable".into()),
    ] {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        let config = crate::llm::Config {
            api_key: "unlocked-dummy-key".into(),
            ..app.settings.llm_config.clone()
        };
        deliver(
            &mut app,
            WorkerResult::CommitMessage {
                result: result.map(|message| crate::llm::GenerationResult {
                    message,
                    usage: None,
                }),
                config,
                repository: None,
            },
        );
        let mut next = app.effective_llm_config("/repo").clone();
        assert_eq!(next.api_key, "unlocked-dummy-key");
        crate::llm::CREDENTIAL_READS.with(|reads| reads.set(0));
        crate::llm::load_api_key_if_needed(&mut next, None).unwrap();
        crate::llm::load_api_key_if_needed(&mut next, None).unwrap();
        crate::llm::CREDENTIAL_READS.with(|reads| assert_eq!(reads.get(), 0));
        let saved = serde_json::to_string(&app.settings.llm_config).unwrap();
        assert!(!saved.contains("unlocked-dummy-key"));
        let restored: crate::llm::Config = serde_json::from_str(&saved).unwrap();
        assert!(restored.api_key.is_empty());
    }
}

#[test]
fn unlocked_repository_key_stays_in_its_original_scope_after_selection_changes() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.settings
        .repository_llm_configs
        .insert("/first".into(), app.settings.llm_config.clone());
    app.settings
        .repository_llm_configs
        .insert("/second".into(), app.settings.llm_config.clone());
    let config = crate::llm::Config {
        api_key: "first-repository-dummy-key".into(),
        ..app.settings.llm_config.clone()
    };
    deliver(
        &mut app,
        WorkerResult::CommitMessage {
            result: Err("Provider unavailable".into()),
            config,
            repository: Some("/first".into()),
        },
    );
    assert_eq!(
        app.effective_llm_config("/first").api_key,
        "first-repository-dummy-key"
    );
    assert!(app.effective_llm_config("/second").api_key.is_empty());
    assert!(app.settings.llm_config.api_key.is_empty());
}

#[test]
fn late_unlock_does_not_restore_removed_or_changed_credentials() {
    for change in 0..4 {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        let config = crate::llm::Config {
            api_key: "old-unlocked-dummy-key".into(),
            ..app.settings.llm_config.clone()
        };
        app.settings
            .repository_llm_configs
            .insert("/repo".into(), app.settings.llm_config.clone());
        match change {
            0 => {
                app.settings.repository_llm_configs.remove("/repo");
            }
            1 => {
                app.settings
                    .repository_llm_configs
                    .get_mut("/repo")
                    .unwrap()
                    .endpoint = "https://other.invalid/v1".into()
            }
            2 => {
                app.settings
                    .repository_llm_configs
                    .get_mut("/repo")
                    .unwrap()
                    .store_api_key = false
            }
            _ => {
                app.settings
                    .repository_llm_configs
                    .get_mut("/repo")
                    .unwrap()
                    .api_key = "new-dummy-key".into()
            }
        }
        let expected = app.settings.repository_llm_configs.clone();
        deliver(
            &mut app,
            WorkerResult::CommitMessage {
                result: Ok(crate::llm::GenerationResult {
                    message: "Generated message".into(),
                    usage: None,
                }),
                config,
                repository: Some("/repo".into()),
            },
        );
        assert_eq!(app.settings.repository_llm_configs, expected);
        assert!(app.settings.llm_config.api_key.is_empty());
    }
}

#[test]
fn generation_sends_current_changes_after_one_click() {
    check_generation_request(false);
}

#[test]
fn generation_sends_only_index_changes_after_automatic_staged_switch() {
    check_generation_request(true);
}

fn check_generation_request(stage_first: bool) {
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
        time::{Duration, Instant},
    };
    let repo = crate::test_support::TempRepo::new();
    repo.write("review.txt", "reviewed contents\n");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.settings.llm_config.endpoint = format!("http://{}/v1", listener.local_addr().unwrap());
    app.settings.llm_config.store_api_key = false;
    app.workspace.commit.message = "Keep draft".into();
    if stage_first {
        let index = app
            .workspace
            .changes
            .iter()
            .position(|file| file.path == "review.txt")
            .unwrap();
        app.set_staged(index, true);
        let deadline = Instant::now() + Duration::from_secs(30);
        while app.busy() {
            assert!(Instant::now() < deadline);
            app.poll_worker();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
        assert_eq!(app.workspace.commit.contents, git::CommitContents::Staged);
        repo.write("review.txt", "unstaged edits in the staged file\n");
        repo.write("excluded.txt", "unstaged file must not reach the LLM\n");
    }
    let patch = git::commit_patch(
        &SYSTEM_GIT,
        &repo.0,
        app.workspace.commit.contents,
        None,
        git::CommitPatchOptions {
            max_new_file_content_bytes: usize::MAX,
            ..git::CommitPatchOptions::default()
        },
    )
    .unwrap();
    if stage_first {
        assert!(!patch.contains("unstaged edits"));
        assert!(!patch.contains("excluded.txt"));
    }
    app.settings.repository_llm_instructions.insert(
        app.repository_list.repositories[app.repository_list.selected_repository]
            .path
            .clone(),
        "Repository-specific instructions".into(),
    );
    assert!(patch.contains("reviewed contents"));
    let server = std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut socket = loop {
            match listener.accept() {
                Ok((socket, _)) => break socket,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(Instant::now() < deadline);
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(error) => panic!("{error}"),
            }
        };
        socket.set_nonblocking(false).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut reader = BufReader::new(&mut socket);
        let mut length = 0;
        loop {
            let mut line = String::new();
            assert!(reader.read_line(&mut line).unwrap() > 0);
            if line == "\r\n" {
                break;
            }
            if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                length = value.trim().parse::<usize>().unwrap();
            }
        }
        let mut bytes = vec![0; length];
        reader.read_exact(&mut bytes).unwrap();
        let body = r#"{"choices":[{"message":{"content":"Reviewed message"}}]}"#;
        write!(
            socket,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        serde_json::from_slice::<serde_json::Value>(&bytes).unwrap()
    });
    app.generate_commit_message();
    assert!(app.workspace.commit.generating_message);
    assert_eq!(app.workspace.commit.message, "Keep draft");
    let deadline = Instant::now() + Duration::from_secs(10);
    while app.busy() {
        assert!(Instant::now() < deadline);
        app.poll_worker();
        std::thread::sleep(Duration::from_millis(5));
    }
    let request = server.join().unwrap();
    assert_eq!(
        request["messages"][0]["content"],
        "Repository-specific instructions"
    );
    assert_eq!(
        request["messages"][1]["content"],
        format!("Generate a commit message for these changes:\n\n{patch}")
    );
    assert_eq!(app.workspace.commit.message, "Reviewed message");
    assert_eq!(
        std::fs::read_to_string(repo.0.join("review.txt")).unwrap(),
        if stage_first {
            "unstaged edits in the staged file\n"
        } else {
            "reviewed contents\n"
        }
    );
}

#[test]
fn generation_keeps_reads_available_and_blocks_file_changes() {
    use crate::menu::MenuAction;

    let repo = crate::test_support::TempRepo::new();
    repo.write("a.txt", "alpha\n");
    repo.write("b.txt", "beta\n");
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.settings.llm_config.endpoint = "http://127.0.0.1:1/v1".into();
    app.settings.llm_config.store_api_key = false;
    let ctx = egui::Context::default();
    let first = app
        .workspace
        .changes
        .iter()
        .position(|change| change.path == "a.txt")
        .unwrap();
    app.workspace.selection.active = first;
    app.load_selected_diff(&ctx);
    assert!(app.tasks.diff_worker.is_some());
    app.generate_commit_message();
    assert!(app.workspace.commit.generating_message);
    assert!(app.busy());
    assert!(!app.blocks_reads());
    assert!(
        app.tasks.diff_worker.is_some(),
        "generation must not cancel an in-flight diff"
    );
    assert!(!app.staging_allowed(first, true));
    assert!(app.commit_blocker().is_some());
    assert!(!app.menu_action_enabled(MenuAction::Stage));
    assert!(!app.menu_action_enabled(MenuAction::Commit));
    assert!(!app.menu_action_enabled(MenuAction::Discard));
    assert!(app.menu_action_enabled(MenuAction::Refresh));
    assert!(app.menu_action_enabled(MenuAction::ReloadHistory));

    let second = app
        .workspace
        .changes
        .iter()
        .position(|change| change.path == "b.txt")
        .unwrap();
    app.workspace.selection.active = second;
    app.load_selected_diff(&ctx);
    assert!(
        app.tasks.diff_worker.is_some(),
        "selecting another file must load its diff during generation"
    );
    app.reload_history();
    assert!(app.workspace.history.history_pending);
    app.load_history();
    assert!(app.workspace.history.history_worker.is_some());
    app.reload_refs();
    assert!(app.branches.pending);
    app.cancel_commit_message_generation();
    assert!(!app.workspace.commit.generating_message);
    assert!(app.tasks.diff_worker.is_some());
    assert!(app.workspace.history.history_worker.is_some());
}

#[test]
fn generation_preparation_failure_preserves_draft_and_reports_a_modal_error() {
    use std::time::{Duration, Instant};

    let repo = crate::test_support::TempRepo::new();
    repo.write("file", "initial contents\n");
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.settings.llm_config.endpoint = "http://127.0.0.1:1/v1".into();
    app.settings.llm_config.store_api_key = false;
    app.workspace.commit.message = "Keep draft".into();
    // The selected changes disappear before the worker reads the diff.
    std::fs::remove_file(repo.0.join("file")).unwrap();
    app.generate_commit_message();
    assert!(app.workspace.commit.generating_message);
    let deadline = Instant::now() + Duration::from_secs(10);
    while app.busy() {
        assert!(Instant::now() < deadline);
        app.poll_worker();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!app.workspace.commit.generating_message);
    assert!(app.workspace.commit.generation_cancel.is_none());
    assert_eq!(app.workspace.commit.message, "Keep draft");
    assert_eq!(
        app.workspace.error.as_deref(),
        Some("The commit diff is empty")
    );
    app.collect_errors();
    assert!(app
        .workspace
        .error_dialogs
        .pending
        .iter()
        .any(|error| error == "The commit diff is empty"));
}

#[test]
fn automatic_staged_mode_requires_successful_staging_and_enabled_preference() {
    let repo = crate::test_support::TempRepo::new();
    repo.write("file.txt", "staged contents\n");
    repo.git(&["add", "--", "file.txt"]);
    for enabled in [false, true] {
        for (success, outcome, expected) in [
            (OperationKind::FileStaged, Ok(()), enabled),
            (
                OperationKind::FileStaged,
                Err("Staging failed".to_owned()),
                false,
            ),
            (OperationKind::IndexUpdated, Ok(()), false),
            (OperationKind::Fetch, Ok(()), false),
        ] {
            let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
            app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
            app.workspace.commit.contents = git::CommitContents::All;
            app.settings.preferences.staged_only_after_staging = enabled;
            deliver(
                &mut app,
                WorkerResult::Operation {
                    committed: false,
                    kind: success,
                    outcome,
                    snapshot: git::load(&SYSTEM_GIT, &repo.0),
                },
            );
            assert_eq!(
                app.workspace.commit.contents == git::CommitContents::Staged,
                expected
            );
        }
    }
}

#[test]
fn opening_repository_uses_staged_mode_only_when_enabled_and_index_has_changes() {
    let repo = crate::test_support::TempRepo::new();
    repo.write("staged.txt", "index contents\n");
    for staged in [false, true] {
        if staged {
            repo.git(&["add", "--", "staged.txt"]);
        }
        for enabled in [false, true] {
            let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
            app.settings.preferences.staged_only_after_staging = enabled;
            // Reproduce reopening a saved repository before its first snapshot arrives.
            let snapshot = git::load(&SYSTEM_GIT, &repo.0).unwrap();
            app.repository_list.repositories.push(Repository {
                name: snapshot.repository.name.clone(),
                path: snapshot.repository.path.clone(),
            });
            app.apply_snapshot(snapshot);
            assert_eq!(
                app.workspace.commit.contents == git::CommitContents::Staged,
                enabled && staged
            );
            app.workspace.commit.contents = git::CommitContents::All;
            app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
            assert_eq!(
                app.workspace.commit.contents,
                git::CommitContents::All,
                "Refresh must preserve the user's mode"
            );
        }
    }
}

#[test]
fn empty_index_restores_all_changes_after_unstaging_last_file_when_enabled() {
    for enabled in [false, true] {
        let repo = crate::test_support::TempRepo::new();
        repo.write("first.txt", "first\n");
        repo.write("last.txt", "last\n");
        repo.git(&["add", "--", "first.txt", "last.txt"]);
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
        app.settings.preferences.staged_only_after_staging = enabled;
        app.workspace.commit.contents = git::CommitContents::Staged;
        app.workspace.commit.message = "Keep draft".into();
        for path in ["first.txt", "last.txt"] {
            let index = app
                .workspace
                .changes
                .iter()
                .position(|change| change.path == path)
                .unwrap();
            app.set_staged(index, false);
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
            while app.busy() {
                assert!(std::time::Instant::now() < deadline);
                app.poll_worker();
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
            assert_eq!(
                app.workspace.commit.contents,
                if enabled && path == "last.txt" {
                    git::CommitContents::All
                } else {
                    git::CommitContents::Staged
                }
            );
            assert_eq!(app.workspace.commit.message, "Keep draft");
        }
    }
}

#[test]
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

#[test]
fn subscription_sign_in_and_sign_out_record_the_session_state() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.settings.settings_window.copilot_status = AiConnectionStatus::ChangingSession;
    app.apply_worker_result(WorkerResult::CopilotConnection {
        sign_in: false,
        result: Ok("GitHub Copilot disconnected".into()),
    });
    assert!(matches!(
        app.settings.settings_window.copilot_status,
        AiConnectionStatus::SignedOut
    ));
    assert_eq!(app.workspace.status, "GitHub Copilot disconnected");

    app.settings.settings_window.copilot_status = AiConnectionStatus::ChangingSession;
    app.apply_worker_result(WorkerResult::CopilotConnection {
        sign_in: true,
        result: Ok("GitHub Copilot connected".into()),
    });
    assert!(matches!(
        app.settings.settings_window.copilot_status,
        AiConnectionStatus::Connected
    ));

    app.settings.settings_window.chatgpt_status = AiConnectionStatus::ChangingSession;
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

#[test]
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
