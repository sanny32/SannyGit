use super::*;
use crate::theme::ThemeChoice;
use eframe::egui::{pos2, vec2, Context, Event, Modifiers, PointerButton, RawInput, Rect};

#[test]
fn conflict_solver_leaves_workspace_enabled_and_conflict_confirmations_are_modal() {
    use crate::{app::conflict::Dialog, conflict::Action};

    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [vec2(1100.0, 700.0), vec2(1536.0, 1024.0)] {
            let ctx = Context::default();
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            for (action, open_dialog) in [
                (Some(Action::Edit), false),
                (Some(Action::Edit), true),
                (Some(Action::Ours), false),
                (None, false),
            ] {
                app.repository_list.open_dialog = open_dialog;
                app.dialogs.conflict_dialog =
                    action.map(|action| Dialog::new(Default::default(), "file".into(), action));
                let modal = open_dialog || action == Some(Action::Ours);
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                        ..Default::default()
                    },
                    |ui| {
                        show(ui, &mut app);
                        assert_eq!(ui.is_enabled(), !modal);
                        if modal {
                            assert!(ui.opacity() < 1.0);
                        } else {
                            assert_eq!(ui.opacity(), 1.0);
                        }
                    },
                );
                output.textures_delta.clear();
            }
        }
    }
}

#[test]
fn welcome_fits_supported_sizes_and_keeps_geometry_when_selecting_actions() {
    use crate::app::WelcomeAction;
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [vec2(1100.0, 700.0), vec2(1536.0, 1024.0)] {
            for zoom in [1.0, 1.5] {
                let ctx = Context::default();
                crate::theme::install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                theme.apply(&ctx);
                ctx.set_zoom_factor(zoom);
                let mut app = SannyGitApp::with_theme(theme);
                app.dialogs.welcome_open = true;
                app.repository_list.repositories = crate::mock_data::repositories();
                let mut initial = None;
                for action in [
                    WelcomeAction::Reopen,
                    WelcomeAction::Add,
                    WelcomeAction::Clone,
                ] {
                    app.dialogs.welcome_action = action;
                    for _ in 0..3 {
                        let mut output = ctx.run_ui(
                            RawInput {
                                screen_rect: Some(Rect::from_min_size(
                                    eframe::egui::Pos2::ZERO,
                                    size,
                                )),
                                ..Default::default()
                            },
                            |ui| welcome(ui, &mut app),
                        );
                        output.textures_delta.clear();
                    }
                    let rect = ctx
                        .memory(|memory| {
                            memory.area_rect(eframe::egui::Id::unique("application.welcome"))
                        })
                        .unwrap();
                    assert!(
                        ctx.content_rect().contains_rect(rect),
                        "{theme:?} {size:?} {zoom}: {rect:?}"
                    );
                    if let Some(initial) = initial {
                        assert_eq!(
                            rect, initial,
                            "Selecting an action resized the welcome dialog"
                        );
                    }
                    initial = Some(rect);
                }
            }
        }
    }
}

