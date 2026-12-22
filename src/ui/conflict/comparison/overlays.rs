use crate::{
    app::conflict::{Dialog, FindState, Layout},
    conflict::{Comparison, InnerLineEdit, LineChange},
    theme::Palette,
    ui::controls::menu_rows,
};
use eframe::egui::{self, Color32, Galley, Pos2, Rect, Shape, Ui};
use std::ops::Range;

pub(super) fn row_has_find_match(find: &FindState, row: usize, column: usize) -> bool {
    if !find.open || find.matches.is_empty() {
        return false;
    }
    let start = find.matches.partition_point(|found| found.row < row);
    find.matches[start..]
        .iter()
        .take_while(|found| found.row == row)
        .any(|found| found.column == column)
}

pub(super) fn row_has_inner_changes(
    comparison: &Comparison,
    layout: Layout,
    row_index: usize,
    column: usize,
) -> bool {
    let Some(row) = comparison.rows.get(row_index) else {
        return false;
    };
    if row.marker {
        return false;
    }
    match (layout, column) {
        (Layout::ResultBelow, 0 | 1) => comparison.between_sides(row) == Some(LineChange::Replaced),
        (Layout::OursResult, 2) => row.changes[0] == Some(LineChange::Replaced),
        (Layout::ResultTheirs, 2) => row.changes[1] == Some(LineChange::Replaced),
        (_, 2) => {
            row.changes[0] == Some(LineChange::Replaced)
                || row.changes[1] == Some(LineChange::Replaced)
        }
        (_, side) => row.changes[side] == Some(LineChange::Replaced),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn collect_find_shapes(
    shapes: &mut Vec<Shape>,
    palette: Palette,
    find: &FindState,
    row: usize,
    column: usize,
    galley: &Galley,
    origin: Pos2,
    row_y: Range<f32>,
) {
    if !find.open || find.matches.is_empty() {
        return;
    }
    let start = find.matches.partition_point(|found| found.row < row);
    for (offset, found) in find.matches[start..]
        .iter()
        .take_while(|found| found.row == row)
        .enumerate()
    {
        if found.column != column {
            continue;
        }
        let match_index = start + offset;
        let rect = char_span_rect(galley, origin, &found.char_range, row_y.clone());
        let is_active = find.active == Some(match_index);
        let fill = if is_active {
            palette.warning.gamma_multiply(0.45)
        } else {
            palette.warning.gamma_multiply(0.22)
        };
        shapes.push(Shape::rect_filled(rect, 2.0, fill));
        if is_active {
            shapes.push(Shape::rect_stroke(
                rect,
                2.0,
                (1.0, palette.warning),
                egui::StrokeKind::Inside,
            ));
        }
    }
}

pub(super) fn paint_whitespace(
    painter: &egui::Painter,
    palette: Palette,
    font: &egui::FontId,
    text: &str,
    galley: &Galley,
    origin: Pos2,
    center_y: f32,
) {
    let color = palette.muted.gamma_multiply(0.75);
    for (char_idx, ch) in text.chars().enumerate() {
        if ch != ' ' && ch != '\t' {
            continue;
        }
        let left = galley
            .pos_from_cursor(egui::text::CCursor::new(char_idx))
            .left();
        let right = galley
            .pos_from_cursor(egui::text::CCursor::new(char_idx + 1))
            .left();
        if ch == ' ' {
            painter.text(
                Pos2::new(origin.x + (left + right) * 0.5, center_y),
                egui::Align2::CENTER_CENTER,
                "·",
                font.clone(),
                color,
            );
        } else {
            painter.text(
                Pos2::new(origin.x + left + 1.0, center_y),
                egui::Align2::LEFT_CENTER,
                "→",
                font.clone(),
                color,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn collect_and_interact_inner_changes(
    ui: &Ui,
    shapes: &mut Vec<Shape>,
    palette: Palette,
    dialog: &Dialog,
    comparison: &Comparison,
    row_index: usize,
    column: usize,
    galley: &Galley,
    origin: Pos2,
    row_y: Range<f32>,
    row_response: &egui::Response,
) -> Option<InnerLineEdit> {
    let fill = palette
        .modified_background
        .lerp_to_gamma(palette.accent, 0.28);
    let mut applied = None;

    let mut context_edits: Vec<(usize, InnerLineEdit)> = Vec::new();
    let pointer = ui.input(|input| input.pointer.hover_pos());
    let double_clicked = ui.input(|input| {
        input
            .pointer
            .button_double_clicked(egui::PointerButton::Primary)
    });

    if column < 2 {
        let highlight_changes = if dialog.layout == Layout::ResultBelow {
            comparison.between_sides_inner_changes(row_index)
        } else {
            comparison.inner_line_changes(row_index, column)
        };
        for change in &highlight_changes {
            let chars = if dialog.layout == Layout::ResultBelow && column == 1 {
                &change.result_chars
            } else {
                &change.side_chars
            };
            push_inner_span(shapes, galley, origin, chars, row_y.clone(), fill, None);
        }

        if !dialog.show_base && ui.is_enabled() {
            let apply_changes = comparison.inner_line_changes(row_index, column);
            for change in &apply_changes {
                let Some(edit) = comparison.inner_line_edit(row_index, column, change) else {
                    continue;
                };
                let rect = char_span_rect(galley, origin, &change.side_chars, row_y.clone());
                let hit = rect.expand2(egui::vec2(3.0, 0.0));
                let hovered = pointer.is_some_and(|pos| hit.contains(pos));
                if hovered {
                    push_inner_span(
                        shapes,
                        galley,
                        origin,
                        &change.side_chars,
                        row_y.clone(),
                        fill,
                        Some(palette.accent),
                    );
                    if double_clicked {
                        applied = Some(edit.clone());
                    }
                    context_edits.push((column, edit));
                } else if context_edits.is_empty() {
                    context_edits.push((column, edit));
                }
            }
        }
    } else {
        let sides: &[usize] = match dialog.layout {
            Layout::OursResult => &[0],
            Layout::ResultTheirs => &[1],
            Layout::ThreeWay | Layout::ResultBelow => &[0, 1],
        };
        for &side in sides {
            let changes = comparison.inner_line_changes(row_index, side);
            for change in &changes {
                push_inner_span(
                    shapes,
                    galley,
                    origin,
                    &change.result_chars,
                    row_y.clone(),
                    fill,
                    None,
                );
                if !dialog.show_base && ui.is_enabled() {
                    if let Some(edit) = comparison.inner_line_edit(row_index, side, change) {
                        let rect =
                            char_span_rect(galley, origin, &change.result_chars, row_y.clone());
                        let hit = rect.expand2(egui::vec2(3.0, 0.0));
                        let hovered = pointer.is_some_and(|pos| hit.contains(pos));
                        if hovered || !context_edits.iter().any(|(s, _)| *s == side) {
                            if hovered {
                                context_edits.retain(|(s, _)| *s != side);
                            }
                            context_edits.push((side, edit));
                        }
                    }
                }
            }
        }
    }

    if !context_edits.is_empty() && !dialog.show_base && ui.is_enabled() {
        row_response.context_menu(|ui| {
            menu_rows::metrics(ui);
            for (side, edit) in &context_edits {
                let label = crate::i18n::tr_msg(if *side == 0 {
                    "Apply Inner-Line Change from Ours"
                } else {
                    "Apply Inner-Line Change from Theirs"
                });
                if menu_rows::row(ui, &label, true, false, None).clicked() {
                    applied = Some(edit.clone());
                    ui.close();
                }
            }
        });
    }

    applied
}

#[allow(clippy::too_many_arguments)]
pub(super) fn collect_draft_overlays(
    ui: &Ui,
    bg_shapes: &mut Vec<Shape>,
    palette: Palette,
    layout: Layout,
    show_whitespace: bool,
    find: &FindState,
    comparison: &Comparison,
    editor: &egui::text_edit::TextEditOutput,
    first_visible_line: usize,
) {
    let bounds = editor.response.rect.intersect(ui.clip_rect());
    let ws_painter = ui.painter().with_clip_rect(bounds);
    let font = egui::TextStyle::Monospace.resolve(ui.style());
    let rows = &editor.galley.rows;
    let first_aligned = comparison
        .result_row_boundaries
        .partition_point(|&number| number < first_visible_line);
    let mut comp_rows = comparison.rows[first_aligned.min(comparison.rows.len())..]
        .iter()
        .enumerate()
        .filter(|(_, row)| row.lines[2].is_some());

    for galley_row in rows.iter().skip(first_visible_line) {
        let rect = galley_row.rect().translate(editor.galley_pos.to_vec2());
        if rect.top() >= bounds.bottom() {
            break;
        }
        let Some((rel_idx, comp_row)) = comp_rows.next() else {
            break;
        };
        let row_index = first_aligned.min(comparison.rows.len()) + rel_idx;
        let Some(line) = comp_row.lines[2].as_ref() else {
            continue;
        };
        let text = &comparison.result[line.span.clone()];
        let needs_ws = show_whitespace && text.contains([' ', '\t']);
        let needs_find = row_has_find_match(find, row_index, 2);
        let needs_inner = row_has_inner_changes(comparison, layout, row_index, 2);
        if !needs_ws && !needs_find && !needs_inner {
            continue;
        }
        let line_galley = ui
            .painter()
            .layout_no_wrap(text.to_owned(), font.clone(), palette.text);
        let origin = Pos2::new(rect.left(), rect.top());
        if needs_inner {
            let fill = palette
                .modified_background
                .lerp_to_gamma(palette.accent, 0.28);
            let sides: &[usize] = match layout {
                Layout::OursResult => &[0],
                Layout::ResultTheirs => &[1],
                Layout::ThreeWay | Layout::ResultBelow => &[0, 1],
            };
            for &side in sides {
                for change in comparison.inner_line_changes(row_index, side) {
                    push_inner_span(
                        bg_shapes,
                        &line_galley,
                        origin,
                        &change.result_chars,
                        rect.top()..rect.bottom(),
                        fill,
                        None,
                    );
                }
            }
        }
        if needs_find {
            collect_find_shapes(
                bg_shapes,
                palette,
                find,
                row_index,
                2,
                &line_galley,
                origin,
                rect.top()..rect.bottom(),
            );
        }
        if needs_ws {
            paint_whitespace(
                &ws_painter,
                palette,
                &font,
                text,
                &line_galley,
                origin,
                rect.center().y,
            );
        }
    }
}

fn push_inner_span(
    shapes: &mut Vec<Shape>,
    galley: &Galley,
    origin: Pos2,
    chars: &Range<usize>,
    row_y: Range<f32>,
    fill: Color32,
    stroke: Option<Color32>,
) {
    let rect = char_span_rect(galley, origin, chars, row_y);
    shapes.push(Shape::rect_filled(rect, 2.0, fill));
    if let Some(stroke_color) = stroke {
        shapes.push(Shape::rect_stroke(
            rect,
            2.0,
            (1.0, stroke_color),
            egui::StrokeKind::Inside,
        ));
    }
}

fn char_span_rect(galley: &Galley, origin: Pos2, chars: &Range<usize>, row_y: Range<f32>) -> Rect {
    let start_x = galley
        .pos_from_cursor(egui::text::CCursor::new(chars.start))
        .left();
    let end_x = galley
        .pos_from_cursor(egui::text::CCursor::new(chars.end))
        .left();
    let min_x = origin.x + start_x;
    let max_x = (origin.x + end_x).max(min_x + 2.0);
    Rect::from_min_max(
        Pos2::new(min_x, row_y.start + 1.0),
        Pos2::new(max_x, row_y.end - 1.0),
    )
}
