#[test]
fn conflict_actions_fit_in_wide_and_narrow_diff_panes() {
    use super::*;
    use crate::theme::{install_fonts, ThemeChoice};
    use eframe::egui::{Context, Pos2, RawInput, Rect, Shape};

    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for (width, actions) in [
            (320.0, &["Conflict Solver", "Resolve", "Stage"][..]),
            (
                620.0,
                &[
                    "Conflict Solver",
                    "Take Ours",
                    "Take Theirs",
                    "Recreate Conflict",
                    "Stage",
                ][..],
            ),
        ] {
            let ctx = Context::default();
            install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.workspace.changes = crate::git::parse_status(b"UU README.md\0").unwrap();
            app.workspace.selection.active = 0;
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 180.0))),
                    ..Default::default()
                },
                |ui| show(ui, &mut app),
            );
            output.textures_delta.clear();
            let mut end = 0.0;
            for action in actions {
                let (rect, clip) = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        Shape::Text(text) if text.galley.job.text == *action => Some((
                            Rect::from_min_size(text.pos, text.galley.size()),
                            shape.clip_rect,
                        )),
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("Missing action {action} at width {width}"));
                assert!(
                    clip.contains_rect(rect),
                    "Clipped action {action} at width {width}"
                );
                assert!(
                    rect.left() >= end,
                    "Overlapping action {action} at width {width}"
                );
                end = rect.right();
            }
        }
    }
}

#[test]
fn dragging_diff_divider_resizes_both_sides_and_keeps_the_split_for_other_files() {
    use super::*;
    use eframe::egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape};
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        theme.apply(&ctx);
        let app = crate::app::SannyGitApp::with_theme(theme);
        let preview = crate::models::DiffPreview::new("@@ -1 +1 @@\n-old\n+new\n");
        let mut split_id = None;
        let mut render = |events, id| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 300.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    split_id = Some(ui.scope_id().with("diff.side.split"));
                    render_side_by_side(ui, &preview, app.palette(), id)
                },
            );
            output.textures_delta.clear();
            output
        };
        let right_x = |output: &eframe::egui::FullOutput| {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    Shape::Text(text) if text.galley.job.text == "new" => Some(text.pos.x),
                    _ => None,
                })
                .unwrap()
        };
        for _ in 0..3 {
            render(vec![], "first");
        }
        let output = render(vec![], "first");
        let before = right_x(&output);
        let pointer = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::LineSegment { points, .. }
                    if (points[0].x - points[1].x).abs() < 0.1
                        && (points[1].y - points[0].y).abs() > 250.0 =>
                {
                    Some((points[0] + points[1].to_vec2()) * 0.5)
                }
                _ => None,
            })
            .unwrap();
        render(vec![Event::PointerMoved(pointer)], "first");
        render(
            vec![Event::PointerButton {
                pos: pointer,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            }],
            "first",
        );
        let moved = pointer + Vec2::new(100.0, 0.0);
        render(vec![Event::PointerMoved(moved)], "first");
        render(
            vec![Event::PointerButton {
                pos: moved,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }],
            "first",
        );
        let after = right_x(&render(vec![], "first"));
        assert!(after > before + 90.0);
        assert_eq!(right_x(&render(vec![], "second")), after);
        let stored = ctx
            .data_mut(|data| data.get_persisted::<f32>(split_id.unwrap()))
            .expect("Dragged split ratio is not in persisted memory");
        assert!(
            (stored - 0.5).abs() > 0.05,
            "Persisted ratio does not reflect the drag: {stored}"
        );
    }
}
#[test]
fn both_diff_sides_and_their_line_numbers_fit_the_viewport() {
    use super::*;
    use crate::{
        models::DiffPreview,
        theme::{install_fonts, ThemeChoice},
    };
    use eframe::egui::{Context, Pos2, RawInput, Rect, Shape};
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for width in [900.0, 1200.0] {
            let ctx = Context::default();
            install_fonts(&ctx);
            theme.apply(&ctx);
            let app = crate::app::SannyGitApp::with_theme(theme);
            let patch = format!(
                "@@ -10,2 +20,2 @@\n shared\n-old value\n+new value\n{}",
                " more context\n".repeat(200)
            );
            let preview = DiffPreview::new(&patch);
            let mut output = None;
            for _ in 0..3 {
                let mut frame = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 250.0))),
                        ..Default::default()
                    },
                    |ui| render_side_by_side(ui, &preview, app.palette(), "test"),
                );
                frame.textures_delta.clear();
                output = Some(frame);
            }
            let output = output.unwrap();
            for (label, right_side) in [
                ("old value", false),
                ("10", false),
                ("new value", true),
                ("20", true),
            ] {
                let (rect, clip) = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        Shape::Text(text) if text.galley.job.text == label => Some((
                            text.galley.rect.translate(text.pos.to_vec2()),
                            shape.clip_rect,
                        )),
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("Missing {label} in {theme:?}"));
                assert!(
                    clip.contains_rect(rect),
                    "{label} is clipped at {width} in {theme:?}: {rect:?} {clip:?}"
                );
                assert_eq!(
                    rect.center().x > width / 2.0,
                    right_side,
                    "Wrong column for {label}"
                );
            }
        }
    }
}
use super::*;

