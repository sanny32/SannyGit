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
        .edit_author
        .as_ref()
        .filter(|dialog| dialog.visible && dialog.viewport == ctx.viewport_id())
    else {
        return;
    };
    let ready = app.edit_author_target_is_current(dialog);
    let Some(dialog) = app.dialogs.edit_author.as_mut() else {
        return;
    };
    let (mut cancel, mut save) = (false, false);
    let prompt = DialogScaffold::new("commit.edit_author", 480.0)
        .header(
            "Edit Commit Author",
            "Saving rewrites this commit and its descendants on the current branch. Rewritten commits lose their signatures.",
            Icon::Branch,
        )
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.panel, egui::Margin::symmetric(12, 10), |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.label(i18n::tr_args(
                    "Commit (%{id})",
                    &[("id", &dialog.commit[..dialog.commit.len().min(7)])],
                ));
                let name_label = ui.label(i18n::tr_msg("Author name"));
                let name_input = ui
                    .add(
                        egui::TextEdit::singleline(&mut dialog.name)
                            .id_salt("commit.edit_author.name")
                            .desired_width(f32::INFINITY),
                    )
                    .labelled_by(name_label.id);
                if std::mem::take(&mut dialog.focus) {
                    name_input.request_focus();
                }
                let email_label = ui.label(i18n::tr_msg("Author email"));
                ui.add(
                    egui::TextEdit::singleline(&mut dialog.email)
                        .id_salt("commit.edit_author.email")
                        .desired_width(f32::INFINITY),
                )
                .labelled_by(email_label.id);

                let invalid =
                    crate::git::edit_author::validate_author(&dialog.name, &dialog.email).err();
                let changed = dialog.name.trim() != dialog.original_name
                    || dialog.email.trim() != dialog.original_email;
                dialog_style::button_row(ui, |ui| {
                    save = ui
                        .add_enabled(
                            ready && invalid.is_none() && changed,
                            dialog_style::primary("Save Author", palette),
                        )
                        .help_text(if ready {
                            invalid
                                .as_deref()
                                .unwrap_or("Save the updated commit author")
                        } else {
                            "The current branch or HEAD changed. Reopen Edit Author to retry."
                        })
                        .dialog_accept();
                    cancel = ui.add(dialog_style::button("Cancel")).dialog_cancel();
                });
            });
        });
    if cancel || prompt.should_close() {
        app.dialogs.edit_author = None;
    } else if save {
        app.submit_edit_commit_author();
    }
}
