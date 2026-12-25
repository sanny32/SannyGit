#[cfg(not(target_os = "macos"))]
mod menu_bar;

#[cfg(not(target_os = "macos"))]
use self::menu_bar::menu_bar;
use super::controls::icons::{self, Icon};
use super::controls::tooltips::TooltipResponse;
use crate::{
    app::SannyGitApp,
    theme::{semibold_family, Palette, TOOLBAR_BRAND_FONT_SIZE},
};
use eframe::egui::{Align, Button, FontId, Frame, Layout, Margin, Panel, Rect, Response, Ui, Vec2};

const TOOLBAR_BUTTON_MIN_WIDTH: f32 = 58.0;
const TOOLBAR_BUTTON_PADDING_X: f32 = 6.0;
const TOOLBAR_BUTTON_HEIGHT: f32 = 48.0;
const TOOLBAR_BUTTON_PADDING_Y: f32 = 4.0;
const TOOLBAR_ICON_SIZE: f32 = 22.0;
const HOVER_ANIMATION_TIME: f32 = 0.12;
const PRESS_ANIMATION_TIME: f32 = 0.07;

pub(super) fn action_button_width(ui: &mut Ui, caption: &str, font_size: f32) -> f32 {
    let text_width = ui.fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(
                caption.to_owned(),
                FontId::proportional(font_size),
                eframe::egui::Color32::WHITE,
            )
            .size()
            .x
    });
    (text_width.ceil() + TOOLBAR_BUTTON_PADDING_X * 2.0).max(TOOLBAR_BUTTON_MIN_WIDTH)
}

pub(super) fn action_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    caption: String,
    enabled: bool,
    palette: Palette,
    width: f32,
) -> Response {
    toolbar_button(
        ui,
        (
            label,
            eframe::egui::TextStyle::Body.resolve(ui.style()).size,
            Some(caption),
        ),
        enabled,
        palette,
        width,
        false,
        |ui, rect, color| {
            icons::image(icon, color, rect.width()).paint_at(ui, rect);
        },
    )
}

fn toolbar_caption(label: &str) -> String {
    toolbar_caption_key(label).map_or_else(|| crate::i18n::tr_msg(label), crate::i18n::tr_key)
}

fn toolbar_caption_key(label: &str) -> Option<&'static str> {
    Some(match label {
        "Pull" => "toolbar.pull",
        "Sync" => "toolbar.sync",
        "Push" => "toolbar.push",
        "Stage" => "toolbar.stage",
        "Unstage" => "toolbar.unstage",
        "Discard" => "toolbar.discard",
        "Save Stash" => "toolbar.stash",
        "Log" => "toolbar.log",
        "Merge" => "toolbar.merge",
        "Rebase" => "toolbar.rebase",
        "Settings" => "toolbar.settings",
        _ => return None,
    })
}

pub(super) fn toolbar_button(
    ui: &mut Ui,
    caption: (&str, f32, Option<String>),
    enabled: bool,
    palette: Palette,
    width: f32,
    selected: bool,
    paint_icon: impl FnOnce(&Ui, Rect, eframe::egui::Color32),
) -> Response {
    let (label, font_size, caption) = caption;
    let label = crate::i18n::tr_msg(label);
    let response = ui.add_enabled(
        enabled,
        Button::new("")
            .frame(false)
            .min_size(Vec2::new(width, TOOLBAR_BUTTON_HEIGHT)),
    );
    let info = label.clone();
    response.widget_info(|| {
        eframe::egui::WidgetInfo::selected(
            eframe::egui::Role::Button,
            response.enabled(),
            selected,
            info.clone(),
        )
    });

    let (hover_progress, press_progress) = if crate::render_mode::is_software_renderer(ui.ctx()) {
        (
            if enabled && response.hovered() {
                1.0
            } else {
                0.0
            },
            if enabled && response.is_pointer_button_down_on() {
                1.0
            } else {
                0.0
            },
        )
    } else {
        (
            ui.ctx().animate_bool_with_time_and_easing(
                response.id.with("hover"),
                enabled && response.hovered(),
                HOVER_ANIMATION_TIME,
                eframe::egui::emath::easing::quadratic_out,
            ),
            ui.ctx().animate_bool_with_time_and_easing(
                response.id.with("press"),
                enabled && response.is_pointer_button_down_on(),
                PRESS_ANIMATION_TIME,
                eframe::egui::emath::easing::quadratic_out,
            ),
        )
    };

    if selected || hover_progress > 0.0 || press_progress > 0.0 || response.has_focus() {
        let rect = response.rect.shrink(1.0);
        let fill = if selected {
            palette.selection
        } else {
            palette
                .header
                .lerp_to_gamma(palette.hover, hover_progress)
                .lerp_to_gamma(palette.selection, press_progress)
        };
        ui.painter().rect_filled(rect, 3.0, fill);
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect,
                3.0,
                (1.0, palette.accent),
                eframe::egui::StrokeKind::Inside,
            );
        }
    }

    let color = if enabled && palette.panel_radius > 0 {
        palette.text
    } else if enabled {
        palette.accent
    } else {
        palette.muted
    };
    let press_offset = Vec2::new(0.0, press_progress);
    let icon_size = TOOLBAR_ICON_SIZE * (1.0 - 0.07 * press_progress);
    paint_icon(
        ui,
        Rect::from_center_size(
            response.rect.center_top()
                + Vec2::new(0.0, TOOLBAR_BUTTON_PADDING_Y + 11.0)
                + press_offset,
            Vec2::splat(icon_size),
        ),
        color,
    );
    let color = if enabled { palette.text } else { palette.muted };
    let mut job = eframe::egui::text::LayoutJob::simple_singleline(
        caption.unwrap_or_else(|| label.clone()),
        FontId::proportional(font_size),
        color,
    );
    job.wrap.max_width = (response.rect.width() - 4.0).max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.overflow_character = Some('…');
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let pos = response.rect.center_top()
        + Vec2::new(-galley.size().x / 2.0, TOOLBAR_BUTTON_PADDING_Y + 24.0)
        + press_offset;
    ui.painter().galley(pos, galley, color);
    response
}