#[test]
fn file_tab_border_stays_inside_header() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        let ctx = eframe::egui::Context::default();
        crate::theme::install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        theme.apply(&ctx);
        for _ in 0..3 {
            let mut output = ctx.run_ui(eframe::egui::RawInput::default(), |ui| {
                file_header(ui, "app.rs", theme.palette(), None, None, None);
                super::super::header(ui, 26.0, theme.palette(), |ui| {
                    ui.label(crate::i18n::tr_msg("src/app.rs"));
                });
            });
            let palette = theme.palette();
            let header = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    eframe::egui::Shape::Rect(rect)
                        if rect.fill == palette.header
                            && (rect.rect.height() - super::super::WORKSPACE_HEADER_HEIGHT)
                                .abs()
                                < 0.1 =>
                    {
                        Some(rect.rect)
                    }
                    _ => None,
                })
                .expect("Diff header missing");
            let tab = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    eframe::egui::Shape::Rect(rect)
                        if rect.fill == palette.panel
                            && rect.stroke.color == palette.border
                            && rect.stroke.width == 1.0 =>
                    {
                        Some((rect.rect, shape.clip_rect))
                    }
                    _ => None,
                })
                .expect("File tab missing");
            assert!(
                header.contains_rect(tab.0),
                "Tab extends outside header: {tab:?}, {header:?}"
            );
            assert!(tab.1.contains_rect(tab.0), "Tab border is clipped: {tab:?}");
            let next_header = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    eframe::egui::Shape::Rect(rect)
                        if rect.fill == palette.header
                            && (rect.rect.height() - 26.0).abs() < 0.1 =>
                    {
                        Some(rect.rect)
                    }
                    _ => None,
                })
                .expect("Path header missing");
            assert!(
                tab.0.bottom() < next_header.top(),
                "Path header covers the tab border"
            );
            assert!(
                tab.0.bottom() < header.bottom(),
                "Tab overlaps header separator"
            );
            output.textures_delta.clear();
        }
    }
}

