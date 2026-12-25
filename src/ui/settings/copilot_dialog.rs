use crate::{
    app::{AiConnectionStatus, SannyGitApp},
    theme::Palette,
    ui::controls::{
        dialog_style::{self, DialogResponse},
        icons::{self, Icon},
        spinner::Spinner,
    },
};
use eframe::egui::{self, CursorIcon, Frame, Label, Margin, RichText, Sense, Stroke, Ui};

const DIALOG_WIDTH: f32 = 420.0;
const CODE_FONT_SIZE: f32 = 22.0;

#[derive(Clone, Copy)]
enum DialogAction {
    Copy,
    CopyAndOpen,
    Cancel,
}

pub(super) fn is_open(app: &SannyGitApp) -> bool {
    matches!(
        app.settings.settings_window.copilot_status,
        AiConnectionStatus::ChangingSession { sign_in: true }
    ) && !app.settings.settings_window.copilot_sign_in_canceling
}

pub(super) fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    if !is_open(app) {
        return;
    }
    app.poll_copilot_device_prompt();

    let palette = app.palette();
    let has_error = app.has_error_dialog();
    let prompt = app.settings.settings_window.copilot_device_prompt.clone();
    let copied = app.settings.settings_window.copilot_code_copied;
    let has_prompt = prompt.is_some();

    let description = if has_prompt {
        "Enter this one-time code on GitHub."
    } else {
        "Requesting a sign-in code from GitHub…"
    };

    let response = dialog_style::DialogScaffold::new("preferences.copilot.sign_in", DIALOG_WIDTH)
        .header("Sign in to GitHub Copilot", description, Icon::GitHub)
        .show(ctx, palette, |ui| {
            if has_error {
                ui.disable();
            }
            let mut action = None;
            dialog_style::section(ui, palette.header, Margin::symmetric(18, 16), |ui| {
                if let Some(prompt) = prompt.as_ref() {
                    action = device_code_body(ui, palette, prompt, copied);
                } else {
                    requesting_body(ui, palette);
                }
            });
            dialog_style::footer_with_left(
                ui,
                palette,
                |ui| {
                    if has_prompt {
                        ui.add(Spinner::new().size(14.0).color(palette.accent));
                        ui.label(
                            RichText::new(crate::i18n::tr_msg("Waiting for GitHub…"))
                                .small()
                                .color(palette.muted),
                        );
                    }
                },
                |ui| {
                    if ui.add(dialog_style::button("Cancel")).dialog_cancel() {
                        action = Some(DialogAction::Cancel);
                    }
                },
            );
            action
        });

    let action = response.inner.or_else(|| {
        (!has_error && dialog_style::dismissed(&response)).then_some(DialogAction::Cancel)
    });

    match action {
        Some(DialogAction::Copy) => {
            if let Some(prompt) = prompt {
                ctx.copy_text(prompt.user_code);
                app.settings.settings_window.copilot_code_copied = true;
            }
        }
        Some(DialogAction::CopyAndOpen) => {
            if let Some(prompt) = prompt {
                ctx.copy_text(prompt.user_code);
                app.settings.settings_window.copilot_code_copied = true;
                let _ = webbrowser::open(&prompt.verification_uri);
            }
        }
        Some(DialogAction::Cancel) => {
            app.cancel_copilot_sign_in();
        }
        None => {}
    }
}

fn requesting_body(ui: &mut Ui, palette: Palette) {
    ui.vertical_centered(|ui| {
        ui.add_space(10.0);
        ui.add(Spinner::new().size(20.0).color(palette.accent));
        ui.add_space(8.0);
        ui.label(
            RichText::new(crate::i18n::tr_msg(
                "Requesting a sign-in code from GitHub…",
            ))
            .color(palette.muted),
        );
        ui.add_space(10.0);
    });
}

fn device_code_body(
    ui: &mut Ui,
    palette: Palette,
    prompt: &crate::llm::copilot::DevicePrompt,
    copied: bool,
) -> Option<DialogAction> {
    let mut action = None;
    Frame::new()
        .fill(palette.panel_alt)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(6)
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let (code_clicked, button_clicked) = egui::Sides::new().show(
                ui,
                |ui| {
                    ui.add(
                        Label::new(
                            RichText::new(&prompt.user_code)
                                .monospace()
                                .strong()
                                .size(CODE_FONT_SIZE)
                                .color(palette.text),
                        )
                        .sense(Sense::click())
                        .selectable(false),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(crate::i18n::tr_msg("Copy code"))
                    .clicked()
                },
                |ui| {
                    let tooltip = if copied { "Copied" } else { "Copy code" };
                    ui.scope(|ui| {
                        if copied {
                            ui.visuals_mut().override_text_color = Some(palette.accent);
                        }
                        icons::button(ui, Icon::Copy, tooltip).clicked()
                    })
                    .inner
                },
            );
            if code_clicked || button_clicked {
                action = Some(DialogAction::Copy);
            }
        });

    ui.vertical_centered(|ui| {
        ui.add_space(6.0);
        if ui
            .add(dialog_style::primary("Copy code & Open GitHub", palette).icon(Icon::ExternalLink))
            .dialog_accept()
        {
            action = Some(DialogAction::CopyAndOpen);
        }
    });

    action
}
