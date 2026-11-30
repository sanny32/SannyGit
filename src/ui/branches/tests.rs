use super::*;
use eframe::egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect};

#[test]
fn tag_dialog_keeps_geometry_during_validation_progress_and_errors() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        for size in [Vec2::new(1100.0, 700.0), Vec2::new(1400.0, 900.0)] {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.repository_list.repositories = crate::mock_data::repositories();
            app.repository_list.selected_repository = 0;
            app.branches.entries = crate::mock_data::refs();
            app.set_view_current(true);
            app.branches.current = true;
            app.branches.branch_head_exists = true;
            app.branches.tag_dialog_open = true;
            let mut geometry = Vec::new();
            for stage in 0..4 {
                app.branches.new_tag_name = if stage == 0 { "" } else { "feature/new" }.into();
                app.branches.current = stage != 2;
                app.workspace.error = (stage == 3).then(|| "Long error message. ".repeat(100));
                for frame in 0..3 {
                    let mut output = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| tag_dialog(ui, &mut app),
                    );
                    output.textures_delta.clear();
                    if frame == 2 {
                        let rect = ctx
                            .memory(|memory| {
                                memory.area_rect(eframe::egui::Id::unique("branches.add.tag"))
                            })
                            .unwrap();
                        assert!(
                            (rect.center() - (Pos2::ZERO + size * 0.5)).length() < 1.0,
                            "Tag dialog is off center: {rect:?}"
                        );
                        assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(rect));
                        assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, eframe::egui::Shape::Text(text) if text.galley.text() == "Add tag to current branch (HEAD)")));
                        geometry.push(rect);
                    }
                }
            }
            for pair in geometry.windows(2) {
                assert_eq!(pair[0], pair[1]);
            }
        }
    }
}

#[test]
fn create_dialog_stays_centered_with_header_and_stable_status_line() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        for size in [Vec2::new(1100.0, 700.0), Vec2::new(1400.0, 900.0)] {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.repository_list.repositories = crate::mock_data::repositories();
            app.repository_list.selected_repository = 0;
            app.branches.entries = crate::mock_data::refs();
            app.set_view_current(true);
            app.branches.current = true;
            app.branches.branch_head_exists = true;
            app.branches.branch_dialog_open = true;
            let mut geometry = Vec::new();
            for stage in 0..4 {
                app.branches.new_branch_name = if stage == 0 { "" } else { "feature/new" }.into();
                app.branches.current = stage != 2;
                app.workspace.error = (stage == 3).then(|| "Long error message. ".repeat(100));
                for frame in 0..3 {
                    let mut output = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| create_dialog(ui, &mut app),
                    );
                    output.textures_delta.clear();
                    if frame == 2 {
                        let rect = ctx
                            .memory(|memory| {
                                memory.area_rect(eframe::egui::Id::unique("branches.create"))
                            })
                            .unwrap();
                        assert!(
                            (rect.center() - (Pos2::ZERO + size * 0.5)).length() < 1.0,
                            "Create dialog is off center: {rect:?}"
                        );
                        assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(rect));
                        assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, eframe::egui::Shape::Text(text) if text.galley.text() == "Create branch")));
                        geometry.push(rect);
                    }
                }
            }
            for pair in geometry.windows(2) {
                assert_eq!(pair[0], pair[1]);
            }
        }
    }
}

#[test]
fn rename_dialog_keeps_geometry_with_validation_progress_and_long_errors() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        for size in [Vec2::new(1100.0, 700.0), Vec2::new(1400.0, 900.0)] {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.repository_list.repositories = crate::mock_data::repositories();
            app.repository_list.selected_repository = 0;
            app.set_view_current(true);
            app.branches.current = true;
            app.branches.entries = crate::mock_data::refs();
            app.branches.selected_branch = "refs/heads/develop".into();
            app.open_rename_branch();
            let mut geometry = Vec::new();
            for stage in 0..4 {
                app.branches.rename_branch_dialog.as_mut().unwrap().name =
                    if stage == 0 { "develop" } else { "new-name" }.into();
                app.branches.current = stage != 2;
                app.workspace.error = (stage == 3).then(|| "A very long Git error. ".repeat(80));
                for frame in 0..3 {
                    let mut output = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| rename_dialog(ui, &mut app),
                    );
                    output.textures_delta.clear();
                    if frame == 2 {
                        let rect = ctx
                            .memory(|memory| {
                                memory.area_rect(eframe::egui::Id::unique("branches.rename"))
                            })
                            .unwrap();
                        assert!(
                            (rect.center() - (Pos2::ZERO + size * 0.5)).length() < 1.0,
                            "Rename dialog is off center: {rect:?}"
                        );
                        let buttons: Vec<_> = output
                            .shapes
                            .iter()
                            .filter_map(|shape| {
                                if let eframe::egui::Shape::Text(text) = &shape.shape {
                                    if matches!(text.galley.text(), "Rename" | "Cancel") {
                                        return Some((text.pos, text.galley.size()));
                                    }
                                }
                                None
                            })
                            .collect();
                        assert_eq!(buttons.len(), 2);
                        for (pos, extent) in &buttons {
                            assert!(Rect::from_min_size(Pos2::ZERO, size)
                                .contains_rect(Rect::from_min_size(*pos, *extent)));
                        }
                        geometry.push(buttons);
                    }
                }
            }
            for pair in geometry.windows(2) {
                assert_eq!(pair[0], pair[1]);
            }
        }
    }
}