#[test]
fn clicking_workspace_titles_does_not_add_an_accent_marker() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for style in [
            crate::theme::InterfaceStyle::Classic,
            crate::theme::InterfaceStyle::Modern,
        ] {
            for size in [vec2(1100.0, 700.0), vec2(1536.0, 1024.0)] {
                let ctx = Context::default();
                crate::theme::install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                theme.apply_style(&ctx, style);
                let mut app = SannyGitApp::with_theme(theme);
                app.settings.interface_style = style;
                let mut render = |events| {
                    let mut output = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                            events,
                            ..Default::default()
                        },
                        |ui| {
                            assert!(!ui.style().interaction.selectable_labels);
                            show(ui, &mut app);
                        },
                    );
                    output.textures_delta.clear();
                    output
                };
                let _ = render(vec![]);
                let output = render(vec![]);
                for title in [
                    "Files",
                    "Changes",
                    "Repositories",
                    "Branches",
                    "Commit",
                    "Journal",
                ] {
                    let pointer = output
                        .shapes
                        .iter()
                        .find_map(|shape| match &shape.shape {
                            eframe::egui::Shape::Text(text) if text.galley.job.text == title => {
                                Some(text.pos + text.galley.size() / 2.0)
                            }
                            _ => None,
                        })
                        .unwrap_or_else(|| {
                            panic!("Missing {title} in {theme:?} {style:?} {size:?}")
                        });
                    for pressed in [true, false] {
                        let output = render(vec![
                            Event::PointerMoved(pointer),
                            Event::PointerButton {
                                pos: pointer,
                                button: PointerButton::Primary,
                                pressed,
                                modifiers: Modifiers::NONE,
                            },
                        ]);
                        assert!(!output.shapes.iter().any(|shape| {
                            matches!(&shape.shape, eframe::egui::Shape::Rect(rect)
                                if rect.fill == style.palette(theme).accent && rect.rect.height() == 3.0)
                        }), "Unexpected accent marker on {title} in {theme:?} {style:?} {size:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn sidebar_resize_highlight_is_visible_in_the_vertical_gutter() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [vec2(1100.0, 700.0), vec2(1536.0, 1024.0)] {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx);
            theme.apply_style(&ctx, crate::theme::InterfaceStyle::Modern);
            let mut app = SannyGitApp::with_theme(theme);
            app.settings.interface_style = crate::theme::InterfaceStyle::Modern;
            let render = |app: &mut SannyGitApp, events| {
                let mut sidebar_id = None;
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        sidebar_id = Some(
                            ui.scope_id()
                                .with_salt(eframe::egui::IdSalt::new("working_tree.v3.sidebar")),
                        );
                        show(ui, app);
                    },
                );
                output.textures_delta.clear();
                // The branches panel can have the same approximate bounds;
                // select the actual sidebar rather than HashMap iteration order.
                let sidebar = eframe::egui::PanelState::load(&ctx, sidebar_id.unwrap())
                    .unwrap()
                    .outer_rect;
                (sidebar, output)
            };
            for _ in 0..3 {
                render(&mut app, vec![]);
            }
            let (before, idle) = render(&mut app, vec![]);
            let has_highlight = |output: &eframe::egui::FullOutput, rect: Rect| {
                output.shapes.iter().any(|shape| {
                    matches!(&shape.shape, eframe::egui::Shape::LineSegment { points, .. }
                        if points[0].x == points[1].x
                            && points[0].x > rect.right() - f32::from(PANEL_GAP)
                            && points[0].x < rect.right()
                            && points[0].y == rect.top()
                            && points[1].y == rect.bottom())
                })
            };
            // The gutter must have the theme background even with no hover
            // highlight; transparent outer margins otherwise expose black.
            let gutter = pos2(
                before.right() - f32::from(PANEL_GAP) / 2.0,
                before.center().y,
            );
            let background = idle.shapes.iter().rev().find_map(|shape| {
                if !shape.clip_rect.contains(gutter) {
                    return None;
                }
                match &shape.shape {
                    eframe::egui::Shape::Rect(rect)
                        if rect.rect.contains(gutter) && rect.fill.is_opaque() =>
                    {
                        Some(rect.fill)
                    }
                    _ => None,
                }
            });
            assert_eq!(
                background,
                Some(app.palette().background),
                "Unpainted sidebar gutter {theme:?} {size:?}"
            );
            assert!(!has_highlight(&idle, before));
            let pointer = pos2(
                before.right() - f32::from(PANEL_GAP) / 2.0,
                before.center().y,
            );
            render(&mut app, vec![Event::PointerMoved(pointer)]);
            let (hovered, output) = render(&mut app, vec![Event::PointerMoved(pointer)]);
            assert_eq!(before, hovered);
            assert!(
                has_highlight(&output, hovered),
                "Missing sidebar highlight {theme:?} {size:?}"
            );
            render(
                &mut app,
                vec![Event::PointerButton {
                    pos: pointer,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                }],
            );
            let moved = pointer + vec2(30.0, 0.0);
            for _ in 0..3 {
                render(&mut app, vec![Event::PointerMoved(moved)]);
            }
            let (dragged, output) = render(
                &mut app,
                vec![Event::PointerButton {
                    pos: moved,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                }],
            );
            assert!(
                dragged.width() > before.width() + 25.0,
                "Sidebar did not resize {theme:?} {size:?}: {before:?} -> {dragged:?}"
            );
            assert!(has_highlight(&output, dragged));
        }
    }
}