#[test]
fn read_only_diff_header_keeps_the_display_menu_without_edit_actions() {
    use crate::theme::{install_fonts, InterfaceStyle, ThemeChoice};
    use eframe::egui::{Context, Event, Pos2, RawInput, Rect, Shape};

    for (theme, side_by_side, width) in [
        (ThemeChoice::Light, false, 1100.0),
        (ThemeChoice::Dark, true, 320.0),
    ] {
        let ctx = Context::default();
        install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        theme.apply_style(&ctx, InterfaceStyle::Modern);
        let mut app = SannyGitApp::with_theme(theme);
        app.settings.interface_style = InterfaceStyle::Modern;
        app.repository_list
            .repositories
            .push(crate::models::Repository {
                name: "demo".into(),
                path: "D:/demo".into(),
            });
        app.repository_list.selected_repository = 0;
        app.branches.entries = crate::mock_data::refs();
        app.branches.selected_branch = app.branches.entries[0].full_name.clone();
        app.set_view_current(true);
        app.settings.preferences.diff_side_by_side = side_by_side;
        app.workspace.changes = crate::git::parse_status(b" M src/file.rs\0").unwrap();
        app.workspace.selection.active = 0;
        let preview =
            crate::models::DiffPreview::new("Working tree changes\n@@ -1 +1 @@\n-old\n+new\n");
        app.show_diff_preview_for_test(preview);

        let render = |app: &mut SannyGitApp, events| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 320.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    crate::ui::handle_branch_shortcuts(ui.ctx(), app);
                    show(ui, app);
                },
            );
            output.textures_delta.clear();
            output
        };
        render(&mut app, vec![]);
        let output = render(&mut app, vec![]);
        let text = |output: &eframe::egui::FullOutput, label: &str| {
            output.shapes.iter().find_map(|shape| match &shape.shape {
                Shape::Text(text) if text.galley.job.text == label => {
                    Some(Rect::from_min_size(text.pos, text.galley.size()))
                }
                _ => None,
            })
        };
        let path = text(&output, "src/file.rs").expect("path");
        let unified = text(&output, "Unified").expect("Unified");
        let side = text(&output, "Side by Side").expect("Side by Side");
        for label in ["Stage", "Unstage", "Discard"] {
            assert!(text(&output, label).is_none(), "{label} in {theme:?}");
        }
        assert!(
            (path.center().y - unified.center().y).abs() < 2.0,
            "Path and view mode are on different rows in {theme:?}"
        );
        assert!((path.center().y - side.center().y).abs() < 2.0, "{theme:?}");
        assert!(path.right() < unified.left(), "{theme:?}");
        assert!(unified.right() < side.left(), "{theme:?}");
        let palette = app.palette();
        let header = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Rect(rect)
                    if rect.fill == palette.header
                        && rect.rect.contains(path.center())
                        && (rect.rect.height() - super::super::WORKSPACE_HEADER_HEIGHT).abs()
                            < 0.1 =>
                {
                    Some(rect.rect)
                }
                _ => None,
            })
            .expect("Single-row path header");
        let menu_left = header.right() - 8.0 - crate::ui::controls::icons::BUTTON_SIZE;
        assert!(side.right() < menu_left, "{theme:?}");
        let click = |at, pressed| Event::PointerButton {
            pos: at,
            button: eframe::egui::PointerButton::Primary,
            pressed,
            modifiers: eframe::egui::Modifiers::NONE,
        };
        let removed_line = text(&output, "old").expect("removed line");
        let changed_line = text(&output, "new").expect("added line");
        let (start, end, expected) = if side_by_side {
            (
                changed_line.left_center() + Vec2::new(changed_line.width() / 3.0, 0.0),
                changed_line.right_center() - Vec2::new(1.0, 0.0),
                "ew",
            )
        } else {
            (
                removed_line.left_center() + Vec2::new(removed_line.width() / 3.0, 0.0),
                changed_line.right_center() - Vec2::new(changed_line.width() / 3.0, 0.0),
                "ld\nne",
            )
        };
        render(
            &mut app,
            vec![Event::PointerMoved(start), click(start, true)],
        );
        render(&mut app, vec![Event::PointerMoved(end)]);
        render(&mut app, vec![click(end, false)]);
        let copied = render(&mut app, vec![Event::Copy]);
        assert_eq!(
            copied.platform_output.commands,
            [eframe::egui::OutputCommand::CopyText(expected.into())],
            "{theme:?}",
        );
        assert!(app.workspace.diff_line_selection.is_empty(), "{theme:?}");
        assert!(app.workspace.diff_fragment.is_none(), "{theme:?}");

        let right_click = |app: &mut SannyGitApp, at| {
            render(app, vec![Event::PointerMoved(at)]);
            for pressed in [true, false] {
                render(
                    app,
                    vec![Event::PointerButton {
                        pos: at,
                        button: eframe::egui::PointerButton::Secondary,
                        pressed,
                        modifiers: eframe::egui::Modifiers::NONE,
                    }],
                );
            }
            render(app, vec![])
        };
        let first_line = if side_by_side {
            changed_line
        } else {
            removed_line
        };
        let outside = first_line.left_center() + Vec2::new(2.0, 0.0);
        assert!(
            text(&right_click(&mut app, outside), "Copy").is_none(),
            "{theme:?}"
        );
        let inside = first_line.center();
        let popup = right_click(&mut app, inside);
        let copy = text(&popup, "Copy").expect("copy menu item").center();
        render(&mut app, vec![Event::PointerMoved(copy), click(copy, true)]);
        let copied = render(&mut app, vec![click(copy, false)]);
        assert_eq!(
            copied.platform_output.commands,
            [eframe::egui::OutputCommand::CopyText(expected.into())],
            "{theme:?}",
        );

        let menu = Pos2::new(
            menu_left + crate::ui::controls::icons::BUTTON_SIZE / 2.0,
            header.center().y,
        );
        render(&mut app, vec![Event::PointerMoved(menu), click(menu, true)]);
        render(&mut app, vec![click(menu, false)]);
        let shown = render(&mut app, vec![]);
        let menu_row = |label| text(&shown, label).expect(label);
        for mode in ["Unified", "Side by Side"] {
            assert!(shown.shapes.iter().any(|shape| matches!(
                &shape.shape,
                Shape::Text(text) if text.galley.job.text == mode && text.pos.y > header.bottom()
            )), "{mode} missing from Display in {theme:?}");
        }
        let endings = menu_row("Show line endings");
        let compact = menu_row("Compact");
        assert!(endings.bottom() < compact.top(), "{theme:?}");
        assert!(header.bottom() <= endings.top(), "{theme:?}");
        assert!(compact.right() < width, "{theme:?}");

        render(
            &mut app,
            vec![
                Event::PointerMoved(compact.center()),
                click(compact.center(), true),
            ],
        );
        render(&mut app, vec![click(compact.center(), false)]);
        assert!(app.settings.preferences.diff_compact, "{theme:?}");
        for (button, expected) in [(unified, false), (side, true)] {
            let at = button.center();
            render(&mut app, vec![Event::PointerMoved(at), click(at, true)]);
            render(&mut app, vec![click(at, false)]);
            assert_eq!(
                app.settings.preferences.diff_side_by_side, expected,
                "{theme:?}"
            );
        }
    }
}

