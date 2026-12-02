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

const OUTPUT_HEIGHT: f32 = 220.0;

pub(super) fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let Some(dialog) = app.dialogs.tool_output.clone() else {
        return;
    };
    let palette = app.palette();
    let title = crate::i18n::tr_key(dialog.title_key);
    let description = crate::i18n::tr_key(dialog.description_key);
    let mut dismiss = false;
    let mut copy_output = false;
    let mut cancel_operation = false;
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
                                egui::vec2(ui.available_width(), OUTPUT_HEIGHT),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_min_size(egui::vec2(
                                        ui.available_width(),
                                        OUTPUT_HEIGHT,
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
                            ScrollArea::both()
                                .id_salt("tools.output.scroll")
                                .min_scrolled_height(OUTPUT_HEIGHT)
                                .max_height(OUTPUT_HEIGHT)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    let text = RichText::new(&dialog.output).monospace();
                                    ui.add(Label::new(text).selectable(true));
                                });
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
                        if ui
                            .add_enabled(!dialog.output.is_empty(), dialog_style::button("Copy"))
                            .clicked()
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
        app.dialogs.tool_output = None;
    }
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
    ) -> Option<egui::Rect> {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1100.0, 700.0),
                )),
                events,
                ..Default::default()
            },
            |ui| show(ui.ctx(), app),
        );
        output.textures_delta.clear();
        ctx.memory(|memory| memory.area_rect(egui::Id::unique("tools.output")))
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
            let loading_rect = run_frame(&ctx, &mut app, Vec::new()).unwrap();
            assert!(loading_rect.height() > OUTPUT_HEIGHT);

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
            let finished_rect = run_frame(&ctx, &mut app, Vec::new()).unwrap();
            assert_eq!(loading_rect, finished_rect);

            let _ = run_frame(&ctx, &mut app, escape_events());
            assert!(app.dialogs.tool_output.is_none());
            assert!(!app.modal_dialog_open());
        }
    }
}
