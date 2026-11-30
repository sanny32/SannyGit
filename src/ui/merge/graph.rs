use super::{COMMIT_ROW_HEIGHT, GRAPH_LANE_WIDTH};
use crate::{
    app::merge::Dialog,
    models::RefKind,
    theme::Palette,
    ui::controls::{
        self,
        dialog_style::{self, DialogResponse},
        icons::Icon,
        section_header,
        tooltips::TooltipResponse,
    },
};
use eframe::egui::{self, Align, Label, Layout, RichText, ScrollArea};
use egui_extras::{Column, TableBuilder};
use std::collections::{BTreeSet, HashMap, HashSet};
pub(super) fn graph(
    ui: &mut egui::Ui,
    dialog: &mut Dialog,
    palette: Palette,
    preferences: &crate::preferences::Preferences,
    loading: bool,
) {
    let shown = dialog.visible();
    let query = dialog.filter.trim().to_lowercase();
    let Some(snapshot) = &dialog.snapshot else {
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), 340.0),
            egui::Sense::hover(),
        );
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        painter.rect_filled(rect, 0.0, palette.panel);
        painter.rect_stroke(
            rect.shrink(0.5),
            0.0,
            (1.0, palette.border),
            egui::StrokeKind::Inside,
        );
        if loading {
            let fill = palette.panel.lerp_to_gamma(palette.muted, 0.12);
            for row in 0..15 {
                if (5..10).contains(&row) {
                    continue;
                }
                let y = rect.top() + 16.0 + row as f32 * COMMIT_ROW_HEIGHT;
                let start = rect.left() + 42.0;
                let width = (rect.width() - 220.0) * [0.72, 0.94, 0.58, 0.82][row % 4];
                painter.circle_filled(egui::pos2(rect.left() + 16.0, y), 3.0, fill);
                painter.rect_filled(
                    egui::Rect::from_min_size(egui::pos2(start, y - 4.0), egui::vec2(width, 8.0)),
                    3.0,
                    fill,
                );
                painter.rect_filled(
                    egui::Rect::from_min_size(
                        egui::pos2(rect.right() - 118.0, y - 4.0),
                        egui::vec2(100.0, 8.0),
                    ),
                    3.0,
                    fill,
                );
            }
            ui.put(
                egui::Rect::from_center_size(
                    rect.center() - egui::vec2(0.0, 15.0),
                    egui::Vec2::splat(24.0),
                ),
                egui::Spinner::new().size(24.0).color(palette.accent),
            );
            painter.text(
                rect.center() + egui::vec2(0.0, 19.0),
                egui::Align2::CENTER_CENTER,
                crate::i18n::tr_msg("Loading commit graph…"),
                egui::FontId::proportional(crate::theme::ui_font_size()),
                palette.muted,
            );
        }
        return;
    };
    let commits: Vec<_> = snapshot
        .history
        .commits
        .iter()
        .filter(|commit| shown.contains(&commit.hash) && commit.matches(&query))
        .collect();
    let indices: HashMap<_, _> = commits
        .iter()
        .enumerate()
        .map(|(index, commit)| (commit.hash.as_str(), index))
        .collect();
    // Hidden branches must not leave wide, empty lanes before the commit text.
    // Keep lane positions stable while the text filter changes.
    let lanes: HashMap<_, _> = snapshot
        .history
        .commits
        .iter()
        .filter(|commit| shown.contains(&commit.hash))
        .map(|commit| commit.lane)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .enumerate()
        .map(|(column, lane)| (lane, column))
        .collect();
    let graph_width =
        (lanes.len().saturating_sub(1) as f32 * GRAPH_LANE_WIDTH + 22.0).clamp(22.0, 96.0);
    egui::Frame::new()
        .fill(palette.panel)
        .stroke((1.0, palette.border))
        .show(ui, |ui| {
            // Table stripes extend into cell spacing; clip them inside the frame.
            ui.shrink_clip_rect(ui.available_rect_before_wrap());
            // The row pitch must match graph coordinates, including at clip edges.
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 0.0);
            ui.style_mut().interaction.selectable_labels = false;
            controls::table_resize_style(ui);
            TableBuilder::new(ui)
                .id_salt((dialog.operation.id(), "commits"))
                .striped(true)
                .sense(egui::Sense::click())
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(
                    Column::initial(graph_width)
                        .range(22.0..=180.0)
                        .resizable(true),
                )
                .column(Column::remainder().clip(true))
                .column(Column::exact(134.0))
                .min_scrolled_height(338.0)
                .max_scroll_height(338.0)
                .body(|body| {
                    body.rows(COMMIT_ROW_HEIGHT, commits.len(), |mut row| {
                        let index = row.index();
                        let commit = commits[index];
                        row.set_selected(dialog.selected.as_ref() == Some(&commit.hash));
                        row.col(|ui| {
                            let (rect, response) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), COMMIT_ROW_HEIGHT),
                                egui::Sense::hover(),
                            );
                            if lanes.len().saturating_sub(1) as f32 * GRAPH_LANE_WIDTH + 22.0
                                > rect.width()
                            {
                                response.help_text(crate::i18n::tr_msg(
                                    "Drag the graph column separator to show more lanes.",
                                ));
                            }
                            let painter =
                                ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
                            let pos = |row: usize, lane: usize| {
                                egui::pos2(
                                    rect.left()
                                        + 8.0
                                        + lanes.get(&lane).copied().unwrap_or(0) as f32
                                            * GRAPH_LANE_WIDTH,
                                    rect.center().y
                                        + (row as f32 - index as f32) * COMMIT_ROW_HEIGHT,
                                )
                            };
                            if query.is_empty() {
                                for edge in &snapshot.history.edges {
                                    let child = &snapshot.history.commits[edge.child];
                                    let parent = &snapshot.history.commits[edge.parent];
                                    if let (Some(&child_row), Some(&parent_row)) = (
                                        indices.get(child.hash.as_str()),
                                        indices.get(parent.hash.as_str()),
                                    ) {
                                        if child_row <= index && parent_row >= index {
                                            let bend = pos(child_row + 1, edge.parent_lane);
                                            painter.line_segment(
                                                [pos(child_row, edge.child_lane), bend],
                                                (
                                                    1.25,
                                                    if edge.child_lane == 0 {
                                                        palette.graph_main
                                                    } else {
                                                        palette.graph_branch
                                                    },
                                                ),
                                            );
                                            painter.line_segment(
                                                [bend, pos(parent_row, edge.parent_lane)],
                                                (
                                                    1.25,
                                                    if edge.child_lane == 0 {
                                                        palette.graph_main
                                                    } else {
                                                        palette.graph_branch
                                                    },
                                                ),
                                            );
                                        }
                                    }
                                }
                            }
                            painter.circle_filled(
                                pos(index, commit.lane),
                                3.5,
                                if commit.hash == snapshot.head {
                                    palette.graph_root
                                } else {
                                    palette.graph_main
                                },
                            );
                        });
                        row.col(|ui| {
                            let refs: Vec<_> = snapshot
                                .refs
                                .iter()
                                .filter(|entry| {
                                    entry.hash == commit.hash && entry.kind != RefKind::Tag
                                })
                                .collect();
                            let mut text = egui::text::LayoutJob::default();
                            let badge = egui::TextFormat {
                                font_id: egui::FontId::proportional(crate::theme::ui_font_size()),
                                color: palette.accent,
                                background: palette.selection,
                                valign: Align::Center,
                                ..Default::default()
                            };
                            for entry in refs.iter().take(2) {
                                text.append(&format!(" {} ", entry.name), 0.0, badge.clone());
                                text.append(" ", 0.0, egui::TextFormat::default());
                            }
                            if refs.len() > 2 {
                                text.append(&format!(" +{} ", refs.len() - 2), 0.0, badge);
                            }
                            text.append(
                                commit.subject(),
                                4.0,
                                egui::TextFormat {
                                    font_id: egui::FontId::proportional(
                                        crate::theme::ui_font_size(),
                                    ),
                                    color: palette.text,
                                    valign: Align::Center,
                                    ..Default::default()
                                },
                            );
                            ui.add(Label::new(text).truncate().selectable(false));
                        });
                        row.col(|ui| {
                            ui.add(
                                Label::new(
                                    RichText::new(preferences.commit_date(&commit.date))
                                        .color(palette.muted),
                                )
                                .truncate(),
                            );
                        });
                        if row.response().clicked() {
                            dialog.selected = Some(commit.hash.clone());
                        }
                        let refs = snapshot
                            .refs
                            .iter()
                            .filter(|entry| entry.hash == commit.hash)
                            .map(|entry| entry.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", ");
                        row.response().help_text(format!(
                            "{}\n{}\n{}\n{}",
                            commit.hash, commit.author, refs, commit.message
                        ));
                    });
                });
        });
}