#[test]
fn selecting_a_line_keeps_following_lines_in_place() {
    use std::collections::BTreeSet;

    use crate::models::{DiffLineKind, DiffPreview};
    use crate::theme::{install_fonts, ThemeChoice};
    use eframe::egui::{Context, Pos2, RawInput, Rect, Shape, Vec2};

    let preview = DiffPreview::new("@@ -1,4 +1,4 @@\n context\n-removed\n+added\n tail\n");
    let added = preview
        .lines
        .iter()
        .position(|line| line.kind == DiffLineKind::Added)
        .expect("added line");
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = Context::default();
        install_fonts(&ctx);
        theme.apply(&ctx);
        let palette = theme.palette();
        let tops = |selected: bool| {
            let selection = selected.then(|| BTreeSet::from([added]));
            let mut output = None;
            for _ in 0..2 {
                let mut frame = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 400.0))),
                        ..Default::default()
                    },
                    |ui| {
                        let _ = render_preview_with(
                            ui,
                            &preview,
                            palette,
                            "line-selection-layout",
                            selection.as_ref(),
                            None,
                            DisplayOptions::default(),
                        );
                    },
                );
                frame.textures_delta.clear();
                output = Some(frame);
            }
            let output = output.unwrap();
            let top = |label: &str| {
                output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        Shape::Text(text) if text.galley.job.text == label => Some(text.pos.y),
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("missing {label} in {theme:?}"))
            };
            let stroke = output.shapes.iter().find_map(|shape| match &shape.shape {
                Shape::Rect(rect)
                    if rect.stroke.width == 1.0 && rect.stroke.color == palette.accent =>
                {
                    Some(rect.rect)
                }
                _ => None,
            });
            (
                top("context"),
                top("removed"),
                top("added"),
                top("tail"),
                stroke,
            )
        };
        let plain = tops(false);
        let picked = tops(true);
        for (label, before, after) in [
            ("context", plain.0, picked.0),
            ("removed", plain.1, picked.1),
            ("added", plain.2, picked.2),
            ("tail", plain.3, picked.3),
        ] {
            assert!(
                (before - after).abs() < 0.1,
                "{label} moved when selected in {theme:?}: {before} -> {after}"
            );
        }
        let stroke = picked.4.expect("selection stroke");
        assert!(
            stroke.top() >= picked.2 - 4.0 && stroke.bottom() <= picked.3 + 0.5,
            "Selection stroke leaves the added row in {theme:?}: {stroke:?} added={} tail={}",
            picked.2,
            picked.3
        );
        assert!(plain.4.is_none(), "Unselected diff draws an accent stroke");
    }
}