#[test]
fn tag_dialog_content_stays_within_header_width() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        for size in [Vec2::new(1100.0, 700.0), Vec2::new(1536.0, 1024.0)] {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.branches.tag_dialog_open = true;
            app.branches.new_tag_name = "v1.0.0-b1".into();
            for frame in 0..3 {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        ..Default::default()
                    },
                    |ui| tag_dialog(ui, &mut app),
                );
                output.textures_delta.clear();
                if frame == 2 {
                    let header = output
                        .shapes
                        .iter()
                        .find_map(|shape| match &shape.shape {
                            eframe::egui::Shape::Rect(rect)
                                if (rect.rect.width() - 500.0).abs() < 1.0
                                    && (60.0..150.0).contains(&rect.rect.height()) =>
                            {
                                Some(rect.rect)
                            }
                            _ => None,
                        })
                        .expect("Dialog header missing");
                    for shape in &output.shapes {
                        if let eframe::egui::Shape::Rect(rect) = &shape.shape {
                            if rect.rect.width() > 300.0 && rect.rect.width() < size.x {
                                assert!(rect.rect.right() <= header.right() + 2.0,
                                    "Dialog content expanded beyond header: header={header:?}, rect={:?}", rect.rect);
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn initial_ref_load_never_shows_a_tags_only_tree() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        for size in [Vec2::new(1100.0, 700.0), Vec2::new(1400.0, 900.0)] {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.repository_list.repositories = crate::mock_data::repositories();
            app.repository_list.selected_repository = 1;
            for stage in 0..4 {
                app.branches.loading = stage == 0;
                app.branches.current = stage >= 2;
                app.branches.entries = if stage == 2 {
                    crate::mock_data::refs()
                } else {
                    Vec::new()
                };
                let mut labels = Vec::new();
                for _ in 0..3 {
                    let mut output = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| {
                            ui.set_width(260.0);
                            show(ui, &mut app);
                        },
                    );
                    labels = output
                        .shapes
                        .iter()
                        .filter_map(|shape| match &shape.shape {
                            egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
                            _ => None,
                        })
                        .collect();
                    output.textures_delta.clear();
                }
                let has = |label: &str| labels.iter().any(|text| text.starts_with(label));
                assert!(!has(&crate::i18n::tr_msg("Loading…")));
                assert_eq!(has(&crate::i18n::tr_msg("Tags")), stage >= 2);
                assert_eq!(has(&crate::i18n::tr_msg("Local Branches")), stage == 2);
                assert_eq!(has(&crate::i18n::tr_msg("Remote Branches")), stage == 2);
            }
        }
    }
}

#[test]
fn background_ref_updates_do_not_move_branch_rows() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        for size in [Vec2::new(1100.0, 700.0), Vec2::new(1400.0, 900.0)] {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.branches.entries = vec![BranchRef {
                name: "feature".into(),
                full_name: "refs/heads/feature".into(),
                hash: "a".repeat(40),
                tag_subject: None,
                upstream: None,
                upstream_remote: None,
                upstream_delta: None,
                upstream_gone: false,
                worktree_path: None,
                current: false,
                kind: RefKind::Local,
            }];
            let mut positions = Vec::new();
            for stage in 0..3 {
                app.branches.loading = stage == 1;
                app.branches.error = (stage == 2).then(|| "Cannot load refs".into());
                for frame in 0..3 {
                    let mut output = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| {
                            ui.set_width(260.0);
                            show(ui, &mut app);
                        },
                    );
                    if frame == 2 {
                        let position = output
                            .shapes
                            .iter()
                            .find_map(|shape| match &shape.shape {
                                eframe::egui::Shape::Text(text)
                                    if text.galley.job.text == "feature" =>
                                {
                                    Some(text.pos)
                                }
                                _ => None,
                            })
                            .expect("Branch row missing");
                        positions.push(position);
                        assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape,
                            eframe::egui::Shape::Text(text) if text.galley.job.text == "Loading branches…")));
                    }
                    output.textures_delta.clear();
                }
            }
            assert!(
                positions
                    .windows(2)
                    .all(|pair| pair[0].distance(pair[1]) < 0.5),
                "Branch rows moved during a background update: {positions:?}"
            );
        }
    }
}

