use eframe::egui::{self, Label, Margin};

use super::controls::{dialog_style, singleline, tooltips::TooltipResponse};
use crate::{app::SannyGitApp, i18n::tr_key};

#[derive(Clone, Copy)]
enum Choice {
    Save,
    Remove,
    Remotes,
    Close,
}

pub(super) fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let can_edit_remotes = app.menu_action_enabled(crate::menu::MenuAction::ManageRemotes);
    let Some(form) = app.dialogs.review.as_mut() else {
        return;
    };
    let response =
        dialog_style::DialogScaffold::new("review.configure", 490.0).show(ctx, palette, |ui| {
            dialog_style::header(ui, palette, "review.title", "review.description");
            let mut choice = None;
            dialog_style::section(
                ui,
                palette.header,
                Margin {
                    left: 18,
                    right: 18,
                    top: 12,
                    bottom: 8,
                },
                |ui| {
                    egui::Sides::new().height(28.0).shrink_left().show(
                        ui,
                        |ui| {
                            if let Some(target) = &form.target {
                                let url = target.web_url();
                                ui.add(Label::new(&url).truncate()).help_text(&url);
                            }
                        },
                        |ui| {
                            if ui
                                .add_enabled(
                                    can_edit_remotes,
                                    dialog_style::button("review.manage_remotes"),
                                )
                                .clicked()
                            {
                                choice = Some(Choice::Remotes);
                            }
                        },
                    );
                    if form.target.is_some() {
                        ui.label(tr_key(if form.has_token {
                            "review.token_saved"
                        } else {
                            "review.token_optional"
                        }));
                        ui.add(
                            singleline(&mut form.token)
                                .id(egui::Id::unique("review.token"))
                                .password(true)
                                .hint_text(tr_key("review.token"))
                                .desired_width(f32::INFINITY),
                        );
                        ui.add(Label::new(tr_key("review.token_permissions")).wrap());
                    } else {
                        ui.label(tr_key("review.unsupported"));
                    }
                },
            );
            dialog_style::section(ui, palette.header, Margin::symmetric(18, 10), |ui| {
                dialog_style::button_row(ui, |ui| {
                    if form.target.is_some()
                        && ui
                            .add_enabled(
                                !form.token.trim().is_empty(),
                                dialog_style::primary("review.save_token", palette),
                            )
                            .clicked()
                    {
                        choice = Some(Choice::Save);
                    }
                    if ui.add(dialog_style::button("Close")).clicked() {
                        choice = Some(Choice::Close);
                    }
                    if form.has_token
                        && ui
                            .add(dialog_style::button("review.remove_token"))
                            .clicked()
                    {
                        choice = Some(Choice::Remove);
                    }
                });
            });
            choice
        });
    let choice = response
        .inner
        .or_else(|| response.should_close().then_some(Choice::Close));
    match choice {
        Some(Choice::Save) => app.save_review_token(false),
        Some(Choice::Remove) => app.save_review_token(true),
        Some(Choice::Remotes) => {
            app.dialogs.review = None;
            app.handle_menu_action(crate::menu::MenuAction::ManageRemotes, ctx);
        }
        Some(Choice::Close) => app.dialogs.review = None,
        None => {}
    }
}

#[cfg(test)]
mod tests;