#[test]
fn dragging_changed_text_selects_a_fragment_in_both_layouts() {
    use eframe::egui::{
        self, Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, Vec2,
    };

    let preview = crate::models::DiffPreview::new("@@ -1 +1 @@\n-old text\n+new text\n");
    let line = preview
        .lines
        .iter()
        .position(|line| line.text == "new text")
        .unwrap();
    for (side_by_side, theme) in [
        (false, crate::theme::ThemeChoice::Light),
        (true, crate::theme::ThemeChoice::Dark),
    ] {
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        theme.apply(&ctx);
        let rows = BTreeSet::new();
        let mut fragment = None;
        let mut frame = |events| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 400.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let render = if side_by_side {
                        render_side_by_side_with
                    } else {
                        render_preview_with
                    };
                    let clicks = render(
                        ui,
                        &preview,
                        theme.palette(),
                        "drag-fragment",
                        Some(&rows),
                        fragment.as_ref(),
                        DisplayOptions::default(),
                    );
                    assert!(clicks.lines.is_empty());
                    fragment = clicks.fragment;
                },
            );
            output.textures_delta.clear();
            output
        };
        frame(vec![]);
        let output = frame(vec![]);
        let text = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Text(text) if text.galley.job.text == "new text" => Some(text),
                _ => None,
            })
            .unwrap();
        let pos = |index| {
            text.pos
                + text
                    .galley
                    .pos_from_cursor(egui::text::CCursor::new(index))
                    .center()
                    .to_vec2()
        };
        let start = pos(1);
        let end = pos(4);
        let button = |pos, pressed| Event::PointerButton {
            pos,
            pressed,
            button: PointerButton::Primary,
            modifiers: Modifiers::NONE,
        };
        frame(vec![Event::PointerMoved(start)]);
        frame(vec![button(start, true)]);
        frame(vec![Event::PointerMoved(end)]);
        frame(vec![button(end, false)]);
        let fragment = fragment.expect("pointer drag selects changed text");
        assert_eq!(fragment.line, line);
        assert_eq!(fragment.chars, 1..4);
    }
}

