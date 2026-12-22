use super::{
    icons::{tool, ToolIcon},
    navigation::draft_caret_row,
    toolbar::ToolbarStyle,
};
use crate::{
    app::{
        conflict::{Dialog, Layout},
        SannyGitApp,
    },
    conflict::{Action, BlockEdit, LineChange},
    ui::controls::dialog_style::{self, DialogResponse},
};
use eframe::egui::{self, Button, Margin, RichText, Ui};
pub(super) fn can_take(dialog: &Dialog, side: usize, both: bool) -> bool {
    if dialog.show_base {
        return false;
    }
    let target = take_target(dialog);
    target.conflict.is_some()
        || target.recovered.is_some()
        || (!both && target.block_available[side])
}

pub(super) fn apply_take(dialog: &mut Dialog, side: usize, both: bool) {
    if dialog.show_base {
        return;
    }
    let draft = dialog.draft.as_deref();
    let comparison = dialog
        .draft_comparison
        .as_ref()
        .or(dialog.comparison.as_ref());
    let target = take_target(dialog);
    if let Some(draft) = draft {
        let edit = if let Some(index) = target.conflict {
            dialog
                .review
                .as_ref()
                .and_then(|review| review.draft_conflict_edit(draft, index, side, both))
        } else if let Some((index, span)) = target.recovered {
            dialog
                .review
                .as_ref()
                .and_then(|review| review.conflict_sides(index))
                .map(|sides| BlockEdit {
                    original: span,
                    replacement: crate::conflict::take_sides(sides, side, both),
                    side,
                })
        } else {
            selected_block(dialog, comparison, target.row, side)
                .and_then(|(run, span)| comparison?.block_edit(run, side, draft, span))
        };
        if let Some(edit) = edit {
            dialog.apply_draft_block(edit);
        }
    } else if let Some(index) = target.conflict {
        dialog.take_conflict_sides(index, side, both);
    } else if let Some((run, span)) = selected_block(dialog, comparison, target.row, side) {
        if let (Some(comparison), Some(original)) = (
            &dialog.comparison,
            dialog
                .review
                .as_ref()
                .and_then(|review| review.text.as_deref()),
        ) {
            if let Some(edit) = comparison.block_edit(run, side, original, span) {
                dialog.apply_block(edit);
            }
        }
    }
}

struct TakeTarget {
    row: Option<usize>,
    conflict: Option<usize>,
    recovered: Option<(usize, std::ops::Range<usize>)>,
    block_available: [bool; 2],
}

fn take_target(dialog: &Dialog) -> TakeTarget {
    let draft = dialog.draft.as_deref();
    let comparison = dialog
        .draft_comparison
        .as_ref()
        .or(dialog.comparison.as_ref());
    let draft_row = draft.and_then(|_| {
        dialog
            .draft_selection
            .as_ref()
            .map(|range| range.start)
            .or_else(|| draft_caret_row(dialog, comparison?))
    });
    let row = if draft.is_some() {
        draft_row
    } else {
        dialog.change_row
    };
    let conflict = if draft.is_none() && row.is_none() {
        dialog.selected.filter(|&index| index < dialog.edits.len())
    } else {
        row.and_then(|row| comparison?.rows.get(row)?.conflict)
    };
    let recovered = draft_row.and_then(|row| {
        let offset = comparison?.result_offset_at(row);
        dialog
            .draft_recovered_spans
            .iter()
            .enumerate()
            .find_map(|(index, span)| {
                let span = span.as_ref()?;
                (span.contains(&offset) || (span.is_empty() && span.start == offset))
                    .then_some((index, span.clone()))
            })
    });
    let block_available = [
        selected_block(dialog, comparison, row, 0).is_some(),
        selected_block(dialog, comparison, row, 1).is_some(),
    ];
    TakeTarget {
        row,
        conflict,
        recovered,
        block_available,
    }
}

