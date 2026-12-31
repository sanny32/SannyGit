//! Modal output dialog for diagnostic Tools commands and deferred patch file picker.
use super::controls::{
    dialog_style::{self, DialogResponse},
    icons::{self, Icon},
};
use crate::app::{tools::ToolOutputDialog, SannyGitApp};
use eframe::egui::{self, Align, Frame, Id, Label, Layout, Margin, RichText, ScrollArea};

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

const DIALOG_ID: &str = "tools.output";
/// Output well never drops below this height.
const OUTPUT_MIN_HEIGHT: f32 = 48.0;
/// Smallest size that still fits the header, a short output, and the action row.
const DIALOG_MIN_SIZE: egui::Vec2 = egui::vec2(460.0, 220.0);
/// Upper bound for automatic initial sizing; users may still drag larger.
const DIALOG_MAX_INITIAL_SIZE: egui::Vec2 = egui::vec2(760.0, 460.0);
/// Footer bar: vertical margin 10 + 10 and a 28px action row.
const FOOTER_HEIGHT: f32 = 48.0;
/// Horizontal chrome: section (36) + frame (18) + inline copy icon/gap (34) + scrollbar (18).
const CHROME_HORIZONTAL: f32 = 106.0;
/// Vertical chrome: header (~78) + section/frame margins (54) + footer (48) + scrollbar/pad (16).
const CHROME_VERTICAL: f32 = 196.0;
const MAX_MEASURED_LINES: usize = 200;

fn displayed_output(output: &str) -> (bool, String) {
    if output.trim().is_empty() {
        (true, crate::i18n::tr_key("tools.no_output"))
    } else {
        (false, output.trim_end_matches(['\r', '\n']).to_owned())
    }
}

fn fit_dialog_size(ctx: &egui::Context, dialog: &ToolOutputDialog) -> egui::Vec2 {
    if dialog.loading {
        return DIALOG_MIN_SIZE;
    }
    let (_, shown) = displayed_output(&dialog.output);
    let font_id = egui::TextStyle::Monospace.resolve(&ctx.global_style());
    let (max_line_width, row_height, line_count) = ctx.fonts_mut(|fonts| {
        let mut max_width = 0.0_f32;
        let mut lines = 0usize;
        for line in shown.lines() {
            lines += 1;
            if lines <= MAX_MEASURED_LINES {
                let width = fonts
                    .layout_no_wrap(line.to_owned(), font_id.clone(), egui::Color32::WHITE)
                    .size()
                    .x;
                max_width = max_width.max(width);
            }
        }
        (max_width, fonts.row_height(&font_id), lines.max(1))
    });
    let width =
        (max_line_width + CHROME_HORIZONTAL).clamp(DIALOG_MIN_SIZE.x, DIALOG_MAX_INITIAL_SIZE.x);
    let height = (line_count as f32 * row_height + CHROME_VERTICAL)
        .clamp(DIALOG_MIN_SIZE.y, DIALOG_MAX_INITIAL_SIZE.y);
    egui::vec2(width, height)
}

pub(super) fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let _ = render(ctx, app);
}

