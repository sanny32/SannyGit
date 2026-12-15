use super::patch_selection;
use crate::{
    app::{index_editor::Layout, SannyGitApp},
    diff_edit::DiffEdit,
    git::index_editor::{Block, Version, Versions},
    i18n,
    theme::Palette,
    ui::comparison_style,
};
use eframe::egui::{self, Frame, Rect, RichText, ScrollArea, Sense, TextStyle, Ui};
use egui_extras::syntax_highlighting::{self, CodeTheme};
use std::{collections::BTreeSet, ops::Range};

#[derive(Default)]
pub(super) struct PaneOutcome {
    pub(super) clicked: Option<(usize, usize)>,
    pub(super) ribbon_edit: Option<(usize, DiffEdit, BTreeSet<usize>)>,
}

pub(super) struct PaneView<'a> {
    pub(super) app: &'a SannyGitApp,
    pub(super) versions: &'a Versions,
    pub(super) palette: Palette,
    pub(super) layout: Layout,
    pub(super) selection: Option<&'a Block>,
    pub(super) jump: Option<Range<usize>>,
    pub(super) ready_for_edits: bool,
    pub(super) language: &'a str,
}

pub(super) fn show(ui: &mut Ui, view: &PaneView<'_>, scroll_y: &mut f32) -> PaneOutcome {
    let PaneView {
        versions,
        palette,
        layout,
        selection,
        jump,
        language,
        ..
    } = view;
    let palette = *palette;
    let layout = *layout;
    let selection = *selection;
    let jump = jump.clone();
    let language = *language;
    const TITLES: [&str; 3] = ["HEAD", "Index", "Working Tree"];
    let columns = layout.columns();
    let row_height = ui.text_style_height(&TextStyle::Monospace).ceil() + 4.0;
    let font = TextStyle::Monospace.resolve(ui.style());
    let cell_width = ui.fonts_mut(|fonts| fonts.glyph_width(&font, 'M'));
    let viewport_height = (ui.available_height() - 30.0).max(30.0);
    let offset = jump.map_or(*scroll_y, |range| {
        comparison_style::centered_block_offset(
            range,
            versions.comparison.rows.len(),
            row_height,
            viewport_height,
        )
    });
    let code_theme = CodeTheme::from_style(ui.style());
    let sides = versions.sides();
    let mut outcome = PaneOutcome::default();
    let mut next_scroll = None;
    let mut panes = [None; 3];

    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(30.0, 0.0);
        ui.columns(columns.len(), |uis| {
            for (ui, &column) in uis.iter_mut().zip(columns) {
                let width = ui.available_width();
                comparison_style::pane_header(ui, palette, &i18n::tr_msg(TITLES[column]));
                let height = ui.available_height();
                let content_width =
                    width.max(55.0 + versions.comparison.max_columns[column] as f32 * cell_width);
                let output = Frame::new()
                    .fill(palette.editor)
                    .show(ui, |ui| {
                        ScrollArea::both()
                            .id_salt(("index-editor-pane", column))
                            .max_height(height)
                            .auto_shrink([false; 2])
                            .vertical_scroll_offset(offset)
                            .show_rows(
                                ui,
                                row_height,
                                versions.comparison.rows.len(),
                                |ui, rows| {
                                    ui.spacing_mut().item_spacing.y = 0.0;
                                    ui.set_min_width(content_width);
                                    ui.style_mut().interaction.selectable_labels = false;
                                    for index in rows {
                                        let row = &versions.comparison.rows[index];
                                        let pair =
                                            row_pair(layout, column, row.changed, selection, index);
                                        let changed = row.changed[pair];
                                        let selected_range = selection
                                            .filter(|block| {
                                                block.rows.contains(&index)
                                                    && (block.pair == column
                                                        || block.pair + 1 == column)
                                            })
                                            .map(|block| &block.rows);
                                        let (rect, response) = ui.allocate_exact_size(
                                            egui::vec2(content_width, row_height),
                                            if changed {
                                                Sense::click()
                                            } else {
                                                Sense::hover()
                                            },
                                        );
                                        let line = row.lines[column];
                                        let (fill, mark, ink) = if changed && line.is_some() {
                                            let (fill, ink, mark) = style(
                                                palette,
                                                [
                                                    row.lines[pair].is_some(),
                                                    row.lines[pair + 1].is_some(),
                                                ],
                                            );
                                            (fill, mark, ink)
                                        } else {
                                            (palette.editor, "", palette.muted)
                                        };
                                        let painter = ui.painter();
                                        if let Some(range) = selected_range {
                                            painter.rect_filled(
                                                rect,
                                                0.0,
                                                fill.lerp_to_gamma(palette.selection, 0.55),
                                            );
                                            painter.rect_filled(
                                                Rect::from_min_size(
                                                    egui::pos2(ui.clip_rect().left(), rect.top()),
                                                    egui::vec2(3.0, row_height),
                                                ),
                                                0.0,
                                                palette.accent,
                                            );
                                            for (edge, y) in [
                                                (range.start, rect.top() + 0.5),
                                                (range.end.saturating_sub(1), rect.bottom() - 0.5),
                                            ] {
                                                if index == edge {
                                                    painter.hline(
                                                        rect.x_range(),
                                                        y,
                                                        (1.0, palette.accent),
                                                    );
                                                }
                                            }
                                        } else if changed && line.is_some() {
                                            painter.rect_filled(rect, 0.0, fill);
                                        }
                                        if response.clicked() {
                                            outcome.clicked = Some((index, column));
                                        }
                                        if let Some(line) = line {
                                            if !mark.is_empty() {
                                                painter.text(
                                                    rect.left_center() + egui::vec2(8.0, 0.0),
                                                    egui::Align2::CENTER_CENTER,
                                                    mark,
                                                    font.clone(),
                                                    ink,
                                                );
                                            }
                                            painter.text(
                                                rect.left_center() + egui::vec2(43.0, 0.0),
                                                egui::Align2::RIGHT_CENTER,
                                                line + 1,
                                                font.clone(),
                                                palette.muted,
                                            );
                                            let text = &sides[column].lines()[line];
                                            let job = syntax_highlighting::highlight(
                                                ui.ctx(),
                                                ui.style(),
                                                &code_theme,
                                                text,
                                                language,
                                            );
                                            ui.scope_builder(
                                                egui::UiBuilder::new()
                                                    .max_rect(Rect::from_min_max(
                                                        rect.min + egui::vec2(52.0, 0.0),
                                                        rect.max,
                                                    ))
                                                    .layout(egui::Layout::left_to_right(
                                                        egui::Align::Center,
                                                    )),
                                                |ui| ui.add(egui::Label::new(job).extend()),
                                            );
                                        } else if index == 0 && sides[column].lines().is_empty() {
                                            placeholder(ui, rect, sides[column]);
                                        }
                                    }
                                    if versions.comparison.rows.is_empty() {
                                        let rect = ui.available_rect_before_wrap();
                                        placeholder(ui, rect, sides[column]);
                                    }
                                },
                            )
                    })
                    .inner;
                let actual = output.state.clamped_offset().y;
                panes[column] = Some((output.inner_rect, actual));
                if ui.rect_contains_pointer(output.inner_rect.expand(14.0)) {
                    next_scroll = Some(actual);
                }
            }
        });
    });

    let first_scroll = columns
        .first()
        .and_then(|&col| panes[col].map(|(_, offset)| offset))
        .unwrap_or(0.0);
    let actual = next_scroll.unwrap_or(first_scroll);
    if (*scroll_y - actual).abs() > 0.1 {
        *scroll_y = actual;
        ui.ctx().request_repaint();
    }
    outcome.ribbon_edit = draw_ribbons(ui, view, columns, panes, row_height);
    outcome
}

