use super::*;

#[test]
fn automatic_ref_and_history_failures_stay_quiet_until_an_explicit_retry() {
    let repo = crate::test_support::TempRepo::new();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot_with_origin(git::load(&SYSTEM_GIT, &repo.0).unwrap(), true);
    let path = app.current_repo_path().unwrap().to_owned();

    for explicit in [false, true] {
        if explicit {
            app.mark_status_degraded(&path, "Automatic refresh failed");
            app.reload_refs();
            app.reload_history();
        }
        app.apply_worker_result(WorkerResult::Refs {
            path: path.clone(),
            result: Err("Cannot load refs".into()),
        });
        app.apply_worker_result(WorkerResult::History {
            path: path.clone(),
            all: app.workspace.history.history_all_branches,
            generation: app.workspace.history.history_session.generation,
            append: false,
            result: Err("Cannot load history".into()),
        });
        app.collect_errors();
        assert_eq!(
            app.workspace.error_dialogs.pending.len(),
            if explicit { 2 } else { 0 }
        );
    }
}

#[test]
fn automatic_diff_failure_keeps_the_preview_and_explicit_reload_reports_the_error() {
    let repo = crate::test_support::TempRepo::new();
    repo.write("file", "contents");
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    let index = app.workspace.selection.active;
    app.apply_selected_diff(
        index,
        Ok((
            "+previous".into(),
            crate::models::DiffPreview::new("+previous"),
        )),
    );

    for explicit in [false, true] {
        if explicit {
            app.reload_selected_diff();
        } else {
            app.tasks.diff_refresh_pending = true;
        }
        app.load_selected_diff(&egui::Context::default());
        app.tasks.diff_worker = None;
        app.apply_selected_diff(index, Err("Cannot load diff".into()));
        app.collect_errors();
        assert!(app.selected_diff().is_some());
        assert_eq!(
            app.workspace.error_dialogs.pending.len(),
            usize::from(explicit)
        );
    }
}

#[test]
fn disconnected_view_readers_keep_drafts_and_report_modal_errors() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.workspace.commit.message = "Keep draft".into();
    app.workspace.changes = crate::mock_data::changes();
    app.workspace.history.history_loading = true;
    app.tasks.explicit_diff_read = true;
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
        sync_order: Default::default(),
        pull: Default::default(),
        depth: Default::default(),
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
