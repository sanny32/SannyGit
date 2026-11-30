use super::*;

#[test]
fn appending_and_cancelling_keep_scrolled_rows_graph_nodes_and_selection_stationary() {
    use crate::theme::InterfaceStyle;
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for style in [InterfaceStyle::Classic, InterfaceStyle::Modern] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = Context::default();
                install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                app.settings.interface_style = style;
                app.repository_list.repositories = crate::mock_data::repositories();
                app.repository_list.selected_repository = 0;
                app.set_view_current(true);
                let mut commits = crate::mock_data::long_history();
                let tail = commits.split_off(60);
                app.workspace.history.commits = commits;
                app.workspace.history.history_max_lane = 1;
                app.workspace.history.selected_commit =
                    Some(app.workspace.history.commits[20].hash.clone());
                let selected = app.workspace.history.selected_commit.clone();
                let mut time = 0.0;
                let mut render = |app: &mut SannyGitApp, events| {
                    time += 0.1;
                    let mut output = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                            time: Some(time),
                            events,
                            ..Default::default()
                        },
                        |ui| crate::ui::show(ui, app),
                    );
                    output.textures_delta.clear();
                    output
                };
                let rows = |output: &egui::FullOutput| {
                    output
                        .shapes
                        .iter()
                        .filter_map(|shape| match &shape.shape {
                            egui::Shape::Text(text)
                                if text.galley.job.text.starts_with("History ")
                                    && text.galley.job.text.contains(':') =>
                            {
                                Some((text.galley.job.text.clone(), text.pos))
                            }
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                };
                let nodes = |output: &egui::FullOutput| {
                    output
                        .shapes
                        .iter()
                        .filter_map(|shape| match &shape.shape {
                            egui::Shape::Circle(circle)
                                if circle.radius == 3.5
                                    && shape.clip_rect.contains(circle.center) =>
                            {
                                Some(circle.center)
                            }
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                };
                for _ in 0..4 {
                    render(&mut app, vec![]);
                }
                let initial = render(&mut app, vec![]);
                let pointer = rows(&initial)[0].1;
                render(
                    &mut app,
                    vec![
                        Event::PointerMoved(pointer),
                        Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: egui::vec2(0.0, -10000.0),
                            phase: egui::TouchPhase::Move,
                            source: egui::MouseWheelSource::Wheel,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
                render(&mut app, vec![Event::PointerMoved(Pos2::ZERO)]);
                for _ in 0..12 {
                    render(&mut app, vec![]);
                }
                let before = render(&mut app, vec![]);
                let baseline = rows(&before);
                let graph = nodes(&before);
                assert_ne!(baseline, rows(&initial));
                assert!(!graph.is_empty());
                app.reload_history();
                for _ in 0..3 {
                    let output = render(&mut app, vec![]);
                    assert_eq!(rows(&output), baseline);
                    assert_eq!(nodes(&output), graph);
                }
                app.cancel_history();
                let output = render(&mut app, vec![]);
                assert_eq!(rows(&output), baseline);
                app.workspace.history.commits.extend(tail);
                app.workspace.history.history_max_lane = 6;
                for _ in 0..3 {
                    let output = render(&mut app, vec![]);
                    assert_eq!(
                        rows(&output),
                        baseline,
                        "Rows moved after append: {theme:?} {style:?} {size:?}"
                    );
                    assert_eq!(
                        nodes(&output),
                        graph,
                        "Graph nodes moved when later lanes were added"
                    );
                    assert_eq!(app.workspace.history.selected_commit, selected);
                }
            }
        }
    }
}
#[test]
fn history_status_preserves_rows_controls_scroll_and_selection() {
    use crate::theme::InterfaceStyle;
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for style in [InterfaceStyle::Classic, InterfaceStyle::Modern] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let context = Context::default();
                install_fonts(&context);
                egui_extras::install_image_loaders(&context);
                theme.apply(&context);
                let mut app = SannyGitApp::with_theme(theme);
                app.settings.interface_style = style;
                app.repository_list.repositories = crate::mock_data::repositories();
                app.repository_list.selected_repository = 0;
                app.workspace.history.commits = crate::mock_data::long_history();
                app.workspace.history.selected_commit =
                    Some(app.workspace.history.commits[10].hash.clone());
                let selected = app.workspace.history.selected_commit.clone();
                let mut time = 0.0;
                let mut render = |app: &mut SannyGitApp, events| {
                    time += 0.1;
                    let mut output = context.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                            time: Some(time),
                            events,
                            ..Default::default()
                        },
                        |ui| crate::ui::show(ui, app),
                    );
                    output.textures_delta.clear();
                    output
                };
                for _ in 0..4 {
                    render(&mut app, vec![]);
                }
                let positions = |output: &egui::FullOutput| {
                    output
                        .shapes
                        .iter()
                        .filter_map(|shape| match &shape.shape {
                            egui::Shape::Text(text)
                                if (text.galley.job.text.starts_with("History ")
                                    && text.galley.job.text.contains(':'))
                                    || [
                                        "Journal",
                                        "Reload",
                                        "Current branch",
                                        "Message",
                                        "Author",
                                        "Date",
                                        "Hash",
                                    ]
                                    .contains(&text.galley.job.text.as_str()) =>
                            {
                                Some((text.galley.job.text.clone(), text.pos))
                            }
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                };
                let initial = render(&mut app, vec![]);
                let initial_positions = positions(&initial);
                let pointer = initial_positions
                    .iter()
                    .find(|(label, _)| label.starts_with("History "))
                    .unwrap()
                    .1;
                render(
                    &mut app,
                    vec![
                        Event::PointerMoved(pointer),
                        Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            phase: egui::TouchPhase::Move,
                            source: egui::MouseWheelSource::Wheel,
                            delta: egui::vec2(0.0, -240.0),
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
                render(&mut app, vec![Event::PointerMoved(Pos2::ZERO)]);
                for _ in 0..12 {
                    render(&mut app, vec![]);
                }
                let baseline = positions(&render(&mut app, vec![]));
                assert_ne!(
                    baseline, initial_positions,
                    "History did not scroll: {theme:?} {style:?} {size:?}"
                );
                assert!(baseline
                    .iter()
                    .any(|(label, _)| label.starts_with("History ")));
                for stage in 0..5 {
                    match stage {
                        0 => app.workspace.history.history_loading = true,
                        1 => {
                            app.workspace.history.history_loading = false;
                            app.workspace.history.history_error =
                                Some("Cannot read history. ".repeat(100));
                        }
                        2 => app.reload_history(),
                        3 => {
                            app.workspace.history.history_loading = false;
                            app.workspace.history.history_error =
                                Some("History reload cancelled".into());
                        }
                        _ => {
                            app.workspace.history.history_error = None;
                        }
                    }
                    for _ in 0..3 {
                        let output = render(&mut app, vec![]);
                        let after = positions(&output);
                        assert_eq!(after.len(), baseline.len());
                        for ((label, position), (before_label, before_position)) in
                            after.iter().zip(&baseline)
                        {
                            assert_eq!(label, before_label);
                            assert!((*position - *before_position).length() < 1.0,
                                "History moved at stage {stage}: {theme:?} {style:?} {size:?}: {label} {before_position:?} -> {position:?}");
                        }
                        assert_eq!(app.workspace.history.selected_commit, selected);
                    }
                }
            }
        }
    }
}
#[test]
fn single_click_selects_and_double_click_opens_history() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for label in [
            "Improve diff view highlighting",
            "SaNNy",
            "2 hours ago",
            "a1b2c3d",
        ] {
            let context = Context::default();
            install_fonts(&context);
            theme.apply(&context);
            let mut app = SannyGitApp::with_theme(theme);
            app.workspace.history.commits = crate::mock_data::commits();
            let render = |app: &mut SannyGitApp, events| {
                context.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 300.0))),
                        events,
                        ..Default::default()
                    },
                    |ui| show(ui, app),
                )
            };
            let mut output = render(&mut app, Vec::new());
            let position = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == label => {
                        Some(text.galley.rect.translate(text.pos.to_vec2()).center())
                    }
                    _ => None,
                })
                .expect("Commit cell is missing");
            output.textures_delta.clear();
            for pressed in [true, false] {
                let mut output = render(
                    &mut app,
                    vec![
                        Event::PointerMoved(position),
                        Event::PointerButton {
                            pos: position,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
                output.textures_delta.clear();
            }
            assert_eq!(
                app.workspace.history.selected_commit.as_deref(),
                Some("a1b2c3d"),
                "Click on {label} in {theme:?}"
            );
            assert!(!app.workspace.history.commit_details_open);
            for pressed in [true, false] {
                let mut output = render(
                    &mut app,
                    vec![
                        Event::PointerMoved(position),
                        Event::PointerButton {
                            pos: position,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
                output.textures_delta.clear();
            }
            assert!(
                app.workspace.history.commit_details_open,
                "Double click on {label} in {theme:?}"
            );
            assert_eq!(
                app.workspace.history.selected_commit.as_deref(),
                Some("a1b2c3d")
            );
        }
    }
}
#[test]
fn history_diff_view_mode_is_persisted() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = Context::default();
        install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        app.workspace.history.commits = crate::mock_data::commits();
        app.workspace.history.selected_commit = Some(app.workspace.history.commits[0].hash.clone());
        app.workspace.history.commit_preview =
            Some(crate::models::DiffPreview::new("@@ -1 +1 @@\n-old\n+new\n"));
        let render = |app: &mut SannyGitApp, events| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
                    events,
                    ..Default::default()
                },
                |ui| history_contents(ui, app),
            );
            output.textures_delta.clear();
            output
        };
        let mode_id = egui::Id::unique("history.diff.side_by_side");
        // The side-by-side divider only exists in the split view; a saved
        // Unified mode must render without it after a restart.
        let divider_fill = app.palette().border;
        let has_split_divider = |output: &egui::FullOutput| {
            output.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Rect(rect)
                    if rect.fill == divider_fill && rect.rect.height() > 100.0)
            })
        };
        let click = |app: &mut SannyGitApp, label: &str| {
            let pointer = render(app, vec![])
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == label => {
                        Some(text.galley.rect.translate(text.pos.to_vec2()).center())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Missing {label} toggle in {theme:?}"));
            for pressed in [true, false] {
                render(
                    app,
                    vec![
                        Event::PointerMoved(pointer),
                        Event::PointerButton {
                            pos: pointer,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
        };
        for _ in 0..3 {
            render(&mut app, vec![]);
        }
        assert_eq!(
            ctx.data_mut(|data| data.get_persisted::<bool>(mode_id)),
            Some(true),
            "Default mode is not persisted in {theme:?}"
        );
        assert!(has_split_divider(&render(&mut app, vec![])));
        click(&mut app, "Unified");
        assert_eq!(
            ctx.data_mut(|data| data.get_persisted::<bool>(mode_id)),
            Some(false),
            "Unified mode is not persisted in {theme:?}"
        );
        assert!(!has_split_divider(&render(&mut app, vec![])));
        click(&mut app, "Side by Side");
        assert_eq!(
            ctx.data_mut(|data| data.get_persisted::<bool>(mode_id)),
            Some(true),
            "Side by Side mode is not persisted in {theme:?}"
        );
        assert!(has_split_divider(&render(&mut app, vec![])));
        // A restored session picks the saved mode up before any click.
        click(&mut app, "Unified");
        let restored = crate::test_support::restart_memory(&ctx);
        let restored_ctx = Context::default();
        install_fonts(&restored_ctx);
        theme.apply(&restored_ctx);
        restored_ctx.memory_mut(|memory| *memory = restored);
        let mut output = restored_ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
                ..Default::default()
            },
            |ui| history_contents(ui, &mut app),
        );
        output.textures_delta.clear();
        assert!(
            !output.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Rect(rect)
                    if rect.fill == divider_fill && rect.rect.height() > 100.0)
            }),
            "Restored session did not keep Unified mode in {theme:?}"
        );
    }
}
