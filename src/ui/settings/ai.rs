use super::{
    ai_forms::{llm_api_form, timeout_settings},
    ai_generation::generation_settings_field,
    form_label, heading,
    navigation::insert_repository_llm_draft,
};
use crate::{
    app::{AiConnectionStatus, SannyGitApp},
    branding,
    theme::{semibold_family, Palette},
    ui::controls::icons::{self, Icon},
};
use eframe::egui::{self, Align, Frame, Layout, Margin, RichText, Sense, StrokeKind, Ui, Vec2};

/// Keeps both provider rows aligned with the Sign in / Sign out button.
const AI_ACTION_BUTTON_MIN_WIDTH: f32 = 112.0;
fn ensure_repository_model_draft(app: &mut SannyGitApp, path: &str) {
    if app
        .settings
        .settings_window
        .llm_repositories
        .contains_key(path)
    {
        return;
    }
    let mut config = app.effective_llm_config(path).clone();
    SannyGitApp::strip_repository_connection_mode(
        &mut config,
        &app.settings.settings_window.llm.config,
    );
    insert_repository_llm_draft(app, path, config);
}

pub(super) fn repository_ai_page(ui: &mut Ui, app: &mut SannyGitApp, palette: Palette, path: &str) {
    let name = app
        .repository_list
        .repositories
        .iter()
        .find(|repository| crate::repository::same_path(&repository.path, path))
        .map_or(path, |repository| repository.name.as_str());
    heading(ui, &crate::i18n::tr_msg("AI"));
    ui.label(
        RichText::new(crate::i18n::tr_args(
            "Model settings used to generate commit messages and resolve conflicts for %{name}. Matching Preferences uses the application defaults.",
            &[("name", name)],
        ))
        .small()
        .color(palette.muted),
    );
    ui.add_space(8.0);
    ensure_repository_model_draft(app, path);
    ai_page(ui, app, palette, false, Some(path));
}

pub(super) fn ai_page(
    ui: &mut Ui,
    app: &mut SannyGitApp,
    palette: Palette,
    show_heading: bool,
    repository: Option<&str>,
) {
    if show_heading {
        heading(ui, &crate::i18n::tr_msg("AI"));
        ui.label(
            RichText::new(crate::i18n::tr_msg(
                "Connect a service to generate commit messages and resolve conflicts.",
            ))
            .small()
            .color(palette.muted),
        );
    }
    let section_gap = ui.spacing().item_spacing.y;
    ui.add_space(section_gap);

    let subscription_mode = app.settings.settings_window.llm.config.chatgpt_subscription;
    let provider_label = crate::i18n::tr_msg("AI Provider");
    let provider_description = crate::i18n::tr_msg("Sign in with your AI Provider account");
    let api_label = crate::i18n::tr_msg("OpenAI API");
    let api_description = crate::i18n::tr_msg("OpenAI-compatible API or local server");
    ui.columns(2, |columns| {
        connection_choice(
            &mut columns[0],
            &mut app.settings.settings_window.llm.config.chatgpt_subscription,
            true,
            Icon::Sparkles,
            (provider_label.as_str(), provider_description.as_str()),
            palette,
        );
        connection_choice(
            &mut columns[1],
            &mut app.settings.settings_window.llm.config.chatgpt_subscription,
            false,
            Icon::Code,
            (api_label.as_str(), api_description.as_str()),
            palette,
        );
    });
    if app.settings.settings_window.llm.config.chatgpt_subscription != subscription_mode {
        app.sync_global_ai_connection_from_draft();
    }
    let subscription = app.settings.settings_window.llm.config.chatgpt_subscription;
    ui.separator();
    ui.add_space(section_gap);
    let idle = !app.busy();
    if subscription {
        use crate::llm::SubscriptionProvider;
        let provider = app
            .settings
            .settings_window
            .llm
            .config
            .subscription_provider;
        let status = match provider {
            SubscriptionProvider::ChatGpt => {
                app.update_chatgpt_models(ui.ctx());
                app.settings.settings_window.chatgpt_status
            }
            SubscriptionProvider::Copilot => {
                app.update_ai_connection_status(ui.ctx(), provider);
                app.settings.settings_window.copilot_status
            }
        };
        let connected = status == AiConnectionStatus::Connected;
        let can_change_session =
            idle && !matches!(
                status,
                AiConnectionStatus::Unknown
                    | AiConnectionStatus::Checking
                    | AiConnectionStatus::ChangingSession { .. }
            ) && (provider == SubscriptionProvider::ChatGpt
                || connected
                || crate::llm::copilot::can_sign_in());
        let chatgpt_models = std::mem::take(&mut app.settings.settings_window.chatgpt_models);
        let connection_clicked = subscription_provider(
            ui,
            app,
            palette,
            can_change_session,
            status,
            &chatgpt_models,
        );
        app.settings.settings_window.chatgpt_models = chatgpt_models;
        if connection_clicked {
            match provider {
                SubscriptionProvider::ChatGpt => {
                    app.change_chatgpt_connection(ui.ctx(), !connected)
                }
                SubscriptionProvider::Copilot => {
                    app.change_copilot_connection(ui.ctx(), !connected)
                }
            }
        }
        ui.add_space(section_gap);
        if matches!(
            status,
            AiConnectionStatus::SignedOut
                | AiConnectionStatus::Failed
                | AiConnectionStatus::ChangingSession { sign_in: true }
        ) {
            let instructions = match app
                .settings
                .settings_window
                .llm
                .config
                .subscription_provider
            {
                SubscriptionProvider::ChatGpt => branding::SIGN_IN_CHATGPT,
                SubscriptionProvider::Copilot if crate::llm::copilot::can_sign_in() => {
                    branding::SIGN_IN_COPILOT
                }
                SubscriptionProvider::Copilot => {
                    &crate::i18n::tr_msg("GitHub Copilot sign-in is unavailable in this build.")
                }
            };
            ai_sign_in_banner(ui, palette, instructions);
        }
        if let Some(path) = repository {
            use crate::llm::SubscriptionProvider;
            if provider == SubscriptionProvider::ChatGpt {
                ensure_repository_model_draft(app, path);
                let window = &mut app.settings.settings_window;
                let Some(draft) = window.llm_repositories.get_mut(path) else {
                    app.workspace.error =
                        Some("Could not prepare repository model settings.".into());
                    return;
                };
                ui.add_space(section_gap);
                chatgpt_model_row(ui, &mut draft.config, &window.chatgpt_models, palette);
            }
        }
    } else {
        match repository {
            None => llm_api_form(
                ui,
                &mut app.settings.settings_window.llm,
                palette,
                None,
                &mut app.settings.llm_models,
                false,
            ),
            Some(path) => {
                ensure_repository_model_draft(app, path);
                let Some(draft) = app.settings.settings_window.llm_repositories.get_mut(path)
                else {
                    app.workspace.error =
                        Some("Could not prepare repository model settings.".into());
                    return;
                };
                llm_api_form(
                    ui,
                    draft,
                    palette,
                    Some(path),
                    &mut app.settings.llm_models,
                    false,
                );
            }
        }
    }
}