#[test]
fn display_options_reduce_row_spacing_and_show_line_endings_in_both_layouts() {
    use eframe::egui::{Context, Pos2, RawInput, Rect, Shape, Vec2};

    let preview = crate::models::DiffPreview::new(
        "@@ -1,3 +1,3 @@\n first\n-old\r\n+new\n last\n\\ No newline at end of file\n",
    );
    for (side_by_side, theme) in [
        (false, crate::theme::ThemeChoice::Light),
        (false, crate::theme::ThemeChoice::Dark),
        (true, crate::theme::ThemeChoice::Light),
        (true, crate::theme::ThemeChoice::Dark),
    ] {
        let render = if side_by_side {
            render_side_by_side_with
        } else {
            render_preview_with
        };
        let frame = |display| {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx);
            theme.apply(&ctx);
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(700.0, 400.0))),
                    ..Default::default()
                },
                |ui| {
                    render(
                        ui,
                        &preview,
                        theme.palette(),
                        "example.txt",
                        None,
                        None,
                        display,
                    );
                },
            );
            output.textures_delta.clear();
            output
        };
        let regular = frame(DisplayOptions::default());
        let compact = frame(DisplayOptions {
            compact: true,
            line_endings: true,
            ..Default::default()
        });
        let top = |output: &eframe::egui::FullOutput, label: &str| {
            output.shapes.iter().find_map(|shape| match &shape.shape {
                Shape::Text(text) if text.galley.text() == label => Some(text.pos.y),
                _ => None,
            })
        };
        let spacing = |output| top(output, "last").unwrap() - top(output, "first").unwrap();
        assert!(spacing(&compact) < spacing(&regular), "{side_by_side:?}");
        let hidden = frame(DisplayOptions {
            compact: true,
            ..Default::default()
        });
        assert_eq!(spacing(&compact), spacing(&hidden));
        assert!(top(&compact, "CRLF").is_none());
        for marker in ["LF", "CR", "No EOL"] {
            assert!(top(&regular, marker).is_none());
            assert!(
                top(&compact, marker).is_some(),
                "{marker} in {side_by_side:?}"
            );
        }
    }
}

#[test]
fn split_diff_routes_selection_to_the_correct_change_section() {
    use super::*;
    use crate::{models::DiffPreview, theme::ThemeChoice};
    use eframe::egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape};

    let patch = concat!(
        "Staged changes (HEAD → index)\n",
        "diff --git a/file b/file\n--- a/file\n+++ b/file\n",
        "@@ -1 +1,2 @@\n-base\n+indexed\n+index addition\n",
        "Working tree changes (index → working tree)\n",
        "diff --git a/file b/file\n--- a/file\n+++ b/file\n",
        "@@ -1,2 +1 @@\n-indexed\n-index addition\n+edited\n",
    );
    for (side_by_side, theme) in [(false, ThemeChoice::Light), (true, ThemeChoice::Dark)] {
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        app.repository_list
            .repositories
            .push(crate::models::Repository {
                name: "test".into(),
                path: "unused-test-root".into(),
            });
        app.repository_list.selected_repository = 0;
        app.workspace.changes = crate::git::parse_status(b"MM file\0").unwrap();
        app.workspace.selection.active = 0;
        app.set_view_current(true);
        app.settings.preferences.diff_side_by_side = side_by_side;
        let preview = DiffPreview::new(patch);
        let row = |text| {
            preview
                .lines
                .iter()
                .position(|line| line.text == text)
                .unwrap()
        };
        let index_row = row("index addition");
        let working_row = row("edited");
        app.show_diff_preview_for_test(preview);
        let render = |app: &mut SannyGitApp, events| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(700.0, 550.0))),
                    events,
                    ..Default::default()
                },
                |ui| show_changes(ui, app, "file", true),
            );
            output.textures_delta.clear();
            output
        };
        render(&mut app, vec![]);
        let output = render(&mut app, vec![]);
        let position = |label| {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    Shape::Text(text) if text.galley.text() == label => {
                        Some(text.pos + text.galley.size() / 2.0)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{label} in {theme:?}"))
        };
        let index = position("index addition");
        let worktree = position("edited");
        assert!(position("Index changes").y < index.y);
        assert!(index.y < position("Working tree changes").y);
        assert!(position("Working tree changes").y < worktree.y);
        let click = |app: &mut SannyGitApp, pos| {
            render(app, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                render(
                    app,
                    vec![Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    }],
                );
            }
        };
        click(&mut app, index);
        assert_eq!(
            app.workspace.diff_line_selection,
            BTreeSet::from([index_row])
        );
        assert!(app.diff_edit_blocker(DiffEdit::Unstage).is_none());
        assert!(app.diff_edit_blocker(DiffEdit::Stage).is_some());
        click(&mut app, worktree);
        assert_eq!(
            app.workspace.diff_line_selection,
            BTreeSet::from([working_row])
        );
        assert!(app.diff_edit_blocker(DiffEdit::Unstage).is_some());
        assert!(app.diff_edit_blocker(DiffEdit::Stage).is_none());
        assert!(app.diff_edit_blocker(DiffEdit::Discard).is_none());

        let text = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Text(text) if text.galley.text() == "edited" => Some(text),
                _ => None,
            })
            .unwrap();
        let cursor = |index| {
            text.pos
                + text
                    .galley
                    .pos_from_cursor(eframe::egui::text::CCursor::new(index))
                    .center()
                    .to_vec2()
        };
        let start = cursor(1);
        let end = cursor(4);
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        render(&mut app, vec![Event::PointerMoved(start)]);
        render(&mut app, vec![button(start, true)]);
        render(&mut app, vec![Event::PointerMoved(end)]);
        render(&mut app, vec![button(end, false)]);
        let fragment = app.workspace.diff_fragment.as_ref().unwrap();
        assert_eq!(fragment.line, working_row);
        assert_eq!(fragment.chars, 1..4);
        assert!(app.workspace.diff_line_selection.is_empty());
        assert!(app.diff_edit_blocker(DiffEdit::Stage).is_none());
    }
}

