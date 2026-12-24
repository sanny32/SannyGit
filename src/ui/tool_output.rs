//! Modal output dialog for diagnostic Tools commands and deferred patch file picker.
use super::controls::{
    dialog_style::{self, DialogResponse},
    icons::Icon,
};
use crate::app::SannyGitApp;
use eframe::egui::{self, Frame, Label, Margin, RichText, ScrollArea};

pub(super) fn pick_pending_apply_patch(ctx: &egui::Context, app: &mut SannyGitApp) {
    let Some(pending) = &mut app.dialogs.pending_apply_patch else {
        return;
    };
    if !pending.menu_painted_closed {
        pending.menu_painted_closed = true;
        ctx.request_repaint();
        return;
    }
    let Some(_) = app.dialogs.pending_apply_patch.take() else {
        return;
    };
    egui::Popup::close_all(ctx);
    let mut picker = rfd::FileDialog::new()
        .set_title(crate::i18n::tr_key("tools.select_patch_file"))
        .add_filter(crate::i18n::tr_key("tools.patch_files"), &["patch", "diff"]);
    if let Some(repo) = app
        .repository_list
        .repositories
        .get(app.repository_list.selected_repository)
    {
        let root = std::path::PathBuf::from(&repo.path);
        if root.is_dir() {
            picker = picker.set_directory(root);
        }
    }
    if let Some(parent) = eframe::viewport_winit_window(ctx, ctx.viewport_id())
        .or_else(|| eframe::viewport_winit_window(ctx, egui::ViewportId::ROOT))
    {
        picker = picker.set_parent(&*parent);
    }
    if let Some(path) = picker.pick_file() {
        app.apply_patch_file(path);
    }
}

/// Output well never drops below this height.
const OUTPUT_MIN_HEIGHT: f32 = 48.0;
/// Initial outer size of the tool output dialog.
const DIALOG_DEFAULT_SIZE: egui::Vec2 = egui::vec2(760.0, 400.0);
/// Smallest size that still fits the header, a few lines, and the action row.
const DIALOG_MIN_SIZE: egui::Vec2 = egui::vec2(420.0, 240.0);
/// Footer bar: vertical margin 10 + 10 and a 28px action row.
const FOOTER_HEIGHT: f32 = 48.0;

fn displayed_output(output: &str) -> (bool, String) {
    if output.trim().is_empty() {
        (true, crate::i18n::tr_key("tools.no_output"))
    } else {
        (false, output.trim_end_matches(['\r', '\n']).to_owned())
    }
}

pub(super) fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let _ = render(ctx, app);
}

