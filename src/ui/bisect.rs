use super::controls::{
    dialog_style::{self, DialogResponse, DialogScaffold},
    icons::Icon,
    tooltips::TooltipResponse,
};
use crate::{app::SannyGitApp, i18n};
use eframe::egui;

pub(super) fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    if app.dialogs.bisect_start.is_none() {
        return;
    }
    let ready = app.can_bisect_start();
    let Some(dialog) = app.dialogs.bisect_start.as_mut() else {
        return;
    };
    let (mut cancel, mut start) = (false, false);
    let prompt = DialogScaffold::new("bisect.start", 460.0)
        .header(
            "Start Bisect",
            "Binary search commit history to find the commit that introduced a regression.",
            Icon::Branch,
        )
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(14, 12), |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                let bad_label = ui.label(i18n::tr_msg("Bad revision"));
                let bad_input = ui
                    .add(
                        egui::TextEdit::singleline(&mut dialog.bad)
                            .id_salt("bisect.start.bad")
                            .desired_width(f32::INFINITY)
                            .hint_text("HEAD"),
                    )
                    .labelled_by(bad_label.id);
                if std::mem::take(&mut dialog.focus) {
                    bad_input.request_focus();
                }
                let good_label = ui.label(i18n::tr_msg("Good revision (optional)"));
                ui.add(
                    egui::TextEdit::singleline(&mut dialog.good)
                        .id_salt("bisect.start.good")
                        .desired_width(f32::INFINITY)
                        .hint_text(i18n::tr_msg("Commit hash, branch, or tag")),
                )
                .labelled_by(good_label.id);
            });
            dialog_style::footer(ui, palette, |ui| {
                start = ui
                    .add_enabled(ready, dialog_style::primary("Start Bisect", palette))
                    .help_text("Start a Git bisect session")
                    .dialog_accept();
                cancel = ui.add(dialog_style::button("Cancel")).dialog_cancel();
            });
        });
    if cancel || dialog_style::dismissed(&prompt) {
        app.dialogs.bisect_start = None;
    } else if start {
        app.submit_bisect_start();
    }
}

pub(super) fn banner(
    ui: &mut egui::Ui,
    app: &mut SannyGitApp,
    palette: crate::theme::Palette,
    height: f32,
) {
    let Some(bisect) = app.workspace.bisect.clone() else {
        return;
    };
    let banner_palette = crate::theme::Palette {
        header: palette.warning_background,
        panel_radius: 0,
        ..palette
    };
    let step_ready = app.can_bisect_step();
    let summary = app.workspace.bisect_message.clone().unwrap_or_else(|| {
        i18n::tr_args(
            "Bisect in progress (at %{commit})",
            &[("commit", &bisect.current_short)],
        )
    });
    crate::ui::header(ui, height, banner_palette, |ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add_enabled(step_ready, egui::Button::new(i18n::tr_msg("Reset")))
                .help_text(i18n::tr_msg("End bisect and return to the original branch"))
                .clicked()
            {
                app.bisect_reset();
            }
            if ui
                .add_enabled(step_ready, egui::Button::new(i18n::tr_msg("Bad")))
                .help_text(i18n::tr_msg("Mark the current commit as bad"))
                .clicked()
            {
                app.bisect_mark(false);
            }
            if ui
                .add_enabled(step_ready, egui::Button::new(i18n::tr_msg("Good")))
                .help_text(i18n::tr_msg("Mark the current commit as good"))
                .clicked()
            {
                app.bisect_mark(true);
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                super::controls::icons::paint(ui, Icon::Warning, palette.warning, 16.0);
                ui.add(egui::Label::new(summary).truncate());
            });
        });
    });
}

#[cfg(test)]
mod tests;