#[test]
fn external_tool_buttons_render_in_file_header_in_both_themes() {
    use super::*;
    use crate::theme::{install_fonts, ThemeChoice};
    use eframe::egui::{Context, Pos2, RawInput, Rect, Shape};

    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = Context::default();
        install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        app.workspace.selection.active = 0;

        for (diff_command, merge_command, conflicted, expected) in [
            ("", "", true, &[][..]),
            ("diff-tool", "", true, &["External Diff"][..]),
            ("", "merge-tool", true, &["External Merge"][..]),
            (
                "diff-tool",
                "merge-tool",
                true,
                &["External Merge", "External Diff"][..],
            ),
            ("diff-tool", "merge-tool", false, &["External Diff"][..]),
        ] {
            app.settings.preferences.external_diff_tool.command = diff_command.into();
            app.settings.preferences.external_merge_tool.command = merge_command.into();
            let status = if conflicted {
                b"UU src/conflict.rs\0"
            } else {
                b" M src/conflict.rs\0"
            };
            app.workspace.changes = crate::git::parse_status(status).unwrap();

            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(620.0, 120.0))),
                    ..Default::default()
                },
                |ui| show(ui, &mut app),
            );
            output.textures_delta.clear();
            let buttons: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    Shape::Text(text)
                        if matches!(text.galley.text(), "External Diff" | "External Merge") =>
                    {
                        Some(text.galley.text())
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(
                buttons, expected,
                "Theme: {theme:?}, conflicted: {conflicted}"
            );
        }
    }
}

#[test]
fn side_by_side_rows_reach_the_bottom_of_the_viewport() {
    use super::*;
    use crate::{
        models::DiffPreview,
        theme::{install_fonts, ThemeChoice},
    };
    use eframe::egui::{Context, Pos2, RawInput, Rect, Shape};

    let ctx = Context::default();
    install_fonts(&ctx);
    ThemeChoice::Light.apply(&ctx);
    let palette = ThemeChoice::Light.palette();
    let patch = format!(
        "@@ -0,0 +1,40 @@\n{}",
        format!("+{}\n", "long_added_line_".repeat(12)).repeat(40)
    );
    let preview = DiffPreview::new(&patch);
    let viewport_height = 200.0;
    let mut output = None;
    for _ in 0..3 {
        let mut frame = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(
                    Pos2::ZERO,
                    Vec2::new(600.0, viewport_height),
                )),
                ..Default::default()
            },
            |ui| render_side_by_side(ui, &preview, palette, "bottom_reach"),
        );
        frame.textures_delta.clear();
        output = Some(frame);
    }
    let output = output.unwrap();
    let max_bottom = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            Shape::Rect(rect) if rect.fill == palette.added_background => {
                Some(rect.rect.bottom().min(shape.clip_rect.bottom()))
            }
            _ => None,
        })
        .fold(0.0_f32, f32::max);
    assert!(
        max_bottom >= viewport_height - 2.0,
        "Expected side-by-side rows to reach viewport bottom ({viewport_height}), got {max_bottom}"
    );
}