pub(super) fn brand(ui: &mut Ui, palette: Palette) {
    use eframe::egui::{text::LayoutJob, TextFormat};

    let mut title = LayoutJob::default();
    for (text, color) in [("Sanny", palette.text), ("Git", palette.brand)] {
        title.append(
            text,
            0.0,
            TextFormat {
                font_id: FontId::new(TOOLBAR_BRAND_FONT_SIZE, semibold_family()),
                color,
                ..Default::default()
            },
        );
    }
    let title = ui.fonts_mut(|fonts| fonts.layout_job(title));
    let subtitle = ui.painter().layout_no_wrap(
        crate::branding::APP_TAGLINE.to_owned(),
        eframe::egui::TextStyle::Body.resolve(ui.style()),
        palette.muted,
    );
    let icon_size = 44.0;
    let gap = 8.0;
    // Align visible glyphs instead of the font's extra space above and below each line.
    let title_bounds = title.mesh_bounds;
    let subtitle_bounds = subtitle.mesh_bounds;
    let line_gap = 3.0;
    let text_height = title_bounds.height() + line_gap + subtitle_bounds.height();
    let width = icon_size + gap + title_bounds.width().max(subtitle_bounds.width());
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(width, icon_size.max(text_height)),
        eframe::egui::Sense::hover(),
    );
    eframe::egui::Image::from_bytes(
        "bytes://app/sannygit.svg",
        include_bytes!("../../assets/app/sannygit.svg"),
    )
    .paint_at(
        ui,
        Rect::from_center_size(
            rect.left_center() + Vec2::new(icon_size / 2.0, 0.0),
            Vec2::splat(icon_size),
        ),
    );
    let text_origin = rect.left_center() + Vec2::new(icon_size + gap, -text_height / 2.0);
    let title_origin = text_origin - title_bounds.min.to_vec2();
    let subtitle_origin = text_origin + Vec2::new(0.0, title_bounds.height() + line_gap)
        - subtitle_bounds.min.to_vec2();
    ui.painter().galley(title_origin, title, palette.text);
    ui.painter()
        .galley(subtitle_origin, subtitle, palette.muted);
}

