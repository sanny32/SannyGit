use super::badges;
use crate::{
    app::review_board::images::ReviewImageCache,
    i18n,
    theme::Palette,
    ui::controls::{
        icons::{self, Icon},
        tooltips::TooltipResponse,
    },
};
use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Sense, Sides, Stroke, Ui,
    Vec2,
};

pub(super) const TIMELINE_LINE_OFFSET_X: f32 = 21.0;

pub(super) struct ThreadCardHeader<'a> {
    pub(super) author: &'a str,
    pub(super) avatar_url: Option<&'a str>,
    pub(super) subtitle: &'a str,
    pub(super) subtitle_tooltip: Option<&'a str>,
    pub(super) is_pr_author: bool,
    pub(super) role_label: Option<&'a str>,
    pub(super) review_state: Option<&'a str>,
    pub(super) file_context: Option<&'a str>,
    pub(super) highlighted: bool,
}

pub(super) fn resolved_role(
    author: &str,
    association: Option<&str>,
    repo_owner: Option<&str>,
) -> Option<String> {
    if let Some(label) = badges::association_label(association) {
        return Some(label);
    }
    repo_owner
        .filter(|owner| owner.eq_ignore_ascii_case(author))
        .map(|_| i18n::tr_key("review.role_owner"))
}

pub(super) fn thread_card(
    ui: &mut Ui,
    header: ThreadCardHeader<'_>,
    images: &mut ReviewImageCache,
    palette: Palette,
    body: impl FnOnce(&mut Ui, &mut ReviewImageCache) -> Option<String>,
) -> Option<String> {
    let border_color = if header.highlighted {
        badges::blend_color(palette.border, palette.accent, 0.35)
    } else {
        palette.border
    };
    let header_bg = if header.highlighted {
        badges::blend_color(palette.header, palette.accent, 0.10)
    } else {
        palette.header
    };
    let mut opened_url = None;

    Frame::new()
        .fill(palette.panel_alt)
        .stroke(Stroke::new(1.0, border_color))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::ZERO)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;

            let header_resp = Frame::new()
                .fill(header_bg)
                .corner_radius(CornerRadius {
                    nw: 5,
                    ne: 5,
                    sw: 0,
                    se: 0,
                })
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    Sides::new().shrink_left().show(
                        ui,
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 7.0;
                            badges::user_avatar(
                                ui,
                                header.author,
                                header.avatar_url,
                                22.0,
                                images,
                                palette,
                            );
                            ui.label(RichText::new(header.author).strong().color(palette.text));
                            let sub = ui
                                .label(RichText::new(header.subtitle).small().color(palette.muted));
                            if let Some(tip) = header.subtitle_tooltip {
                                sub.help_text(tip);
                            }
                        },
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            if let Some(state) = header.review_state {
                                badges::review_verdict_badge(ui, state, palette);
                            }
                            if header.is_pr_author {
                                badges::role_badge(
                                    ui,
                                    &i18n::tr_key("review.role_author"),
                                    true,
                                    palette,
                                );
                            }
                            if let Some(role) = header.role_label {
                                badges::role_badge(ui, role, false, palette);
                            }
                        },
                    );
                });

            let hrect = header_resp.response.rect;
            ui.painter().hline(
                hrect.left()..=hrect.right(),
                hrect.bottom() - 0.5,
                Stroke::new(1.0, border_color),
            );

            Frame::new()
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 6.0;
                    if let Some(loc) = header.file_context {
                        Frame::new()
                            .fill(palette.panel)
                            .stroke(Stroke::new(1.0, palette.border))
                            .corner_radius(CornerRadius::same(4))
                            .inner_margin(Margin::symmetric(6, 2))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(loc).monospace().small().color(palette.muted),
                                );
                            });
                    }
                    opened_url = body(ui, images);
                });
        });

    opened_url
}

pub(super) struct TimelineEvent<'a> {
    pub(super) author: &'a str,
    pub(super) avatar_url: Option<&'a str>,
    pub(super) review_state: &'a str,
    pub(super) detail: &'a str,
    pub(super) timestamp: &'a str,
    pub(super) timestamp_tooltip: Option<&'a str>,
}

