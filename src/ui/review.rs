use eframe::egui::{self, Label, Margin};

use super::controls::{dialog_style, singleline, tooltips::TooltipResponse};
use crate::{
    app::{review::ReviewDialogHost, SannyGitApp},
    i18n::tr_key,
    review::TokenSource,
};

const SAVED_TOKEN_MASK_LEN: usize = 16;

#[derive(Clone, Copy)]
enum Choice {
    Save,
    Remove,
    Remotes,
    Close,
}

/// Grey the Pull Requests window, then paint Configure on that viewport.
pub(super) fn show_over_board(
    ui: &mut egui::Ui,
    app: &mut SannyGitApp,
    contents: impl FnOnce(&mut egui::Ui, &mut SannyGitApp),
) {
    let board_focused = app
        .dialogs
        .review_board
        .as_ref()
        .is_some_and(|board| board.focused);
    if app
        .dialogs
        .review
        .as_ref()
        .is_some_and(|form| form.host == ReviewDialogHost::ReviewBoard)
        || (board_focused && app.has_error_dialog())
    {
        ui.disable();
    }
    contents(ui, app);
    show(ui.ctx(), app);
}

pub(super) fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let Some(host) = app.dialogs.review.as_ref().map(|form| form.host) else {
        return;
    };
    let shown_here = match host {
        ReviewDialogHost::Main => ctx.viewport_id() == egui::ViewportId::ROOT,
        ReviewDialogHost::ReviewBoard => ctx.viewport_id() != egui::ViewportId::ROOT,
    };
    if !shown_here {
        return;
    }
    let palette = app.palette();
    let can_edit_remotes = app.menu_action_enabled(crate::menu::MenuAction::ManageRemotes);
    let Some(form) = app.dialogs.review.as_mut() else {
        return;
    };
    let response =
        dialog_style::DialogScaffold::new("review.configure", 490.0).show(ctx, palette, |ui| {
            dialog_style::header(ui, palette, "review.title", "review.description");
            let mut choice = None;
            dialog_style::section(ui, palette.header, Margin::symmetric(18, 12), |ui| {
                egui::Sides::new().height(28.0).shrink_left().show(
                    ui,
                    |ui| {
                        if let Some(target) = &form.target {
                            let url = target.web_url();
                            ui.add(Label::new(&url).truncate()).help_text(&url);
                        } else {
                            ui.add(Label::new(tr_key("review.unsupported")).wrap());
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
                    ui.add(
                        Label::new(tr_key(match form.token_source {
                            TokenSource::Repository => "review.token_saved",
                            TokenSource::HostingProvider => "review.token_from_provider",
                            TokenSource::None => "review.token_optional",
                        }))
                        .wrap(),
                    );
                    let hint = if form.token_source == TokenSource::Repository {
                        saved_token_mask()
                    } else {
                        tr_key("review.token")
                    };
                    ui.add(
                        singleline(&mut form.token)
                            .id(egui::Id::unique("review.token"))
                            .password(true)
                            .hint_text(hint)
                            .desired_width(f32::INFINITY),
                    );
                    ui.add(Label::new(tr_key("review.token_permissions")).wrap());
                }
            });
            let mut remove_clicked = false;
            dialog_style::footer_with_left(
                ui,
                palette,
                |ui| {
                    if form.token_source == TokenSource::Repository
                        && ui
                            .add(dialog_style::button("review.remove_token"))
                            .clicked()
                    {
                        remove_clicked = true;
                    }
                },
                |ui| {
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
                },
            );
            if remove_clicked {
                choice = Some(Choice::Remove);
            }
            choice
        });
    let choice = response
        .inner
        .or_else(|| dialog_style::dismissed(&response).then_some(Choice::Close));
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

fn saved_token_mask() -> String {
    egui::epaint::text::PASSWORD_REPLACEMENT_CHAR
        .to_string()
        .repeat(SAVED_TOKEN_MASK_LEN)
}

#[cfg(test)]
mod tests;