fn row_pair(
    layout: Layout,
    column: usize,
    changed: [bool; 2],
    selection: Option<&Block>,
    index: usize,
) -> usize {
    match (layout, column) {
        (Layout::HeadIndex, _) => 0,
        (Layout::IndexWorktree, _) => 1,
        (Layout::ThreeWay, 0) => 0,
        (Layout::ThreeWay, 2) => 1,
        (Layout::ThreeWay, _) => {
            if changed[1]
                && !selection.is_some_and(|block| block.pair == 0 && block.rows.contains(&index))
            {
                1
            } else {
                0
            }
        }
    }
}

fn placeholder(ui: &mut Ui, rect: Rect, side: &Version) {
    let label = match side {
        Version::Missing => "File absent in this version",
        Version::Unsupported => "Text preview unavailable for this version",
        Version::Text(_) => "Empty file",
    };
    ui.put(
        rect,
        egui::Label::new(RichText::new(i18n::tr_msg(label)).weak()).truncate(),
    );
}

fn style(palette: Palette, present: [bool; 2]) -> (egui::Color32, egui::Color32, &'static str) {
    match present {
        [false, true] => (palette.added_background, palette.added_text, "+"),
        [true, false] => (palette.removed_background, palette.removed_text, "−"),
        _ => (palette.modified_background, palette.text, "~"),
    }
}

