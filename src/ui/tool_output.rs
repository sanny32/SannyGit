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

/// Output well grows with the text and never drops below this height.
const OUTPUT_MIN_HEIGHT: f32 = 48.0;
/// Long command output scrolls instead of growing past this height.
const OUTPUT_MAX_HEIGHT: f32 = 220.0;

fn displayed_output(output: &str) -> (bool, String) {
    if output.trim().is_empty() {
        (true, crate::i18n::tr_key("tools.no_output"))
    } else {
        (false, output.trim_end_matches(['\r', '\n']).to_owned())
    }
}

fn output_area_height(ui: &egui::Ui, text: &str) -> f32 {
    let font_id = egui::TextStyle::Monospace.resolve(ui.style());
    let text_height = ui.fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(text.to_owned(), font_id, egui::Color32::PLACEHOLDER)
            .rect
            .height()
    });
    text_height.clamp(OUTPUT_MIN_HEIGHT, OUTPUT_MAX_HEIGHT)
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
    dialog_style::DialogScaffold::new("tools.output", 540.0)
        .header(&title, &description, Icon::Command)
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.panel, Margin::same(18), |ui| {
                Frame::new()
                    .fill(palette.header)
                    .stroke((1.0, palette.border))
                    .inner_margin(8)
                    .show(ui, |ui| {
                        if dialog.loading {
                            let status = crate::i18n::tr_key(if dialog.cancelling {
                                "tools.status_cancelling"
                            } else {
                                dialog.status_key
                            });
                            ui.allocate_ui_with_layout(
                                egui::vec2(ui.available_width(), OUTPUT_MIN_HEIGHT),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_min_size(egui::vec2(
                                        ui.available_width(),
                                        OUTPUT_MIN_HEIGHT,
                                    ));
                                    ui.horizontal(|ui| {
                                        ui.spinner();
                                        ui.add(
                                            Label::new(RichText::new(status).color(palette.muted))
                                                .selectable(false),
                                        );
                                    });
                                },
                            );
                        } else {
                            let (placeholder, shown) = displayed_output(&dialog.output);
                            let height = output_area_height(ui, &shown);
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
                                    ui.add(Label::new(text).selectable(true));
                                });
                            scroll_id = Some(output.id);
                            scroll_offset = Some(output.state.clamped_offset());
                        }
                    });
            });
            dialog_style::section(ui, palette.header, Margin::symmetric(18, 12), |ui| {
                dialog_style::button_row(ui, |ui| {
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
                            ui.add_enabled(false, dialog_style::button("Copy"));
                        }
                    } else {
                        if ui.add(dialog_style::primary("OK", palette)).dialog_close() {
                            dismiss = true;
                        }
                        if !dialog.output.trim().is_empty()
                            && ui.add(dialog_style::button("Copy")).clicked()
                        {
                            copy_output = true;
                        }
                    }
                });
            });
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

    #[test]
    fn tool_output_dialog_sizes_to_content_and_shows_empty_placeholder() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        ThemeChoice::Light.apply(&ctx);
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);

        let paint = |app: &mut SannyGitApp| {
            let mut settled = (None, Vec::new());
            for _ in 0..3 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1100.0, 700.0),
                        )),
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
        let (empty_rect, empty_shapes) = paint(&mut app);
        let empty_rect = empty_rect.unwrap();
        assert!(visible_text(&empty_shapes, "(no output)"));
        assert!(!visible_text(&empty_shapes, "Copy"));

        app.dialogs.tool_output = Some(ToolOutputDialog::finished(
            "tools.git_version",
            "tools.git_version_desc",
            "git version 2.45.1.windows.1\n".into(),
        ));
        let (short_rect, short_shapes) = paint(&mut app);
        let short_rect = short_rect.unwrap();
        assert_eq!(short_rect.height(), empty_rect.height());
        assert!(visible_text(&short_shapes, "Copy"));

        let medium = (0..8)
            .map(|index| format!("core.setting{index}=value"))
            .collect::<Vec<_>>()
            .join("\n");
        app.dialogs.tool_output = Some(ToolOutputDialog::finished(
            "tools.git_config",
            "tools.git_config_desc",
            medium,
        ));
        let medium_rect = paint(&mut app).0.unwrap();
        assert!(medium_rect.height() > short_rect.height());

        let long_output = (0..60)
            .map(|index| format!("dangling commit {index:040x}"))
            .collect::<Vec<_>>()
            .join("\n");
        app.dialogs.tool_output = Some(ToolOutputDialog::finished(
            "tools.verify_database",
            "tools.verify_database_desc",
            long_output,
        ));
        let long_rect = paint(&mut app).0.unwrap();
        assert!(long_rect.height() > medium_rect.height());
        assert!(
            long_rect.height() - short_rect.height() <= OUTPUT_MAX_HEIGHT - OUTPUT_MIN_HEIGHT + 1.0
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
