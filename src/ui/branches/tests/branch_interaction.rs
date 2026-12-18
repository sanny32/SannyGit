use super::*;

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
            app.repository_list.repositories = crate::mock_data::repositories();
            app.repository_list.selected_repository = 1;
            app.branches.entries = vec![BranchRef {
                created_unix: 0,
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
            created_unix: 0,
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
                    let shortcuts = crate::shortcuts::ShortcutBindings::default();
                    let mut list_ctx = BranchListCtx {
                        palette: theme.palette(),
                        selected: &mut selected,
                        selected_group: &mut selected_group,
                        repository_path: "",
                        requested: &mut requested,
                        shortcuts: &shortcuts,
                    };
                    let _ = branch_group(ui, &refs, None, RefKind::Local, &mut list_ctx);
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
        created_unix: 0,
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
        created_unix: 0,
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
                created_unix: 0,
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
                        let shortcuts = crate::shortcuts::ShortcutBindings::default();
                        let mut list_ctx = BranchListCtx {
                            palette: theme.palette(),
                            selected: &mut selected,
                            selected_group: &mut selected_group,
                            repository_path: "",
                            requested: &mut requested,
                            shortcuts: &shortcuts,
                        };
                        branch_group(ui, &refs, None, kind, &mut list_ctx);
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
                            "Pull…",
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
                        for item in ["Copy Message", "Copy ID", "Pull…"] {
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
            created_unix: 0,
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
                    let shortcuts = crate::shortcuts::ShortcutBindings::default();
                    let mut list_ctx = BranchListCtx {
                        palette: crate::theme::ThemeChoice::Light.palette(),
                        selected: &mut selected,
                        selected_group: &mut selected_group,
                        repository_path: "",
                        requested: &mut requested,
                        shortcuts: &shortcuts,
                    };
                    let _ = branch_group(ui, &refs, None, RefKind::Local, &mut list_ctx);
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
            created_unix: 0,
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
                            let shortcuts = crate::shortcuts::ShortcutBindings::default();
                            let mut list_ctx = BranchListCtx {
                                palette: theme.palette(),
                                selected: &mut selected,
                                selected_group: &mut selected_group,
                                repository_path: "",
                                requested: &mut requested,
                                shortcuts: &shortcuts,
                            };
                            let _ = branch_group(ui, &refs, None, RefKind::Local, &mut list_ctx);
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