fn draw_ribbons(
    ui: &Ui,
    view: &PaneView<'_>,
    columns: &[usize],
    panes: [Option<(Rect, f32)>; 3],
    row_height: f32,
) -> Option<(usize, DiffEdit, BTreeSet<usize>)> {
    let PaneView {
        app,
        versions,
        palette,
        selection,
        ready_for_edits,
        ..
    } = *view;
    let mut ribbon_edit = None;
    for pair_cols in columns.windows(2) {
        let pair = pair_cols[0];
        let (Some((left, left_offset)), Some((right, right_offset))) =
            (panes[pair_cols[0]], panes[pair_cols[1]])
        else {
            continue;
        };
        let gap = Rect::from_min_max(
            egui::pos2(left.right(), left.top().max(right.top())),
            egui::pos2(right.left(), left.bottom().min(right.bottom())),
        )
        .intersect(ui.clip_rect());
        if !gap.is_positive() {
            continue;
        }
        let painter = ui.painter().with_clip_rect(gap);
        let origins = [left.top() - left_offset, right.top() - right_offset];
        for (block_index, block) in versions
            .comparison
            .blocks
            .iter()
            .enumerate()
            .filter(|(_, block)| block.pair == pair)
        {
            let start = block.rows.start as f32 * row_height;
            let end = block.rows.end as f32 * row_height;
            if origins
                .iter()
                .all(|origin| origin + end < gap.top() || origin + start > gap.bottom())
            {
                continue;
            }
            let present = [0, 1].map(|side| {
                versions.comparison.rows[block.rows.clone()]
                    .iter()
                    .any(|row| row.lines[pair + side].is_some())
            });
            let bands = [0, 1].map(|side| {
                let top = origins[side] + start;
                [
                    top,
                    if present[side] {
                        origins[side] + end
                    } else {
                        top + 1.0
                    },
                ]
            });
            let mut fill = style(palette, present).0;
            if selection
                .is_some_and(|selected| selected.pair == pair && selected.rows == block.rows)
            {
                fill = fill.lerp_to_gamma(palette.selection, 0.55);
            }
            comparison_style::ribbon(&painter, (left.right(), right.left()), bands, fill);

            if !ready_for_edits {
                continue;
            }
            let lines = patch_selection(app, versions, block);
            if lines.is_empty() {
                continue;
            }
            let (id_tag, label, toward_right, edit) = if pair == 0 {
                (
                    "index_editor.unstage_block",
                    "Unstage this block",
                    Some(true),
                    DiffEdit::Unstage,
                )
            } else {
                (
                    "index_editor.stage_block",
                    "Stage this block",
                    Some(false),
                    DiffEdit::Stage,
                )
            };
            if comparison_style::ribbon_button(
                ui,
                palette,
                gap,
                bands,
                (id_tag, pair, block_index),
                label,
                toward_right,
            ) {
                ribbon_edit = Some((block_index, edit, lines));
            }
        }
    }
    ribbon_edit
}
