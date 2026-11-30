use super::controls::icons::{self, Icon};
use super::controls::tooltips::TooltipResponse;
use crate::app::{AiConnectionStatus, SannyGitApp, SettingsPage};
use crate::llm::{Config, SubscriptionProvider};
use eframe::egui::{
    Align, CursorIcon, Frame, Id, Label, Layout, Margin, Panel, RichText, Sense, Ui, Vec2,
};

const HEIGHT: f32 = 26.0;
const BORDER_WIDTH: f32 = 1.0;
/// Clear background between the cancel disc and the status-bar stroke.
const CANCEL_EDGE_GAP: f32 = 4.0;
/// Two pixels under the largest disc that still keeps `CANCEL_EDGE_GAP`.
const CANCEL_DIAMETER: f32 = HEIGHT - 2.0 * BORDER_WIDTH - 2.0 * CANCEL_EDGE_GAP - 2.0;
const CANCEL_SIZE: Vec2 = Vec2::splat(CANCEL_DIAMETER);
/// Clear space between the operation label and the cancel disc.
const CANCEL_MESSAGE_GAP: f32 = 12.0;

pub(crate) fn operation_cancel_id() -> Id {
    Id::unique("status.operation.cancel")
}

pub fn show(ui: &mut Ui, app: &mut SannyGitApp) {
    let palette = app.palette();
    let status = if app.tag_patch_pending() {
        crate::i18n::tr_msg("Exporting patch…")
    } else {
        crate::i18n::tr_msg(&app.workspace.status)
    };
    Panel::bottom("working_tree.v3.status")
        .exact_size(HEIGHT)
        .show_separator_line(false)
        .frame(
            Frame::new()
                .fill(palette.background)
                .stroke((BORDER_WIDTH, palette.border))
                .inner_margin(Margin::symmetric(8, 0)),
        )
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                icons::paint(ui, Icon::Branch, palette.text, 14.0);
                ui.label(if app.branches.current_branch.is_empty() {
                    crate::i18n::tr_msg("No repository")
                } else {
                    app.branches.current_branch.clone()
                });
                let marks = app.tracking.marks();
                if !marks.is_empty() {
                    ui.add(
                        eframe::egui::Label::new(super::sync_badge(&marks, palette))
                            .selectable(false),
                    )
                    .help_text(app.tracking.description());
                }
                ui.separator();
                ui.label(crate::i18n::tr_args(
                    "%{count} changes",
                    &[("count", &app.workspace.changes.len().to_string())],
                ));
                ui.separator();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some((icon, tooltip)) = connection_indicator(app) {
                        let (_, rect) = ui.allocate_space(Vec2::splat(14.0));
                        icons::image(icon, palette.text, 14.0).paint_at(ui, rect);
                        if ui
                            .interact(rect, Id::unique("status.provider"), Sense::CLICK)
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .help_text(tooltip)
                            .clicked()
                        {
                            open_ai_settings(app);
                        }
                        ui.separator();
                    }
                    if let Some(repository) = app
                        .repository_list
                        .repositories
                        .get(app.repository_list.selected_repository)
                    {
                        ui.scope(|ui| {
                            ui.set_max_width(ui.available_width() * 0.45);
                            ui.add(Label::new(&repository.path).truncate());
                        });
                        icons::paint(ui, Icon::Folder, palette.text, 14.0);
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let show_cancel =
                            app.workspace.background_progress_only && app.manager.cancel.is_some();
                        let reserve = if show_cancel {
                            CANCEL_MESSAGE_GAP + CANCEL_SIZE.x
                        } else {
                            0.0
                        };
                        let text_width = (ui.available_width() - reserve).max(0.0);
                        ui.scope(|ui| {
                            ui.set_max_width(text_width);
                            ui.add(
                                Label::new(RichText::new(status.clone()).color(palette.muted))
                                    .truncate()
                                    .show_tooltip_when_elided(false),
                            )
                            .help_text(&status);
                        });
                        if show_cancel {
                            ui.add_space(CANCEL_MESSAGE_GAP);
                            show_operation_cancel(ui, app);
                        }
                    });
                });
            });
        });
}

fn show_operation_cancel(ui: &mut Ui, app: &mut SannyGitApp) {
    if !(app.workspace.background_progress_only && app.manager.cancel.is_some()) {
        return;
    }
    let palette = app.palette();
    let response = icons::circled_button(
        ui,
        Icon::Cancel,
        palette.muted,
        "Cancel the background operation",
        CANCEL_SIZE,
    );
    ui.ctx()
        .data_mut(|data| data.insert_temp(operation_cancel_id(), response.rect));
    if response.clicked() {
        app.cancel_repository_job();
    }
}

fn open_ai_settings(app: &mut SannyGitApp) {
    let path = app
        .repository_list
        .repositories
        .get(app.repository_list.selected_repository)
        .map(|repository| repository.path.clone());
    let overrides = path.as_ref().is_some_and(|path| {
        app.settings.repository_llm_configs.contains_key(path)
            || app.settings.repository_llm_instructions.contains_key(path)
    });
    if overrides {
        app.open_repository_llm_settings();
    } else {
        app.open_settings();
        app.settings.settings_window.page = SettingsPage::Llm;
    }
}

fn connection_indicator(app: &SannyGitApp) -> Option<(Icon, String)> {
    let path = &app
        .repository_list
        .repositories
        .get(app.repository_list.selected_repository)?
        .path;
    // The chosen provider is already in the saved settings. Startup must not
    // read the API key or the provider session to decide which icon to show.
    // An open settings dialog may already have copied its draft into the live
    // config. The icon stays on the connection that was applied with OK.
    let mut config = app.effective_generation_config(path);
    if let Some((subscription, provider)) = app.applied_ai_connection() {
        config.chatgpt_subscription = subscription;
        config.subscription_provider = provider;
    }
    if config.chatgpt_subscription {
        // Login, logout, and the one-shot session check own this state.
        // Painting must not read the credential store to decide the icon.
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

#[cfg(test)]
mod tests;
