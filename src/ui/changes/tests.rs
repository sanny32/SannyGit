mod grouped_names;
mod index_files;
mod split_index;
mod submodule;

use super::menu::{file_context_menu, FileAction};
use super::*;
use crate::theme::{install_fonts, ThemeChoice};
use crate::ui::controls::popup_menu;
use eframe::egui::{Context, Pos2, RawInput};

#[test]
fn files_header_displays_the_actual_count() {
    crate::i18n::activate_english();
    for count in [0, 1, 3] {
        let ctx = Context::default();
        install_fonts(&ctx);
        let mut output = ctx.run_ui(RawInput::default(), |ui| {
            changes_title(ui, count);
        });
        output.textures_delta.clear();
        let expected = format!("({count} files)");
        assert!(
            output.shapes.iter().any(|shape| matches!(
                &shape.shape,
                eframe::egui::Shape::Text(text) if text.galley.job.text == expected
            )),
            "Missing file count {expected}"
        );
    }
}

#[test]
fn files_header_keeps_the_view_menu_next_to_the_filters() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for (width, narrow) in [(310.0, true), (480.0, true), (650.0, false), (800.0, false)] {
            let ctx = Context::default();
            ctx.enable_accesskit();
            install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            theme.apply(&ctx);
            ctx.all_styles_mut(|style| {
                style
                    .text_styles
                    .get_mut(&eframe::egui::TextStyle::Body)
                    .unwrap()
                    .size = 16.0;
            });
            let mut app = SannyGitApp::with_theme(theme);
            let palette = app.palette();
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 200.0))),
                    ..Default::default()
                },
                |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    changes_header(ui, &mut app, palette);
                },
            );
            output.textures_delta.clear();
            let update = output.platform_output.accesskit_update.unwrap();
            let bounds = |label| {
                update
                    .nodes
                    .iter()
                    .find_map(|(_, node)| {
                        (node.label() == Some(label))
                            .then(|| node.bounds())
                            .flatten()
                    })
                    .unwrap_or_else(|| panic!("Missing {label} at width {width}"))
            };
            let filters = ["All", "Modified", "Added", "Deleted", "Conflicted"].map(bounds);
            if width >= 480.0 {
                for label in ["All", "Modified", "Added", "Deleted", "Conflicted"] {
                    assert!(
                        output.shapes.iter().any(|shape| matches!(
                            &shape.shape,
                            eframe::egui::Shape::Text(text)
                                if text.galley.job.text == label && !text.galley.elided
                        )),
                        "{label} was truncated at width {width}"
                    );
                }
            }
            assert!(filters
                .windows(2)
                .all(|pair| (pair[1].x0 - pair[0].x1).abs() < 1.0));
            let last_filter = filters[4];
            let menu = bounds("Changes view");
            let gap = menu.x0 - last_filter.x1;
            assert!((5.0..=7.0).contains(&gap), "Gap at width {width}: {gap}");
            let menu_y = menu.y0.midpoint(menu.y1);
            assert!((menu_y - last_filter.y0.midpoint(last_filter.y1)).abs() <= 1.0);
            assert!(menu.x1 <= f64::from(width) - 8.0);
            let title_y = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    eframe::egui::Shape::Text(text) if text.galley.job.text == "Files" => {
                        Some(f64::from(text.pos.y + text.galley.size().y / 2.0))
                    }
                    _ => None,
                })
                .unwrap();
            assert_eq!(menu_y - title_y > 10.0, narrow);
        }
    }
}

#[test]
fn index_refresh_keeps_visible_row_positions() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = Context::default();
        install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        app.workspace.changes = crate::mock_data::changes();
        let target = app.workspace.changes[2].path.clone();
        let label = |output: &eframe::egui::FullOutput, path: &str| -> f32 {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    eframe::egui::Shape::Text(text) if text.galley.job.text == path => {
                        Some(text.pos.y)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Missing path label: {path}"))
        };
        for _ in 0..2 {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 500.0))),
                    ..Default::default()
                },
                |ui| show(ui, &mut app),
            );
            output.textures_delta.clear();
        }
        let mut before = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 500.0))),
                ..Default::default()
            },
            |ui| show(ui, &mut app),
        );
        before.textures_delta.clear();
        let y_before = label(&before, &target);
        app.workspace.changes.swap(0, 2);
        let staged = app
            .workspace
            .changes
            .iter_mut()
            .find(|change| change.path == target)
            .unwrap();
        staged.staged = true;
        staged.kind = ChangeKind::Added;
        let mut after = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 500.0))),
                ..Default::default()
            },
            |ui| show(ui, &mut app),
        );
        after.textures_delta.clear();
        let y_after = label(&after, &target);
        assert!(
            (y_before - y_after).abs() < 0.5,
            "Row moved after index refresh: before={y_before}, after={y_after}"
        );
    }
}