#[test]
fn branch_name_requires_double_click_to_switch() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        theme.apply(&ctx);
        let refs = vec![BranchRef {
            name: "feature".into(),
            full_name: "refs/heads/feature".into(),
            hash: "a".repeat(40),
            tag_subject: None,
            upstream: None,
            upstream_remote: None,
            upstream_delta: None,
            upstream_gone: false,
            worktree_path: None,
            current: false,
            kind: RefKind::Local,
        }];
        let mut selected = String::new();
        let mut selected_group = Some(RefKind::Remote);
        let mut requested = BranchRequests::default();
        let mut pointer = Pos2::ZERO;
        for (frame, pressed) in [None, None, Some(true), Some(false), Some(true), Some(false)]
            .into_iter()
            .enumerate()
        {
            let mut events = vec![Event::PointerMoved(pointer)];
            if let Some(pressed) = pressed {
                events.push(Event::PointerButton {
                    pos: pointer,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
            }
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
                    time: Some(frame as f64 * 0.05),
                    events,
                    ..Default::default()
                },
                |ui| {
                    pointer = ui.next_widget_position() + Vec2::new(70.0, 34.0);
                    let _ = branch_group(
                        ui,
                        &refs,
                        None,
                        &mut selected,
                        &mut selected_group,
                        RefKind::Local,
                        theme.palette(),
                        &mut requested,
                        &crate::shortcuts::ShortcutBindings::default(),
                    );
                },
            );
            output.textures_delta.clear();
            if frame == 3 {
                assert_eq!(selected, "refs/heads/feature");
                assert_eq!(selected_group, None);
                assert!(requested.action.is_none());
            }
        }
        assert_eq!(
            requested.action,
            Some(BranchRequest::Switch("refs/heads/feature".into()))
        );
    }
}

#[test]
fn local_branch_push_claims_configured_shortcut_and_a_remote_branch_does_not() {
    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    app.set_view_current(true);
    app.branches.current = true;
    app.branches.entries = vec![BranchRef {
        name: "main".into(),
        full_name: "refs/heads/main".into(),
        hash: "b".repeat(40),
        tag_subject: None,
        upstream: None,
        upstream_remote: None,
        upstream_delta: None,
        upstream_gone: false,
        worktree_path: None,
        current: true,
        kind: RefKind::Local,
    }];
    app.branches.selected_branch = "refs/heads/main".into();
    let shortcut = app
        .settings
        .preferences
        .shortcuts
        .branch(crate::shortcuts::BranchShortcut::Push)
        .unwrap();
    assert!(super::branch_shortcut_handles(
        &app,
        shortcut.logical_key,
        shortcut.modifiers
    ));
    app.branches.entries[0].kind = RefKind::Remote;
    app.branches.entries[0].full_name = "refs/remotes/origin/main".into();
    app.branches.selected_branch = app.branches.entries[0].full_name.clone();
    assert!(!super::branch_shortcut_handles(
        &app,
        shortcut.logical_key,
        shortcut.modifiers
    ));
}

#[test]
fn remote_branch_copy_shortcut_targets_only_the_selected_ref() {
    let ctx = Context::default();
    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    app.branches.entries = vec![BranchRef {
        name: "origin/team/topic".into(),
        full_name: "refs/remotes/origin/team/topic".into(),
        hash: "a".repeat(40),
        tag_subject: None,
        upstream: None,
        upstream_remote: None,
        upstream_delta: None,
        upstream_gone: false,
        worktree_path: None,
        current: false,
        kind: RefKind::Remote,
    }];
    app.branches.selected_branch = app.branches.entries[0].full_name.clone();
    for (modifiers, repeat, selected_group, copies) in [
        (Modifiers::COMMAND, false, None, true),
        (Modifiers::COMMAND, true, None, false),
        (
            Modifiers::COMMAND.plus(Modifiers::SHIFT),
            false,
            None,
            false,
        ),
        (Modifiers::COMMAND, false, Some(RefKind::Remote), false),
    ] {
        app.branches.selected_ref_group = selected_group;
        let mut output = ctx.run_ui(RawInput::default(), |ui| {
            ui.input_mut(|input| {
                input.events.push(Event::Key {
                    key: egui::Key::C,
                    physical_key: None,
                    pressed: true,
                    repeat,
                    modifiers,
                });
            });
            handle_branch_shortcuts(ui.ctx(), &mut app);
        });
        output.textures_delta.clear();
        assert_eq!(
            output
                .platform_output
                .commands
                .iter()
                .any(|command| matches!(
                    command, egui::OutputCommand::CopyText(text) if text == "origin/team/topic"
                )),
            copies,
        );
    }
}

