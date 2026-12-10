use super::controls::{
    dialog_style::{self, DialogResponse, DialogScaffold},
    icons::Icon,
    tooltips::TooltipResponse,
};
use crate::{app::SannyGitApp, i18n};
use eframe::egui;

pub(super) fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let Some(dialog) = app
        .dialogs
        .edit_message
        .as_ref()
        .filter(|dialog| dialog.visible && dialog.viewport == ctx.viewport_id())
    else {
        return;
    };
    let ready = app.edit_message_target_is_current(dialog);
    let Some(dialog) = app.dialogs.edit_message.as_mut() else {
        return;
    };
    let (mut cancel, mut save) = (false, false);
    let prompt = DialogScaffold::new("commit.edit_message", 520.0)
        .header(
            "Edit Commit Message",
            "Saving rewrites this commit and its descendants on the current branch. Rewritten commits lose their signatures.",
            Icon::TextFile,
        )
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.panel, egui::Margin::symmetric(12, 10), |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                let label = ui.label(i18n::tr_args(
                    "Commit message (%{id})",
                    &[("id", &dialog.commit[..7])],
                ));
                let corner_radius = ui.visuals().widgets.inactive.corner_radius;
                let editor = egui::Frame::new()
                    .fill(ui.visuals().text_edit_bg_color())
                    .corner_radius(corner_radius)
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(160.0)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::multiline(&mut dialog.message)
                                        .id_salt("commit.edit_message.input")
                                        .frame(egui::Frame::NONE.inner_margin(
                                            ui.spacing().button_padding,
                                        ))
                                        .desired_width(f32::INFINITY)
                                        .min_size(egui::vec2(0.0, 160.0)),
                                )
                                .labelled_by(label.id)
                            })
                            .inner
                    });
                dialog_style::preserve_multiline_enter(&editor.inner);
                if std::mem::take(&mut dialog.focus) {
                    editor.inner.request_focus();
                }
                let stroke = if editor.inner.has_focus() {
                    ui.visuals().widgets.active.bg_stroke
                } else {
                    ui.style().interact(&editor.inner).bg_stroke
                };
                ui.painter().rect_stroke(
                    editor.response.rect,
                    corner_radius,
                    stroke,
                    egui::StrokeKind::Inside,
                );
                let invalid = crate::git::validate_message(&dialog.message).err();
                dialog_style::button_row(ui, |ui| {
                    save = ui
                        .add_enabled(
                            ready && invalid.is_none() && dialog.message != dialog.original,
                            dialog_style::primary("Save Message", palette),
                        )
                        .help_text(if ready {
                            invalid.as_deref().unwrap_or("Save the edited commit message")
                        } else {
                            "The current branch or HEAD changed. Reopen Edit Message to retry."
                        })
                        .dialog_accept();
                    cancel = ui.add(dialog_style::button("Cancel")).dialog_cancel();
                })
            })
        });
    if cancel || prompt.should_close() {
        app.dialogs.edit_message = None;
    } else if save {
        app.submit_edit_commit_message();
    }
}
