use super::controls::icons::{self, Icon};
use super::controls::tooltips::TooltipResponse;
use crate::app::{SannyGitApp, SettingsPage};
use eframe::egui::{
    Align, Color32, CursorIcon, Frame, Id, Label, Layout, Margin, Panel, RichText, Sense,
    TextStyle, Ui, Vec2,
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
    let status = app.status_bar_message();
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
                ui.label(if app.is_cloning_status() {
                    crate::i18n::tr_msg("Cloning…")
                } else if app.branches.current_branch.is_empty() {
                    crate::i18n::tr_msg("No repository")
                } else {
                    app.branches.current_branch.clone()
                });
                let marks = app.tracking.marks();
                if !marks.is_empty() {
                    ui.add(
                        eframe::egui::Label::new(super::sync_badge(ui, &marks, palette))
                            .selectable(false),
                    )
                    .help_card(super::upstream_tip::card(
                        app.tracking.status.as_ref(),
                        app.tracking.error.is_some(),
                        app.tracking.checked,
                        app.tracking.checking,
                    ));
                }
                ui.separator();
                ui.label(crate::i18n::tr_args(
                    "%{count} changes",
                    &[("count", &app.workspace.changes.len().to_string())],
                ));
                ui.separator();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(release) = app.available_update() {
                        let version = release.version.to_string();
                        let label = crate::i18n::tr_args(
                            "updates.status_available",
                            &[("version", &version)],
                        );
                        let tooltip = crate::i18n::tr_args(
                            "updates.status_available_tooltip",
                            &[("version", &version)],
                        );
                        let response = ui
                            .add(
                                Label::new(RichText::new(label).color(palette.accent))
                                    .sense(Sense::CLICK),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .help_text(tooltip);
                        if response.clicked() {
                            app.open_available_update_dialog();
                        }
                        ui.separator();
                    }
                    if let Some((icon, tooltip)) = connection_indicator(app) {
                        let (_, rect) = ui.allocate_space(Vec2::splat(16.0));
                        icons::image(icon.with_ai_badge(), palette.text, 16.0).paint_at(ui, rect);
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
                        show_repository_path(ui, &repository.path, palette.text);
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let show_cancel =
                            app.workspace.background_progress_only && app.manager.cancel.is_some();
                        let has_status = !status.is_empty();
                        let reserve = if show_cancel {
                            if has_status {
                                CANCEL_MESSAGE_GAP + CANCEL_SIZE.x
                            } else {
                                CANCEL_SIZE.x
                            }
                        } else {
                            0.0
                        };
                        if has_status {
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
                        }
                        if show_cancel {
                            if has_status {
                                ui.add_space(CANCEL_MESSAGE_GAP);
                            }
                            show_operation_cancel(ui, app);
                        }
                    });
                });
            });
        });
}

fn show_repository_path(ui: &mut Ui, path: &str, color: Color32) {
    let icon_size = 14.0;
    let spacing = ui.spacing().item_spacing.x;
    let max_path_width = (ui.available_width() * 0.45).max(0.0);
    let font_id = TextStyle::Body.resolve(ui.style());
    let text_width = ui
        .fonts_mut(|fonts| {
            fonts
                .layout_no_wrap(path.to_owned(), font_id, color)
                .size()
                .x
                .ceil()
                + 1.0
        })
        .min(max_path_width);
    let chip_size = Vec2::new(icon_size + spacing + text_width, ui.available_height());
    ui.allocate_ui_with_layout(chip_size, Layout::left_to_right(Align::Center), |ui| {
        icons::paint(ui, Icon::Folder, color, icon_size);
        ui.add(Label::new(path).truncate());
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
    if let Some(path) = path {
        super::ai_status::open_ai_settings(app, &path);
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
    super::ai_status::provider_indicator(app, path)
}

#[cfg(test)]
mod tests;