#[test]
fn repository_switch_keeps_panel_rectangles() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [vec2(1100.0, 700.0), vec2(1536.0, 1024.0)] {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.repository_list.repositories = crate::mock_data::repositories();
            app.repository_list.selected_repository = 0;
            app.workspace.changes = crate::mock_data::changes();
            app.workspace.history.commits = crate::mock_data::commits();
            app.branches.entries = crate::mock_data::refs();
            app.branches.current_branch = "main".into();
            let render = |app: &mut SannyGitApp, events: Vec<Event>| {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                        events,
                        ..Default::default()
                    },
                    |ui| show(ui, app),
                );
                output.textures_delta.clear();
                let mut rects = ctx.data(|data| {
                    data.iter_temp_by_type::<eframe::egui::PanelState>()
                        .map(|state| state.outer_rect)
                        .collect::<Vec<_>>()
                });
                rects.sort_by(|a, b| {
                    a.min
                        .x
                        .total_cmp(&b.min.x)
                        .then(a.min.y.total_cmp(&b.min.y))
                        .then(a.max.x.total_cmp(&b.max.x))
                });
                rects
            };
            for _ in 0..3 {
                render(&mut app, vec![]);
            }
            let initial = render(&mut app, vec![]);
            let journal = initial
                .iter()
                .find(|r| {
                    r.min.x > 100.0
                        && r.height() > 100.0
                        && r.height() <= 300.0
                        && r.max.x > size.x - 10.0
                        && r.max.y > size.y - 40.0
                })
                .unwrap();
            let pointer = pos2(journal.center().x, journal.top());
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
            let moved = pointer - vec2(0.0, 35.0);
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
            let before = render(&mut app, vec![]);
            assert!(
                before
                    .iter()
                    .any(|r| r.max == journal.max && r.height() > journal.height() + 10.0),
                "Journal did not retain custom height"
            );
            assert!(before.len() >= 5);
            // Simulate the loading/empty view of another repository.
            app.repository_list.selected_repository = 1;
            app.workspace.changes.clear();
            app.workspace.history.commits.clear();
            app.branches.entries.clear();
            app.branches.current_branch.clear();
            app.branches.loading = true;
            app.workspace.history.history_loading = true;
            for _ in 0..10 {
                let after = render(&mut app, vec![]);
                assert_eq!(before.len(), after.len());
                for (a, b) in before.iter().zip(&after) {
                    assert!(
                        (a.min - b.min).length() < 1.0 && (a.max - b.max).length() < 1.0,
                        "Panel moved on repository switch {theme:?} {size:?}: {a:?} -> {b:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn resized_panels_restore_after_a_restart() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let size = vec2(1536.0, 1024.0);
        let screen = Rect::from_min_size(pos2(0.0, 0.0), size);
        let render = |ctx: &Context, app: &mut SannyGitApp, events: Vec<Event>| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ui| show(ui, app),
            );
            output.textures_delta.clear();
        };
        let panel_rects = |ctx: &Context| {
            let mut rects = ctx.data(|data| {
                data.iter_temp_by_type::<eframe::egui::PanelState>()
                    .map(|state| state.outer_rect)
                    .collect::<Vec<_>>()
            });
            rects.sort_by(|a, b| {
                a.min
                    .x
                    .total_cmp(&b.min.x)
                    .then(a.min.y.total_cmp(&b.min.y))
                    .then(a.max.x.total_cmp(&b.max.x))
            });
            rects
        };
        let mut app = SannyGitApp::with_theme(theme);
        app.repository_list.repositories = crate::mock_data::repositories();
        app.repository_list.selected_repository = 0;
        app.workspace.changes = crate::mock_data::changes();
        app.workspace.history.commits = crate::mock_data::commits();
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        theme.apply(&ctx);
        for _ in 0..3 {
            render(&ctx, &mut app, vec![]);
        }
        let before = panel_rects(&ctx);
        let sidebar = before
            .iter()
            .copied()
            .filter(|rect| rect.left() < 5.0 && rect.height() > size.y * 0.5)
            .max_by(|a, b| a.height().total_cmp(&b.height()))
            .expect("Sidebar panel is missing");
        let pointer = pos2(sidebar.right() - 1.0, sidebar.center().y);
        render(&ctx, &mut app, vec![Event::PointerMoved(pointer)]);
        render(
            &ctx,
            &mut app,
            vec![Event::PointerButton {
                pos: pointer,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            }],
        );
        let moved = pointer + vec2(60.0, 0.0);
        for _ in 0..3 {
            render(&ctx, &mut app, vec![Event::PointerMoved(moved)]);
        }
        render(
            &ctx,
            &mut app,
            vec![Event::PointerButton {
                pos: moved,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }],
        );
        render(&ctx, &mut app, vec![]);
        let resized = panel_rects(&ctx);
        assert!(
            resized
                .iter()
                .any(|rect| rect.left() < 5.0 && rect.width() > sidebar.width() + 40.0),
            "Sidebar did not resize in {theme:?}"
        );
        // Exit: eframe serializes the egui memory (which holds the panel
        // sizes) into the app storage. Restart: a fresh context begins
        // from that saved memory, like the native runner does.
        let restored_memory = crate::test_support::restart_memory(&ctx);
        let restored_ctx = Context::default();
        crate::theme::install_fonts(&restored_ctx);
        egui_extras::install_image_loaders(&restored_ctx);
        restored_ctx.memory_mut(|memory| *memory = restored_memory);
        theme.apply(&restored_ctx);
        let mut restored_app = SannyGitApp::with_theme(theme);
        restored_app.repository_list.repositories = crate::mock_data::repositories();
        restored_app.repository_list.selected_repository = 0;
        restored_app.workspace.changes = crate::mock_data::changes();
        restored_app.workspace.history.commits = crate::mock_data::commits();
        for _ in 0..3 {
            render(&restored_ctx, &mut restored_app, vec![]);
        }
        let restored = panel_rects(&restored_ctx);
        assert_eq!(
            resized.len(),
            restored.len(),
            "Panel set changed after restart in {theme:?}"
        );
        for (expected, actual) in resized.iter().zip(&restored) {
            assert!(
                (expected.min - actual.min).length() < 0.5
                    && (expected.max - actual.max).length() < 0.5,
                "Panel size was not restored in {theme:?}: {expected:?} -> {actual:?}"
            );
        }
    }
}