#[test]
fn secondary_click_selects_ref_before_dispatching_a_menu_action() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        for kind in [RefKind::Local, RefKind::Remote, RefKind::Tag] {
            let ctx = Context::default();
            theme.apply(&ctx);
            let prefix = match kind {
                RefKind::Local => "refs/heads",
                RefKind::Remote => "refs/remotes/origin",
                RefKind::Tag => "refs/tags",
            };
            let reference = BranchRef {
                name: "target".into(),
                full_name: format!("{prefix}/target"),
                hash: "a".repeat(40),
                tag_subject: None,
                upstream: None,
                upstream_remote: None,
                upstream_delta: None,
                upstream_gone: false,
                worktree_path: None,
                current: false,
                kind,
            };
            let refs = [reference];
            let mut selected = String::new();
            let mut selected_group = Some(RefKind::Local);
            let mut requested = BranchRequests::default();
            let mut header = Pos2::ZERO;
            let mut row = Pos2::ZERO;
            for frame in 0..7 {
                let pointer = if frame < 4 { header } else { row };
                let mut events = vec![Event::PointerMoved(pointer)];
                let button = match frame {
                    1 | 2 if kind != RefKind::Local => Some(PointerButton::Primary),
                    4 | 5 => Some(PointerButton::Secondary),
                    _ => None,
                };
                if let Some(button) = button {
                    events.push(Event::PointerButton {
                        pos: pointer,
                        button,
                        pressed: frame == 1 || frame == 4,
                        modifiers: Modifiers::NONE,
                    });
                }
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            Pos2::ZERO,
                            Vec2::new(1100.0, 700.0),
                        )),
                        time: Some(frame as f64 * 0.25),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        header = ui.next_widget_position() + Vec2::new(70.0, 11.0);
                        row = header + Vec2::new(0.0, 23.0);
                        branch_group(
                            ui,
                            &refs,
                            None,
                            &mut selected,
                            &mut selected_group,
                            kind,
                            theme.palette(),
                            &mut requested,
                            &crate::shortcuts::ShortcutBindings::default(),
                        );
                    },
                );
                output.textures_delta.clear();
                if frame == 6 {
                    let items: &[&str] = if kind == RefKind::Tag {
                        &["Check Out…", "Push To…", "Copy", "Fast-Forward Merge"]
                    } else if kind == RefKind::Local {
                        &[
                            "Check Out…",
                            "Merge…",
                            "Rebase…",
                            "Fast-Forward Merge",
                            "Push",
                            "Push To…",
                            "Log",
                            "Reset…",
                            "Reset Advanced…",
                            "Rename…",
                            "Delete…",
                            "Set Tracked Branch…",
                            "Stop Tracking…",
                            "Copy",
                            "Copy Message",
                            "Copy ID",
                        ]
                    } else {
                        &[
                            "Check Out…",
                            "Merge…",
                            "Rebase…",
                            "Push",
                            "Push To…",
                            "Log",
                            "Reset…",
                            "Reset Advanced…",
                            "Delete…",
                            "Copy",
                        ]
                    };
                    for &item in items {
                        assert!(
                            output.shapes.iter().any(|shape| matches!(
                                &shape.shape,
                                eframe::egui::Shape::Text(text) if text.galley.text() == item
                            )),
                            "Missing context menu item {item}"
                        );
                    }
                    if kind == RefKind::Remote {
                        for item in ["Copy Message", "Copy ID"] {
                            assert!(
                                !output.shapes.iter().any(|shape| matches!(
                                    &shape.shape,
                                    eframe::egui::Shape::Text(text) if text.galley.text() == item
                                )),
                                "Remote branches do not copy a commit {item}"
                            );
                        }
                    }
                }
            }
            assert_eq!(selected, refs[0].full_name);
            assert_eq!(selected_group, None);
            assert!(requested.action.is_none());
        }
    }
}

#[test]
fn group_mouse_click_selects_group_instead_of_branch() {
    for button in [PointerButton::Primary, PointerButton::Secondary] {
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        let refs = vec![BranchRef {
            name: "feature".into(),
            full_name: "refs/heads/feature".into(),
            hash: "a".repeat(40),
            tag_subject: None,
            upstream: None,
            upstream_remote: None,
            upstream_delta: None,
            upstream_gone: false,
            worktree_path: None,
            current: false,
            kind: RefKind::Local,
        }];
        let mut selected = "refs/heads/feature".to_string();
        let mut selected_group = None;
        let mut requested = BranchRequests::default();
        let mut pointer = Pos2::ZERO;
        for (frame, pressed) in [None, None, Some(true), Some(false)]
            .into_iter()
            .enumerate()
        {
            let mut events = vec![Event::PointerMoved(pointer)];
            if let Some(pressed) = pressed {
                events.push(Event::PointerButton {
                    pos: pointer,
                    button,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
            }
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
                    time: Some(frame as f64 * 0.05),
                    events,
                    ..Default::default()
                },
                |ui| {
                    pointer = ui.next_widget_position() + Vec2::new(70.0, 11.0);
                    let _ = branch_group(
                        ui,
                        &refs,
                        None,
                        &mut selected,
                        &mut selected_group,
                        RefKind::Local,
                        crate::theme::ThemeChoice::Light.palette(),
                        &mut requested,
                        &crate::shortcuts::ShortcutBindings::default(),
                    );
                },
            );
            output.textures_delta.clear();
        }
        assert_eq!(selected_group, Some(RefKind::Local));
        assert!(selected.is_empty());
        assert!(requested.action.is_none());
    }
}