#[test]
fn filters_conflicts_and_reverses_status_order_without_losing_selection() {
    use eframe::egui::{Event, Modifiers, PointerButton};
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = Context::default();
        install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        app.workspace.changes = crate::mock_data::changes();
        app.workspace.changes[0].kind = ChangeKind::Conflicted;
        app.workspace.selection.active = 0;
        let conflict = app.workspace.changes[0].path.clone();
        let added = app.workspace.changes[3].path.clone();
        let render = |app: &mut SannyGitApp, events| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(480.0, 360.0))),
                    events,
                    ..Default::default()
                },
                |ui| show(ui, app),
            );
            output.textures_delta.clear();
            output
        };
        let find = |output: &eframe::egui::FullOutput, label: &str| {
            output.shapes.iter().find_map(|shape| match &shape.shape {
                eframe::egui::Shape::Text(text) if text.galley.job.text == label => {
                    Some(text.pos + text.galley.size() / 2.0)
                }
                _ => None,
            })
        };
        let click = |app: &mut SannyGitApp, pos| {
            for pressed in [true, false] {
                render(
                    app,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
            render(app, vec![])
        };
        let output = render(&mut app, vec![]);
        let output = click(&mut app, find(&output, "Status").unwrap());
        assert!(find(&output, &added).unwrap().y < find(&output, &conflict).unwrap().y);
        assert_eq!(app.workspace.selection.active, 0);
        let output = click(&mut app, find(&output, "Status ↑").unwrap());
        assert!(find(&output, &added).unwrap().y > find(&output, &conflict).unwrap().y);
        assert_eq!(app.workspace.selection.active, 0);
        let output = click(&mut app, find(&output, "Conflicted").unwrap());
        assert_eq!(app.workspace.change_filter, ChangeFilter::Conflicted);
        assert!(find(&output, &conflict).is_some());
        assert!(find(&output, &added).is_none());
    }
}

#[test]
fn merge_banner_stays_visible_during_a_refresh() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [Vec2::new(1100.0, 700.0), Vec2::new(1536.0, 1024.0)] {
            let ctx = Context::default();
            install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.workspace.merging = true;
            app.workspace.sequencing = crate::git::Sequencing::Merge;
            app.settings.interface_style = crate::theme::InterfaceStyle::Modern;
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                },
                |ui| show(ui, &mut app),
            );
            output.textures_delta.clear();
            assert!(output.shapes.iter().any(|shape| {
                matches!(&shape.shape, eframe::egui::Shape::Rect(rect)
                    if rect.fill == app.palette().warning_background
                        && rect.rect.height() == MERGE_BANNER_HEIGHT
                        && rect.corner_radius == eframe::egui::CornerRadius::ZERO)
            }));
            for label in ["Merge in progress", "Abort"] {
                assert!(output.shapes.iter().any(|shape| {
                    matches!(&shape.shape, eframe::egui::Shape::Text(text) if text.galley.job.text == label)
                }), "{theme:?} {size:?} {label}");
            }
        }
    }
}

#[test]
fn modifier_clicks_select_ranges_and_right_click_preserves_the_group() {
    use eframe::egui::{Event, Modifiers, PointerButton};
    for (theme, full_window) in [ThemeChoice::Light, ThemeChoice::Dark]
        .into_iter()
        .flat_map(|theme| [false, true].map(|full_window| (theme, full_window)))
    {
        let ctx = Context::default();
        install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        app.workspace.changes = crate::mock_data::changes();
        let render = |app: &mut SannyGitApp, mut events: Vec<Event>, modifiers| {
            events.insert(0, Event::ModifiersChanged(modifiers));
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 700.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    if full_window {
                        crate::ui::show(ui, app);
                    } else {
                        show(ui, app);
                    }
                },
            );
            output.textures_delta.clear();
            output
        };
        for _ in 0..3 {
            render(&mut app, vec![], Modifiers::NONE);
        }
        let output = render(&mut app, vec![], Modifiers::NONE);
        let positions: Vec<_> = app
            .workspace
            .changes
            .iter()
            .map(|change| {
                output
                    .shapes
                    .iter()
                    .find_map(|shape| {
                        if let eframe::egui::Shape::Text(text) = &shape.shape {
                            (text.galley.job.text == change.path).then(|| {
                                Pos2::new(text.pos.x + 8.0, text.pos.y + text.galley.size().y / 2.0)
                            })
                        } else {
                            None
                        }
                    })
                    .unwrap()
            })
            .collect();
        let click = |app: &mut SannyGitApp, index: usize, button, modifiers| {
            for pressed in [true, false] {
                render(
                    app,
                    vec![
                        Event::PointerMoved(positions[index]),
                        Event::PointerButton {
                            pos: positions[index],
                            button,
                            pressed,
                            modifiers,
                        },
                    ],
                    modifiers,
                );
            }
        };
        click(&mut app, 0, PointerButton::Primary, Modifiers::NONE);
        click(&mut app, 2, PointerButton::Primary, Modifiers::COMMAND);
        assert_eq!(app.selected_change_indices(), vec![0, 2]);
        click(&mut app, 4, PointerButton::Primary, Modifiers::SHIFT);
        assert_eq!(app.selected_change_indices(), vec![2, 3, 4]);
        assert!(
            ctx.memory(|memory| memory.has_focus(eframe::egui::Id::unique("files.list.region")))
        );
        let key = |app: &mut SannyGitApp, key, modifiers| {
            render(
                app,
                vec![Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                }],
                modifiers,
            );
        };
        key(&mut app, eframe::egui::Key::ArrowUp, Modifiers::SHIFT);
        assert_eq!(app.selected_change_indices(), vec![2, 3]);
        key(&mut app, eframe::egui::Key::ArrowUp, Modifiers::SHIFT);
        assert_eq!(app.selected_change_indices(), vec![2]);
        key(&mut app, eframe::egui::Key::ArrowUp, Modifiers::SHIFT);
        assert_eq!(app.selected_change_indices(), vec![1, 2]);
        key(&mut app, eframe::egui::Key::ArrowDown, Modifiers::NONE);
        assert_eq!(app.selected_change_indices(), vec![2]);
        key(&mut app, eframe::egui::Key::Home, Modifiers::NONE);
        key(&mut app, eframe::egui::Key::End, Modifiers::SHIFT);
        assert_eq!(
            app.selected_change_indices().len(),
            app.workspace.changes.len()
        );
        click(&mut app, 2, PointerButton::Primary, Modifiers::NONE);
        click(&mut app, 4, PointerButton::Primary, Modifiers::SHIFT);
        click(&mut app, 3, PointerButton::Secondary, Modifiers::NONE);
        assert_eq!(app.selected_change_indices(), vec![2, 3, 4]);
        assert_eq!(app.workspace.selection.active, 3);
        assert!(!app.busy());
    }
}