#[test]
fn error_dialog_does_not_move_panels_and_can_be_dismissed() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for style in [
            crate::theme::InterfaceStyle::Classic,
            crate::theme::InterfaceStyle::Modern,
        ] {
            for size in [vec2(1100.0, 700.0), vec2(1536.0, 1024.0)] {
                let ctx = Context::default();
                crate::theme::install_fonts(&ctx);
                theme.apply_style(&ctx, style);
                let mut app = SannyGitApp::with_theme(theme);
                app.settings.interface_style = style;
                let render = |app: &mut SannyGitApp, events| {
                    let mut output = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                            events,
                            ..Default::default()
                        },
                        |ui| show(ui, app),
                    );
                    output.textures_delta.clear();
                    let mut panels = ctx.data(|data| {
                        data.iter_temp_by_type::<eframe::egui::PanelState>()
                            .map(|state| state.outer_rect)
                            .collect::<Vec<_>>()
                    });
                    panels.sort_by(|a, b| {
                        a.min
                            .x
                            .total_cmp(&b.min.x)
                            .then(a.min.y.total_cmp(&b.min.y))
                            .then(a.max.x.total_cmp(&b.max.x))
                    });
                    (panels, output)
                };
                for _ in 0..3 {
                    render(&mut app, vec![]);
                }
                let (before, _) = render(&mut app, vec![]);
                let summary = "Untracked files overlap paths in the selected commit.";
                let details = "\".github/workflows/build-test.yml\"";
                app.workspace.error = Some(format!("{summary}\n\nGit diagnostic:\n{details}"));
                for _ in 0..3 {
                    render(&mut app, vec![]);
                }
                let (after, output) = render(&mut app, vec![]);
                assert_eq!(before.len(), after.len());
                for (before, after) in before.iter().zip(&after) {
                    assert!(
                        (before.min - after.min).length() < 1.0
                            && (before.max - after.max).length() < 1.0,
                        "Error moved a panel in {theme:?}: {before:?} -> {after:?}"
                    );
                }
                for label in ["Attention required", summary, "Git details", details, "OK"] {
                    assert!(
                        output.shapes.iter().any(|shape| {
                            matches!(&shape.shape, eframe::egui::Shape::Text(text)
                            if text.galley.job.text == label)
                        }),
                        "Missing error dialog text {label} in {theme:?}"
                    );
                }
                let ok = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        eframe::egui::Shape::Text(text) if text.galley.job.text == "OK" => {
                            Some(text.pos)
                        }
                        _ => None,
                    })
                    .unwrap();
                render(&mut app, vec![Event::PointerMoved(ok)]);
                render(
                    &mut app,
                    vec![Event::PointerButton {
                        pos: ok,
                        button: PointerButton::Primary,
                        pressed: true,
                        modifiers: Modifiers::NONE,
                    }],
                );
                render(
                    &mut app,
                    vec![Event::PointerButton {
                        pos: ok,
                        button: PointerButton::Primary,
                        pressed: false,
                        modifiers: Modifiers::NONE,
                    }],
                );
                assert!(
                    app.workspace.error.is_none(),
                    "OK did not dismiss the error dialog"
                );
                let (_, output) = render(&mut app, vec![]);
                assert!(!output.shapes.iter().any(|shape| {
                    matches!(&shape.shape, eframe::egui::Shape::Text(text)
                if text.galley.job.text == "Attention required")
                }));
                app.workspace.commit.message = "Keep this draft".into();
                for diagnostic in [
                "fatal: unable to access 'https://alice:hunter2@example.invalid/repo?auth=abc123': connection refused".to_owned(),
                format!("{}\nAPI-Key: unlabelled-value", "ordinary text ".repeat(5_000)),
            ] {
                let error = crate::git::diagnostics::CommandError::exited(
                    "status", Some(128), diagnostic.as_bytes(),
                ).to_string();
                app.workspace.error = Some(error.clone());
                for _ in 0..3 {
                    render(&mut app, vec![]);
                }
                let (panels, output) = render(&mut app, vec![]);
                assert_eq!(panels, before);
                assert_eq!(app.workspace.commit.message, "Keep this draft");
                let shown = output.shapes.iter().filter_map(|shape| match &shape.shape {
                    eframe::egui::Shape::Text(text) => Some(text.galley.job.text.as_str()),
                    _ => None,
                }).collect::<Vec<_>>();
                assert!(shown.contains(&"Attention required"));
                let (summary, details) = error.split_once("\n\nGit diagnostic:\n").unwrap();
                assert!(shown.contains(&summary));
                assert!(shown.contains(&details.trim_end()));
                assert!(error.contains("exit code: 128"));
                for text in shown {
                    for hidden in ["alice", "hunter2", "abc123", "unlabelled-value"] {
                        assert!(!text.contains(hidden));
                    }
                }
                app.dismiss_error();
                render(&mut app, vec![]);
            }
                let scrolling_details = (1..=25)
                    .map(|line| format!("fatal: detail line {line} for repository ownership check"))
                    .collect::<Vec<_>>()
                    .join("\n");
                app.workspace.error = Some(format!(
                    "Git rev-parse failed.\nGit rev-parse exit code: 128.\n\nGit diagnostic:\n{scrolling_details}"
                ));
                for _ in 0..3 {
                    render(&mut app, vec![]);
                }
                let (_, output) = render(&mut app, vec![]);
                fn find_details_frame(shape: &eframe::egui::Shape) -> Option<Rect> {
                    match shape {
                        eframe::egui::Shape::Rect(rect)
                            if rect.stroke.width > 0.0
                                && (400.0..=450.0).contains(&rect.rect.width())
                                && (200.0..=230.0).contains(&rect.rect.height()) =>
                        {
                            Some(rect.rect)
                        }
                        eframe::egui::Shape::Vec(shapes) => {
                            shapes.iter().find_map(find_details_frame)
                        }
                        _ => None,
                    }
                }
                let (clip_rect, frame_rect) = output
                    .shapes
                    .iter()
                    .find_map(|shape| {
                        find_details_frame(&shape.shape).map(|rect| (shape.clip_rect, rect))
                    })
                    .expect("Missing Git details frame in scrolling error dialog");
                assert!(
                    clip_rect.contains_rect(frame_rect),
                    "Git details frame border was clipped in {theme:?} {style:?}: frame={frame_rect:?}, clip={clip_rect:?}"
                );
                app.dismiss_error();
                render(&mut app, vec![]);
                let directory = if cfg!(windows) {
                    "D:/Work/Example"
                } else {
                    "/work/example"
                };
                app.workspace.error = Some(format!(
                    "Git rev-parse failed.\nGit rev-parse exit code: 128.\n\nGit diagnostic:\n\
                     fatal: detected dubious ownership in repository at '{directory}'\n\
                     To add an exception for this directory, call:\n\n\
                     git config --global --add safe.directory {directory}"
                ));
                for _ in 0..3 {
                    render(&mut app, vec![]);
                }
                let (_, output) = render(&mut app, vec![]);
                let buttons: Vec<_> = output
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        eframe::egui::Shape::Text(text) => Some(text.galley.job.text.as_str()),
                        _ => None,
                    })
                    .collect();
                assert!(
                    buttons.contains(&"Try fix") && buttons.contains(&"Cancel"),
                    "Missing Try fix / Cancel buttons in {theme:?} {style:?}"
                );
                assert!(!buttons.contains(&"OK"));
                app.dismiss_error();
                render(&mut app, vec![]);
            }
        }
    }
}