#[test]
fn selected_group_keeps_standard_header_geometry() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        theme.apply(&ctx);
        let refs = vec![BranchRef {
            name: "feature".into(),
            full_name: "refs/heads/feature".into(),
            hash: "a".repeat(40),
            tag_subject: None,
            upstream: None,
            upstream_remote: None,
            upstream_delta: None,
            upstream_gone: false,
            worktree_path: None,
            current: false,
            kind: RefKind::Local,
        }];
        let render = |selected_header: bool| {
            let mut selected = String::new();
            let mut selected_group = selected_header.then_some(RefKind::Local);
            let mut requested = BranchRequests::default();
            let mut result = None;
            for frame in 0..3 {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
                        time: Some(frame as f64 * 0.05),
                        ..Default::default()
                    },
                    |ui| {
                        if selected_header {
                            let _ = branch_group(
                                ui,
                                &refs,
                                None,
                                &mut selected,
                                &mut selected_group,
                                RefKind::Local,
                                theme.palette(),
                                &mut requested,
                                &crate::shortcuts::ShortcutBindings::default(),
                            );
                        } else {
                            let _ = section_header(
                                RichText::new(crate::i18n::tr_msg("Local Branches (1)"))
                                    .text_style(eframe::egui::TextStyle::Body),
                            )
                            .id_salt("Local Branches")
                            .default_open(true)
                            .show_unindented(ui, |ui| {
                                let _ =
                                    crate::ui::controls::selectable_row(ui, false, 22.0, |ui| {
                                        ui.label(crate::i18n::tr_msg("feature"));
                                    });
                            });
                        }
                    },
                );
                output.textures_delta.clear();
                result = Some(output);
            }
            result.unwrap()
        };
        let geometry = |output: &eframe::egui::FullOutput| {
            let mut title = None;
            let mut branch_y = None;
            let mut arrow = None;
            for shape in &output.shapes {
                match &shape.shape {
                    eframe::egui::Shape::Text(text)
                        if text.galley.job.text == "Local Branches (1)" =>
                    {
                        title = Some(text.galley.rect.translate(text.pos.to_vec2()));
                    }
                    eframe::egui::Shape::Text(text) if text.galley.job.text == "feature" => {
                        branch_y = Some(text.pos.y);
                    }
                    eframe::egui::Shape::Mesh(mesh) => {
                        arrow = Some(mesh.calc_bounds());
                    }
                    _ => {}
                }
            }
            (
                title.expect("Group title missing"),
                branch_y.expect("Branch row missing"),
                arrow.expect("Group arrow missing"),
            )
        };
        assert_eq!(geometry(&render(false)), geometry(&render(true)));
    }
}

fn branch_ref(name: &str, kind: RefKind) -> BranchRef {
    let full_name = match kind {
        RefKind::Local => format!("refs/heads/{name}"),
        RefKind::Remote => format!("refs/remotes/{name}"),
        RefKind::Tag => format!("refs/tags/{name}"),
    };
    BranchRef {
        name: name.into(),
        full_name,
        hash: "a".repeat(40),
        tag_subject: None,
        upstream: None,
        upstream_remote: None,
        upstream_delta: None,
        upstream_gone: false,
        worktree_path: None,
        current: false,
        kind,
    }
}

#[test]
fn local_tree_groups_only_feature_folders_and_counts_each_branch() {
    let refs = [
        branch_ref("main", RefKind::Local),
        branch_ref("release/1.x", RefKind::Local),
        branch_ref("feature/a", RefKind::Local),
        branch_ref("feature/ui/b", RefKind::Local),
    ];
    let tree = LocalTree::build(refs.iter());
    assert_eq!(tree.count(), 4);
    // Branches outside feature folders stay flat, including slashed names.
    assert_eq!(tree.leaves.len(), 2);
    assert_eq!(tree.leaves[1].name, "release/1.x");
    assert_eq!(tree.children.len(), 1);
    let (segment, feature) = &tree.children[0];
    assert_eq!(segment, "feature");
    assert_eq!(feature.count(), 2);
    assert_eq!(feature.leaves.len(), 1);
    assert_eq!(feature.children.len(), 1);
    assert_eq!(feature.children[0].0, "ui");
    assert_eq!(feature.children[0].1.count(), 1);
    assert!(is_group_folder("feature") && is_group_folder("Features"));
    assert!(!is_group_folder("release"));
    assert_eq!(group_title("feature"), "Features");
    assert_eq!(group_title("fix"), "Fixes");
    assert_eq!(group_title("1.0"), "1.0");
}

fn painted(output: &eframe::egui::FullOutput, label: &str) -> bool {
    output.shapes.iter().any(|shape| {
        let eframe::egui::Shape::Text(text) = &shape.shape else {
            return false;
        };
        let painted = text.galley.text();
        painted == label
            || painted
                .strip_prefix(label)
                .is_some_and(|rest| rest.starts_with(" ("))
    })
}

