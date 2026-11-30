use super::{change_style, geometry::PaneViewport};
use crate::{
    app::conflict::{Dialog, Layout},
    conflict::{BlockEdit, Comparison, LineChange},
    theme::Palette,
    ui::controls::icons::{self, Icon},
};
use eframe::egui::{self, Ui};
pub(super) enum RibbonAction {
    TakeConflict(usize, usize),
    UndoConflict(usize),
    EditBlock(BlockEdit),
    UndoBlock(usize),
}

pub(super) fn draw_connectors(
    ui: &Ui,
    palette: Palette,
    comparison: &Comparison,
    columns: (usize, usize),
    panes: [PaneViewport; 2],
    row_height: f32,
    dialog: Option<&Dialog>,
) -> Option<RibbonAction> {
    let [left, right] = panes;
    let (a, b) = columns;
    let clip = egui::Rect::from_min_max(
        egui::pos2(left.rect.right(), left.rect.top().max(right.rect.top())),
        egui::pos2(
            right.rect.left(),
            left.rect.bottom().min(right.rect.bottom()),
        ),
    )
    .intersect(ui.clip_rect());
    if !clip.is_positive() {
        return None;
    }
    let painter = ui.painter().with_clip_rect(clip);
    let first = panes
        .iter()
        .map(|pane| {
            let row = (pane.offset / row_height).floor() as usize;
            if pane.draft {
                comparison
                    .result_row_boundaries
                    .partition_point(|&boundary| boundary < row)
            } else {
                row
            }
        })
        .min()
        .unwrap_or(0);
    let last = panes
        .iter()
        .map(|pane| {
            let row = ((pane.offset + pane.rect.height()) / row_height).ceil() as usize;
            if pane.draft {
                comparison
                    .result_row_boundaries
                    .partition_point(|&boundary| boundary <= row)
            } else {
                row
            }
        })
        .max()
        .unwrap_or(0)
        .saturating_add(1)
        .min(comparison.rows.len());
    let side = if a == 2 || b == 2 { a.min(b) } else { 2 };
    let runs = &comparison.connectors[side];
    let controls = dialog.filter(|dialog| side < 2 && !dialog.show_base);
    let mut action = None;
    let mut shown_conflict = None;
    for run in runs
        .iter()
        .skip(runs.partition_point(|run| run.rows.end <= first))
    {
        if run.rows.start >= last {
            break;
        }
        let start = run.rows.start;
        let end = run.rows.end;
        let change = run.change;
        let occupied = [a, b].map(|column| {
            let present = if side < 2 {
                match change {
                    LineChange::Added => column == 2,
                    LineChange::Removed => column != 2,
                    LineChange::Replaced => true,
                }
            } else {
                match change {
                    LineChange::Added => column == 1,
                    LineChange::Removed => column == 0,
                    LineChange::Replaced => true,
                }
            };
            start..if present { end } else { start }
        });
        let bands: [[f32; 2]; 2] = std::array::from_fn(|side| {
            let range = &occupied[side];
            let top = panes[side].row_y(range.start, comparison, row_height);
            [
                top,
                panes[side]
                    .row_y(range.end, comparison, row_height)
                    .max(top + 1.0),
            ]
        });
        let fill = change_style(palette, change).0;
        let points = (0..=12)
            .map(|step| {
                let t = step as f32 / 12.0;
                let eased = t * t * (3.0 - 2.0 * t);
                let x = egui::lerp(left.rect.right()..=right.rect.left(), t);
                let top = egui::lerp(bands[0][0]..=bands[1][0], eased);
                let bottom = egui::lerp(bands[0][1]..=bands[1][1], eased);
                egui::epaint::BandPoint::new(x, top..=bottom)
            })
            .collect();
        painter.add(egui::epaint::BandShape::filled(points, fill));
        let Some(dialog) = controls else {
            continue;
        };
        if let Some(index) = run.conflict {
            if shown_conflict == Some(index)
                || (dialog.draft.is_none()
                    && dialog
                        .conflict_undo
                        .get(index)
                        .and_then(Option::as_ref)
                        .is_some_and(|undo| undo.side == side || dialog.layout != Layout::ThreeWay))
            {
                continue;
            }
            shown_conflict = Some(index);
            if ribbon_button(
                ui,
                palette,
                clip,
                bands,
                ("take_conflict", side, index),
                if side == 0 {
                    "Take Ours for this conflict"
                } else {
                    "Take Theirs for this conflict"
                },
                Some(a != 2),
            ) {
                action = if let Some(draft) = &dialog.draft {
                    dialog
                        .review
                        .as_ref()
                        .and_then(|review| review.draft_conflict_edit(draft, index, side, false))
                        .map(RibbonAction::EditBlock)
                } else {
                    Some(RibbonAction::TakeConflict(index, side))
                };
            }
        } else if let Some(target) = comparison
            .block_target(run)
            .filter(|target| dialog.draft.is_some() || dialog.can_edit_block(target))
        {
            if ribbon_button(
                ui,
                palette,
                clip,
                bands,
                ("apply_block", side, start),
                if side == 0 {
                    "Apply Ours to this block"
                } else {
                    "Apply Theirs to this block"
                },
                Some(a != 2),
            ) {
                if let Some(edit) = dialog
                    .draft
                    .as_deref()
                    .or_else(|| {
                        dialog
                            .review
                            .as_ref()
                            .and_then(|review| review.text.as_deref())
                    })
                    .and_then(|text| comparison.block_edit(run, side, text, target))
                {
                    action = Some(RibbonAction::EditBlock(edit));
                }
            }
        }
    }

    if let Some(dialog) = controls {
        let undo_bands = |rows: &std::ops::Range<usize>| {
            panes.map(|pane| {
                let first = rows.start.min(comparison.rows.len().saturating_sub(1));
                let top = pane.row_y(first, comparison, row_height);
                [
                    top,
                    pane.row_y(rows.end, comparison, row_height)
                        .max(top + row_height),
                ]
            })
        };
        if dialog.draft.is_some() {
            for (index, undo) in dialog.draft_undo.iter().enumerate() {
                if (undo.side == side || dialog.layout != Layout::ThreeWay)
                    && ribbon_button(
                        ui,
                        palette,
                        clip,
                        undo_bands(&comparison.rows_for_result_span(&undo.span)),
                        ("undo_draft_block", side, index),
                        "Undo the edit to this block",
                        None,
                    )
                {
                    action = Some(RibbonAction::UndoBlock(index));
                }
            }
            return action;
        }
        for (index, undo) in dialog.conflict_undo.iter().enumerate() {
            let Some(rows) = comparison.conflict_rows.get(index) else {
                continue;
            };
            if undo
                .as_ref()
                .is_some_and(|undo| undo.side == side || dialog.layout != Layout::ThreeWay)
                && ribbon_button(
                    ui,
                    palette,
                    clip,
                    undo_bands(rows),
                    ("undo_conflict", side, index),
                    "Undo the choice for this conflict",
                    None,
                )
            {
                action = Some(RibbonAction::UndoConflict(index));
            }
        }
        for (index, (edit, rows)) in dialog
            .block_edits
            .iter()
            .zip(&comparison.applied_rows)
            .enumerate()
        {
            if (edit.side == side || dialog.layout != Layout::ThreeWay)
                && ribbon_button(
                    ui,
                    palette,
                    clip,
                    undo_bands(rows),
                    ("undo_block", side, index),
                    "Undo the edit to this block",
                    None,
                )
            {
                action = Some(RibbonAction::UndoBlock(index));
            }
        }
    }
    action
}