#[test]
fn branch_panel_can_be_resized_by_dragging_divider() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [vec2(1100.0, 700.0), vec2(1536.0, 1024.0)] {
            let ctx = Context::default();
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            let mut rect = Rect::NOTHING;
            let mut frame = |events| {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        Panel::left("test.sidebar")
                            .exact_size(260.0)
                            .frame(Frame::new().inner_margin(4))
                            .show(ui, |ui| {
                                rect = sidebar_contents(ui, &mut app);
                            });
                    },
                );
                output.textures_delta.clear();
                rect
            };
            for _ in 0..3 {
                frame(vec![]);
            }
            let before = frame(vec![]);
            for _ in 0..20 {
                let idle = frame(vec![]);
                assert!(
                    (idle.height() - before.height()).abs() < 1.0,
                    "Branch panel shrank without input: {before:?} -> {idle:?}"
                );
            }
            let pointer = pos2(before.center().x, before.top());
            frame(vec![Event::PointerMoved(pointer)]);
            frame(vec![Event::PointerButton {
                pos: pointer,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            }]);
            let moved = pointer - vec2(0.0, 70.0);
            for _ in 0..3 {
                frame(vec![Event::PointerMoved(moved)]);
            }
            frame(vec![Event::PointerButton {
                pos: moved,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }]);
            let after = frame(vec![]);
            for _ in 0..20 {
                let idle = frame(vec![]);
                assert!(
                    (idle.height() - after.height()).abs() < 1.0,
                    "Branch panel lost dragged height: {after:?} -> {idle:?}"
                );
            }
            assert!(
                after.height() > before.height() + 50.0,
                "Divider failed to grow {theme:?} {size:?}: {before:?} -> {after:?}"
            );
            let pointer = pos2(after.center().x, after.top());
            frame(vec![Event::PointerMoved(pointer)]);
            frame(vec![Event::PointerButton {
                pos: pointer,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            }]);
            let moved = pos2(pointer.x, after.bottom() - 140.0);
            for _ in 0..3 {
                frame(vec![Event::PointerMoved(moved)]);
            }
            frame(vec![Event::PointerButton {
                pos: moved,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }]);
            let shrunk = frame(vec![]);
            assert!(
                shrunk.height() < 160.0,
                "Divider failed to shrink: {shrunk:?}"
            );
        }
    }
}