pub(super) fn timeouts_page(
    ui: &mut Ui,
    app: &mut SannyGitApp,
    palette: Palette,
    repository: Option<&str>,
) {
    heading(ui, &crate::i18n::tr_msg("Timeouts"));
    let description = if repository.is_some() {
        "Override how long this repository waits for the AI service to connect and respond."
    } else {
        "How long to wait when connecting to the AI service and for its response."
    };
    ui.label(
        RichText::new(crate::i18n::tr_msg(description))
            .small()
            .color(palette.muted),
    );
    ui.add_space(8.0);
    if let Some(path) = repository {
        ensure_repository_model_draft(app, path);
    }
    let window = &mut app.settings.settings_window;
    let config = match repository {
        Some(path) => {
            let Some(draft) = window.llm_repositories.get_mut(path) else {
                app.workspace.error = Some("Could not prepare repository model settings.".into());
                return;
            };
            &mut draft.config
        }
        None => &mut window.llm.config,
    };
    timeout_settings(ui, config);
}

pub(super) fn subscription_provider(
    ui: &mut Ui,
    app: &mut SannyGitApp,
    palette: Palette,
    enabled: bool,
    status: AiConnectionStatus,
    models: &[crate::llm::chatgpt::Model],
) -> bool {
    let mut clicked = false;
    let config = &mut app.settings.settings_window.llm.config;
    let previous_provider = config.subscription_provider;
    Frame::new().inner_margin(Margin::ZERO).show(ui, |ui| {
        use crate::llm::SubscriptionProvider::{ChatGpt, Copilot};
        let label = |provider| match provider {
            ChatGpt => (
                icons::image(Icon::OpenAi, palette.text, 20.0),
                "OpenAI (ChatGPT)",
            ),
            Copilot => (
                icons::image(Icon::GitHub, palette.text, 20.0),
                "GitHub Copilot",
            ),
        };
        egui::Grid::new("preferences.ai.provider")
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                form_label(ui, &crate::i18n::tr_msg("Provider:"));
                ai_provider_field_row(ui, palette, Some((enabled, status)), &mut clicked, |ui| {
                    egui::ComboBox::from_id_salt("preferences.ai.provider")
                        .width(ui.available_width())
                        .selected_text(label(config.subscription_provider))
                        .show_ui(ui, |ui| {
                            let providers: &[_] = if crate::llm::copilot::can_sign_in() {
                                &[ChatGpt, Copilot]
                            } else {
                                &[ChatGpt]
                            };
                            for &provider in providers {
                                if ui
                                    .selectable_value(
                                        &mut config.subscription_provider,
                                        provider,
                                        label(provider),
                                    )
                                    .clicked()
                                {
                                    ui.close();
                                }
                            }
                        });
                });
                ui.end_row();

                if config.subscription_provider != Copilot {
                    form_label(ui, &crate::i18n::tr_msg("Model:"));
                    ai_provider_field_row(ui, palette, None, &mut clicked, |ui| {
                        let settings = config
                            .subscription_models
                            .entry(crate::llm::chatgpt::PROVIDER_ID.into())
                            .or_default();
                        ui.add_enabled_ui(!models.is_empty(), |ui| {
                            generation_settings_field(ui, palette, settings, models);
                        });
                    });
                    ui.end_row();
                }
            });
    });
    if config.subscription_provider != previous_provider {
        app.sync_global_ai_connection_from_draft();
    }
    clicked
}