#[test]
fn row_separators_align_with_striped_backgrounds() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = Context::default();
        install_fonts(&ctx);
        theme.apply_style(&ctx, crate::theme::InterfaceStyle::Classic);
        let mut app = SannyGitApp::with_theme(theme);
        app.settings.interface_style = crate::theme::InterfaceStyle::Classic;
        app.workspace.changes = crate::mock_data::changes();
        app.workspace.selection.active = 2;
        for _ in 0..3 {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 500.0))),
                    ..Default::default()
                },
                |ui| show(ui, &mut app),
            );
            output.textures_delta.clear();
            let palette = app.palette();
            let stripes: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    eframe::egui::Shape::Rect(rect)
                        if (rect.fill == palette.panel_alt || rect.fill == palette.selection)
                            && rect.rect.width() > 100.0
                            && (rect.rect.height() - 23.0).abs() < 0.1 =>
                    {
                        Some(rect.rect)
                    }
                    _ => None,
                })
                .collect();
            let separators: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    eframe::egui::Shape::LineSegment { points, stroke }
                        if stroke.color == palette.border.gamma_multiply(0.6)
                            && points[0].y == points[1].y =>
                    {
                        Some(points[0].y)
                    }
                    _ => None,
                })
                .collect();
            let checkboxes: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    eframe::egui::Shape::Rect(rect)
                        if rect.rect.right() < 52.0 && rect.rect.size() == Vec2::splat(14.0) =>
                    {
                        Some(rect.rect)
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(checkboxes.len(), separators.len());
            let index_center_x = 26.0;
            for (checkbox, bottom) in checkboxes.iter().zip(&separators) {
                assert!(
                    (checkbox.center().y - (bottom - 11.0)).abs() <= 0.5,
                    "Checkbox {checkbox:?} is not centered above separator {bottom}"
                );
                assert!(
                    (checkbox.center().x - index_center_x).abs() <= 4.0,
                    "Checkbox {checkbox:?} is not centered in the Index column"
                );
            }
            assert!(!stripes.is_empty());
            for stripe in stripes {
                assert!(
                    separators
                        .iter()
                        .any(|y| (*y - stripe.bottom()).abs() <= 0.5),
                    "Stripe boundary {} does not match separators {separators:?}",
                    stripe.bottom()
                );
            }
        }
    }
}