fn label_center(output: &eframe::egui::FullOutput, label: &str) -> Pos2 {
    output
        .shapes
        .iter()
        .find_map(|shape| {
            let eframe::egui::Shape::Text(text) = &shape.shape else {
                return None;
            };
            let painted = text.galley.text();
            let matches = painted == label
                || painted
                    .strip_prefix(label)
                    .is_some_and(|rest| rest.starts_with(" ("));
            matches.then(|| text.galley.rect.translate(text.pos.to_vec2()).center())
        })
        .unwrap_or_else(|| panic!("missing {label}"))
}

struct BranchPanel {
    ctx: Context,
    app: SannyGitApp,
    time: f64,
}

impl BranchPanel {
    fn new(theme: crate::theme::ThemeChoice) -> Self {
        Self::with_refs(
            theme,
            vec![
                branch_ref("main", RefKind::Local),
                branch_ref("origin/main", RefKind::Remote),
                branch_ref("v1", RefKind::Tag),
            ],
        )
    }

    fn with_refs(theme: crate::theme::ThemeChoice, entries: Vec<BranchRef>) -> Self {
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        app.repository_list.repositories = vec![
            crate::models::Repository {
                name: "alpha".into(),
                path: "/repos/alpha".into(),
            },
            crate::models::Repository {
                name: "beta".into(),
                path: "/repos/beta".into(),
            },
        ];
        app.repository_list.selected_repository = 0;
        app.branches.entries = entries;
        Self {
            ctx,
            app,
            time: 0.0,
        }
    }

    fn from_memory(theme: crate::theme::ThemeChoice, memory: eframe::egui::Memory) -> Self {
        let panel = Self::new(theme);
        panel.ctx.memory_mut(|stored| *stored = memory);
        crate::theme::install_fonts(&panel.ctx);
        egui_extras::install_image_loaders(&panel.ctx);
        theme.apply(&panel.ctx);
        panel
    }

    fn render(&mut self, events: Vec<Event>) -> eframe::egui::FullOutput {
        self.time += 0.05;
        let time = self.time;
        let mut output = self.ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 600.0))),
                time: Some(time),
                events,
                ..Default::default()
            },
            |ui| {
                ui.set_width(260.0);
                show(ui, &mut self.app);
            },
        );
        output.textures_delta.clear();
        output
    }

    fn settle(&mut self) -> eframe::egui::FullOutput {
        self.time += 1.0;
        self.render(Vec::new());
        self.time += 1.0;
        self.render(Vec::new())
    }

    fn click(&mut self, label: &str) {
        let output = self.render(Vec::new());
        let pos = label_center(&output, label);
        self.render(vec![Event::PointerMoved(pos)]);
        self.render(vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }]);
        self.render(vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }]);
        self.settle();
    }
}

fn assert_groups(output: &eframe::egui::FullOutput, local: bool, remote: bool, tags: bool) {
    assert_eq!(painted(output, "main"), local, "local group: {local}");
    assert_eq!(
        painted(output, "origin/main"),
        remote,
        "remote group: {remote}"
    );
    assert_eq!(painted(output, "v1"), tags, "tag group: {tags}");
}

fn text_rect(output: &eframe::egui::FullOutput, label: &str) -> Option<Rect> {
    output.shapes.iter().find_map(|shape| {
        let eframe::egui::Shape::Text(text) = &shape.shape else {
            return None;
        };
        (text.galley.job.text == label).then(|| text.galley.rect.translate(text.pos.to_vec2()))
    })
}

