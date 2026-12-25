use super::*;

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
                        sync_order: Default::default(),
                        pull: Default::default(),
                        depth: Default::default(),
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
                                    resolved_path: String::new(),
                                    branch: "main".into(),
                                    head: String::new(),
                                    changes: vec![],
                                    sequencing: Default::default(),
                                    merging: false,
                                    merge_message: None,
                                    bisect: None,
                                    rebase_progress: None,
                                })
                            },
                        },
                    );
                    assert_eq!(app.dialogs.network_dialog.is_some(), !skip && failed);
                    assert_eq!(app.workspace.error.is_some(), failed || refresh_failed);
                    assert_eq!(
                        app.status_degraded_summary("/test").is_some(),
                        refresh_failed
                    );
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
                        sync_order: Default::default(),
                        pull: Default::default(),
                        depth: Default::default(),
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
                                    remotes: if operation == crate::remotes::Operation::Fetch {
                                        vec!["origin".into(), "upstream".into()]
                                    } else {
                                        vec!["origin".into()]
                                    },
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
                            resolved_path: String::new(),
                            branch: "main".into(),
                            head: String::new(),
                            changes: crate::mock_data::changes(),
                            sequencing: Default::default(),
                            merging: false,
                            merge_message: None,
                            bisect: None,
                            rebase_progress: None,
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