#[test]
fn file_menu_targets_right_clicked_row_and_preserves_disabled_operations() {
    use eframe::egui::{Event, Modifiers, OutputCommand, PointerButton};

    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for width in [350.0, 900.0] {
            for action in [
                "Copy Name",
                "Copy Path",
                "Copy Relative Path",
                "Stage",
                "Unstage",
            ] {
                let ctx = Context::default();
                install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                app.repository_list.repositories = crate::mock_data::repositories();
                app.repository_list.selected_repository = 0;
                app.workspace.changes = crate::mock_data::changes();
                app.workspace.selection.active = 1;
                app.set_view_current(false);
                let render = |app: &mut SannyGitApp, events| {
                    let mut output = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(
                                Pos2::ZERO,
                                Vec2::new(1100.0, 700.0),
                            )),
                            events,
                            ..Default::default()
                        },
                        |ui| {
                            ui.set_width(width);
                            show(ui, app);
                        },
                    );
                    output.textures_delta.clear();
                    output
                };
                let position = |output: &eframe::egui::FullOutput, label: &str| {
                    output
                        .shapes
                        .iter()
                        .find_map(|shape| match &shape.shape {
                            eframe::egui::Shape::Text(text) if text.galley.job.text == label => {
                                Some(text.pos + text.galley.size() / 2.0)
                            }
                            _ => None,
                        })
                        .unwrap_or_else(|| panic!("Missing menu or file label: {label}"))
                };
                for _ in 0..3 {
                    render(&mut app, vec![]);
                }
                let output = render(&mut app, vec![]);
                let y = position(&output, &app.workspace.changes[0].path).y;
                let pointer = Pos2::new(130.0, y);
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
                assert_eq!(app.workspace.selection.active, 0);
                for _ in 0..3 {
                    render(&mut app, vec![]);
                }
                let output = render(&mut app, vec![]);
                for label in [
                    "Show Changes",
                    "Commit…",
                    "Stage",
                    "Unstage",
                    "Ignore…",
                    "Select Directory",
                    "Select Repository Root",
                    "Discard…",
                    "Copy Name",
                    "Copy Path",
                    "Copy Relative Path",
                ] {
                    position(&output, label);
                }
                for label in ["Rename…", "Stash Selection…"] {
                    position(&output, label);
                }
                assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape,
                    eframe::egui::Shape::Text(text) if matches!(text.galley.job.text.as_str(),
                        "Delete…" | "Blame"))));
                let pointer = position(&output, action);
                render(&mut app, vec![Event::PointerMoved(pointer)]);
                let mut copied = None;
                for pressed in [true, false] {
                    let output = render(
                        &mut app,
                        vec![Event::PointerButton {
                            pos: pointer,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        }],
                    );
                    for command in output.platform_output.commands {
                        if let OutputCommand::CopyText(text) = command {
                            copied = Some(text);
                        }
                    }
                }
                let expected = match action {
                    "Copy Name" => Some("main.rs".to_owned()),
                    "Copy Path" => Some(
                        std::path::Path::new(&app.repository_list.repositories[0].path)
                            .join(&app.workspace.changes[0].path)
                            .to_string_lossy()
                            .into_owned(),
                    ),
                    "Copy Relative Path" => Some(app.workspace.changes[0].path.clone()),
                    _ => None,
                };
                assert_eq!(copied, expected, "{theme:?} {width} {action}");
                assert!(!app.busy(), "Disabled operation started a worker");
                assert!(app.workspace.error.is_none());
                assert!(!app.workspace.changes[0].staged);
            }
        }
    }
}

#[test]
fn header_separator_resizes_columns_and_keeps_the_new_width() {
    use eframe::egui::{Event, Modifiers, PointerButton};
    let ctx = Context::default();
    install_fonts(&ctx);
    ThemeChoice::Light.apply(&ctx);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let mut render = |events| {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 300.0))),
                events,
                ..Default::default()
            },
            |ui| show(ui, &mut app),
        );
        let line = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                eframe::egui::Shape::LineSegment { points, .. }
                    if (points[0].x - points[1].x).abs() < 0.1 =>
                {
                    Some((points[0] + points[1].to_vec2()) * 0.5)
                }
                _ => None,
            })
            .unwrap();
        let x = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                eframe::egui::Shape::Text(text) if text.galley.job.text == "File" => {
                    Some(text.pos.x)
                }
                _ => None,
            })
            .unwrap();
        output.textures_delta.clear();
        (line, x)
    };
    for _ in 0..3 {
        render(vec![]);
    }
    let (pointer, before) = render(vec![]);
    render(vec![Event::PointerMoved(pointer)]);
    render(vec![Event::PointerButton {
        pos: pointer,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    }]);
    let moved = pointer + Vec2::new(12.0, 0.0);
    for _ in 0..3 {
        render(vec![Event::PointerMoved(moved)]);
    }
    render(vec![Event::PointerButton {
        pos: moved,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    }]);
    let (_, after) = render(vec![]);
    assert!(
        after > before + 8.0,
        "Header drag did not resize column: {before} -> {after}"
    );
    for _ in 0..5 {
        assert_eq!(render(vec![]).1, after);
    }
}

#[test]
fn file_column_positions_do_not_change_with_rows_or_long_names() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for width in [350.0, 900.0] {
            let ctx = Context::default();
            install_fonts(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            let render = |app: &mut SannyGitApp| {
                let mut positions = Vec::new();
                for _ in 0..3 {
                    let mut output = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(
                                Pos2::ZERO,
                                Vec2::new(width, 300.0),
                            )),
                            ..Default::default()
                        },
                        |ui| show(ui, app),
                    );
                    for shape in &output.shapes {
                        if let eframe::egui::Shape::LineSegment { points, .. } = &shape.shape {
                            if (points[0].x - points[1].x).abs() < 0.1 {
                                assert!(
                                    (points[0].y - points[1].y).abs() <= 24.0,
                                    "Column separator extends into body"
                                );
                            }
                        }
                    }
                    positions = ["Index", "File", "Status"]
                        .into_iter()
                        .map(|label| {
                            output
                                .shapes
                                .iter()
                                .find_map(|shape| {
                                    if let eframe::egui::Shape::Text(text) = &shape.shape {
                                        if text.galley.job.text == label {
                                            return Some(text.pos);
                                        }
                                    }
                                    None
                                })
                                .unwrap_or_else(|| {
                                    panic!("Missing column {label} at width {width}")
                                })
                        })
                        .collect::<Vec<_>>();
                    output.textures_delta.clear();
                }
                positions
            };
            let empty = render(&mut app);
            for path in [
                "file.rs".to_owned(),
                format!("{}/file.rs", "very-long-directory-name/".repeat(25)),
            ] {
                app.workspace.changes = (0..80)
                    .map(|i| crate::models::ChangeFile {
                        path: format!("{i}-{path}"),
                        original_path: None,
                        kind: ChangeKind::Modified,
                        conflict_status: None,
                        staged: false,
                        unstaged: true,
                        diff: String::new(),
                    })
                    .collect();
                let populated = render(&mut app);
                for (before, after) in empty.iter().zip(populated) {
                    assert!(
                        (*before - after).length() < 1.0,
                        "Columns moved in {theme:?} at width {width}: {before:?} -> {after:?}"
                    );
                }
                app.workspace.changes.clear();
                assert_eq!(render(&mut app), empty);
            }
        }
    }
}