#[test]
fn local_branches_group_by_path_and_show_tracked_remote_with_missing_upstream() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        let mut refs = vec![
            branch_ref("main", RefKind::Local),
            branch_ref("release/1.x", RefKind::Local),
            branch_ref("feature/login", RefKind::Local),
            branch_ref("feature/signup", RefKind::Local),
            branch_ref("origin/main", RefKind::Remote),
            branch_ref("v1", RefKind::Tag),
        ];
        refs[0].upstream_delta = Some((0, 46));
        refs[0].upstream = Some("origin/main".into());
        refs[0].upstream_remote = Some("origin".into());
        refs[1].upstream = Some("origin/release/1.x".into());
        refs[1].upstream_remote = Some("origin".into());
        refs[2].upstream = Some("origin/login".into());
        refs[2].upstream_remote = Some("origin".into());
        refs[2].upstream_gone = true;
        refs[3].upstream = Some("origin/signup".into());
        refs[3].upstream_remote = Some("origin".into());
        let mut panel = BranchPanel::with_refs(theme, refs);
        let output = panel.settle();
        let painted_texts: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                eframe::egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect();
        for label in [
            "Features (2)",
            "Local Branches (2)",
            "Remote Branches (1)",
            "Tags (1)",
            "-46",
            "main < origin",
            "release/1.x origin",
            "login ? origin",
            "signup origin",
        ] {
            assert!(
                painted(&output, label),
                "missing {label}: {painted_texts:?}"
            );
        }
        assert!(
            !painted(&output, "Releases"),
            "Only feature folders become groups"
        );
        assert!(
            !output.shapes.iter().any(|shape| matches!(
                &shape.shape,
                eframe::egui::Shape::Text(text)
                    if text.galley.job.text == "main ? origin"
            )),
            "Only the missing upstream carries a question mark"
        );
        let login_x = text_rect(&output, "login ? origin").unwrap().left();
        let flat_x = text_rect(&output, "release/1.x origin").unwrap().left();
        let main_x = text_rect(&output, "main < origin").unwrap().left();
        let features_x = text_rect(&output, "Features (2)").unwrap().left();
        let locals_x = text_rect(&output, "Local Branches (2)").unwrap().left();
        assert_eq!(flat_x, main_x, "Slash-prefixed locals stay flat rows");
        assert!(
            (flat_x
                - 18.0
                - locals_x
                - panel
                    .ctx
                    .style_of(if theme == crate::theme::ThemeChoice::Dark {
                        egui::Theme::Dark
                    } else {
                        egui::Theme::Light
                    })
                    .spacing
                    .indent
                + 6.0)
                .abs()
                < 0.5,
            "Branch rows should use the shared tree step: header={locals_x}, row={flat_x}"
        );
        assert_eq!(
            features_x, locals_x,
            "Folder groups are siblings of Local Branches"
        );
        assert_eq!(
            login_x, flat_x,
            "Section children and folder children share one indent level"
        );
        assert!(
            login_x > features_x,
            "Branches inside a group indent past its header: header={features_x}, login={login_x}"
        );

        panel.click("Remote Branches (1)");
        panel.click("Tags (1)");
        let expanded = panel.settle();
        let remote_x = text_rect(&expanded, "origin/main").unwrap().left();
        let tag_x = text_rect(&expanded, "v1").unwrap().left();
        assert_eq!(remote_x, flat_x, "Remote rows share the section indent");
        assert_eq!(tag_x, flat_x, "Tag rows share the section indent");
        let remote_color = |label: &str| {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    eframe::egui::Shape::Text(text) if text.galley.job.text == label => text
                        .galley
                        .job
                        .sections
                        .last()
                        .map(|section| section.format.color),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {label}"))
        };
        assert_eq!(remote_color("login ? origin"), theme.palette().removed_text);
        assert_ne!(remote_color("signup origin"), theme.palette().removed_text);

        panel.click("Features (2)");
        let collapsed = panel.settle();
        assert!(!painted(&collapsed, "login ? origin"));
        assert!(painted(&collapsed, "Features (2)"));
        assert!(painted(&collapsed, "main < origin"));

        panel.click("Features (2)");
        let expanded = panel.settle();
        assert!(painted(&expanded, "login ? origin"));
        panel.click("login ? origin");
        panel.settle();
        assert_eq!(
            panel.app.branches.selected_branch,
            "refs/heads/feature/login"
        );
        assert_eq!(panel.app.branches.selected_ref_group, None);
    }
}

#[test]
fn nested_branch_groups_use_one_tree_step_per_level() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        let mut panel = BranchPanel::with_refs(
            theme,
            vec![
                branch_ref("main", RefKind::Local),
                branch_ref("feature/login", RefKind::Local),
                branch_ref("feature/mobile/payments", RefKind::Local),
            ],
        );
        let output = panel.settle();
        let x = |label| text_rect(&output, label).unwrap().left();
        let step = panel
            .ctx
            .style_of(if theme == crate::theme::ThemeChoice::Dark {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            })
            .spacing
            .indent
            - 6.0;
        assert!((x("Mobiles (1)") - x("Features (2)") - step).abs() < 0.5);
        assert!((x("payments") - 18.0 - x("Mobiles (1)") - step).abs() < 0.5);
        assert!((x("payments") - x("login") - step).abs() < 0.5);
    }
}
#[test]
fn branch_group_expansion_is_remembered_per_repository() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        let mut panel = BranchPanel::new(theme);
        assert_groups(&panel.settle(), true, false, false);

        panel.click("Local Branches");
        panel.click("Remote Branches");
        panel.click("Tags");
        assert_groups(&panel.settle(), false, true, true);

        panel.app.repository_list.selected_repository = 1;
        assert_groups(&panel.settle(), true, false, false);
        panel.click("Local Branches");
        assert_groups(&panel.settle(), false, false, false);

        panel.app.repository_list.selected_repository = 0;
        assert_groups(&panel.settle(), false, true, true);

        let memory = crate::test_support::restart_memory(&panel.ctx);
        let mut restored = BranchPanel::from_memory(theme, memory);
        assert_groups(&restored.settle(), false, true, true);
        restored.app.repository_list.selected_repository = 1;
        assert_groups(&restored.settle(), false, false, false);
    }
}