fn render(ctx: &egui::Context, app: &mut SannyGitApp) -> Option<egui::Vec2> {
    let dialog = app.dialogs.tool_output.clone()?;
    let palette = app.palette();
    let title = crate::i18n::tr_key(dialog.title_key);
    let description = crate::i18n::tr_key(dialog.description_key);
    let mut dismiss = false;
    let mut copy_output = false;
    let mut cancel_operation = false;
    let mut scroll_offset = None;
    let mut scroll_id = None;
    dialog_style::DialogScaffold::new("tools.output", DIALOG_DEFAULT_SIZE.x)
        .resizable(DIALOG_DEFAULT_SIZE, DIALOG_MIN_SIZE)
        .header(&title, &description, Icon::Command)
        .show(ctx, palette, |ui| {
            // Keep the footer out of the well so the dialog can shrink to the grip size.
            let body_height = (ui.available_height() - FOOTER_HEIGHT).max(OUTPUT_MIN_HEIGHT);
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), body_height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_min_height(body_height);
                    dialog_style::section(ui, palette.panel, Margin::same(18), |ui| {
                        Frame::new()
                            .fill(palette.header)
                            .stroke((1.0, palette.border))
                            .inner_margin(8)
                            .show(ui, |ui| {
                                let height = ui.available_height().max(OUTPUT_MIN_HEIGHT);
                                ui.set_min_height(height);
                                if dialog.loading {
                                    let status = crate::i18n::tr_key(if dialog.cancelling {
                                        "tools.status_cancelling"
                                    } else {
                                        dialog.status_key
                                    });
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(ui.available_width(), height),
                                        egui::Layout::top_down(egui::Align::Min),
                                        |ui| {
                                            ui.set_min_size(egui::vec2(
                                                ui.available_width(),
                                                height,
                                            ));
                                            ui.horizontal(|ui| {
                                                ui.spinner();
                                                ui.add(
                                                    Label::new(
                                                        RichText::new(status).color(palette.muted),
                                                    )
                                                    .selectable(false),
                                                );
                                            });
                                        },
                                    );
                                } else {
                                    let (placeholder, shown) = displayed_output(&dialog.output);
                                    let mut text = RichText::new(shown).monospace();
                                    if placeholder {
                                        text = text.color(palette.muted);
                                    }
                                    let output = ScrollArea::both()
                                        .id_salt(("tools.output.scroll", dialog.session_id))
                                        .min_scrolled_height(height)
                                        .max_height(height)
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            ui.style_mut().wrap_mode =
                                                Some(egui::TextWrapMode::Extend);
                                            ui.add(
                                                Label::new(text)
                                                    .selectable(true)
                                                    .wrap_mode(egui::TextWrapMode::Extend),
                                            );
                                        });
                                    scroll_id = Some(output.id);
                                    scroll_offset = Some(output.state.clamped_offset());
                                }
                            });
                    });
                },
            );
            dialog_style::footer_with_left(
                ui,
                palette,
                |ui| {
                    if dialog.loading {
                        if dialog.cancel.is_none() {
                            ui.add_enabled(false, dialog_style::button("Copy"));
                        }
                    } else if !dialog.output.trim().is_empty()
                        && ui.add(dialog_style::button("Copy")).clicked()
                    {
                        copy_output = true;
                    }
                },
                |ui| {
                    if dialog.loading {
                        if dialog.cancel.is_some() {
                            if ui
                                .add_enabled(!dialog.cancelling, dialog_style::button("Cancel"))
                                .dialog_cancel()
                            {
                                cancel_operation = true;
                            }
                        } else {
                            ui.add_enabled(false, dialog_style::primary("OK", palette));
                        }
                    } else if ui.add(dialog_style::primary("OK", palette)).dialog_close() {
                        dismiss = true;
                    }
                },
            );
        });
    if cancel_operation {
        if let Some(cancel) = dialog.cancel.as_ref() {
            crate::git::signal_cancel(cancel);
        }
        if let Some(current) = &mut app.dialogs.tool_output {
            current.cancelling = true;
        }
        app.workspace.status = "Cancelling operation…".into();
    }
    if copy_output {
        ctx.copy_text(dialog.output);
    }
    if dismiss {
        if let Some(id) = scroll_id {
            ctx.data_mut(|data| data.remove::<egui::scroll_area::State>(id));
        }
        app.dialogs.tool_output = None;
    }
    scroll_offset
}

#[cfg(test)]
mod tests {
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
        let rect = ctx.memory(|memory| memory.area_rect(egui::Id::unique("tools.output")));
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

    #[test]
    fn tool_output_dialog_keeps_geometry_between_loading_and_finished_and_handles_cancel() {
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
            assert!(loading_rect.height() > OUTPUT_MIN_HEIGHT);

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
            assert_eq!(loading_rect, finished_rect);

            let _ = run_frame(&ctx, &mut app, escape_events());
            assert!(app.dialogs.tool_output.is_none());
            assert!(!app.modal_dialog_open());
        }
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
                    let diagonal =
                        (delta.x.abs() - delta.y.abs()).abs() < 1.5 && delta.length() < 20.0;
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
    fn tool_output_dialog_keeps_a_resizable_size_and_does_not_wrap_lines() {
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
                let rect = ctx.memory(|memory| memory.area_rect(egui::Id::unique("tools.output")));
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
        assert!(visible_text(&empty_shapes, "(no output)"));
        assert!(!visible_text(&empty_shapes, "Copy"));

        app.dialogs.tool_output = Some(ToolOutputDialog::finished(
            "tools.git_version",
            "tools.git_version_desc",
            "git version 2.45.1.windows.1\n".into(),
        ));
        let (short_rect, short_shapes) = paint(&mut app, Vec::new());
        let short_rect = short_rect.unwrap();
        assert_eq!(short_rect.size(), empty_rect.size());
        assert!(visible_text(&short_shapes, "Copy"));

        let long_line = format!("http.sslcainfo={}", "C:/Program Files/Git/".repeat(8));
        app.dialogs.tool_output = Some(ToolOutputDialog::finished(
            "tools.git_config",
            "tools.git_config_desc",
            long_line.clone(),
        ));
        let (config_rect, config_shapes) = paint(&mut app, Vec::new());
        let config_rect = config_rect.unwrap();
        assert_eq!(config_rect.size(), short_rect.size());
        assert_eq!(galley_row_count(&config_shapes, &long_line), Some(1));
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
            ctx.memory(|memory| memory.area_rect(egui::Id::unique("tools.output")))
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
        let step = |ctx: &egui::Context,
                    app: &mut SannyGitApp,
                    time: &mut f64,
                    events: Vec<egui::Event>| {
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
            let rect = ctx.memory(|memory| memory.area_rect(egui::Id::unique("tools.output")));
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
}
