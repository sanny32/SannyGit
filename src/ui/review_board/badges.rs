use crate::{
    i18n,
    review::PullRequest,
    theme::Palette,
    ui::controls::icons::{self, Icon},
};
use eframe::egui::{self, Color32, CornerRadius, FontId, Label, RichText, Sense, Stroke, Ui, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PrVisualState {
    Open,
    Draft,
    Merged,
    Closed,
}

impl PrVisualState {
    pub(super) fn from_pr(pr: &PullRequest) -> Self {
        if pr.state.eq_ignore_ascii_case("merged") {
            Self::Merged
        } else if pr.state.eq_ignore_ascii_case("closed") {
            Self::Closed
        } else if pr.draft {
            Self::Draft
        } else {
            Self::Open
        }
    }

    pub(super) fn is_mergeable_state(self) -> bool {
        matches!(self, Self::Open | Self::Draft)
    }

    fn label(self) -> String {
        match self {
            Self::Open => i18n::tr_key("review.badge_open"),
            Self::Draft => i18n::tr_key("review.badge_draft"),
            Self::Merged => i18n::tr_key("review.badge_merged"),
            Self::Closed => i18n::tr_key("review.badge_closed"),
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Open | Self::Draft => Icon::GitPullRequest,
            Self::Merged => Icon::GitMerge,
            Self::Closed => Icon::GitPullRequestClosed,
        }
    }

    fn colors(self, palette: Palette) -> (Color32, Color32, Option<Color32>) {
        match self {
            Self::Open => (palette.added_background, palette.added_text, None),
            Self::Merged => (palette.hunk_background, palette.accent, None),
            Self::Closed => (palette.removed_background, palette.removed_text, None),
            Self::Draft => (palette.panel_alt, palette.muted, Some(palette.border)),
        }
    }
}

pub(super) fn state_badge(ui: &mut Ui, pr: &PullRequest, palette: Palette) {
    let state = PrVisualState::from_pr(pr);
    let (bg, fg, border) = state.colors(palette);
    let text = state.label();
    let font = FontId::proportional(11.0);
    let galley = ui.painter().layout_no_wrap(text, font, fg);
    let icon_size = 11.0;
    let gap = 4.0;
    let pad_x = 6.0;
    let height = 18.0;
    let width = pad_x + icon_size + gap + galley.size().x + pad_x;

    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(9), bg);
    if let Some(stroke_color) = border {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(9),
            Stroke::new(1.0, stroke_color),
            egui::StrokeKind::Inside,
        );
    }
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + pad_x + icon_size * 0.5, rect.center().y),
        Vec2::splat(icon_size),
    );
    icons::image(state.icon(), fg, icon_size).paint_at(ui, icon_rect);
    ui.painter().galley(
        egui::pos2(
            icon_rect.right() + gap,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        fg,
    );
}

pub(super) fn count_badge(ui: &mut Ui, text: &str, palette: Palette) {
    let font = FontId::proportional(11.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, palette.muted);
    let height = 18.0;
    let width = (galley.size().x + 12.0).max(20.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(9), palette.panel_alt);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(9),
        Stroke::new(1.0, palette.border),
        egui::StrokeKind::Inside,
    );
    ui.painter().galley(
        egui::pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        palette.muted,
    );
}

pub(super) fn branch_chip(ui: &mut Ui, branch: &str, palette: Palette, max_width: f32) {
    egui::Frame::new()
        .fill(palette.panel_alt)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(6, 1))
        .show(ui, |ui| {
            ui.set_max_width(max_width.max(40.0));
            ui.add(
                Label::new(
                    RichText::new(branch)
                        .monospace()
                        .small()
                        .color(palette.text),
                )
                .truncate()
                .show_tooltip_when_elided(true),
            );
        });
}
