use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use super::*;
use crate::app::tools::ToolOutputDialog;
use crate::theme::ThemeChoice;

fn run_frame(
    ctx: &egui::Context,
    app: &mut SannyGitApp,
    events: Vec<egui::Event>,
) -> (Option<egui::Rect>, Option<egui::Vec2>) {
    let mut scroll_offset = None;
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1100.0, 700.0),
            )),
            events,
            ..Default::default()
        },
        |ui| {
            scroll_offset = render(ui.ctx(), app);
        },
    );
    output.textures_delta.clear();
    let rect = ctx.memory(|memory| memory.area_rect(egui::Id::unique(DIALOG_ID)));
    (rect, scroll_offset)
}

fn escape_events() -> Vec<egui::Event> {
    [true, false]
        .into_iter()
        .map(|pressed| egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        })
        .collect()
}

fn shape_contains_text(shape: &egui::Shape, expected: &str) -> bool {
    match shape {
        egui::Shape::Text(text) => text.galley.job.text == expected,
        egui::Shape::Vec(shapes) => shapes
            .iter()
            .any(|shape| shape_contains_text(shape, expected)),
        _ => false,
    }
}

fn visible_text(shapes: &[egui::epaint::ClippedShape], expected: &str) -> bool {
    shapes
        .iter()
        .any(|shape| shape_contains_text(&shape.shape, expected))
}

fn diagonal_grip_lines(shapes: &[egui::epaint::ClippedShape], corner: egui::Pos2) -> usize {
    fn walk(shape: &egui::Shape, corner: egui::Pos2, count: &mut usize) {
        match shape {
            egui::Shape::LineSegment { points, .. } => {
                let delta = points[1] - points[0];
                let mid = points[0] + delta * 0.5;
                let near = mid.distance(corner) < 24.0;
                let diagonal = (delta.x.abs() - delta.y.abs()).abs() < 1.5 && delta.length() < 20.0;
                if near && diagonal {
                    *count += 1;
                }
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    walk(shape, corner, count);
                }
            }
            _ => {}
        }
    }
    let mut count = 0;
    for shape in shapes {
        walk(&shape.shape, corner, &mut count);
    }
    count
}

fn galley_row_count(shapes: &[egui::epaint::ClippedShape], snippet: &str) -> Option<usize> {
    fn walk(shape: &egui::Shape, snippet: &str) -> Option<usize> {
        match shape {
            egui::Shape::Text(text) if text.galley.job.text.contains(snippet) => {
                Some(text.galley.rows.len())
            }
            egui::Shape::Vec(shapes) => shapes.iter().find_map(|shape| walk(shape, snippet)),
            _ => None,
        }
    }
    shapes.iter().find_map(|shape| walk(&shape.shape, snippet))
}

#[test]
fn tool_output_dialog_handles_loading_cancel_and_finished_transition() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        let cancel = Arc::new(AtomicBool::new(false));
        app.dialogs.tool_output = Some(ToolOutputDialog::loading(
            "tools.verify_database",
            "tools.verify_database_desc",
            "tools.status_verifying_database",
            Some(cancel.clone()),
        ));
        assert!(app.modal_dialog_open());

        for _ in 0..3 {
            let _ = run_frame(&ctx, &mut app, Vec::new());
        }
        let loading_rect = run_frame(&ctx, &mut app, Vec::new()).0.unwrap();
        assert!(loading_rect.width() >= DIALOG_MIN_SIZE.x - 1.0);
        assert!(loading_rect.height() >= DIALOG_MIN_SIZE.y - 1.0);

        let _ = run_frame(&ctx, &mut app, escape_events());
        assert!(cancel.load(Ordering::Relaxed));
        assert!(app
            .dialogs
            .tool_output
            .as_ref()
            .is_some_and(|dialog| dialog.cancelling));

        app.dialogs.tool_output = Some(ToolOutputDialog::finished(
            "tools.verify_database",
            "tools.verify_database_desc",
            "Database verification passed with no issues.".into(),
        ));
        for _ in 0..3 {
            let _ = run_frame(&ctx, &mut app, Vec::new());
        }
        let finished_rect = run_frame(&ctx, &mut app, Vec::new()).0.unwrap();
        assert!(finished_rect.width() >= DIALOG_MIN_SIZE.x - 1.0);
        assert!(finished_rect.height() >= DIALOG_MIN_SIZE.y - 1.0);

        let _ = run_frame(&ctx, &mut app, escape_events());
        assert!(app.dialogs.tool_output.is_none());
        assert!(!app.modal_dialog_open());
    }
}

