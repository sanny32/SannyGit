mod connectors;
mod geometry;
mod overlays;
mod pane;

#[cfg(test)]
use self::geometry::draft_scroll_offset;
use self::{
    connectors::{draw_connectors, RibbonAction},
    geometry::{centered_conflict_offset, result_row, PaneViewport},
    pane::pane,
};
use super::{navigation::selected_range, start_editing_on_input, working_tree_caret_id};
use crate::{
    app::conflict::{Dialog, Layout, PaneCaret},
    conflict::{CompareRow, Comparison, InnerLineEdit, LineChange},
    theme::Palette,
};
use eframe::egui::{self, Ui};

pub(super) fn documents(ui: &mut Ui, dialog: &mut Dialog, palette: Palette) {
    start_editing_on_input(ui, dialog);
    let Some(review) = &dialog.review else {
        return;
    };
    let Some(comparison) = dialog
        .draft_comparison
        .as_ref()
        .or(dialog.comparison.as_ref())
    else {
        ui.label(crate::i18n::tr_msg(
            "This file has no editable text. Use Take Ours or Take Theirs from the file menu.",
        ));
        return;
    };
    let row_height = ui.text_style_height(&egui::TextStyle::Monospace) + 4.0;
    let jump = dialog.jump_to_row.take();
    let jump_range = jump
        .and_then(|_| selected_range(dialog, comparison))
        .cloned();

    let height = ui.available_height();
    let columns = match (
        dialog.edits.is_empty() && review.versions.iter().all(Option::is_none),
        dialog.layout,
    ) {
        (true, _) => &[2][..],
        (_, Layout::OursResult) => &[0, 2][..],
        (_, Layout::ThreeWay) => &[0, 2, 1][..],
        (_, Layout::ResultTheirs) => &[2, 1][..],
        (_, Layout::ResultBelow) => &[0, 1][..],
    };
    let navigated_position = jump.and_then(|index| {
        let row = comparison.rows.get(index)?;
        [2, 0, 1]
            .into_iter()
            .filter(|column| *column == 2 || columns.contains(column))
            .find_map(|column| {
                let line = row.lines[column].as_ref()?;
                Some((
                    PaneCaret {
                        column,
                        row: index,
                        character: 0,
                    },
                    (line.number, 1),
                ))
            })
    });
    if let Some(jump_row) = jump {
        if !dialog.pane_caret.is_some_and(|caret| caret.row == jump_row) {
            dialog.pane_caret = navigated_position.map(|(caret, _)| caret);
        }
    }
    let below = columns == [0, 1];
    let top_height = if below { (height - 8.0) / 2.0 } else { height };
    let row_count = comparison.rows.len();
    let draft_jump_offset = |height, range: &std::ops::Range<usize>| {
        let boundaries = &comparison.result_row_boundaries;
        let position = centered_conflict_offset(
            result_row(comparison, range.start)..result_row(comparison, range.end),
            result_row(comparison, row_count).saturating_add(1),
            row_height,
            height,
        ) / row_height;
        let aligned = boundaries
            .partition_point(|&value| value <= position as usize)
            .saturating_sub(1);
        (aligned as f32 + position.fract()) * row_height
    };
    let jump_offset = |height| {
        jump.map(|row| {
            jump_range.as_ref().map_or_else(
                || row.saturating_sub(2) as f32 * row_height,
                |range| centered_conflict_offset(range.clone(), row_count, row_height, height),
            )
        })
    };
    if let Some(offset) = jump_offset(top_height) {
        dialog.scroll_y = [offset; 2];
    }
    if let Some(range) = jump.and(dialog.draft_selection.as_ref()) {
        dialog.draft_navigation_offset = Some(draft_jump_offset(top_height, range));
    }
    let mut event = PaneEvent::default();
    let mut viewports = [None; 3];
    let spacing = ui.spacing().item_spacing.x;
    ui.spacing_mut().item_spacing.x = 30.0;
    ui.columns(columns.len(), |uis| {
        for (pane_ui, &column) in uis.iter_mut().zip(columns) {
            let outcome = pane(
                pane_ui,
                dialog,
                palette,
                column,
                top_height,
                dialog.scroll_y[0],
                row_height,
            );
            viewports[column] = outcome.viewport;
            event.merge(outcome);
        }
    });
    ui.spacing_mut().item_spacing.x = spacing;
    let mut ribbon_action = None;
    if let Some(comparison) = dialog
        .draft_comparison
        .as_ref()
        .or(dialog.comparison.as_ref())
    {
        for pair in columns.windows(2) {
            if let (Some(left), Some(right)) = (viewports[pair[0]], viewports[pair[1]]) {
                let (a, b) = (pair[0], pair[1]);
                let action = draw_connectors(
                    ui,
                    palette,
                    comparison,
                    (a, b),
                    [left, right],
                    row_height,
                    (!event.draft_changed).then_some(&*dialog),
                );
                ribbon_action = action.or(ribbon_action);
            }
        }
    }
    if let Some(offset) = event.scroll {
        if jump.is_none() {
            dialog.draft_navigation_offset = None;
        }
        dialog.scroll_y[0] = offset;
        if jump.is_none() {
            dialog.conflict_navigation_row = None;
        }
        ui.ctx().request_repaint();
    }
    if below {
        ui.add_space(8.0);
        let result_height = ui.available_height();
        if let Some(offset) = jump_offset(result_height) {
            dialog.scroll_y[1] = offset;
        }
        let result = pane(
            ui,
            dialog,
            palette,
            2,
            result_height,
            dialog.scroll_y[1],
            row_height,
        );
        if let Some(offset) = result.scroll {
            if jump.is_none() {
                dialog.draft_navigation_offset = None;
            }
            dialog.scroll_y[1] = offset;
            if jump.is_none() {
                dialog.conflict_navigation_row = None;
            }
            ui.ctx().request_repaint();
        }
        event.merge(result);
    }
    if let Some(row) = event.activated_row.filter(|_| dialog.draft.is_none()) {
        dialog.selected = dialog
            .comparison
            .as_ref()
            .and_then(|comparison| comparison.rows[row].conflict);
        dialog.change_row = Some(row);
        dialog.conflict_navigation_row = Some(row);
        dialog.pane_caret = event.caret;
        let id = working_tree_caret_id();
        ui.memory_mut(|memory| {
            if event.caret.is_some_and(|caret| caret.column == 2) && !dialog.show_base {
                memory.interested_in_focus(id, ui.layer_id());
                memory.request_focus(id);
            } else {
                memory.surrender_focus(id);
            }
        });
        ui.ctx().request_repaint();
    }
    if let Some(position) = event
        .cursor_position
        .or(navigated_position.map(|(_, position)| position))
    {
        if dialog.cursor_position != Some(position) {
            dialog.cursor_position = Some(position);
            ui.ctx().request_repaint();
        }
    }
    if let Some(edit) = event.inner_edit {
        dialog.apply_inner_line(edit);
        ui.ctx().request_repaint();
    } else if event.draft_changed {
        dialog.draft_text_changed();
        ui.ctx().request_repaint();
    }
    match ribbon_action {
        Some(RibbonAction::TakeConflict(index, side)) => dialog.take_conflict(index, side),
        Some(RibbonAction::UndoConflict(index)) => dialog.undo_conflict(index),
        Some(RibbonAction::EditBlock(edit)) => {
            if dialog.draft.is_some() {
                dialog.apply_draft_block(edit);
            } else {
                dialog.apply_block(edit);
            }
        }
        Some(RibbonAction::UndoBlock(index)) => {
            if dialog.draft.is_some() {
                dialog.undo_draft_block(index);
            } else {
                dialog.undo_block(index);
            }
        }
        None => {}
    }
}