pub fn show(ui: &mut Ui, app: &mut SannyGitApp) {
    #[cfg(not(target_os = "macos"))]
    menu_bar(ui, app);
    if !app.settings.preferences.show_toolbar {
        return;
    }
    let palette = app.palette();
    let modern = app.settings.interface_style == crate::theme::InterfaceStyle::Modern;
    let height = if modern { 68.0 } else { 56.0 };
    Panel::top("working_tree.v3.toolbar")
        .exact_size(height)
        .frame(Frame::new().fill(palette.header).inner_margin(Margin {
            left: 8,
            right: 8,
            top: 4,
            bottom: 4,
        }))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                if modern {
                    brand(ui, palette);
                    ui.add_space(12.0);
                }
                let font_size = eframe::egui::TextStyle::Body.resolve(ui.style()).size;
                for (icon, label) in [
                    (Icon::Pull, "Pull"),
                    (Icon::Fetch, "Sync"),
                    (Icon::Push, "Push"),
                    (Icon::FileCheck, "Stage"),
                    (Icon::File, "Unstage"),
                    (Icon::Discard, "Discard"),
                    (Icon::Stash, "Save Stash"),
                    (Icon::Branch, "Log"),
                    (Icon::Merge, "Merge"),
                    (Icon::Rebase, "Rebase"),
                ] {
                    if matches!(label, "Stage" | "Save Stash" | "Log" | "Merge") {
                        ui.separator();
                    }
                    let caption = toolbar_caption(label);
                    let action_width = action_button_width(ui, &caption, font_size);
                    ui.allocate_ui_with_layout(
                        Vec2::new(action_width, TOOLBAR_BUTTON_HEIGHT),
                        Layout::top_down(Align::Center),
                        |ui| {
                            ui.set_min_width(action_width);
                            if matches!(label, "Sync" | "Pull" | "Push") {
                                let operation = match label {
                                    "Sync" => crate::remotes::Operation::Sync,
                                    "Pull" => crate::remotes::Operation::Pull,
                                    _ => crate::remotes::Operation::Push,
                                };
                                if action_button(ui, icon, label, caption, app.remote_allowed(), palette, action_width)
                                    .help_text(remote_help(operation, app.tracking.status.as_ref().and_then(|status| status.remote.as_deref())))
                                    .disabled_help_text(crate::i18n::tr_msg("Open and refresh a repository; wait for the current operation"))
                                    .clicked()
                                {
                                    app.open_remote(operation);
                                }
                            } else if matches!(label, "Merge" | "Rebase") {
                                if action_button(ui, icon, label, caption, app.merge_allowed(), palette, action_width)
                                    .help_text(crate::i18n::tr_msg(if label == "Rebase" { "Rebase HEAD onto a selected commit" } else { "Select a branch or commit to merge" }))
                                    .disabled_help_text(crate::i18n::tr_msg("Open and refresh a repository with commits; wait for the current operation"))
                                    .clicked() { if label == "Rebase" { app.open_rebase(); } else { app.open_merge(); } }
                            } else if label == "Discard" {
                                let blocker = app.discard_blocker();
                                if action_button(ui, icon, label, caption, blocker.is_none(), palette, action_width)
                                    .help_text(crate::i18n::tr_msg("Review restoring selected files from the index or deleting selected untracked files"))
                                    .disabled_help_text(crate::i18n::tr_blocker(blocker))
                                    .clicked() { app.open_discard(); }
                            } else if label == "Save Stash" {
                                if action_button(ui, icon, label, caption, app.stash_allowed(), palette, action_width)
                                    .help_text(crate::i18n::tr_msg("Save local changes for later"))
                                    .disabled_help_text(crate::i18n::tr_msg("Open and refresh a repository; wait for the current operation"))
                                    .clicked() { app.open_save_stash(); }
                            } else if label == "Stage" || label == "Unstage" {
                                let staged = label == "Stage";
                                let enabled = app.selected_staging_allowed(staged);
                                let tooltip = if staged {
                                    crate::i18n::tr_msg("Stage all changes in the selected files")
                                } else {
                                    crate::i18n::tr_msg("Unstage the selected files; preserve working-tree contents")
                                };
                                if action_button(ui, icon, label, caption, enabled, palette, action_width)
                                    .help_text(&tooltip)
                                    .disabled_help_text(crate::i18n::tr_msg("Select a suitable file after refreshing; conflicts must be resolved outside SannyGit"))
                                    .clicked() {
                                    app.set_selected_staged(staged);
                                }
                            } else if label == "Log" {
                                let enabled = !app.blocks_reads()
                                    && app.repository_list.repositories.get(app.repository_list.selected_repository).is_some()
                                    && !app.workspace.history.commits.is_empty();
                                if action_button(ui, icon, label, caption, enabled, palette, action_width)
                                    .help_text(crate::i18n::tr_msg("Open the history of the current branch"))
                                    .disabled_help_text(crate::i18n::tr_msg("Open a repository and wait until its history is loaded"))
                                    .clicked()
                                {
                                    app.open_current_branch_log();
                                    super::journal::focus_history(ui.ctx());
                                }
                            }
                        },
                    );
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let caption = toolbar_caption("Settings");
                    let settings_width = action_button_width(ui, &caption, font_size);
                    let response = action_button(
                        ui,
                        Icon::Settings,
                        "Settings",
                        caption,
                        true,
                        palette,
                        settings_width,
                    )
                    .help_text(crate::i18n::tr_msg("Settings"));
                    if response.clicked() {
                        app.open_settings();
                    }
                });
            });
        });
}

fn remote_help(operation: crate::remotes::Operation, remote: Option<&str>) -> String {
    let repository = remote.map_or_else(
        || crate::i18n::tr_msg("remote repository"),
        |name| crate::i18n::tr_args("remote %{name} repository", &[("name", name)]),
    );
    let key = match operation {
        crate::remotes::Operation::Sync => {
            "Sync with %{repository}. Merge and push if the branches diverge."
        }
        crate::remotes::Operation::Fetch
        | crate::remotes::Operation::FetchMore
        | crate::remotes::Operation::SetDepth => "Fetch branches and tags from the %{repository}.",
        crate::remotes::Operation::Pull => {
            "Pull remote commits from the %{repository} into the current branch."
        }
        crate::remotes::Operation::Push => "Push local commits to the %{repository}.",
    };
    crate::i18n::tr_args(key, &[("repository", &repository)])
}

#[cfg(test)]
mod tests;