pub(super) fn branches(ctx: &egui::Context, dialog: &mut Dialog, palette: Palette) {
    let Some(snapshot) = &dialog.snapshot else {
        return;
    };
    dialog_style::DialogScaffold::new(dialog.operation.branches_id(), 460.0)
        .header(
            "Select shown branches",
            "Select the branches for which to show commits in the graph.",
            Icon::Branch,
        )
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(12, 10), |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                egui::Frame::new()
                    .fill(palette.panel)
                    .stroke((1.0, palette.border))
                    .inner_margin(6)
                    .show(ui, |ui| {
                        ScrollArea::both()
                            .id_salt((dialog.operation.id(), "branch.tree"))
                            .min_scrolled_height(200.0)
                            .max_height(200.0)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.checkbox(
                                    &mut dialog.include_head,
                                    crate::i18n::tr_args(
                                        "HEAD (%{hash})",
                                        &[(
                                            "hash",
                                            snapshot.head.get(..8).unwrap_or(&snapshot.head),
                                        )],
                                    ),
                                );
                                section_header(crate::i18n::tr_msg("Local Branches"))
                                    .id_salt((dialog.operation.id(), "local"))
                                    .default_open(true)
                                    .show(ui, |ui| {
                                        for entry in snapshot
                                            .refs
                                            .iter()
                                            .filter(|entry| entry.kind == RefKind::Local)
                                        {
                                            let label = format!(
                                                "{}{}{}",
                                                if entry.current { "▶ " } else { "" },
                                                entry.name,
                                                entry
                                                    .upstream
                                                    .as_ref()
                                                    .map(|upstream| format!(" → {upstream}"))
                                                    .unwrap_or_default()
                                            );
                                            branch_checkbox(
                                                ui,
                                                &mut dialog.shown,
                                                &entry.full_name,
                                                &label,
                                            );
                                        }
                                    });
                                let remotes: std::collections::BTreeSet<_> = snapshot
                                    .refs
                                    .iter()
                                    .filter(|entry| entry.kind == RefKind::Remote)
                                    .filter_map(|entry| {
                                        entry.name.split_once('/').map(|(remote, _)| remote)
                                    })
                                    .collect();
                                for remote in remotes {
                                    section_header(remote)
                                        .id_salt((dialog.operation.id(), "remote", remote))
                                        .show(ui, |ui| {
                                            for entry in snapshot.refs.iter().filter(|entry| {
                                                entry.kind == RefKind::Remote
                                                    && entry
                                                        .name
                                                        .split_once('/')
                                                        .is_some_and(|(name, _)| name == remote)
                                            }) {
                                                branch_checkbox(
                                                    ui,
                                                    &mut dialog.shown,
                                                    &entry.full_name,
                                                    &entry.name,
                                                );
                                            }
                                        });
                                }
                            });
                    });
                ui.checkbox(
                    &mut dialog.include_tracked,
                    crate::i18n::tr_msg("Include tracked remote branches"),
                );
            });
            dialog_style::section(ui, palette.panel, egui::Margin::symmetric(12, 10), |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(dialog_style::button("Close")).dialog_close() {
                        dialog.branches_open = false;
                    }
                });
            });
        });
}

fn branch_checkbox(ui: &mut egui::Ui, shown: &mut HashSet<String>, name: &str, label: &str) {
    let mut checked = shown.contains(name);
    if ui.checkbox(&mut checked, label).changed() {
        if checked {
            shown.insert(name.to_owned());
        } else {
            shown.remove(name);
        }
    }
}