fn ribbon_button(
    ui: &Ui,
    palette: Palette,
    clip: egui::Rect,
    bands: [[f32; 2]; 2],
    id: (&'static str, usize, usize),
    label: &str,
    toward_right: Option<bool>,
) -> bool {
    let middle = |edge| (bands[0][edge] + bands[1][edge]) / 2.0;
    let top = middle(0).max(clip.top());
    let bottom = middle(1).min(clip.bottom());
    let size = 17.0;
    if bottom <= top || clip.width() < size || clip.height() < size {
        return false;
    }
    let y = ((top + bottom) / 2.0).clamp(clip.top() + size / 2.0, clip.bottom() - size / 2.0);
    let rect =
        egui::Rect::from_center_size(egui::pos2(clip.center().x, y), egui::Vec2::splat(size));
    let label = crate::i18n::tr_msg(label);
    let response = ui.interact(rect, ui.make_persistent_id(id), egui::Sense::click());
    let info = label.clone();
    let enabled = response.enabled();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, info.clone()));
    let fill = if response.hovered() || response.has_focus() {
        palette.selection
    } else {
        palette.panel_alt
    };
    ui.painter().rect_filled(rect, 3.0, fill);
    let stroke = if response.has_focus() {
        palette.accent
    } else {
        palette.border
    };
    ui.painter()
        .rect_stroke(rect, 3.0, (1.0, stroke), egui::StrokeKind::Inside);
    let color = if response.enabled() {
        palette.text
    } else {
        palette.muted
    };
    let image = if let Some(right) = toward_right {
        let angle = if right {
            -std::f32::consts::FRAC_PI_2
        } else {
            std::f32::consts::FRAC_PI_2
        };
        icons::image(Icon::Chevron, color, 14.0).rotate(angle, egui::vec2(0.5, 0.5))
    } else {
        icons::image(Icon::Fetch, color, 12.0)
    };
    image.paint_at(ui, rect.shrink(2.0));
    response.on_hover_text(label).clicked()
}
