use super::*;
use crate::theme::{install_fonts, ThemeChoice};
use eframe::egui::{self, Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect};

#[test]
fn history_is_centered_over_the_parent_including_native_decorations() {
    let outer = Rect::from_min_size(egui::pos2(200.0, 100.0), Vec2::new(1536.0, 1024.0));
    let inner = Rect::from_min_size(egui::pos2(208.0, 130.0), Vec2::new(1520.0, 986.0));
    assert_eq!(
        history_position(outer, Some(inner), Vec2::new(1200.0, 800.0)),
        egui::pos2(360.0, 193.0)
    );
    let outer = Rect::from_min_size(egui::pos2(-1920.0, 0.0), Vec2::new(1600.0, 900.0));
    assert_eq!(
        history_position(outer, None, Vec2::new(1400.0, 900.0)),
        egui::pos2(-1820.0, 0.0)
    );
}

#[test]
fn file_columns_resize_and_keep_widths_when_the_commit_changes() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = Context::default();
        install_fonts(&ctx);
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        let render = |app: &mut SannyGitApp, events| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(500.0, 280.0))),
                    events,
                    ..Default::default()
                },
                |ui| files(ui, app),
            );
            output.textures_delta.clear();
            output
        };
        let column_x = |output: &egui::FullOutput| {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == "Modification" => {
                        Some(text.pos.x)
                    }
                    _ => None,
                })
                .unwrap()
        };
        for _ in 0..3 {
            render(&mut app, vec![]);
        }
        let output = render(&mut app, vec![]);
        let before = column_x(&output);
        let pointer = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::LineSegment { points, .. }
                    if (points[0].x - points[1].x).abs() < 0.1 =>
                {
                    Some((points[0] + points[1].to_vec2()) * 0.5)
                }
                _ => None,
            })
            .unwrap();
        render(&mut app, vec![Event::PointerMoved(pointer)]);
        render(
            &mut app,
            vec![Event::PointerButton {
                pos: pointer,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            }],
        );
        let moved = pointer + Vec2::new(24.0, 0.0);
        for _ in 0..3 {
            render(&mut app, vec![Event::PointerMoved(moved)]);
        }
        render(
            &mut app,
            vec![Event::PointerButton {
                pos: moved,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }],
        );
        let after = column_x(&render(&mut app, vec![]));
        assert!(
            after > before + 16.0,
            "Column did not resize: {before} -> {after}"
        );
        app.workspace.history.selected_commit = Some("another commit".into());
        assert_eq!(column_x(&render(&mut app, vec![])), after);
    }
}

#[test]
fn copy_icon_copies_the_full_commit_hash() {
    let ctx = Context::default();
    install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.workspace.history.commits = crate::mock_data::commits();
    let hash = app.workspace.history.commits[0].hash.clone();
    app.select_commit(hash.clone());
    let render = |events| {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(360.0, 240.0))),
                events,
                ..Default::default()
            },
            |ui| metadata(ui, &app),
        );
        output.textures_delta.clear();
        output
    };
    let output = render(vec![]);
    let pointer = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.job.text == hash.get(..8).unwrap_or(&hash) => {
                Some(egui::pos2(
                    text.pos.x + text.galley.size().x + 8.0 + icons::BUTTON_SIZE / 2.0,
                    text.pos.y + text.galley.size().y / 2.0,
                ))
            }
            _ => None,
        })
        .unwrap();
    render(vec![
        Event::PointerMoved(pointer),
        Event::PointerButton {
            pos: pointer,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        },
    ]);
    let output = render(vec![Event::PointerButton {
        pos: pointer,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    }]);
    assert!(output
        .platform_output
        .commands
        .iter()
        .any(|command| matches!(command, egui::OutputCommand::CopyText(text) if text == &hash)));
}

