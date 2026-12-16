use crate::{
    models::{BranchRef, RefKind},
    theme::Palette,
    ui::controls::tooltips::TooltipResponse,
};
use eframe::egui::{self, Color32, CornerRadius, FontId, Sense, Ui, Vec2};

pub(crate) fn branch_badges(
    ui: &mut Ui,
    refs: &[BranchRef],
    head_commit: &str,
    hash: &str,
    palette: Palette,
) {
    let labels = commit_labels(refs, head_commit, hash, palette);
    let font = FontId::proportional(11.0);
    for label in labels {
        let galley = ui
            .painter()
            .layout_no_wrap(label.name, font.clone(), Color32::WHITE);
        let width = galley.size().x + 10.0;
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 16.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, CornerRadius::same(3), label.fill);
        ui.painter().galley(
            egui::pos2(rect.left() + 5.0, rect.center().y - galley.size().y * 0.5),
            galley,
            Color32::WHITE,
        );
        response.help_text(label.tip);
    }
}

struct BranchBadge {
    name: String,
    tip: String,
    fill: Color32,
}

fn commit_labels(
    refs: &[BranchRef],
    head_commit: &str,
    hash: &str,
    palette: Palette,
) -> Vec<BranchBadge> {
    let mut labels: Vec<(u8, BranchBadge)> = refs
        .iter()
        .filter(|entry| entry.hash == hash)
        .map(|entry| {
            (
                match entry.kind {
                    RefKind::Remote => 0,
                    RefKind::Local if entry.current => 1,
                    RefKind::Local => 2,
                    RefKind::Tag => 3,
                },
                BranchBadge {
                    name: entry.name.clone(),
                    tip: entry.full_name.clone(),
                    fill: badge_fill(entry.kind, palette),
                },
            )
        })
        .collect();
    if labels.is_empty() && head_commit == hash {
        labels.push((
            1,
            BranchBadge {
                name: "HEAD".to_owned(),
                tip: "HEAD".to_owned(),
                fill: palette.accent,
            },
        ));
    }
    labels.sort_by(|left, right| {
        left.0
            .cmp(&right.0)
            .then_with(|| left.1.name.cmp(&right.1.name))
    });
    labels.into_iter().map(|(_, badge)| badge).collect()
}

pub(crate) fn badge_fill(kind: RefKind, palette: Palette) -> Color32 {
    match kind {
        RefKind::Remote => Color32::from_rgb(32, 145, 78),
        RefKind::Local => palette.accent,
        RefKind::Tag => Color32::from_rgb(176, 98, 18),
    }
}