#[test]
fn directory_groups_start_left_of_files_and_collapse() {
    use eframe::egui::{Event, Modifiers, PointerButton};
    let ctx = Context::default();
    install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    ThemeChoice::Light.apply(&ctx);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.settings.preferences.changes_group_directories = true;
    app.workspace.changes = crate::mock_data::changes();
    let folder = "crates/sannygit/src";
    let file_path = "crates/sannygit/src/main.rs";
    let file = "main.rs";
    let nested_path = "crates/sannygit/src/ui/diff_view.rs";
    let nested = "diff_view.rs";
    let render = |app: &mut SannyGitApp, events| {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 700.0))),
                events,
                ..Default::default()
            },
            |ui| show(ui, app),
        );
        output.textures_delta.clear();
        output
    };
    let text_anchor = |output: &eframe::egui::FullOutput, label: &str| {
        output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                eframe::egui::Shape::Text(text) if text.galley.job.text == label => {
                    Some((text.pos.x, text.pos.y + text.galley.size().y * 0.5))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("Missing label: {label}"))
    };
    let click = |app: &mut SannyGitApp, pos| {
        for pressed in [true, false] {
            render(
                app,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
        render(app, vec![])
    };
    for _ in 0..2 {
        render(&mut app, vec![]);
    }
    let output = render(&mut app, vec![]);
    let folder_clip = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            eframe::egui::Shape::Text(text) if text.galley.job.text == folder => {
                Some(shape.clip_rect)
            }
            _ => None,
        })
        .expect("folder label");
    assert!(
        folder_clip.width() > 400.0,
        "Folder label is clipped to a column: {folder_clip:?}"
    );
    assert!(
        output.shapes.iter().all(|shape| {
            !matches!(
                &shape.shape,
                eframe::egui::Shape::Text(text) if text.galley.job.text == file_path
            )
        }),
        "Grouped rows repeat the directory already shown in the folder header"
    );
    let (folder_x, folder_y) = text_anchor(&output, folder);
    let (file_x, _) = text_anchor(&output, file);
    assert!(folder_clip.contains(Pos2::new(folder_x, folder_y)));
    assert!(
        folder_x + 12.0 < file_x,
        "Folder header should start left of its files: {folder_x} vs {file_x}"
    );
    let output = click(&mut app, Pos2::new(folder_x - 30.0, folder_y));
    assert!(text_anchor(&output, folder).0 > 0.0);
    assert!(
        output.shapes.iter().all(|shape| {
            !matches!(&shape.shape, eframe::egui::Shape::Text(text) if text.galley.job.text == file)
        }),
        "Collapsing a folder should hide its files"
    );
    assert!(output.shapes.iter().any(|shape| {
        matches!(&shape.shape, eframe::egui::Shape::Text(text) if text.galley.job.text == nested)
    }));
    let (folder_x, folder_y) = text_anchor(&output, folder);
    let output = click(&mut app, Pos2::new(folder_x - 30.0, folder_y));
    let (file_x, file_y) = text_anchor(&output, file);
    click(&mut app, Pos2::new(file_x + 8.0, file_y));
    assert!(app.workspace.selection.paths.contains(file_path));
    assert!(!app.workspace.selection.paths.contains(folder));
    let output = render(&mut app, vec![]);
    let (folder_x, folder_y) = text_anchor(&output, folder);
    click(&mut app, Pos2::new(folder_x + 8.0, folder_y));
    assert!(app.workspace.selection.paths.contains(file_path));
    assert!(app
        .workspace
        .selection
        .paths
        .contains("crates/sannygit/src/app.rs"));
    assert!(!app.workspace.selection.paths.contains(nested_path));
}

