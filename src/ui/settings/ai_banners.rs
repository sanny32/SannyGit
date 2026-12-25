use crate::{
    app::SannyGitApp,
    theme::Palette,
    ui::controls::{
        dialog_style,
        icons::{self, Icon},
    },
};
use eframe::egui::{Frame, Margin, RichText, Ui};

pub(super) fn ai_sign_in_banner(ui: &mut Ui, palette: Palette, instructions: &str) {
    Frame::new()
        .fill(palette.selection.gamma_multiply(0.4))
        .corner_radius(6)
        .inner_margin(Margin::symmetric(6, 6))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_top(|ui| {
                icons::paint(ui, Icon::Info, palette.accent, 17.0);
                ui.label(RichText::new(instructions).color(palette.muted));
            });
        });
}

pub(super) fn copilot_device_banner(ui: &mut Ui, app: &mut SannyGitApp, palette: Palette) {
    let prompt = app.settings.settings_window.copilot_device_prompt.clone();
    let copied = app.settings.settings_window.copilot_code_copied;
    let mut copy_clicked = false;
    let mut cancel_clicked = false;
    Frame::new()
        .fill(palette.selection.gamma_multiply(0.4))
        .corner_radius(6)
        .inner_margin(Margin::symmetric(8, 8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if let Some(prompt) = prompt {
                ui.horizontal_top(|ui| {
                    icons::paint(ui, Icon::Info, palette.accent, 17.0);
                    ui.label(
                        RichText::new(crate::i18n::tr_msg(
                            "Enter this code on GitHub to finish signing in:",
                        ))
                        .color(palette.muted),
                    );
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    Frame::new()
                        .fill(palette.panel_alt)
                        .stroke((1.0, palette.border))
                        .corner_radius(4)
                        .inner_margin(Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(&prompt.user_code)
                                    .monospace()
                                    .strong()
                                    .color(palette.text),
                            );
                        });
                    let copy_label =
                        crate::i18n::tr_msg(if copied { "Copied" } else { "Copy code" });
                    if ui.add(dialog_style::button(&copy_label)).clicked() {
                        ui.ctx().copy_text(prompt.user_code.clone());
                        copy_clicked = true;
                    }
                    if ui
                        .add(dialog_style::button(&crate::i18n::tr_msg("Open GitHub")))
                        .clicked()
                    {
                        let _ = webbrowser::open(&prompt.verification_uri);
                    }
                    if ui
                        .add(dialog_style::button(&crate::i18n::tr_msg("Cancel")))
                        .clicked()
                    {
                        cancel_clicked = true;
                    }
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    icons::paint(ui, Icon::Info, palette.accent, 17.0);
                    ui.label(
                        RichText::new(crate::i18n::tr_msg(
                            "Requesting a sign-in code from GitHub…",
                        ))
                        .color(palette.muted),
                    );
                    if ui
                        .add(dialog_style::button(&crate::i18n::tr_msg("Cancel")))
                        .clicked()
                    {
                        cancel_clicked = true;
                    }
                });
            }
        });
    if copy_clicked {
        app.settings.settings_window.copilot_code_copied = true;
    }
    if cancel_clicked {
        app.cancel_copilot_sign_in();
    }
}
