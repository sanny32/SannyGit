use super::{
    icons::{tool, ToolIcon},
    navigation::{change_navigation, conflict_navigation},
    resolution::resolution_controls,
};
use crate::{
    app::conflict::{Dialog, Layout},
    theme::Palette,
    ui::controls::menu_rows,
};
use eframe::egui::{self, Id, Key, ScrollArea, Ui};
#[derive(Clone, Copy)]
pub(super) struct ToolbarStyle {
    pub(super) palette: Palette,
    pub(super) width: f32,
    pub(super) compact: bool,
    pub(super) font_size: f32,
}

#[derive(Default)]
pub(super) struct ToolbarAction {
    pub(super) save: bool,
    pub(super) external_merge: bool,
    pub(super) ai_solve: bool,
}

pub(super) fn toolbar(
    ui: &mut Ui,
    dialog: &mut Dialog,
    palette: Palette,
    busy: bool,
    repository_active: bool,
    external_merge_configured: bool,
    ai_solver_blocker: Option<&str>,
) -> ToolbarAction {
    const BUTTONS: f32 = 16.0;
    const GAP: f32 = 2.0;
    const DIVIDER: f32 = 6.0;
    // Three dividers, the spacing within both groups and the gap before the right group.
    let space = 3.0 * DIVIDER + 18.0 * GAP + 4.0;
    let available = ((ui.available_width() - space) / BUTTONS).floor().max(38.0);
    let font = egui::TextStyle::Body.resolve(ui.style());
    const CAPTION_PADDING: f32 = 4.0;
    let (full_text, compact_text) = ui.fonts_mut(|fonts| {
        let mut caption_width = |labels: &[&str]| {
            labels
                .iter()
                .map(|label| {
                    fonts
                        .layout_no_wrap(crate::i18n::tr_msg(label), font.clone(), palette.text)
                        .size()
                        .x
                })
                .fold(0.0_f32, f32::max)
                .ceil()
        };
        let full = caption_width(&[
            "Base Changes",
            "External Merge",
            "Take Left, Right",
            "Take Right, Left",
            "AI Solver",
            "Prev. Conflict",
            "Next Conflict",
            "Merge + Right",
        ]);
        (
            full,
            caption_width(&["External", "L + Merge", "Merge + R", "L + Base", "Base + R"]),
        )
    });
    let full_width = full_text + CAPTION_PADDING;
    let compact = available < full_text * 0.78;
    let width = available.min(full_width);
    let caption_text = if compact { compact_text } else { full_text };
    let style = ToolbarStyle {
        palette,
        width,
        compact,
        font_size: font.size
            * ((width - CAPTION_PADDING).max(1.0) / caption_text.max(1.0)).min(1.0),
    };
    let right_width = 2.0 * style.width + GAP;
    let left_width = (ui.available_width() - right_width - 2.0 * GAP).max(0.0);
    ui.spacing_mut().item_spacing.x = GAP;
    ui.horizontal_centered(|ui| {
        let action = ScrollArea::horizontal()
            .id_salt("conflict.toolbar.scroll")
            .max_width(left_width)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    base_control(ui, dialog, style, busy);
                    let save = tool(
                        ui,
                        style,
                        ToolIcon::Save,
                        "Save",
                        !busy && repository_active && dialog.ready(),
                        false,
                    )
                    .on_hover_text(crate::i18n::tr_msg("Save and stage the resolved file."))
                    .on_disabled_hover_text(crate::i18n::tr_msg(if repository_active {
                        "Resolve all conflicts before saving and staging the file."
                    } else {
                        "Switch back to this file's repository to save and stage it."
                    }))
                    .clicked();
                    let external_merge_enabled =
                        !busy && repository_active && !dialog.dirty() && external_merge_configured;
                    let external_merge_disabled_help = if !external_merge_configured {
                        "Configure an external merge tool in Preferences."
                    } else if dialog.dirty() {
                        "Save or discard Conflict Solver edits before opening an external merge tool."
                    } else if !repository_active {
                        "Switch back to this file's repository to open an external merge tool."
                    } else {
                        "Wait for the current operation to finish."
                    };
                    let external_merge = tool(
                        ui,
                        style,
                        ToolIcon::ExternalMerge,
                        if style.compact {
                            "External"
                        } else {
                            "External Merge"
                        },
                        external_merge_enabled,
                        false,
                    )
                    .on_hover_text(crate::i18n::tr_msg(
                        "Open this conflict in the configured external merge tool.",
                    ))
                    .on_disabled_hover_text(crate::i18n::tr_msg(external_merge_disabled_help))
                    .clicked();
                    ui.add(egui::Separator::default().spacing(DIVIDER));
                    change_navigation(ui, dialog, style, busy);
                    ui.add(egui::Separator::default().spacing(DIVIDER));
                    resolution_controls(ui, dialog, style, busy);
                    let ai_solve = tool(
                        ui,
                        style,
                        ToolIcon::AiSolver,
                        if style.compact { "AI" } else { "AI Solver" },
                        !busy && ai_solver_blocker.is_none(),
                        false,
                    )
                    .on_hover_text(crate::i18n::tr_msg(
                        "Propose a conflict resolution draft using the configured AI provider.",
                    ))
                    .on_disabled_hover_text(crate::i18n::tr_msg(
                        ai_solver_blocker.unwrap_or("Wait for the current operation to finish."),
                    ))
                    .clicked();
                    ui.add(egui::Separator::default().spacing(DIVIDER));
                    layout_controls(ui, dialog, style, busy);
                    ToolbarAction {
                        save,
                        external_merge,
                        ai_solve,
                    }
                })
                .inner
            })
            .inner;

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            conflict_navigation(ui, dialog, style, busy);
        });
        action
    })
    .inner
}