#[test]
fn file_context_menu_exposes_external_diff_and_merge_tools() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = vec![crate::models::Repository {
        name: "Demo".into(),
        path: "/tmp/demo".into(),
    }];
    app.repository_list.selected_repository = 0;
    app.workspace.changes = vec![
        crate::models::ChangeFile {
            path: "src/lib.rs".into(),
            original_path: None,
            kind: ChangeKind::Modified,
            conflict_status: None,
            staged: false,
            unstaged: true,
            diff: String::new(),
        },
        crate::models::ChangeFile {
            path: "src/conflict.rs".into(),
            original_path: None,
            kind: ChangeKind::Conflicted,
            conflict_status: Some("both modified"),
            staged: false,
            unstaged: true,
            diff: String::new(),
        },
    ];

    let find_item = |entries: &[popup_menu::Entry<FileAction>], label: &str| {
        entries.iter().find_map(|entry| match entry {
            popup_menu::Entry::Item {
                label: item_label,
                enabled,
                ..
            } if item_label == label => Some(*enabled),
            _ => None,
        })
    };

    let modified_menu = file_context_menu(&app, 0);
    assert_eq!(
        find_item(&modified_menu, "Open in External Diff Tool"),
        Some(false)
    );
    assert_eq!(
        find_item(&modified_menu, "Open in External Merge Tool"),
        None
    );

    let conflict_menu = file_context_menu(&app, 1);
    assert_eq!(
        find_item(&conflict_menu, "Open in External Diff Tool"),
        Some(false)
    );
    assert_eq!(
        find_item(&conflict_menu, "Open in External Merge Tool"),
        Some(false)
    );

    app.settings.preferences.external_diff_tool.command = "/usr/bin/meld".into();
    app.settings.preferences.external_merge_tool.command = "/usr/bin/kdiff3".into();

    let modified_menu = file_context_menu(&app, 0);
    assert_eq!(
        find_item(&modified_menu, "Open in External Diff Tool"),
        Some(true)
    );
    assert_eq!(
        find_item(&modified_menu, "Open in External Merge Tool"),
        None
    );

    let conflict_menu = file_context_menu(&app, 1);
    assert_eq!(
        find_item(&conflict_menu, "Open in External Diff Tool"),
        Some(true)
    );
    assert_eq!(
        find_item(&conflict_menu, "Open in External Merge Tool"),
        Some(true)
    );
}

#[test]
fn edit_filter_files_opens_focuses_filters_and_closes_on_escape() {
    use crate::menu::MenuAction;
    use eframe::egui::{Event, Key, Modifiers};

    crate::i18n::activate_english();
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = Context::default();
        install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        app.repository_list.repositories = crate::mock_data::repositories();
        app.repository_list.selected_repository = 0;
        app.workspace.changes = crate::mock_data::changes();
        app.workspace.selection.active = 0;

        let render = |app: &mut SannyGitApp, events: Vec<Event>| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(720.0, 420.0))),
                    events,
                    ..Default::default()
                },
                |ui| show(ui, app),
            );
            output.textures_delta.clear();
            output
        };
        let has_text = |output: &eframe::egui::FullOutput, label: &str| {
            output.shapes.iter().any(|shape| {
                matches!(
                    &shape.shape,
                    eframe::egui::Shape::Text(text) if text.galley.job.text == label
                )
            })
        };

        let main_path = app.workspace.changes[0].path.clone();
        let diff_path = app.workspace.changes[2].path.clone();

        let before = render(&mut app, vec![]);
        assert!(!app.workspace.file_filter_open);
        assert!(has_text(&before, &main_path));
        assert!(has_text(&before, &diff_path));

        app.handle_menu_action(MenuAction::FilterFiles, &ctx);
        assert!(app.workspace.file_filter_open);
        let _ = render(&mut app, vec![]);
        let filter_id = crate::app::file_selection::changes_filter_id();
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(filter_id));
        let filter_rect = ctx
            .read_response(filter_id)
            .expect("filter input response must exist")
            .rect;
        assert!(
            filter_rect.top() >= 34.0,
            "filter input should have top padding below the 30px header, got top={}",
            filter_rect.top()
        );
        assert!(
            filter_rect.bottom() <= 62.0,
            "filter input should have bottom padding inside the 36px bar, got bottom={}",
            filter_rect.bottom()
        );

        let filtered = render(&mut app, vec![Event::Text("DIFF_VIEW".into())]);
        assert_eq!(app.workspace.file_filter, "DIFF_VIEW");
        assert!(has_text(&filtered, &diff_path));
        assert!(!has_text(&filtered, &main_path));
        assert_eq!(app.visible_change_indices().len(), 1);

        let closed = render(
            &mut app,
            vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        assert!(!app.workspace.file_filter_open);
        assert!(app.workspace.file_filter.is_empty());
        assert!(has_text(&closed, &main_path));
        assert!(has_text(&closed, &diff_path));
    }
}