#[test]
fn closing_native_child_paints_theme_background_without_uncovering_the_owner() {
    use std::{cell::RefCell, rc::Rc};

    use crate::{app::conflict::Dialog, conflict::Action, theme::InterfaceStyle};
    use eframe::egui::{Color32, FullOutput, Shape, ViewportCommand, ViewportId, ViewportInfo};

    struct RestoreRenderer;
    impl Drop for RestoreRenderer {
        fn drop(&mut self) {
            // Later tests keep viewports embedded. Leave a renderer that still
            // runs the callback if one of them opts out.
            Context::set_immediate_viewport_renderer(|ctx, mut viewport| {
                let input = RawInput {
                    viewport_id: viewport.ids.this,
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| (viewport.viewport_ui_cb)(ui));
                output.textures_delta.clear();
            });
        }
    }
    let _restore = RestoreRenderer;

    let child_size = vec2(800.0, 600.0);
    let run_close = |theme: ThemeChoice,
                     prepare: &mut dyn FnMut(&mut SannyGitApp),
                     check: &mut dyn FnMut(&SannyGitApp)|
     -> (FullOutput, FullOutput) {
        let captured = Rc::new(RefCell::new(None));
        let slot = Rc::clone(&captured);
        Context::set_immediate_viewport_renderer(move |ctx, mut viewport| {
            let mut input = RawInput {
                viewport_id: viewport.ids.this,
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), child_size)),
                focused: true,
                ..Default::default()
            };
            input.viewports.insert(
                viewport.ids.this,
                ViewportInfo {
                    parent: Some(ViewportId::ROOT),
                    events: vec![eframe::egui::ViewportEvent::Close],
                    inner_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), child_size)),
                    focused: Some(true),
                    ..Default::default()
                },
            );
            let mut output = ctx.run_ui(input, |ui| (viewport.viewport_ui_cb)(ui));
            output.textures_delta.clear();
            *slot.borrow_mut() = Some(output);
        });
        let ctx = Context::default();
        ctx.set_embed_viewports(false);
        crate::theme::install_fonts(&ctx);
        theme.apply(&ctx);
        // About attaches on its first frame. Seed a position so this pass takes
        // the close path instead of the missing-window failure path.
        ctx.data_mut(|data| {
            data.insert_temp(
                eframe::egui::Id::unique("sannygit.about.presentation"),
                Some(pos2(40.0, 40.0)),
            );
        });
        let mut app = SannyGitApp::with_theme(theme);
        prepare(&mut app);
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 800.0))),
                ..Default::default()
            },
            |ui| show(ui, &mut app),
        );
        output.textures_delta.clear();
        let hides_root = output.viewport_output[&ViewportId::ROOT]
            .commands
            .iter()
            .any(|command| matches!(command, ViewportCommand::Visible(false)));
        assert!(!hides_root, "close hid the main window ({theme:?})");
        check(&app);
        let child = captured
            .borrow_mut()
            .take()
            .expect("native child viewport did not render");
        // Child commands are reported with the outermost pass, not the nested one.
        (output, child)
    };
    let background_of = |theme| InterfaceStyle::default().palette(theme).background;
    let covers_background = |output: &FullOutput, color: Color32| {
        output.shapes.iter().any(|shape| {
            matches!(
                &shape.shape,
                Shape::Rect(rect)
                    if rect.fill == color
                        && rect.rect.width() >= child_size.x - 1.0
                        && rect.rect.height() >= child_size.y - 1.0
            )
        })
    };
    let hides_child = |output: &FullOutput| {
        output.viewport_output.iter().any(|(id, viewport)| {
            *id != ViewportId::ROOT
                && viewport
                    .commands
                    .iter()
                    .any(|command| matches!(command, ViewportCommand::Visible(false)))
        })
    };

    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let color = background_of(theme);
        let (about_parent, about) = run_close(
            theme,
            &mut |app| app.dialogs.about_dialog = true,
            &mut |app| assert!(!app.dialogs.about_dialog, "About stayed open"),
        );
        assert!(
            covers_background(&about, color),
            "About close left the clear color uncovered ({theme:?})"
        );
        assert!(
            !hides_child(&about_parent),
            "About close uncovered the main window before it was presented"
        );
        let (settings_parent, settings) = run_close(
            theme,
            &mut |app| app.settings.settings_window.open = true,
            &mut |app| assert!(!app.settings.settings_window.open, "Settings stayed open"),
        );
        assert!(
            covers_background(&settings, color),
            "Settings close left the clear color uncovered ({theme:?})"
        );
        assert!(
            !hides_child(&settings_parent),
            "Settings close uncovered the main window before it was presented"
        );
        let (solver_parent, solver) = run_close(
            theme,
            &mut |app| {
                app.dialogs.conflict_dialog = Some(Dialog::new(
                    std::path::PathBuf::new(),
                    "conflict.txt".into(),
                    Action::Edit,
                ));
            },
            &mut |app| assert!(app.dialogs.conflict_dialog.is_none(), "solver stayed open"),
        );
        assert!(
            covers_background(&solver, color),
            "Conflict Solver close left the clear color uncovered ({theme:?})"
        );
        assert!(
            !hides_child(&solver_parent),
            "Conflict Solver close uncovered the main window before it was presented"
        );
        let (history_parent, history) = run_close(
            theme,
            &mut |app| {
                app.workspace.history.commit_details_open = true;
                app.workspace.history.selected_commit = Some("abc".into());
            },
            &mut |app| {
                assert!(
                    !app.history_window().commit_details_open,
                    "History window stayed open"
                );
            },
        );
        assert!(
            covers_background(&history, color),
            "History close left the clear color uncovered ({theme:?})"
        );
        assert!(
            !hides_child(&history_parent),
            "History close uncovered the main window before it was presented"
        );
        let (confirm_parent, confirm) = run_close(
            theme,
            &mut |app| {
                let mut dialog = Dialog::new(
                    std::path::PathBuf::new(),
                    "conflict.txt".into(),
                    Action::Edit,
                );
                dialog.edits.push(Some("unsaved".into()));
                app.dialogs.conflict_dialog = Some(dialog);
            },
            &mut |app| {
                let dialog = app
                    .dialogs
                    .conflict_dialog
                    .as_ref()
                    .expect("unsaved solver closed");
                assert!(dialog.confirm_close, "missing discard confirmation");
            },
        );
        assert!(
            covers_background(&confirm, color),
            "Unsaved Conflict Solver close left the clear color uncovered ({theme:?})"
        );
        assert!(
            !hides_child(&confirm_parent),
            "Unsaved close confirm hid Conflict Solver"
        );
    }
}