#[test]
fn file_table_selects_from_each_column_and_filters_without_losing_selection() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for (label, occurrence) in [("app.rs", 0), ("Modified", 1), ("crates/sannygit/src", 1)] {
            let ctx = Context::default();
            install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.workspace.history.commit_files = Some(
                crate::mock_data::changes()
                    .into_iter()
                    .take(2)
                    .map(|file| crate::history::CommitFile {
                        status: "M".into(),
                        path: file.path,
                        original_path: None,
                    })
                    .collect(),
            );
            let selected = app.workspace.history.commit_files.as_ref().unwrap()[1]
                .path
                .clone();
            let render = |app: &mut SannyGitApp, events| {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(450.0, 250.0))),
                        events,
                        ..Default::default()
                    },
                    |ui| files(ui, app),
                );
                output.textures_delta.clear();
                output
            };
            let position = |output: &egui::FullOutput, label: &str, occurrence| {
                output
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.job.text == label => {
                            Some(text.pos + text.galley.size() / 2.0)
                        }
                        _ => None,
                    })
                    .nth(occurrence)
                    .unwrap()
            };
            for _ in 0..3 {
                render(&mut app, vec![]);
            }
            let pointer = position(&render(&mut app, vec![]), label, occurrence);
            for pressed in [true, false] {
                render(
                    &mut app,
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
            assert_eq!(
                app.workspace.history.selected_commit_file.as_ref(),
                Some(&selected),
                "{theme:?}: {label}"
            );
            let pointer = position(&render(&mut app, vec![]), "File filter", 0);
            for pressed in [true, false] {
                render(
                    &mut app,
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
            render(&mut app, vec![Event::Text("app.rs".into())]);
            let output = render(&mut app, vec![]);
            assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == "main.rs")));
            assert_eq!(
                app.workspace.history.selected_commit_file.as_ref(),
                Some(&selected)
            );
            assert_eq!(
                app.workspace.history.commit_files.as_ref().unwrap().len(),
                2
            );
        }
    }
}

#[test]
fn commit_details_geometry_is_stable_across_file_loading_errors_and_retry() {
    use crate::theme::InterfaceStyle;
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for style in [InterfaceStyle::Classic, InterfaceStyle::Modern] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = Context::default();
                install_fonts(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                app.settings.interface_style = style;
                app.workspace.history.commits = crate::mock_data::commits();
                app.select_commit(app.workspace.history.commits[0].hash.clone());
                let render = |app: &mut SannyGitApp| {
                    let mut output = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| details(ui, app),
                    );
                    output.textures_delta.clear();
                    output
                };
                let mut baseline = None;
                for stage in 0..6 {
                    match stage {
                        1 => {
                            app.workspace.history.commit_preview_error =
                                Some("Long diagnostic ".repeat(100))
                        }
                        2 => {
                            app.retry_commit_preview();
                            app.workspace.history.commit_files =
                                Some(vec![crate::history::CommitFile {
                                    status: "A".into(),
                                    path: "file.txt".into(),
                                    original_path: None,
                                }]);
                            app.workspace.history.selected_commit_file = Some("file.txt".into());
                        }
                        3 => {
                            app.workspace.history.commit_preview = Some(
                                crate::models::DiffPreview::new(&"+preview line\n".repeat(500)),
                            )
                        }
                        4 => {
                            app.workspace.history.commit_preview = None;
                            app.workspace.history.commit_preview_error =
                                Some("File diff limit ".repeat(100));
                        }
                        5 => app.retry_commit_preview(),
                        _ => {}
                    }
                    for _ in 0..5 {
                        render(&mut app);
                    }
                    let output = render(&mut app);
                    let rect = egui::AreaState::load(&ctx, egui::Id::unique("journal.details"))
                        .unwrap()
                        .rect();
                    if let Some(before) = baseline {
                        assert_eq!(rect, before, "stage {stage}: {theme:?} {style:?} {size:?}");
                    } else {
                        baseline = Some(rect);
                    }
                    assert!(rect.width() <= size.x && rect.height() <= size.y);
                    assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text.contains("Long diagnostic") || text.galley.job.text.contains("File diff limit"))));
                    if stage >= 2 {
                        assert_eq!(
                            app.workspace.history.selected_commit_file.as_deref(),
                            Some("file.txt")
                        );
                        assert_eq!(
                            app.workspace.history.commit_files.as_ref().unwrap().len(),
                            1
                        );
                    }
                }
            }
        }
    }
}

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