#[test]
fn edit_menu_selection_and_copy_actions_match_changes_and_journal_state() {
    use crate::menu::MenuAction;
    use eframe::egui::OutputCommand;

    let ctx = Context::default();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    for action in [
        MenuAction::FilterFiles,
        MenuAction::SelectCommittableFiles,
        MenuAction::SelectDirectory,
        MenuAction::SelectRepositoryRoot,
        MenuAction::CopyName,
        MenuAction::CopyPath,
        MenuAction::CopyRelativePath,
        MenuAction::CopyMessage,
        MenuAction::CopyId,
    ] {
        assert!(
            !app.menu_action_enabled(action),
            "{action:?} should be disabled with no repository or selection"
        );
    }

    let make_change = |path: &str, kind: ChangeKind| crate::models::ChangeFile {
        path: path.into(),
        original_path: None,
        kind,
        conflict_status: None,
        staged: false,
        unstaged: true,
        diff: String::new(),
    };
    app.workspace.changes = vec![
        make_change("README.md", ChangeKind::Modified),
        make_change("src/main.rs", ChangeKind::Modified),
        make_change("src/ui/menu.rs", ChangeKind::Added),
        make_change("src/conflict.rs", ChangeKind::Conflicted),
        make_change("target/ignored.tmp", ChangeKind::Ignored),
    ];
    app.workspace.selection.active = 0;

    assert!(app.menu_action_enabled(MenuAction::FilterFiles));
    assert!(app.menu_action_enabled(MenuAction::SelectCommittableFiles));
    assert!(!app.menu_action_enabled(MenuAction::SelectDirectory));
    assert!(app.menu_action_enabled(MenuAction::SelectRepositoryRoot));
    assert!(app.menu_action_enabled(MenuAction::CopyName));
    assert!(!app.menu_action_enabled(MenuAction::CopyPath));
    assert!(app.menu_action_enabled(MenuAction::CopyRelativePath));

    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    assert!(app.menu_action_enabled(MenuAction::CopyPath));

    app.handle_menu_action(MenuAction::SelectCommittableFiles, &ctx);
    assert_eq!(app.selected_change_indices(), vec![0, 1, 2]);

    app.workspace.selection.paths.clear();
    app.workspace.selection.active = 1;
    assert!(app.menu_action_enabled(MenuAction::SelectDirectory));
    app.handle_menu_action(MenuAction::SelectDirectory, &ctx);
    assert_eq!(app.selected_change_indices(), vec![1, 2, 3]);

    app.handle_menu_action(MenuAction::SelectRepositoryRoot, &ctx);
    assert_eq!(app.selected_change_indices(), vec![0, 1, 2, 3, 4]);

    let run_copy = |app: &mut SannyGitApp, action: MenuAction| {
        let mut copied = None;
        let mut output = ctx.run_ui(RawInput::default(), |ui| {
            app.handle_menu_action(action, ui.ctx());
        });
        output.textures_delta.clear();
        for command in output.platform_output.commands {
            if let OutputCommand::CopyText(text) = command {
                copied = Some(text);
            }
        }
        copied
    };

    app.workspace.selection.paths.clear();
    app.workspace.selection.active = 2;
    assert_eq!(
        run_copy(&mut app, MenuAction::CopyName).as_deref(),
        Some("menu.rs")
    );
    assert_eq!(
        run_copy(&mut app, MenuAction::CopyRelativePath).as_deref(),
        Some("src/ui/menu.rs")
    );
    let expected_full = std::path::Path::new(&app.repository_list.repositories[0].path)
        .join("src/ui/menu.rs")
        .to_string_lossy()
        .into_owned();
    assert_eq!(
        run_copy(&mut app, MenuAction::CopyPath).as_deref(),
        Some(expected_full.as_str())
    );

    assert!(!app.menu_action_enabled(MenuAction::CopyMessage));
    assert!(!app.menu_action_enabled(MenuAction::CopyId));

    let commit = crate::models::Commit::new(
        "Implement Edit menu",
        "Alice",
        "alice@example.com",
        "2026-12-02",
        "0123456789abcdef0123456789abcdef01234567",
        vec![],
        0,
    );
    app.workspace.history.commits.push(commit);
    app.workspace.history.selected_commit = Some("0123456789abcdef0123456789abcdef01234567".into());
    assert!(app.menu_action_enabled(MenuAction::CopyMessage));
    assert!(app.menu_action_enabled(MenuAction::CopyId));
    assert_eq!(
        run_copy(&mut app, MenuAction::CopyMessage).as_deref(),
        Some("Implement Edit menu")
    );
    assert_eq!(
        run_copy(&mut app, MenuAction::CopyId).as_deref(),
        Some("0123456789abcdef0123456789abcdef01234567")
    );
}

