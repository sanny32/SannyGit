use super::provider_icon;
use crate::{
    app::SannyGitApp,
    hosting::{validate_servers, HostingProviderKind},
    ui::{
        controls::{
            dialog_style::{self, DialogResponse},
            icons, singleline,
        },
        settings::form_label,
    },
};
use eframe::egui::{self, Button, Margin, RichText, Vec2};

#[derive(Clone, Copy)]
enum DialogChoice {
    Save,
    Cancel,
    Test,
}

pub(in crate::ui::settings) fn show_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    if app.settings.settings_window.hosting_dialog.is_none() {
        return;
    }
    let palette = app.palette();
    let has_error = app.has_error_dialog();
    let testing_id = app.settings.settings_window.hosting_testing_id.clone();
    let test_ok = app.settings.settings_window.hosting_test_ok.clone();
    let Some(dialog) = app.settings.settings_window.hosting_dialog.as_mut() else {
        return;
    };
    let title = if dialog.editing_index.is_some() {
        "Edit Hosting Server"
    } else {
        "Add Hosting Server"
    };
    let primary_label = if dialog.editing_index.is_some() {
        "Save"
    } else {
        "Add"
    };
    let server_id = dialog.server.id.clone();
    let is_existing = dialog.is_existing;

    let response = dialog_style::DialogScaffold::new("preferences.hosting.dialog", 500.0).show(
        ctx,
        palette,
        |ui| {
            if has_error {
                ui.disable();
            }
            dialog_style::header(
                ui,
                palette,
                title,
                "Configure a Git hosting server for Pull Requests and CI status.",
            );
            let mut choice = None;
            dialog_style::section(ui, palette.header, Margin::symmetric(18, 12), |ui| {
                let field_width = 340.0;
                egui::Grid::new("preferences.hosting.dialog.grid")
                    .num_columns(2)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        form_label(ui, &crate::i18n::tr_msg("Provider:"));
                        let previous_provider = dialog.server.provider;
                        let height = ui.spacing().interact_size.y.max(crate::theme::CONTROL_HEIGHT);
                        let combo_btn = Button::new((
                            icons::image(provider_icon(dialog.server.provider), palette.text, 15.0),
                            dialog.server.provider.label(),
                            egui::Atom::grow(),
                            egui::Atom::custom(
                                egui::IdSalt::new("preferences.hosting.dialog.provider.arrow"),
                                egui::vec2(ui.spacing().icon_width, height - 8.0),
                            ),
                        ))
                        .gap(6.0);
                        let combo_resp = ui.add_sized([field_width, height], combo_btn);
                        let visuals = ui.style().interact(&combo_resp);
                        let icon_width = ui.spacing().icon_width;
                        let right_padding = ui.spacing().button_padding.x;
                        let icon_rect = egui::Rect::from_center_size(
                            egui::pos2(
                                combo_resp.rect.right() - right_padding - icon_width / 2.0,
                                combo_resp.rect.center().y,
                            ),
                            egui::Vec2::splat(icon_width),
                        )
                        .expand(visuals.expansion);
                        let triangle_rect = egui::Rect::from_center_size(
                            icon_rect.center(),
                            egui::vec2(icon_rect.width() * 0.7, icon_rect.height() * 0.45),
                        );
                        ui.painter().add(egui::Shape::rotated_triangle(
                            triangle_rect,
                            0.0,
                            visuals.fg_stroke.color,
                        ));
                        let popup_width = combo_resp.rect.width();
                        egui::Popup::from_toggle_button_response(&combo_resp)
                            .width(popup_width)
                            .show(|ui| {
                                let inner_width = (popup_width - 16.0).max(120.0);
                                ui.set_min_width(inner_width);
                                let icon_color = ui.visuals().text_color();
                                for kind in HostingProviderKind::ALL {
                                    let button = Button::selectable(
                                        dialog.server.provider == kind,
                                        (
                                            icons::image(provider_icon(kind), icon_color, 15.0),
                                            kind.label(),
                                            egui::Atom::grow(),
                                        ),
                                    )
                                    .gap(6.0);
                                    if ui.add_sized([inner_width, 22.0], button).clicked() {
                                        dialog.server.provider = kind;
                                    }
                                }
                            });
                        if dialog.server.provider != previous_provider {
                            let old_default = previous_provider.default_base_url();
                            if dialog.server.base_url.trim().is_empty()
                                || dialog.server.base_url.trim() == old_default
                            {
                                dialog.server.base_url =
                                    dialog.server.provider.default_base_url().into();
                            }
                            if dialog.server.name.trim().is_empty()
                                || dialog.server.name.trim() == previous_provider.label()
                            {
                                dialog.server.name = dialog.server.provider.label().into();
                            }
                        }
                        ui.end_row();

                        form_label(ui, &crate::i18n::tr_msg("Name:"));
                        ui.add(
                            singleline(&mut dialog.server.name)
                                .id(egui::Id::unique(("preferences.hosting.name", &server_id)))
                                .hint_text(dialog.server.provider.label())
                                .desired_width(field_width),
                        );
                        ui.end_row();

                        form_label(ui, &crate::i18n::tr_msg("Server URL:"));
                        ui.add(
                            singleline(&mut dialog.server.base_url)
                                .id(egui::Id::unique(("preferences.hosting.url", &server_id)))
                                .hint_text(dialog.server.provider.url_placeholder())
                                .desired_width(field_width),
                        );
                        ui.end_row();

                        form_label(ui, &crate::i18n::tr_msg("Username:"));
                        ui.add(
                            singleline(&mut dialog.server.username)
                                .id(egui::Id::unique(("preferences.hosting.user", &server_id)))
                                .hint_text(crate::i18n::tr_msg(
                                    "Optional (required for Bitbucket App passwords)",
                                ))
                                .desired_width(field_width),
                        );
                        ui.end_row();

                        form_label(ui, &crate::i18n::tr_msg("API Token:"));
                        let hint = if is_existing && !dialog.token.clear {
                            crate::i18n::tr_msg("Leave empty to keep saved token")
                        } else {
                            crate::i18n::tr_msg(dialog.server.provider.token_hint())
                        };
                        let token_resp = ui.add(
                            singleline(&mut dialog.token.input)
                                .id(egui::Id::unique(("preferences.hosting.token", &server_id)))
                                .password(true)
                                .hint_text(hint)
                                .desired_width(field_width),
                        );
                        if token_resp.changed() {
                            dialog.token.dirty = true;
                            dialog.token.clear = false;
                        }
                        ui.end_row();
                    });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let testing = testing_id.is_some();
                    let test_label = if testing_id.as_deref() == Some(&server_id) {
                        "Testing..."
                    } else {
                        "Test Connection"
                    };
                    let font = egui::TextStyle::Button.resolve(ui.style());
                    let text_width = ["Test Connection", "Testing..."]
                        .into_iter()
                        .map(|label| {
                            ui.painter()
                                .layout_no_wrap(
                                    crate::i18n::tr_msg(label),
                                    font.clone(),
                                    palette.text,
                                )
                                .size()
                                .x
                        })
                        .fold(0.0_f32, f32::max);
                    let test_btn_width =
                        (text_width + ui.spacing().button_padding.x * 2.0 + 2.0).max(82.0);
                    let test_button =
                        Button::new((crate::i18n::tr_msg(test_label), egui::Atom::grow()))
                            .min_size(egui::vec2(test_btn_width, 28.0));
                    if ui.add_enabled(!testing, test_button).clicked() {
                        choice = Some(DialogChoice::Test);
                    }
                    if is_existing
                        && ui
                            .add_enabled(!dialog.token.clear, dialog_style::button("Clear Token"))
                            .clicked()
                    {
                        dialog.token.input.clear();
                        dialog.token.dirty = true;
                        dialog.token.clear = true;
                    }
                    if let Some((tested_id, user)) = &test_ok {
                        if tested_id == &server_id {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(crate::i18n::tr_args(
                                    "hosting.connected_as",
                                    &[("user", user)],
                                ))
                                .small()
                                .color(palette.accent),
                            );
                        }
                    } else if dialog.token.clear {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(crate::i18n::tr_msg(
                                "Saved token will be removed when you click OK.",
                            ))
                            .small()
                            .color(palette.muted),
                        );
                    }
                });

                ui.add_space(6.0);
                ui.allocate_ui(Vec2::new(ui.available_width(), 0.0), |ui| {
                    ui.label(
                        RichText::new(crate::i18n::tr_msg(
                            "Tokens are stored in the system credential store, never in plain text settings.",
                        ))
                        .small()
                        .color(palette.muted),
                    );
                });
            });
            dialog_style::footer(ui, palette, |ui| {
                if ui
                    .add(dialog_style::primary(primary_label, palette))
                    .dialog_accept()
                {
                    choice = Some(DialogChoice::Save);
                }
                if ui.add(dialog_style::button("Cancel")).dialog_cancel() {
                    choice = Some(DialogChoice::Cancel);
                }
            });
            choice
        },
    );

    let choice = response.inner.or_else(|| {
        (!has_error && dialog_style::dismissed(&response)).then_some(DialogChoice::Cancel)
    });

    match choice {
        Some(DialogChoice::Cancel) => {
            app.settings.settings_window.hosting_dialog = None;
        }
        Some(DialogChoice::Test) => {
            if let Some(dialog) = app.settings.settings_window.hosting_dialog.clone() {
                app.start_hosting_connection_test(ctx, dialog.server, Some(dialog.token));
            }
        }
        Some(DialogChoice::Save) => {
            let Some(mut dialog) = app.settings.settings_window.hosting_dialog.clone() else {
                return;
            };
            dialog.server.name = dialog.server.name.trim().to_owned();
            dialog.server.username = dialog.server.username.trim().to_owned();
            let mut candidate = app
                .settings
                .settings_window
                .preferences
                .hosting_servers
                .clone();
            let target_index = match dialog.editing_index {
                Some(index) if index < candidate.len() => {
                    candidate[index] = dialog.server.clone();
                    index
                }
                _ => {
                    candidate.push(dialog.server.clone());
                    candidate.len() - 1
                }
            };
            if let Err(error) = validate_servers(&candidate) {
                app.workspace.error = Some(error);
                return;
            }
            if let Ok(normalized) = candidate[target_index].normalized_base_url() {
                candidate[target_index].base_url = normalized;
            }
            let window = &mut app.settings.settings_window;
            window.preferences.hosting_servers = candidate;
            window.hosting_selected = Some(target_index);
            if dialog.token.dirty {
                window.hosting_tokens.insert(dialog.server.id, dialog.token);
            }
            window.hosting_dialog = None;
        }
        None => {}
    }
}
