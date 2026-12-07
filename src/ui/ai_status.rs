//! Provider icon and token summary shared by the main status bar and AI dialogs.
use super::controls::icons::{self, Icon};
use super::controls::tooltips::TooltipResponse;
use crate::app::{AiConnectionStatus, SannyGitApp, SettingsPage};
use crate::llm::{Config, SubscriptionProvider, TokenUsage};
use eframe::egui::{Align, CursorIcon, FontFamily, FontId, Id, Layout, Rect, Sense, Ui, Vec2};

pub(crate) fn token_summary_label(usage: TokenUsage) -> String {
    format!(
        "↑{} ↓{}",
        crate::llm::format_token_count(usage.input),
        crate::llm::format_token_count(usage.output),
    )
}

pub(crate) fn token_summary_tooltip(usage: TokenUsage, session_tokens: u64) -> String {
    format!(
        "↑ {} input tokens\n↓ {} output tokens\nSession: {} tokens",
        crate::llm::format_token_count(usage.input),
        crate::llm::format_token_count(usage.output),
        crate::llm::format_token_count_u64(session_tokens),
    )
}

/// Icon for the saved provider of `repository_path`.
///
/// Painting must not read the API key or the provider session. An open settings
/// dialog keeps the icon on the connection that was applied with OK.
pub(crate) fn provider_indicator(
    app: &SannyGitApp,
    repository_path: &str,
) -> Option<(Icon, String)> {
    let mut config = app.effective_generation_config(repository_path);
    if let Some((subscription, provider)) = app.applied_ai_connection() {
        config.chatgpt_subscription = subscription;
        config.subscription_provider = provider;
    }
    if config.chatgpt_subscription {
        let signed_in = match config.subscription_provider {
            SubscriptionProvider::ChatGpt => app.settings.settings_window.chatgpt_status,
            SubscriptionProvider::Copilot => app.settings.settings_window.copilot_status,
        } == AiConnectionStatus::Connected;
        if !signed_in {
            return None;
        }
        return Some(match config.subscription_provider {
            SubscriptionProvider::ChatGpt => (Icon::OpenAi, "OpenAI (ChatGPT)".into()),
            SubscriptionProvider::Copilot => (Icon::GitHub, "GitHub Copilot".into()),
        });
    }
    Some((Icon::Code, api_tooltip(&config)))
}

pub(crate) fn open_ai_settings(app: &mut SannyGitApp, repository_path: &str) {
    let overrides = app
        .settings
        .repository_llm_configs
        .contains_key(repository_path)
        || app
            .settings
            .repository_llm_instructions
            .contains_key(repository_path);
    if overrides {
        app.open_settings();
        app.settings.settings_window.page = SettingsPage::Llm;
        app.settings.settings_window.llm_repository = Some(repository_path.to_owned());
    } else {
        app.open_settings();
        app.settings.settings_window.page = SettingsPage::Llm;
    }
}

/// Paints `[tokens] [provider icon]` at the current edge of a right-to-left row.
/// Returns whether anything was painted.
pub(crate) fn show_dialog_cluster(
    ui: &mut Ui,
    app: &mut SannyGitApp,
    repository_path: &str,
    usage: Option<TokenUsage>,
    provider_id: Id,
) -> bool {
    let indicator = provider_indicator(app, repository_path);
    let usage = app
        .settings
        .preferences
        .show_commit_token_usage
        .then_some(usage)
        .flatten();
    if indicator.is_none() && usage.is_none() {
        ui.ctx().data_mut(|data| data.remove::<Rect>(provider_id));
        return false;
    }
    let session = app.session_generation_tokens();
    let palette = app.palette();
    let path = repository_path.to_owned();
    let tooltip = usage.map(|usage| token_summary_tooltip(usage, session));
    let tokens = usage.map(|usage| {
        ui.painter().layout_no_wrap(
            token_summary_label(usage),
            FontId::new(11.0, FontFamily::Proportional),
            palette.muted,
        )
    });
    let token_size = tokens
        .as_ref()
        .map(|galley| galley.size())
        .unwrap_or_default();
    let icon_width = if indicator.is_some() { 14.0 } else { 0.0 };
    let gap = if indicator.is_some() && tokens.is_some() {
        6.0
    } else {
        0.0
    };
    let width = icon_width + gap + token_size.x;
    let height = 14.0_f32.max(token_size.y);
    ui.allocate_ui_with_layout(
        Vec2::new(width, height),
        Layout::right_to_left(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            if let Some((icon, tooltip)) = indicator {
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::click());
                icons::image(icon, palette.text, 14.0).paint_at(ui, rect);
                if ui.is_rect_visible(rect) {
                    ui.ctx()
                        .data_mut(|data| data.insert_temp(provider_id, rect));
                }
                if response
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .help_text(tooltip)
                    .clicked()
                {
                    open_ai_settings(app, &path);
                }
                if tokens.is_some() {
                    ui.add_space(gap);
                }
            } else {
                ui.ctx().data_mut(|data| data.remove::<Rect>(provider_id));
            }
            if let (Some(galley), Some(tooltip)) = (tokens, tooltip) {
                let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
                ui.painter().galley(rect.left_top(), galley, palette.muted);
                response.help_text(tooltip);
            }
        },
    );
    true
}

fn api_tooltip(config: &Config) -> String {
    let name = crate::llm::PROVIDER_PRESETS
        .iter()
        .find(|preset| preset.endpoint == crate::llm::base_endpoint(&config.endpoint))
        .map(|preset| preset.name.as_str())
        .unwrap_or("OpenAI-compatible API");
    let model = config.model.trim();
    if model.is_empty() {
        name.to_owned()
    } else {
        format!("{name} ({model})")
    }
}