#[test]
fn worktree_branch_row_marks_worktree_in_tooltip_menu_and_layout() {
    let make_branch = || {
        let mut branch = branch_ref("feature/linked-worktree-branch", RefKind::Local);
        branch.worktree_path = Some("/work/repos/linked-topic".into());
        branch.upstream = Some("origin/feature/linked-worktree-branch".into());
        branch.upstream_remote = Some("origin".into());
        branch.upstream_delta = Some((2, 1));
        branch
    };
    let branch = make_branch();

    let tip = branch_tooltip(&branch, RefKind::Local);
    assert!(tip.contains("Worktree: /work/repos/linked-topic"), "{tip}");
    assert!(tip.contains("Double-click to open worktree"), "{tip}");

    let shortcuts = crate::shortcuts::ShortcutBindings::default();
    let requested = BranchRequests {
        action: None,
        rename_allowed: true,
        tag_add_allowed: true,
        tag_actions_allowed: true,
        tag_merge_allowed: true,
        tag_log_allowed: true,
        tag_patch_allowed: true,
        ref_reset_allowed: true,
        has_remote_refs: true,
    };
    let entries = branch_menu(&branch, &requested, &shortcuts);
    let labels: Vec<&str> = entries
        .iter()
        .filter_map(|entry| match entry {
            popup_menu::Entry::Item { label, .. } => Some(label.as_str()),
            popup_menu::Entry::Separator | popup_menu::Entry::Submenu { .. } => None,
        })
        .collect();
    assert!(labels.contains(&"Open Worktree…"), "{labels:?}");
    assert!(!labels.contains(&"Check Out…"), "{labels:?}");
    let (delete_enabled, delete_help) = entries
        .iter()
        .find_map(|entry| match entry {
            popup_menu::Entry::Item {
                label,
                enabled,
                help,
                ..
            } if label == "Delete…" => Some((*enabled, help.as_str())),
            _ => None,
        })
        .expect("Delete menu item should exist");
    assert!(!delete_enabled);
    assert_eq!(
        delete_help,
        "This branch is checked out in another worktree and cannot be deleted."
    );

    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        let mut main = branch_ref("main", RefKind::Local);
        main.current = true;
        let mut panel = BranchPanel::with_refs(theme, vec![main, make_branch()]);
        let output = panel.settle();
        assert!(painted(&output, "+2 -1"));
        assert!(
            output.shapes.iter().any(|shape| matches!(
                &shape.shape,
                eframe::egui::Shape::Text(text)
                    if text.galley.job.text.starts_with("linked-worktree-branch")
            )),
            "linked worktree branch should be painted in {theme:?}"
        );
    }
}

#[test]
fn worktree_checkout_dialog_keeps_stable_geometry_across_themes_sizes_and_long_paths() {
    let modal_rect = |ctx: &Context| {
        ctx.memory(|memory| {
            memory
                .area_rect(egui::Id::unique("branches.worktree.open"))
                .expect("worktree checkout modal should be painted")
        })
    };
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        for size in [Vec2::new(1100.0, 700.0), Vec2::new(1400.0, 900.0)] {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.branches.worktree_checkout = Some(crate::app::WorktreeCheckoutDialog {
                branch: "topic".into(),
                path: "/work/topic".into(),
            });
            let render = |app: &mut SannyGitApp| {
                let mut out = None;
                for _ in 0..3 {
                    let mut output = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| worktree_checkout_dialog(ui, app),
                    );
                    output.textures_delta.clear();
                    out = Some(output);
                }
                out.unwrap()
            };

            let short_out = render(&mut app);
            let short_rect = modal_rect(&ctx);
            assert!(painted(&short_out, "Open Worktree"));
            assert!(painted(&short_out, "Open in New Window"));
            assert!(painted(&short_out, "Cancel"));
            assert!(painted(
                &short_out,
                "Opening will add and open this worktree in the repository list."
            ));
            assert!(short_rect.left() >= 0.0 && short_rect.right() <= size.x);
            assert!(short_rect.top() >= 0.0 && short_rect.bottom() <= size.y);

            let long_path = format!(
                "/very/long/nested/workspace/{}/worktree",
                "segment/".repeat(18)
            );
            app.repository_list
                .repositories
                .push(crate::models::Repository {
                    name: "worktree".into(),
                    path: long_path.clone(),
                });
            app.branches.worktree_checkout = Some(crate::app::WorktreeCheckoutDialog {
                branch: format!("feature/{}", "very-long-branch-name-".repeat(8)),
                path: long_path,
            });
            let long_out = render(&mut app);
            let long_rect = modal_rect(&ctx);
            assert!(painted(
                &long_out,
                "Opening will switch the active repository to this worktree."
            ));
            assert!(
                (long_rect.width() - short_rect.width()).abs() < 1.0,
                "modal width changed in {theme:?} at {size:?}: short={short_rect:?}, long={long_rect:?}"
            );
            assert!(
                (long_rect.height() - short_rect.height()).abs() < 1.0,
                "modal height changed in {theme:?} at {size:?}: short={short_rect:?}, long={long_rect:?}"
            );
        }
    }
}