fn ai_provider_field_row(
    ui: &mut Ui,
    palette: Palette,
    action: Option<(bool, AiConnectionStatus)>,
    clicked: &mut bool,
    field: impl FnOnce(&mut Ui),
) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if let Some((enabled, status)) = action {
            let button = match status {
                AiConnectionStatus::ChangingSession { sign_in } => {
                    egui::Button::new(crate::i18n::tr_msg(if sign_in {
                        "Signing in…"
                    } else {
                        "Signing out…"
                    }))
                }
                AiConnectionStatus::Connected => egui::Button::new(crate::i18n::tr_msg("Sign out")),
                _ => egui::Button::image_and_text(
                    icons::image(Icon::ExternalLink, palette.text, 18.0),
                    crate::i18n::tr_msg("Sign in"),
                )
                .gap(6.0),
            };
            *clicked |= ui
                .add_enabled(
                    enabled,
                    button.corner_radius(6).min_size(Vec2::new(
                        AI_ACTION_BUTTON_MIN_WIDTH,
                        crate::theme::CONTROL_HEIGHT,
                    )),
                )
                .clicked();
        } else {
            ui.allocate_exact_size(
                Vec2::new(AI_ACTION_BUTTON_MIN_WIDTH, crate::theme::CONTROL_HEIGHT),
                Sense::hover(),
            );
        }
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_width(ui.available_width());
            field(ui);
        });
    });
}

fn ai_sign_in_banner(ui: &mut Ui, palette: Palette, instructions: &str) {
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

fn connection_choice(
    ui: &mut Ui,
    subscription: &mut bool,
    value: bool,
    icon: Icon,
    (title, description): (&str, &str),
    palette: Palette,
) {
    let selected = *subscription == value;
    let icon_color = if selected {
        palette.accent
    } else {
        palette.text
    };
    let mut label = egui::text::LayoutJob::default();
    label.append(
        title,
        0.0,
        egui::TextFormat::simple(egui::FontId::new(14.0, semibold_family()), palette.text),
    );
    label.append(
        &format!("\n{description}"),
        0.0,
        egui::TextFormat::simple(egui::TextStyle::Body.resolve(ui.style()), palette.muted),
    );
    let compact = ui.spacing().item_spacing.y < 6.0;
    let heading_offset = egui::vec2(0.0, if compact { 6.0 } else { 10.0 });
    let indicator = egui::Atom::paint(Vec2::new(36.0, 18.0), move |ui, geometry| {
        let center = geometry.rect.center() - heading_offset;
        let outline = if selected {
            palette.accent
        } else {
            palette.border
        };
        ui.painter().circle_stroke(center, 6.5, (1.5, outline));
        if selected {
            ui.painter().circle_filled(center, 4.0, palette.accent);
        }
    });
    let image = icons::image(
        icon,
        icon_color,
        if icon == Icon::Sparkles { 26.0 } else { 22.0 },
    );
    let symbol = egui::Atom::paint(Vec2::splat(24.0), move |ui, geometry| {
        image.paint_at(ui, geometry.rect.translate(-heading_offset));
    });
    let background = ui.painter().add(egui::Shape::Noop);
    let height = if compact { 48.0 } else { 58.0 };
    let response = ui.add_sized(
        [ui.available_width(), height],
        egui::Button::new((indicator, symbol, label, egui::Atom::grow()))
            .gap(8.0)
            .selected(selected)
            .frame(false),
    );
    let (fill, border) = if selected {
        (
            palette.panel_alt.lerp_to_gamma(palette.selection, 0.7),
            palette.accent,
        )
    } else if response.has_focus() || response.hovered() {
        (palette.hover, palette.accent)
    } else {
        (palette.panel_alt, palette.border)
    };
    ui.painter()
        .set(background, egui::Shape::rect_filled(response.rect, 7, fill));
    ui.painter()
        .rect_stroke(response.rect, 7, (1.0, border), StrokeKind::Inside);
    if response.clicked() {
        *subscription = value;
    }
}

fn chatgpt_model_row(
    ui: &mut Ui,
    config: &mut crate::llm::Config,
    models: &[crate::llm::chatgpt::Model],
    palette: Palette,
) {
    use crate::llm::chatgpt::PROVIDER_ID;

    let settings = config
        .subscription_models
        .entry(PROVIDER_ID.into())
        .or_default();
    ui.horizontal(|ui| {
        form_label(ui, &crate::i18n::tr_msg("Model:"));
        ui.add_enabled_ui(!models.is_empty(), |ui| {
            generation_settings_field(ui, palette, settings, models);
        });
    });
}
