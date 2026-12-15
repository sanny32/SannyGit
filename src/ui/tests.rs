mod layout_and_dialogs;

use super::*;
use crate::theme::ThemeChoice;
use eframe::egui::{pos2, vec2, Context, Event, Modifiers, PointerButton, RawInput, Rect};

#[test]
fn panel_underline_follows_pointer_and_keyboard_focus() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = Context::default();
        let palette = theme.palette();
        let bounds = Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 200.0));
        let right_field = eframe::egui::Id::unique("right_field");
        let render = |events, focused| {
            let mut titles = [Rect::NOTHING; 2];
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(bounds),
                    events,
                    focused,
                    ..Default::default()
                },
                |ui| {
                    Panel::left("left").exact_size(200.0).show(ui, |ui| {
                        panel_header(ui, 30.0, palette, |ui| {
                            titles[0] = ui.heading("Left").rect;
                            titles[0]
                        });
                    });
                    CentralPanel::default().show(ui, |ui| {
                        panel_header(ui, 30.0, palette, |ui| {
                            titles[1] = ui.heading("Right").rect;
                            titles[1]
                        });
                        ui.add(
                            eframe::egui::TextEdit::singleline(&mut String::new()).id(right_field),
                        );
                    });
                },
            );
            output.textures_delta.clear();
            output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    eframe::egui::Shape::Rect(rect)
                        if rect.fill == palette.accent
                            && (rect.rect.height() - 3.0).abs() < 0.1 =>
                    {
                        Some(
                            titles
                                .iter()
                                .position(|title| {
                                    (rect.rect.left() - (title.left() - 6.0)).abs() < 0.5
                                        && (rect.rect.right() - (title.right() + 6.0)).abs() < 0.5
                                        && rect.rect.top() >= title.bottom() - 0.5
                                })
                                .expect("underline must sit under the title on the header edge"),
                        )
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert!(render(vec![], true).is_empty());
        let pos = pos2(100.0, 80.0);
        assert_eq!(
            render(
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed: true,
                        modifiers: Modifiers::NONE,
                    },
                ],
                true,
            ),
            [0]
        );
        ctx.memory_mut(|memory| memory.request_focus(right_field));
        assert_eq!(render(vec![], true), [1]);
        assert!(render(vec![], false).is_empty());
    }
}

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
fn changes_focus_underline_stays_still_after_the_click() {
    let theme = ThemeChoice::Light;
    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    theme.apply_style(&ctx, crate::theme::InterfaceStyle::Modern);
    ctx.set_pixels_per_point(1.5);
    let mut app = SannyGitApp::with_theme(theme);
    app.settings.interface_style = crate::theme::InterfaceStyle::Modern;
    app.repository_list
        .repositories
        .push(crate::models::Repository {
            name: "NaftaSimulator".into(),
            path: "D:/Work/NaftaSimulator".into(),
        });
    app.repository_list.selected_repository = 0;
    app.workspace.changes = crate::git::parse_status(
        b" M src/very/long/nested/directory/name/that/forces/the/header/chip/to/use/the/remaining/width/file.rs\0",
    )
    .unwrap();
    app.workspace.selection.active = 0;
    app.settings.preferences.diff_side_by_side = true;
    app.settings.preferences.separate_working_tree_and_index = true;
    let long = "x".repeat(240);
    app.show_diff_preview_for_test(crate::models::DiffPreview::new(&format!(
        "diff --git a/src/file.rs b/src/file.rs\n@@ -1 +1 @@\n-{long}\n+{long}\n"
    )));
    let size = vec2(1100.0, 700.0);
    let accent = theme.palette().accent;
    let mut render = |events| {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                events,
                ..Default::default()
            },
            |ui| show(ui, &mut app),
        );
        output.textures_delta.clear();
        output
    };
    let _ = render(vec![]);
    ctx.memory_mut(|memory| memory.request_focus(eframe::egui::Id::unique("files.list.region")));
    let _ = render(vec![]);
    let output = render(vec![]);
    assert!(
        ctx.memory(|memory| memory.has_focus(eframe::egui::Id::unique("files.list.region"))),
        "the files list should keep focus before the Changes click"
    );
    let title_span = |output: &eframe::egui::FullOutput, title: &str| {
        output.shapes.iter().find_map(|shape| match &shape.shape {
            eframe::egui::Shape::Text(text) if text.galley.job.text == title => Some((
                text.pos.x,
                text.pos.x + text.galley.size().x,
                text.pos.y + text.galley.size().y / 2.0,
            )),
            _ => None,
        })
    };
    let bars = |output: &eframe::egui::FullOutput| {
        output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                eframe::egui::Shape::Rect(rect)
                    if rect.fill == accent && (rect.rect.height() - 3.0).abs() < 0.1 =>
                {
                    Some(rect.rect)
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let under = |output: &eframe::egui::FullOutput, title: &str| {
        let markers = bars(output);
        title_span(output, title).is_some_and(|(left, right, _)| {
            markers.len() == 1
                && (markers[0].left() - (left - 6.0)).abs() < 1.0
                && (markers[0].right() - (right + 6.0)).abs() < 1.0
        })
    };
    let (left, right, y) = title_span(&output, "Changes").expect("Changes title");
    let pointer = pos2((left + right) / 2.0, y);
    let press = render(vec![
        Event::PointerMoved(pointer),
        Event::PointerButton {
            pos: pointer,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        },
    ]);
    assert!(
        under(&press, "Changes"),
        "press should underline Changes, saw {:?}",
        bars(&press)
    );
    // The button stays down. Focus is still the files list until release,
    // and the line must not jump back there for those frames.
    for _ in 0..4 {
        let held = render(vec![Event::PointerMoved(pointer)]);
        assert!(
            under(&held, "Changes"),
            "Changes underline flickered while the button was held, saw {:?}",
            bars(&held)
        );
    }
    let release = render(vec![
        Event::PointerMoved(pointer),
        Event::PointerButton {
            pos: pointer,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        },
    ]);
    assert!(
        under(&release, "Changes"),
        "release should underline Changes, saw {:?}",
        bars(&release)
    );
    for _ in 0..3 {
        let idle = render(vec![]);
        assert!(
            under(&idle, "Changes"),
            "Changes underline flickered after the click, saw {:?}",
            bars(&idle)
        );
    }
    ctx.memory_mut(|memory| memory.request_focus(eframe::egui::Id::unique("commit.message")));
    let editor = render(vec![]);
    assert!(
        under(&editor, "Commit"),
        "keyboard focus should move the underline to Commit, saw {:?}",
        bars(&editor)
    );
}

#[test]
fn clicking_a_workspace_title_underlines_only_that_panel() {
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
                        let markers = output
                            .shapes
                            .iter()
                            .filter(|shape| {
                                matches!(&shape.shape, eframe::egui::Shape::Rect(rect)
                                    if rect.fill == style.palette(theme).accent
                                        && (rect.rect.height() - 3.0).abs() < 0.1)
                            })
                            .count();
                        assert_eq!(
                            markers, 1,
                            "Expected one focus underline after clicking {title} in {theme:?} {style:?} {size:?}"
                        );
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