#[test]
fn tool_output_dialog_fits_output_moves_copy_inline_and_stays_resizable() {
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    ThemeChoice::Light.apply(&ctx);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);

    let paint = |app: &mut SannyGitApp, events: Vec<egui::Event>| {
        let mut settled = (None, Vec::new());
        for _ in 0..3 {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1100.0, 700.0),
                    )),
                    events: events.clone(),
                    ..Default::default()
                },
                |ui| {
                    let _ = render(ui.ctx(), app);
                },
            );
            let shapes = std::mem::take(&mut output.shapes);
            output.textures_delta.clear();
            let rect = ctx.memory(|memory| memory.area_rect(egui::Id::unique(DIALOG_ID)));
            settled = (rect, shapes);
        }
        settled
    };

    app.dialogs.tool_output = Some(ToolOutputDialog::finished(
        "tools.git_version",
        "tools.git_version_desc",
        " \n".into(),
    ));
    let (empty_rect, empty_shapes) = paint(&mut app, Vec::new());
    let empty_rect = empty_rect.unwrap();
    assert!(empty_rect.width() >= DIALOG_MIN_SIZE.x - 1.0);
    assert!(empty_rect.height() >= DIALOG_MIN_SIZE.y - 1.0);
    assert!(visible_text(&empty_shapes, "(no output)"));
    assert!(!visible_text(&empty_shapes, "Copy"));

    app.dialogs.tool_output = Some(ToolOutputDialog::finished(
        "tools.git_version",
        "tools.git_version_desc",
        "git version 2.45.1.windows.1\n".into(),
    ));
    let (short_rect, short_shapes) = paint(&mut app, Vec::new());
    let short_rect = short_rect.unwrap();
    assert!(short_rect.width() >= DIALOG_MIN_SIZE.x - 1.0);
    assert!(short_rect.height() >= DIALOG_MIN_SIZE.y - 1.0);
    assert!(
        short_rect.width() < DIALOG_MAX_INITIAL_SIZE.x,
        "short output should not open at full max width: {short_rect:?}"
    );
    assert!(
        !visible_text(&short_shapes, "Copy"),
        "Copy text button must not appear in the footer"
    );

    let long_line = format!("http.sslcainfo={}", "C:/Program Files/Git/".repeat(8));
    let long_output = (0..25)
        .map(|i| format!("{long_line}.{i}"))
        .collect::<Vec<_>>()
        .join("\n");
    app.dialogs.tool_output = Some(ToolOutputDialog::finished(
        "tools.git_config",
        "tools.git_config_desc",
        long_output,
    ));
    let (config_rect, config_shapes) = paint(&mut app, Vec::new());
    let config_rect = config_rect.unwrap();
    assert!(
        config_rect.width() > short_rect.width(),
        "longer output should open wider: short={short_rect:?}, config={config_rect:?}"
    );
    assert!(
        config_rect.height() > short_rect.height(),
        "multi-line output should open taller: short={short_rect:?}, config={config_rect:?}"
    );
    assert_eq!(galley_row_count(&config_shapes, &long_line), Some(25));
    assert_eq!(
        diagonal_grip_lines(&config_shapes, config_rect.right_bottom()),
        0,
        "the resize corner must not paint a grip"
    );

    let mut time = 0.0_f64;
    let mut step = |time: &mut f64, events: Vec<egui::Event>| {
        *time += 0.1;
        let mut output = ctx.run_ui(
            egui::RawInput {
                time: Some(*time),
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1100.0, 700.0),
                )),
                events,
                ..Default::default()
            },
            |ui| {
                let _ = render(ui.ctx(), &mut app);
            },
        );
        output.textures_delta.clear();
        ctx.memory(|memory| memory.area_rect(egui::Id::unique(DIALOG_ID)))
            .unwrap()
    };
    let grip = config_rect.right_bottom() - egui::vec2(6.0, 6.0);
    let pulled = grip + egui::vec2(80.0, 50.0);
    let _ = step(&mut time, vec![egui::Event::PointerMoved(grip)]);
    let _ = step(
        &mut time,
        vec![egui::Event::PointerButton {
            pos: grip,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    let mut grown = config_rect;
    for _ in 0..4 {
        grown = step(&mut time, vec![egui::Event::PointerMoved(pulled)]);
    }
    assert!(
        grown.width() > config_rect.width() + 40.0,
        "expected a wider dialog, got {} -> {}",
        config_rect.width(),
        grown.width()
    );
    assert!(
        grown.height() > config_rect.height() + 20.0,
        "expected a taller dialog, got {} -> {}",
        config_rect.height(),
        grown.height()
    );
}

#[test]
fn tool_output_dialog_resets_scroll_to_zero_when_reopened() {
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    ThemeChoice::Light.apply(&ctx);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let long_output = (0..60)
        .map(|index| format!("dangling commit {index:040x}"))
        .collect::<Vec<_>>()
        .join("\n");

    app.dialogs.tool_output = Some(ToolOutputDialog::finished(
        "tools.verify_database",
        "tools.verify_database_desc",
        long_output.clone(),
    ));
    let mut time = 0.0_f64;
    let step =
        |ctx: &egui::Context, app: &mut SannyGitApp, time: &mut f64, events: Vec<egui::Event>| {
            *time += 0.1;
            let mut scroll_offset = None;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    time: Some(*time),
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1100.0, 700.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    scroll_offset = render(ui.ctx(), app);
                },
            );
            output.textures_delta.clear();
            let rect = ctx.memory(|memory| memory.area_rect(egui::Id::unique(DIALOG_ID)));
            (rect, scroll_offset)
        };

    let (rect, initial_offset) = step(&ctx, &mut app, &mut time, Vec::new());
    let rect = rect.unwrap();
    assert_eq!(initial_offset, Some(egui::Vec2::ZERO));

    let _ = step(
        &ctx,
        &mut app,
        &mut time,
        vec![
            egui::Event::PointerMoved(rect.center()),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -180.0),
                phase: egui::TouchPhase::Move,
                modifiers: egui::Modifiers::NONE,
                source: egui::MouseWheelSource::Wheel,
            },
        ],
    );
    let mut scrolled = egui::Vec2::ZERO;
    for _ in 0..10 {
        if let (_, Some(offset)) = step(&ctx, &mut app, &mut time, Vec::new()) {
            scrolled = offset;
        }
    }
    assert!(
        scrolled.y > 0.0,
        "expected scroll offset > 0, got {scrolled:?}"
    );

    let _ = step(&ctx, &mut app, &mut time, escape_events());
    assert!(app.dialogs.tool_output.is_none());

    app.dialogs.tool_output = Some(ToolOutputDialog::finished(
        "tools.verify_database",
        "tools.verify_database_desc",
        long_output,
    ));
    let (_, reset_first) = step(&ctx, &mut app, &mut time, Vec::new());
    let (_, reset_next) = step(&ctx, &mut app, &mut time, Vec::new());
    assert_eq!(reset_first, Some(egui::Vec2::ZERO));
    assert_eq!(reset_next, Some(egui::Vec2::ZERO));
}