fn base_control(ui: &mut Ui, dialog: &mut Dialog, style: ToolbarStyle, busy: bool) {
    let available = dialog
        .review
        .as_ref()
        .is_some_and(|review| review.versions[0].is_some());
    if tool(
        ui,
        style,
        ToolIcon::Base,
        if style.compact {
            "Base"
        } else {
            "Base Changes"
        },
        !busy && dialog.draft.is_none() && available,
        dialog.show_base,
    )
    .on_hover_text(crate::i18n::tr_msg(
        "Compare Left and Right with their common base. Click again to return to the merge.",
    ))
    .on_disabled_hover_text(crate::i18n::tr_msg(
        "The common base is unavailable or the Working Tree is being edited.",
    ))
    .clicked()
    {
        dialog.toggle_base();
    }
}

pub(super) fn working_tree_menu(ui: &Ui, dialog: &mut Dialog, header: egui::Rect) {
    let response = ui.interact(
        header,
        ui.make_persistent_id("conflict.working_tree.menu"),
        egui::Sense::click(),
    );
    response.context_menu(|ui| {
        menu_rows::metrics(ui);
        if let Some(draft) = &dialog.draft {
            let clean = dialog
                .comparison
                .as_ref()
                .is_some_and(|comparison| *draft == comparison.result);
            let label = crate::i18n::tr_msg("Return to Merge");
            let help = crate::i18n::tr_msg(
                "Save the result or undo manual edits to return to block selection.",
            );
            if menu_rows::row(ui, &label, clean, false, None)
                .on_disabled_hover_text(&help)
                .clicked()
            {
                dialog.draft = None;
                dialog.draft_comparison = None;
                dialog.draft_undo.clear();
                ui.close();
            }
        } else if menu_rows::row(
            ui,
            &crate::i18n::tr_msg("Edit Working Tree"),
            true,
            false,
            None,
        )
        .clicked()
        {
            dialog.begin_draft(0);
            ui.close();
        }
    });
}
pub(super) fn working_tree_caret_id() -> Id {
    Id::unique("conflict.working_tree.caret")
}

pub(super) fn start_editing_on_input(ui: &Ui, dialog: &mut Dialog) {
    let id = working_tree_caret_id();
    if !ui.is_enabled()
        || dialog.show_base
        || dialog.draft.is_some()
        || egui::Popup::is_any_open(ui.ctx())
        || !ui.memory(|memory| memory.has_focus(id))
    {
        return;
    }
    ui.memory_mut(|memory| memory.interested_in_focus(id, ui.layer_id()));
    if !ui.input(|input| {
        input.events.iter().any(|event| {
            matches!(
                event,
                egui::Event::Text(_)
                    | egui::Event::Paste(_)
                    | egui::Event::Ime(_)
                    | egui::Event::Key {
                        key: Key::Backspace | Key::Delete | Key::Enter,
                        pressed: true,
                        ..
                    }
            )
        })
    }) {
        return;
    }
    let Some(caret) = dialog.pane_caret.filter(|caret| caret.column == 2) else {
        return;
    };
    let Some(comparison) = dialog
        .draft_comparison
        .as_ref()
        .or(dialog.comparison.as_ref())
    else {
        return;
    };
    if let Some(line) = comparison
        .rows
        .get(caret.row)
        .and_then(|row| row.lines[2].as_ref())
    {
        let character = comparison.result[..line.span.start].chars().count() + caret.character;
        dialog.begin_draft(character);
    }
}

fn layout_controls(ui: &mut Ui, dialog: &mut Dialog, style: ToolbarStyle, busy: bool) {
    let enabled = !busy
        && dialog.comparison.is_some()
        && (!dialog.edits.is_empty()
            || dialog
                .review
                .as_ref()
                .is_some_and(|review| review.versions.iter().any(Option::is_some)));
    for (layout, label, tooltip) in [
        (
            Layout::OursResult,
            if style.compact {
                if dialog.show_base {
                    "L + Base"
                } else {
                    "L + Merge"
                }
            } else if dialog.show_base {
                "Left + Base"
            } else {
                "Left + Merge"
            },
            "Show Ours and Working Tree side by side.",
        ),
        (
            Layout::ThreeWay,
            "All",
            "Show Ours, Working Tree and Theirs side by side.",
        ),
        (
            Layout::ResultTheirs,
            if style.compact {
                if dialog.show_base {
                    "Base + R"
                } else {
                    "Merge + R"
                }
            } else if dialog.show_base {
                "Base + Right"
            } else {
                "Merge + Right"
            },
            "Show Working Tree and Theirs side by side.",
        ),
        (
            Layout::ResultBelow,
            if style.compact {
                "Below"
            } else if dialog.show_base {
                "Base Below"
            } else {
                "Merge Below"
            },
            "Show Working Tree below Ours and Theirs.",
        ),
    ] {
        if tool(
            ui,
            style,
            ToolIcon::Panes(layout),
            label,
            enabled,
            dialog.layout == layout,
        )
        .on_hover_text(crate::i18n::tr_msg(tooltip))
        .clicked()
        {
            dialog.layout = layout;
            dialog.scroll_y[1] = dialog.scroll_y[0];
        }
    }
}