pub(super) fn timeline_event(
    ui: &mut Ui,
    event: TimelineEvent<'_>,
    images: &mut ReviewImageCache,
    palette: Palette,
) -> egui::Rect {
    let row_height = 28.0;
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), row_height), Sense::hover());

    let badge_radius = 10.0;
    let badge_center = egui::pos2(rect.left() + TIMELINE_LINE_OFFSET_X, rect.center().y);
    let (badge_fill, action_text, icon_fg) = match event.review_state {
        "APPROVED" => (
            palette.added_text,
            i18n::tr_key("review.event_approved"),
            Color32::WHITE,
        ),
        "CHANGES_REQUESTED" => (
            palette.removed_text,
            i18n::tr_key("review.event_changes_requested"),
            Color32::WHITE,
        ),
        "MERGED" => (
            palette.accent,
            if event.detail.is_empty() {
                i18n::tr_key("review.event_merged")
            } else {
                i18n::tr_key("review.event_merged_commit")
            },
            palette.on_accent,
        ),
        "CLOSED" => (
            palette.removed_text,
            i18n::tr_key("review.event_closed"),
            Color32::WHITE,
        ),
        "REOPENED" => (
            palette.added_text,
            i18n::tr_key("review.event_reopened"),
            Color32::WHITE,
        ),
        _ => (
            palette.header,
            i18n::tr_key("review.event_force_pushed"),
            palette.muted,
        ),
    };
    // Subtle halo matching the panel background so the timeline line breaks cleanly around the badge.
    ui.painter()
        .circle_filled(badge_center, badge_radius + 2.0, palette.panel);
    ui.painter()
        .circle_filled(badge_center, badge_radius, badge_fill);
    if event.review_state == "FORCE_PUSHED" {
        ui.painter()
            .circle_stroke(badge_center, badge_radius, Stroke::new(1.0, palette.border));
    }
    paint_timeline_icon(ui, badge_center, event.review_state, icon_fg);

    let content_left = badge_center.x + badge_radius + 8.0;
    let content_rect = egui::Rect::from_min_max(egui::pos2(content_left, rect.top()), rect.max);
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(content_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    row.spacing_mut().item_spacing.x = 6.0;
    badges::user_avatar(
        &mut row,
        event.author,
        event.avatar_url,
        20.0,
        images,
        palette,
    );
    row.label(RichText::new(event.author).strong().color(palette.text));
    row.label(RichText::new(action_text).color(palette.muted));
    if !event.detail.is_empty() {
        row.label(
            RichText::new(event.detail)
                .monospace()
                .small()
                .strong()
                .color(palette.text),
        );
    }
    let ts = row.label(RichText::new(event.timestamp).small().color(palette.muted));
    if let Some(tip) = event.timestamp_tooltip {
        ts.help_text(tip);
    }

    rect
}

fn paint_timeline_icon(ui: &Ui, center: egui::Pos2, state: &str, color: Color32) {
    let icon_rect = egui::Rect::from_center_size(center, Vec2::splat(11.0));
    match state {
        "MERGED" => icons::image(Icon::GitMerge, color, 11.0).paint_at(ui, icon_rect),
        "CLOSED" => icons::image(Icon::GitPullRequestClosed, color, 11.0).paint_at(ui, icon_rect),
        "REOPENED" => icons::image(Icon::GitPullRequest, color, 11.0).paint_at(ui, icon_rect),
        "FORCE_PUSHED" => icons::image(Icon::Push, color, 11.0).paint_at(ui, icon_rect),
        "APPROVED" => {
            let stroke = Stroke::new(1.8, color);
            let p1 = egui::pos2(center.x - 4.0, center.y + 0.2);
            let p2 = egui::pos2(center.x - 1.2, center.y + 3.0);
            let p3 = egui::pos2(center.x + 4.2, center.y - 2.8);
            ui.painter().line_segment([p1, p2], stroke);
            ui.painter().line_segment([p2, p3], stroke);
        }
        _ => {
            let stroke = Stroke::new(1.8, color);
            let d = 3.2;
            ui.painter().line_segment(
                [
                    egui::pos2(center.x - d, center.y - d),
                    egui::pos2(center.x + d, center.y + d),
                ],
                stroke,
            );
            ui.painter().line_segment(
                [
                    egui::pos2(center.x - d, center.y + d),
                    egui::pos2(center.x + d, center.y - d),
                ],
                stroke,
            );
        }
    }
}
