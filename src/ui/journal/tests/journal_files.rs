use super::*;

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