fn selected_block<'a>(
    dialog: &Dialog,
    comparison: Option<&'a crate::conflict::Comparison>,
    row: Option<usize>,
    side: usize,
) -> Option<(&'a crate::conflict::Connector, std::ops::Range<usize>)> {
    if matches!(
        (dialog.layout, side),
        (Layout::OursResult, 1) | (Layout::ResultTheirs, 0)
    ) {
        return None;
    }
    let row = row?;
    let comparison = comparison?;
    let connectors = &comparison.connectors[side];
    let index = connectors.partition_point(|run| run.rows.end <= row);
    let run = connectors
        .get(index)
        .filter(|run| run.rows.contains(&row))
        .or_else(|| {
            let previous = connectors.get(index.checked_sub(1)?)?;
            let boundaries = &comparison.result_row_boundaries;
            (dialog.draft.is_some()
                && previous.change == LineChange::Removed
                && boundaries[previous.rows.start] == boundaries[row])
                .then_some(previous)
        })?;
    let target = comparison.block_target(run)?;
    (dialog.draft.is_some() || dialog.can_edit_block(&target)).then_some((run, target))
}

pub(super) fn resolution_controls(
    ui: &mut Ui,
    dialog: &mut Dialog,
    style: ToolbarStyle,
    busy: bool,
) {
    let enabled = !busy && !dialog.show_base;
    let mut choice = None;
    for (side, both, icon, label, short, tooltip) in [
        (
            0,
            true,
            ToolIcon::Take {
                first: 0,
                both: true,
            },
            "Take Left, Right",
            "L → R",
            "Take both sides for this conflict, Left first.",
        ),
        (
            0,
            false,
            ToolIcon::Take {
                first: 0,
                both: false,
            },
            "Take Left",
            "Left",
            "Take the Left (Ours) version of this block.",
        ),
        (
            1,
            false,
            ToolIcon::Take {
                first: 1,
                both: false,
            },
            "Take Right",
            "Right",
            "Take the Right (Theirs) version of this block.",
        ),
        (
            1,
            true,
            ToolIcon::Take {
                first: 1,
                both: true,
            },
            "Take Right, Left",
            "R → L",
            "Take both sides for this conflict, Right first.",
        ),
    ] {
        if tool(
            ui,
            style,
            icon,
            if style.compact { short } else { label },
            enabled && can_take(dialog, side, both),
            false,
        )
        .on_hover_text(crate::i18n::tr_msg(tooltip))
        .clicked()
        {
            choice = Some((side, both));
        }
    }
    if let Some((side, both)) = choice {
        apply_take(dialog, side, both);
    }
}
pub(super) fn confirm_action(ctx: &egui::Context, app: &mut SannyGitApp) {
    let busy = app.busy();
    let palette = app.palette();
    let Some(dialog) = &app.dialogs.conflict_dialog else {
        return;
    };
    let mut submit = false;
    let mut close = false;
    dialog_style::modal(ctx, palette, "working_tree.conflict_action").show(ctx, |ui| {
        ui.set_width(460.0);
        dialog_style::header(
            ui,
            palette,
            dialog.action.label(),
            dialog.action.description(),
        );
        dialog_style::section(ui, palette.panel, Margin::same(10), |ui| {
            ui.add(egui::Label::new(RichText::new(&dialog.path).strong()).truncate())
                .on_hover_text(&dialog.path);
            let message = crate::i18n::tr_msg(match (&dialog.review, dialog.action) {
                (Some(review), Action::Ours) if !review.stages[2] => {
                    "Ours deleted this file. Confirm to remove it and stage the deletion."
                }
                (Some(review), Action::Theirs) if !review.stages[3] => {
                    "Theirs deleted this file. Confirm to remove it and stage the deletion."
                }
                _ => "This replaces the current working copy.",
            });
            ui.allocate_ui(egui::vec2(ui.available_width(), 46.0), |ui| {
                ui.set_min_height(46.0);
                ui.label(message);
            });
        });
        dialog_style::footer(ui, palette, |ui| {
            submit = ui
                .add_enabled(
                    !busy && dialog.ready(),
                    dialog_style::primary(dialog.action.label(), palette),
                )
                .clicked();
            close = ui
                .add_enabled(!busy, Button::new(crate::i18n::tr_msg("Cancel")))
                .dialog_cancel();
        });
    });
    if submit {
        app.apply_conflict();
    } else if close {
        app.dialogs.conflict_dialog = None;
    }
}