#[derive(Default)]
struct PaneEvent {
    scroll: Option<f32>,
    activated_row: Option<usize>,
    caret: Option<PaneCaret>,
    cursor_position: Option<(usize, usize)>,
    viewport: Option<PaneViewport>,
    draft_changed: bool,
    inner_edit: Option<InnerLineEdit>,
}

fn pane_change(
    comparison: &Comparison,
    row: &CompareRow,
    layout: Layout,
    column: usize,
) -> Option<LineChange> {
    match (layout, column) {
        (Layout::OursResult, 2) => row.changes[0],
        (Layout::ResultTheirs, 2) => row.changes[1],
        (Layout::ResultBelow, 0 | 1) => comparison.between_sides(row),
        (_, 2) => row.changes[0].or(row.changes[1]),
        (_, side) => row.changes[side],
    }
}

fn change_style(
    palette: Palette,
    change: LineChange,
) -> (egui::Color32, egui::Color32, &'static str) {
    match change {
        LineChange::Added => (palette.added_background, palette.added_text, "+"),
        LineChange::Removed => (palette.removed_background, palette.removed_text, "−"),
        LineChange::Replaced => (palette.modified_background, palette.text, "~"),
    }
}

impl PaneEvent {
    fn merge(&mut self, other: Self) {
        self.scroll = other.scroll.or(self.scroll);
        self.activated_row = other.activated_row.or(self.activated_row);
        self.caret = other.caret.or(self.caret);
        self.cursor_position = other.cursor_position.or(self.cursor_position);
        self.draft_changed |= other.draft_changed;
        self.inner_edit = other.inner_edit.or_else(|| self.inner_edit.take());
    }
}

fn text_position(text: &str, index: usize) -> (usize, usize) {
    let mut line = 1;
    let mut column = 1;
    let mut chars = text.chars().peekable();
    for _ in 0..index {
        match chars.next() {
            Some('\n') => {
                line += 1;
                column = 1;
            }
            Some('\r') if chars.peek() == Some(&'\n') => {}
            Some(_) => column += 1,
            None => break,
        }
    }
    (line, column)
}

#[cfg(test)]
mod tests;
