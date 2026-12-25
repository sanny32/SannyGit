use super::controls::{
    dialog_style::{self, DialogResponse, DialogScaffold},
    icons::{self, Icon},
    tooltips::TooltipResponse,
};
use crate::{
    app::{ai_assistant::AssistantKind, SannyGitApp},
    i18n,
};
use eframe::egui::{self, Align, Button, Layout};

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
    let rewording = app.ai_assistant.is_running(AssistantKind::Reword);
    let reword_blocker = app.ai_reword_blocker();
    let Some(dialog) = app.dialogs.edit_message.as_mut() else {
        return;
    };
    let (mut cancel, mut save, mut reword, mut cancel_reword) = (false, false, false, false);
    let prompt = DialogScaffold::new("commit.edit_message", 520.0)
        .header(
            "Edit Commit Message",
            "Saving rewrites this commit and its descendants on the current branch. Rewritten commits lose their signatures.",
            Icon::TextFile,
        )
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(14, 12), |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                let label = ui
                    .horizontal(|ui| {
                        let label = ui.label(i18n::tr_args(
                            "Commit message (%{id})",
                            &[("id", &dialog.commit[..7])],
                        ));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if rewording {
                                if ui
                                    .add(Button::new(i18n::tr_msg("Cancel")))
                                    .help_text(i18n::tr_msg("Cancel AI reword"))
                                    .clicked()
                                {
                                    cancel_reword = true;
                                }
                                crate::ui::controls::spinner::show(ui);
                            } else {
                                let button = ui.add_enabled(
                                    reword_blocker.is_none(),
                                    Button::image_and_text(
                                        icons::image(Icon::Sparkles, palette.text, 14.0),
                                        i18n::tr_msg("AI Reword"),
                                    )
                                    .gap(4.0),
                                );
                                let response = if let Some(reason) = reword_blocker {
                                    button.disabled_help_text(i18n::tr_msg(reason))
                                } else {
                                    button.help_text(i18n::tr_msg(
                                        "Rewrite and improve this commit message using AI",
                                    ))
                                };
                                reword = response.clicked();
                            }
                        });
                        label
                    })
                    .inner;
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
            });
            let invalid = crate::git::validate_message(&dialog.message).err();
            dialog_style::footer(ui, palette, |ui| {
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
            });
        });
    if cancel || dialog_style::dismissed(&prompt) {
        if rewording {
            app.cancel_ai_assistant();
        }
        app.dialogs.edit_message = None;
    } else if cancel_reword {
        app.cancel_ai_assistant();
    } else if reword {
        app.start_ai_reword();
    } else if save {
        app.submit_edit_commit_message();
    }
}
