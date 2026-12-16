use super::controls::{
    dialog_style::{self, DialogResponse, DialogScaffold},
    icons::Icon,
};
use crate::{app::SannyGitApp, i18n};
use eframe::egui::{self, Align, Frame, Layout, Margin, ScrollArea, StrokeKind, TextEdit, Vec2};

pub(super) fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let Some(dialog) = app
        .dialogs
        .git_note
        .as_mut()
        .filter(|dialog| dialog.visible && dialog.viewport == ctx.viewport_id())
    else {
        return;
    };
    let (mut cancel, mut save, mut remove) = (false, false, false);
    let prompt = DialogScaffold::new("commit.git_note", 500.0)
        .header(
            "Git Note",
            "Attach or edit a Git note for this commit without rewriting commit history.",
            Icon::TextFile,
        )
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.header, Margin::same(18), |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.label(i18n::tr_args(
                    "Commit (%{id})",
                    &[("id", &dialog.commit[..dialog.commit.len().min(7)])],
                ));
                let editor_width = ui.available_width();
                let editor_height = 140.0;
                let corner_radius = ui.visuals().widgets.inactive.corner_radius;
                ui.set_max_width(editor_width);
                let editor = Frame::new()
                    .fill(ui.visuals().text_edit_bg_color())
                    .corner_radius(corner_radius)
                    .show(ui, |ui| {
                        ui.set_max_width(editor_width);
                        ScrollArea::vertical()
                            .id_salt("commit.git_note.scroll")
                            .max_width(editor_width)
                            .min_scrolled_height(editor_height)
                            .max_height(editor_height)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let response = ui.add(
                                    TextEdit::multiline(&mut dialog.draft)
                                        .id_salt("commit.git_note.draft")
                                        .frame(Frame::NONE.inner_margin(Margin::symmetric(6, 4)))
                                        .desired_rows(1)
                                        .desired_width(ui.available_width())
                                        .min_size(Vec2::new(0.0, editor_height)),
                                );
                                dialog_style::preserve_multiline_enter(&response);
                                if std::mem::take(&mut dialog.focus) {
                                    response.request_focus();
                                }
                                response
                            })
                            .inner
                    });
                let border = if editor.inner.has_focus() {
                    ui.visuals().widgets.hovered.bg_stroke
                } else {
                    ui.style().interact(&editor.inner).bg_stroke
                };
                ui.painter().rect_stroke(
                    editor.response.rect,
                    corner_radius,
                    border,
                    StrokeKind::Inside,
                );
            });
            let trimmed = dialog.draft.trim();
            let can_save = !trimmed.is_empty() && dialog.original_note.as_deref() != Some(trimmed);
            let has_note = dialog.original_note.is_some();
            dialog_style::footer(ui, palette, |ui| {
                save = ui
                    .add_enabled(can_save, dialog_style::primary("Save Note", palette))
                    .dialog_accept();
                cancel = ui.add(dialog_style::button("Cancel")).dialog_cancel();
                if has_note {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        if ui.add(dialog_style::button("Remove Note")).clicked() {
                            remove = true;
                        }
                    });
                }
            });
        });
    if cancel || dialog_style::dismissed(&prompt) {
        app.dialogs.git_note = None;
    } else if remove {
        app.submit_remove_commit_note();
    } else if save {
        app.submit_save_commit_note();
    }
}