#[test]
fn view_menu_navigation_and_visibility_toggles_update_changes_list() {
    use crate::menu::MenuAction;

    crate::i18n::activate_english();
    let ctx = Context::default();
    install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    ThemeChoice::Light.apply(&ctx);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);

    assert!(!app.menu_action_enabled(MenuAction::PreviousChange));
    assert!(!app.menu_action_enabled(MenuAction::NextChange));
    assert!(!app.menu_action_enabled(MenuAction::ShowIgnoredFiles));
    assert!(!app.menu_action_enabled(MenuAction::ShowSubdirectoryFiles));
    assert!(!app.menu_action_enabled(MenuAction::ShowUnversionedFiles));
    assert!(!app.menu_action_enabled(MenuAction::ShowOnlyStagedFiles));
    assert!(!app.menu_action_enabled(MenuAction::ShowRenameSource));
    assert!(app.menu_action_enabled(MenuAction::ShowToolbar));
    assert_eq!(
        app.menu_action_checked(MenuAction::ShowToolbar, &ctx),
        Some(true)
    );
    assert_eq!(
        app.menu_action_checked(MenuAction::ShowSubdirectoryFiles, &ctx),
        Some(true)
    );
    assert_eq!(
        app.menu_action_checked(MenuAction::ShowUnversionedFiles, &ctx),
        Some(true)
    );
    assert_eq!(
        app.menu_action_checked(MenuAction::ShowIgnoredFiles, &ctx),
        Some(false)
    );
    assert_eq!(
        app.menu_action_checked(MenuAction::ShowOnlyStagedFiles, &ctx),
        Some(false)
    );
    assert_eq!(
        app.menu_action_checked(MenuAction::ShowRenameSource, &ctx),
        Some(false)
    );

    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    assert!(app.menu_action_enabled(MenuAction::ShowIgnoredFiles));
    assert!(app.menu_action_enabled(MenuAction::ShowSubdirectoryFiles));
    assert!(app.menu_action_enabled(MenuAction::ShowUnversionedFiles));
    assert!(app.menu_action_enabled(MenuAction::ShowOnlyStagedFiles));
    assert!(app.menu_action_enabled(MenuAction::ShowRenameSource));

    app.workspace.changes = vec![
        crate::models::ChangeFile {
            path: "README.md".into(),
            original_path: None,
            kind: ChangeKind::Modified,
            conflict_status: None,
            staged: true,
            unstaged: false,
            diff: String::new(),
        },
        crate::models::ChangeFile {
            path: "src/new_name.rs".into(),
            original_path: Some("src/old_name.rs".into()),
            kind: ChangeKind::Renamed,
            conflict_status: None,
            staged: true,
            unstaged: false,
            diff: String::new(),
        },
        crate::models::ChangeFile {
            path: "notes.txt".into(),
            original_path: None,
            kind: ChangeKind::Untracked,
            conflict_status: None,
            staged: false,
            unstaged: true,
            diff: String::new(),
        },
    ];
    app.workspace.selection.active = 0;

    // Navigation boundary checks and stepping.
    assert!(!app.menu_action_enabled(MenuAction::PreviousChange));
    assert!(app.menu_action_enabled(MenuAction::NextChange));
    app.handle_menu_action(MenuAction::NextChange, &ctx);
    assert_eq!(app.workspace.selection.active, 1);
    assert!(app.menu_action_enabled(MenuAction::PreviousChange));
    assert!(app.menu_action_enabled(MenuAction::NextChange));
    app.handle_menu_action(MenuAction::NextChange, &ctx);
    assert_eq!(app.workspace.selection.active, 2);
    assert!(app.menu_action_enabled(MenuAction::PreviousChange));
    assert!(!app.menu_action_enabled(MenuAction::NextChange));
    app.handle_menu_action(MenuAction::PreviousChange, &ctx);
    assert_eq!(app.workspace.selection.active, 1);

    // Show Rename Source toggles inline "old -> new" rendering in the Files column.
    let render_texts = |app: &mut SannyGitApp| {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(720.0, 420.0))),
                ..Default::default()
            },
            |ui| show(ui, app),
        );
        output.textures_delta.clear();
        output
            .shapes
            .into_iter()
            .filter_map(|shape| match shape.shape {
                eframe::egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    let without_rename_source = render_texts(&mut app);
    assert!(without_rename_source.iter().any(|t| t == "src/new_name.rs"));
    assert!(without_rename_source
        .iter()
        .all(|t| !t.contains("src/old_name.rs")));

    app.handle_menu_action(MenuAction::ShowRenameSource, &ctx);
    assert_eq!(
        app.menu_action_checked(MenuAction::ShowRenameSource, &ctx),
        Some(true)
    );
    let with_rename_source = render_texts(&mut app);
    assert!(with_rename_source
        .iter()
        .any(|t| t == "src/old_name.rs → src/new_name.rs"));

    // Show Only Staged Files filters to staged rows and checks the menu item.
    app.handle_menu_action(MenuAction::ShowOnlyStagedFiles, &ctx);
    assert_eq!(
        app.menu_action_checked(MenuAction::ShowOnlyStagedFiles, &ctx),
        Some(true)
    );
    assert_eq!(app.visible_change_indices(), vec![0, 1]);
    app.handle_menu_action(MenuAction::ShowOnlyStagedFiles, &ctx);
    assert_eq!(
        app.menu_action_checked(MenuAction::ShowOnlyStagedFiles, &ctx),
        Some(false)
    );
    assert_eq!(app.visible_change_indices(), vec![0, 1, 2]);

    // Show Unversioned Files hides untracked rows.
    app.handle_menu_action(MenuAction::ShowUnversionedFiles, &ctx);
    assert_eq!(
        app.menu_action_checked(MenuAction::ShowUnversionedFiles, &ctx),
        Some(false)
    );
    assert_eq!(app.visible_change_indices(), vec![0, 1]);

    // Files from Subdirectories hides nested paths and re-syncs selection to a visible row.
    app.workspace.selection.active = 1;
    app.handle_menu_action(MenuAction::ShowSubdirectoryFiles, &ctx);
    assert_eq!(
        app.menu_action_checked(MenuAction::ShowSubdirectoryFiles, &ctx),
        Some(false)
    );
    assert_eq!(app.visible_change_indices(), vec![0]);
    assert_eq!(app.workspace.selection.active, 0);
}