fn render(ctx: &egui::Context, app: &mut SannyGitApp) -> Option<egui::Vec2> {
    let dialog = app.dialogs.tool_output.clone()?;
    let palette = app.palette();
    let mut dialog_palette = palette;
    let section_fill = if app.settings.interface_style == crate::theme::InterfaceStyle::Classic {
        // Use the dialog surface directly, without a rounded panel behind the output.
        dialog_palette.header = match app.settings.theme {
            crate::theme::ThemeChoice::Light => palette.panel_alt,
            crate::theme::ThemeChoice::Dark => palette.panel,
        };
        egui::Color32::TRANSPARENT
    } else {
        palette.panel
    };
    let title = crate::i18n::tr_key(dialog.title_key);
    let description = crate::i18n::tr_key(dialog.description_key);

    let session_size_key = Id::unique(DIALOG_ID).with("sized_session");
    let prev_session = ctx.data(|data| data.get_temp::<u64>(session_size_key));
    if prev_session != Some(dialog.session_id) {
        dialog_style::reset_resizable_size(ctx, DIALOG_ID);
        ctx.data_mut(|data| data.insert_temp(session_size_key, dialog.session_id));
    }
    let initial_size = fit_dialog_size(ctx, &dialog);

    let mut dismiss = false;
    let mut copy_output = false;
    let mut cancel_operation = false;
    let mut scroll_offset = None;
    let mut scroll_id = None;
    dialog_style::DialogScaffold::new(DIALOG_ID, initial_size.x)
        .resizable(initial_size, DIALOG_MIN_SIZE)
        .header(&title, &description, Icon::Command)
        .show(ctx, dialog_palette, |ui| {
            // Keep the footer out of the well so the dialog can shrink to the grip size.
            let body_height = (ui.available_height() - FOOTER_HEIGHT).max(OUTPUT_MIN_HEIGHT);
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), body_height),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_min_height(body_height);
                    dialog_style::section(ui, section_fill, Margin::same(18), |ui| {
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
                                        Layout::top_down(Align::Min),
                                        |ui| {
                                            ui.set_min_size(egui::vec2(
                                                ui.available_width(),
                                                height,
                                            ));
                                            ui.horizontal(|ui| {
                                                crate::ui::controls::spinner::show(ui);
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
                                    let mut text = RichText::new(&shown).monospace();
                                    if placeholder {
                                        text = text.color(palette.muted);
                                    }
                                    let btn_size = 26.0_f32;
                                    let row_height =
                                        ui.text_style_height(&egui::TextStyle::Monospace);
                                    let top_align = if placeholder {
                                        0.0
                                    } else {
                                        ((btn_size - row_height) * 0.5).max(0.0)
                                    };
                                    let output = ScrollArea::both()
                                        .id_salt(("tools.output.scroll", dialog.session_id))
                                        .min_scrolled_height(height)
                                        .max_height(height)
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            if top_align > 0.0 {
                                                ui.add_space(top_align);
                                            }
                                            ui.style_mut().wrap_mode =
                                                Some(egui::TextWrapMode::Extend);
                                            ui.add(
                                                Label::new(text)
                                                    .selectable(true)
                                                    .wrap_mode(egui::TextWrapMode::Extend),
                                            );
                                        });
                                    if !placeholder {
                                        let v_scrolling = output.content_size.y
                                            > output.inner_rect.height() + 1.0;
                                        let right_inset = if v_scrolling {
                                            ui.spacing().scroll.bar_width
                                                + ui.spacing().scroll.bar_outer_margin
                                                + 6.0
                                        } else {
                                            0.0
                                        };
                                        let copy_rect = egui::Rect::from_min_size(
                                            egui::pos2(
                                                output.inner_rect.right() - right_inset - btn_size,
                                                output.inner_rect.top(),
                                            ),
                                            egui::vec2(btn_size, btn_size),
                                        );
                                        ui.painter().rect_filled(
                                            copy_rect,
                                            ui.visuals().widgets.inactive.corner_radius,
                                            palette.header,
                                        );
                                        let clicked = ui
                                            .scope_builder(
                                                egui::UiBuilder::new().max_rect(copy_rect),
                                                |ui| {
                                                    icons::button(ui, Icon::Copy, "Copy output")
                                                        .on_hover_cursor(egui::CursorIcon::Default)
                                                        .clicked()
                                                },
                                            )
                                            .inner;
                                        if clicked {
                                            copy_output = true;
                                        }
                                    }
                                    scroll_id = Some(output.id);
                                    scroll_offset = Some(output.state.clamped_offset());
                                }
                            });
                    });
                },
            );
            dialog_style::footer(ui, palette, |ui| {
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
        ctx.data_mut(|data| data.remove::<u64>(session_size_key));
        dialog_style::reset_resizable_size(ctx, DIALOG_ID);
        app.dialogs.tool_output = None;
    }
    scroll_offset
}

#[cfg(test)]
mod tests;