fn menu_item(entries: &[Entry<CommitAction>], label: &str) -> (bool, CommitAction) {
    entries
        .iter()
        .find_map(|entry| match entry {
            Entry::Item {
                label: item,
                enabled,
                action,
                ..
            } if item == label => Some((*enabled, action.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("Missing menu item {label}"))
}

fn sample_commit(hash: &str, message: &str) -> crate::models::Commit {
    crate::models::Commit::new(
        message,
        "Sam",
        "sam@example.invalid",
        "2026-01-01T00:00:00Z",
        hash,
        Vec::new(),
        0,
    )
}

#[test]
fn commit_menu_limits_head_operations_and_pushes_the_current_branch() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let head = "aa".repeat(20);
    let other = "bb".repeat(20);
    app.repository_list
        .repositories
        .push(crate::models::Repository {
            name: "Repo".into(),
            path: "/repo".into(),
        });
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.branches.current = true;
    app.branches.branch_head_exists = true;
    app.branches.head_commit.clone_from(&head);
    app.workspace.history.commits = vec![
        sample_commit(&head, "Head"),
        sample_commit(&other, "Other\n\nbody"),
    ];
    app.branches.entries = vec![
        crate::models::BranchRef {
            name: "topic".into(),
            full_name: "refs/heads/topic".into(),
            hash: other.clone(),
            upstream: None,
            upstream_remote: None,
            upstream_delta: None,
            upstream_gone: false,
            worktree_path: None,
            tag_subject: None,
            current: false,
            kind: RefKind::Local,
        },
        crate::models::BranchRef {
            name: "copy".into(),
            full_name: "refs/heads/copy".into(),
            hash: other.clone(),
            upstream: None,
            upstream_remote: None,
            upstream_delta: None,
            upstream_gone: false,
            worktree_path: None,
            tag_subject: None,
            current: false,
            kind: RefKind::Local,
        },
    ];
    let ambiguous = commit_menu(&app, 1);
    assert!(!menu_item(&ambiguous, "Push").0);
    assert!(menu_item(&ambiguous, "Merge…").0);
    app.branches.entries[0].current = true;
    assert!(!menu_item(&commit_menu(&app, 1), "Push").0);
    app.branches.entries[0].hash.clone_from(&head);
    app.branches.entries[0].upstream = Some("origin/main".into());
    let menu = commit_menu(&app, 1);
    assert!(menu_item(&menu, "Log").0);
    assert!(menu_item(&menu, "Merge…").0);
    assert!(menu_item(&menu, "Rebase…").0);
    assert!(menu_item(&menu, "Reset…").0);
    assert!(menu_item(&menu, "Reset Advanced…").0);
    assert!(matches!(
        menu_item(&menu, "Push").1,
        CommitAction::Push(hash) if hash == other
    ));
    assert!(matches!(
        menu_item(&menu, "Copy Message").1,
        CommitAction::CopyMessage(message) if message == "Other\n\nbody"
    ));
    assert!(matches!(
        menu_item(&menu, "Copy ID").1,
        CommitAction::CopyId(hash) if hash == other
    ));
    let head_menu = commit_menu(&app, 0);
    assert!(!menu_item(&head_menu, "Merge…").0);
    assert!(!menu_item(&head_menu, "Rebase…").0);
    assert!(!menu_item(&head_menu, "Cherry-Pick").0);
    assert!(!menu_item(&head_menu, "Revert").0);
    assert!(menu_item(&head_menu, "Push").0);
    assert!(menu_item(&head_menu, "Reset…").0);
    assert!(menu_item(&head_menu, "Copy ID").0);
}

#[test]
fn journal_context_menu_lists_commit_commands_and_copies_the_id() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = Context::default();
        install_fonts(&ctx);
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        app.workspace.history.commits = crate::mock_data::commits();
        let hash = app.workspace.history.commits[0].hash.clone();
        let subject = app.workspace.history.commits[0].subject().to_owned();
        let render = |app: &mut SannyGitApp, events| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 700.0))),
                    events,
                    ..Default::default()
                },
                |ui| rows(ui, app, false),
            );
            output.textures_delta.clear();
            output
        };
        let position = |output: &egui::FullOutput, label: &str| {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == label => {
                        Some(text.pos + text.galley.size() / 2.0)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Missing {label} in {theme:?}"))
        };
        for _ in 0..3 {
            render(&mut app, vec![]);
        }
        let output = render(&mut app, vec![]);
        let pointer = position(&output, &subject);
        for pressed in [true, false] {
            render(
                &mut app,
                vec![
                    Event::PointerMoved(pointer),
                    Event::PointerButton {
                        pos: pointer,
                        button: PointerButton::Secondary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
        for _ in 0..3 {
            render(&mut app, vec![]);
        }
        let output = render(&mut app, vec![]);
        for item in [
            "Log",
            "Merge…",
            "Rebase…",
            "Cherry-Pick",
            "Revert",
            "Reset…",
            "Reset Advanced…",
            "Push",
            "Copy Message",
            "Copy ID",
        ] {
            position(&output, item);
        }
        let copy_at = position(&output, "Copy ID");
        render(&mut app, vec![Event::PointerMoved(copy_at)]);
        let mut copied = false;
        for pressed in [true, false] {
            let output = render(
                &mut app,
                vec![Event::PointerButton {
                    pos: copy_at,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
            );
            copied |= output.platform_output.commands.iter().any(
                |command| matches!(command, egui::OutputCommand::CopyText(text) if text == &hash),
            );
        }
        assert!(copied, "Copy ID did not copy {hash} in {theme:?}");
        assert_eq!(
            app.workspace.history.selected_commit.as_deref(),
            Some(hash.as_str())
        );
    }
}

#[test]
fn commit_columns_resize_and_keep_their_widths() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = Context::default();
        install_fonts(&ctx);
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        app.workspace.history.commits = crate::mock_data::commits();
        let render = |app: &mut SannyGitApp, events| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 420.0))),
                    events,
                    ..Default::default()
                },
                |ui| rows(ui, app, false),
            );
            output.textures_delta.clear();
            output
        };
        let header_x = |output: &egui::FullOutput, label: &str| {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == label => Some(text.pos.x),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Missing {label} header in {theme:?}"))
        };
        let separator = |output: &egui::FullOutput, left_of: f32| {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::LineSegment { points, .. }
                        if (points[0].x - points[1].x).abs() < 0.1
                            && points[0].x < left_of
                            && left_of - points[0].x < 24.0 =>
                    {
                        Some((points[0] + points[1].to_vec2()) * 0.5)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Missing separator left of {left_of} in {theme:?}"))
        };
        let drag = |app: &mut SannyGitApp, from: Pos2, delta: f32| {
            render(app, vec![Event::PointerMoved(from)]);
            render(
                app,
                vec![Event::PointerButton {
                    pos: from,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                }],
            );
            let moved = from + Vec2::new(delta, 0.0);
            for _ in 0..3 {
                render(app, vec![Event::PointerMoved(moved)]);
            }
            render(
                app,
                vec![Event::PointerButton {
                    pos: moved,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                }],
            );
        };
        for _ in 0..3 {
            render(&mut app, vec![]);
        }
        let output = render(&mut app, vec![]);
        let author = header_x(&output, "Author");
        let date = header_x(&output, "Date");
        let hash = header_x(&output, "Hash");
        let author_separator = separator(&output, date);

        // Dragging the Author/Date divider moves the boundary right:
        // Author keeps its label position, Date moves right, Hash stays.
        drag(&mut app, author_separator, 24.0);
        let output = render(&mut app, vec![]);
        assert!((header_x(&output, "Author") - author).abs() < 1.0);
        assert!(header_x(&output, "Date") > date + 12.0);
        assert!((header_x(&output, "Hash") - hash).abs() < 1.0);

        // Dragging the Date/Hash divider moves Hash right and keeps Date.
        let output = render(&mut app, vec![]);
        let date_before = header_x(&output, "Date");
        let hash_before = header_x(&output, "Hash");
        let date_separator = separator(&output, hash_before);
        drag(&mut app, date_separator, 24.0);
        let output = render(&mut app, vec![]);
        assert!((header_x(&output, "Date") - date_before).abs() < 1.0);
        assert!(header_x(&output, "Hash") > hash_before + 12.0);

        // Dragging the Message/Author divider resizes Author against the
        // flexible Message column.
        let output = render(&mut app, vec![]);
        let author_before = header_x(&output, "Author");
        let date_before = header_x(&output, "Date");
        let message_separator = separator(&output, author_before);
        drag(&mut app, message_separator, 20.0);
        let output = render(&mut app, vec![]);
        assert!(header_x(&output, "Author") > author_before + 8.0);
        assert!((header_x(&output, "Date") - date_before).abs() < 1.0);

        // Widths persist across renders and commit changes.
        let expected = (
            header_x(&output, "Author"),
            header_x(&output, "Date"),
            header_x(&output, "Hash"),
        );
        app.workspace.history.selected_commit = Some(app.workspace.history.commits[1].hash.clone());
        for _ in 0..3 {
            let output = render(&mut app, vec![]);
            assert_eq!(
                (
                    header_x(&output, "Author"),
                    header_x(&output, "Date"),
                    header_x(&output, "Hash"),
                ),
                expected
            );
        }
    }
}
