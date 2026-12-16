use super::{age_color, format_date, ROW_HEIGHT};
use crate::{app::blame::BlameWindow, i18n, theme::Palette};
use eframe::egui::{self, Frame, Margin, RichText, ScrollArea, Sense, TextStyle, Ui};

pub(super) fn show(ui: &mut Ui, window: &mut BlameWindow, palette: Palette, date_pattern: &str) {
    if window.loading() && window.result.is_none() {
        ui.centered_and_justified(|ui| {
            ui.label(RichText::new(i18n::tr_key("blame.loading")).color(palette.muted));
        });
        return;
    }
    let Some(result) = window.result.as_ref() else {
        ui.centered_and_justified(|ui| {
            ui.label(RichText::new(i18n::tr_key("blame.empty")).color(palette.muted));
        });
        return;
    };

    let filter_lower = window.filter.trim().to_lowercase();
    let visible_indices: Vec<usize> = result
        .lines
        .iter()
        .enumerate()
        .filter(|(_, line)| {
            if filter_lower.is_empty() {
                return true;
            }
            if line.content.to_lowercase().contains(&filter_lower)
                || line.oid.to_lowercase().starts_with(&filter_lower)
            {
                return true;
            }
            result.commits.get(&line.oid).is_some_and(|c| {
                c.author.to_lowercase().contains(&filter_lower)
                    || c.summary.to_lowercase().contains(&filter_lower)
            })
        })
        .map(|(i, _)| i)
        .collect();

    Frame::new()
        .fill(palette.header)
        .stroke((1.0, palette.border))
        .inner_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                for (width, key) in [
                    (72.0, "blame.col_commit"),
                    (120.0, "blame.col_author"),
                    (84.0, "blame.col_date"),
                    (48.0, "blame.col_line"),
                ] {
                    ui.add_sized(
                        [width, 16.0],
                        egui::Label::new(
                            RichText::new(i18n::tr_key(key))
                                .strong()
                                .color(palette.muted),
                        ),
                    );
                }
                ui.label(
                    RichText::new(i18n::tr_key("blame.col_code"))
                        .strong()
                        .color(palette.muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let shown = visible_indices.len().to_string();
                    let total = result.lines.len().to_string();
                    ui.label(
                        RichText::new(i18n::tr_args(
                            "blame.lines_count",
                            &[("shown", &shown), ("total", &total)],
                        ))
                        .color(palette.muted),
                    );
                    if result.truncated {
                        ui.label(
                            RichText::new(i18n::tr_key("blame.truncated")).color(palette.warning),
                        );
                    }
                });
            });
        });

    let selected_oid = window
        .selected_line
        .and_then(|idx| result.lines.get(idx))
        .map(|line| line.oid.as_str());
    let mono = TextStyle::Monospace.resolve(ui.style());

    ScrollArea::both()
        .id_salt("blame.lines")
        .auto_shrink([false, false])
        .show_rows(ui, ROW_HEIGHT, visible_indices.len(), |ui, row_range| {
            for row_pos in row_range {
                let idx = visible_indices[row_pos];
                let line = &result.lines[idx];
                let commit = result.commits.get(&line.oid);
                let is_selected = window.selected_line == Some(idx);
                let is_same_commit = !is_selected && selected_oid == Some(line.oid.as_str());
                let (rect, response) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width().max(640.0), ROW_HEIGHT),
                    Sense::click(),
                );
                let bg = if is_selected {
                    palette.selection
                } else if is_same_commit || response.hovered() {
                    palette.hover
                } else if row_pos % 2 == 1 {
                    palette.panel_alt
                } else {
                    palette.panel
                };
                ui.painter().rect_filled(rect, 0.0, bg);
                if let Some(c) = commit {
                    let strip_color = if c.is_uncommitted {
                        palette.warning
                    } else {
                        age_color(c.author_time, result.min_time, result.max_time, palette)
                    };
                    let strip = egui::Rect::from_min_size(rect.min, egui::vec2(4.0, rect.height()));
                    ui.painter().rect_filled(strip, 0.0, strip_color);
                }

                let mut child = ui
                    .new_child(egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(8.0, 0.0))));
                child.horizontal(|ui| {
                    let short = commit.map_or("-------", |c| c.short_oid());
                    let author = commit.map_or("", |c| {
                        if c.is_uncommitted {
                            "*"
                        } else {
                            c.author.as_str()
                        }
                    });
                    let date = commit
                        .filter(|c| !c.is_uncommitted)
                        .map(|c| format_date(c.author_time, date_pattern))
                        .unwrap_or_default();
                    ui.add_sized(
                        [72.0, ROW_HEIGHT],
                        egui::Label::new(
                            RichText::new(short)
                                .font(mono.clone())
                                .color(palette.accent),
                        )
                        .selectable(false),
                    );
                    ui.add_sized(
                        [120.0, ROW_HEIGHT],
                        egui::Label::new(RichText::new(author).color(palette.muted))
                            .selectable(false),
                    );
                    ui.add_sized(
                        [84.0, ROW_HEIGHT],
                        egui::Label::new(RichText::new(date).color(palette.muted))
                            .selectable(false),
                    );
                    ui.add_sized(
                        [48.0, ROW_HEIGHT],
                        egui::Label::new(
                            RichText::new(line.line_no.to_string())
                                .font(mono.clone())
                                .color(palette.muted),
                        )
                        .selectable(false),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(&line.content)
                                .font(mono.clone())
                                .color(palette.text),
                        )
                        .selectable(false),
                    );
                });
                if response.clicked() {
                    window.selected_line = Some(idx);
                }
            }
        });
}
