use super::versions;
use crate::{
    app::{index_editor::Layout, Action, SannyGitApp},
    diff_edit::DiffEdit,
    i18n,
    theme::Palette,
    ui::{
        comparison_style,
        controls::icons::{self, Icon},
    },
};
use eframe::egui::{self, ScrollArea, Ui};
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
struct ToolbarStyle {
    palette: Palette,
    width: f32,
    compact: bool,
    font_size: f32,
}

#[derive(Clone, Copy)]
enum ToolIcon {
    Svg(Icon),
    Navigate { previous: bool },
    Panes(Layout),
}

#[derive(Default)]
pub(super) struct ToolbarAction {
    pub(super) refresh: bool,
    pub(super) edit: Option<(DiffEdit, BTreeSet<usize>)>,
}

pub(super) fn show(ui: &mut Ui, app: &mut SannyGitApp, palette: Palette) -> ToolbarAction {
    const BUTTONS: f32 = 11.0;
    const GAP: f32 = 2.0;
    const DIVIDER: f32 = 6.0;
    // Three dividers and gaps around the 11 buttons.
    let space = 3.0 * DIVIDER + 13.0 * GAP + 4.0;
    let available = ((ui.available_width() - space) / BUTTONS).floor().max(42.0);
    let font = egui::FontId::proportional(crate::theme::ui_font_size());
    const CAPTION_PADDING: f32 = 6.0;
    let (full_text, compact_text) = ui.fonts_mut(|fonts| {
        let mut measure = |text: String, max: &mut f32| {
            let width = fonts
                .layout_no_wrap(text, font.clone(), palette.text)
                .size()
                .x;
            *max = max.max(width);
        };
        let mut full = 0.0_f32;
        for label in [
            "File versions",
            "Changes",
            "Refresh",
            "Prev. Change",
            "Next Change",
            "HEAD + Index",
            "All",
            "Index + Tree",
        ] {
            measure(i18n::tr_msg(label), &mut full);
        }
        for key in ["toolbar.stage", "toolbar.unstage", "toolbar.discard"] {
            measure(i18n::tr_key(key), &mut full);
        }
        let mut compact = 0.0_f32;
        for label in [
            "Versions",
            "Changes",
            "Refresh",
            "Prev.",
            "Next",
            "H + Index",
            "All",
            "I + Tree",
        ] {
            measure(i18n::tr_msg(label), &mut compact);
        }
        for key in ["toolbar.stage", "toolbar.unstage", "toolbar.discard"] {
            measure(i18n::tr_key(key), &mut compact);
        }
        (full.ceil(), compact.ceil())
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

    let waiting = app.blocks_reads();
    let allows_mutate = app.allows(Action::MutateOpen);
    let Some(editor) = app.dialogs.index_editor.as_ref() else {
        return ToolbarAction::default();
    };
    let in_versions = !editor.changes;
    let loading = editor.loading();
    let has_versions = editor.versions.is_some();
    let active_file_matches = app
        .workspace
        .changes
        .get(app.workspace.selection.active)
        .is_some_and(|change| change.path == editor.path);
    let layout = editor.layout;

    let (previous_target, next_target, selected_pair, selection) =
        if let Some(versions_data) = editor.versions.as_ref().filter(|_| in_versions) {
            let visible = versions::visible_block_indices(versions_data, layout);
            let current_pos = editor
                .selected_block
                .and_then(|sel| visible.iter().position(|&idx| idx == sel));
            let prev = current_pos.and_then(|pos| pos.checked_sub(1).map(|p| visible[p]));
            let next = match current_pos {
                Some(pos) => visible.get(pos + 1).copied(),
                None => visible.first().copied(),
            };
            let (pair, patch_lines) = current_pos.map_or((None, BTreeSet::new()), |pos| {
                let block = &versions_data.comparison.blocks[visible[pos]];
                let ready = !loading && allows_mutate && active_file_matches;
                let lines = if ready {
                    versions::patch_selection(app, versions_data, block)
                } else {
                    BTreeSet::new()
                };
                (Some(block.pair), lines)
            });
            (prev, next, pair, patch_lines)
        } else {
            (None, None, None, BTreeSet::new())
        };

    let mut mode_changes = editor.changes;
    let mut next_layout = layout;
    let mut navigate_to = None;
    let mut action = ToolbarAction::default();

    ui.spacing_mut().item_spacing.x = GAP;
    ScrollArea::horizontal()
        .id_salt("index_editor.toolbar.scroll")
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                if tool(
                    ui,
                    style,
                    ToolIcon::Svg(Icon::TextFile),
                    if style.compact {
                        "Versions"
                    } else {
                        "File versions"
                    },
                    true,
                    !mode_changes,
                )
                .on_hover_text(i18n::tr_msg(
                    "Compare HEAD, Index and Working Tree side by side.",
                ))
                .clicked()
                {
                    mode_changes = false;
                }
                if tool(
                    ui,
                    style,
                    ToolIcon::Svg(Icon::List),
                    "Changes",
                    true,
                    mode_changes,
                )
                .on_hover_text(i18n::tr_msg(
                    "Show the diff view for staging individual lines and fragments.",
                ))
                .clicked()
                {
                    mode_changes = true;
                }
                action.refresh = tool(
                    ui,
                    style,
                    ToolIcon::Svg(Icon::Fetch),
                    "Refresh",
                    !waiting && !loading,
                    false,
                )
                .on_hover_text(i18n::tr_msg(
                    "Reload HEAD, Index and Working Tree versions.",
                ))
                .on_disabled_hover_text(i18n::tr_msg("Wait for the current operation to finish."))
                .clicked();

                ui.add(egui::Separator::default().spacing(DIVIDER));

                let nav_disabled_tip = if !in_versions {
                    "Available in File versions view."
                } else if !has_versions {
                    "Wait for file versions to load."
                } else {
                    "No more changes in this direction."
                };
                for (previous, label, compact_label, tooltip, target) in [
                    (
                        true,
                        "Prev. Change",
                        "Prev.",
                        "Previous change",
                        previous_target,
                    ),
                    (false, "Next Change", "Next", "Next change", next_target),
                ] {
                    if tool(
                        ui,
                        style,
                        ToolIcon::Navigate { previous },
                        if style.compact { compact_label } else { label },
                        in_versions && target.is_some(),
                        false,
                    )
                    .on_hover_text(i18n::tr_msg(tooltip))
                    .on_disabled_hover_text(i18n::tr_msg(nav_disabled_tip))
                    .clicked()
                    {
                        navigate_to = target;
                    }
                }

                ui.add(egui::Separator::default().spacing(DIVIDER));

                for (label, caption_key, icon, edit, required_pair, tooltip, select_hint) in [
                    (
                        "Stage",
                        "toolbar.stage",
                        Icon::FileCheck,
                        DiffEdit::Stage,
                        1,
                        "Stage the selected change block.",
                        "Select an unstaged change block to stage.",
                    ),
                    (
                        "Unstage",
                        "toolbar.unstage",
                        Icon::File,
                        DiffEdit::Unstage,
                        0,
                        "Unstage the selected change block.",
                        "Select a staged change block to unstage.",
                    ),
                    (
                        "Discard",
                        "toolbar.discard",
                        Icon::Discard,
                        DiffEdit::Discard,
                        1,
                        "Discard the selected change block from the working tree.",
                        "Select an unstaged change block to discard.",
                    ),
                ] {
                    let pair_matches = selected_pair == Some(required_pair);
                    let enabled = in_versions && pair_matches && !selection.is_empty();
                    let disabled_help = if !in_versions {
                        "Available in File versions view."
                    } else if !has_versions || loading {
                        "Wait for file versions to load."
                    } else if !pair_matches {
                        select_hint
                    } else {
                        "Open Changes to edit this block."
                    };
                    if tool_with_caption(
                        ui,
                        style,
                        ToolIcon::Svg(icon),
                        label,
                        Some(i18n::tr_key(caption_key)),
                        enabled,
                        false,
                    )
                    .on_hover_text(i18n::tr_msg(tooltip))
                    .on_disabled_hover_text(i18n::tr_msg(disabled_help))
                    .clicked()
                    {
                        action.edit = Some((edit, selection.clone()));
                    }
                }

                ui.add(egui::Separator::default().spacing(DIVIDER));

                let layout_enabled = in_versions && has_versions;
                let layout_disabled_help = if !in_versions {
                    "Available in File versions view."
                } else {
                    "Wait for file versions to load."
                };
                for (target_layout, label, compact_label, tooltip) in [
                    (
                        Layout::HeadIndex,
                        "HEAD + Index",
                        "H + Index",
                        "Show HEAD and Index side by side.",
                    ),
                    (
                        Layout::ThreeWay,
                        "All",
                        "All",
                        "Show HEAD, Index and Working Tree side by side.",
                    ),
                    (
                        Layout::IndexWorktree,
                        "Index + Tree",
                        "I + Tree",
                        "Show Index and Working Tree side by side.",
                    ),
                ] {
                    if tool(
                        ui,
                        style,
                        ToolIcon::Panes(target_layout),
                        if style.compact { compact_label } else { label },
                        layout_enabled,
                        in_versions && next_layout == target_layout,
                    )
                    .on_hover_text(i18n::tr_msg(tooltip))
                    .on_disabled_hover_text(i18n::tr_msg(layout_disabled_help))
                    .clicked()
                    {
                        next_layout = target_layout;
                    }
                }
            });
        });

    if let Some(editor) = app.dialogs.index_editor.as_mut() {
        editor.changes = mode_changes;
        if editor.layout != next_layout {
            editor.layout = next_layout;
            if let (Some(sel), Some(versions_data)) = (editor.selected_block, &editor.versions) {
                if !versions_data
                    .comparison
                    .blocks
                    .get(sel)
                    .is_some_and(|block| next_layout.shows_pair(block.pair))
                {
                    editor.selected_block = None;
                }
            }
        }
        if let Some(target) = navigate_to {
            editor.selected_block = Some(target);
            editor.reveal_selected = true;
        }
    }
    action
}

fn tool(
    ui: &mut Ui,
    style: ToolbarStyle,
    icon: ToolIcon,
    label: &str,
    enabled: bool,
    selected: bool,
) -> egui::Response {
    tool_with_caption(ui, style, icon, label, None, enabled, selected)
}

fn tool_with_caption(
    ui: &mut Ui,
    style: ToolbarStyle,
    icon: ToolIcon,
    label: &str,
    caption: Option<String>,
    enabled: bool,
    selected: bool,
) -> egui::Response {
    crate::ui::toolbar::toolbar_button(
        ui,
        (label, style.font_size, caption),
        enabled,
        style.palette,
        style.width,
        selected,
        |ui, rect, color| {
            let active = enabled && ui.is_enabled();
            match icon {
                ToolIcon::Svg(svg) => {
                    icons::image(svg, color, rect.width()).paint_at(ui, rect);
                }
                ToolIcon::Navigate { previous } => {
                    comparison_style::paint_nav_arrow(ui, rect, color, previous);
                }
                ToolIcon::Panes(layout) => {
                    let accent = if active { style.palette.accent } else { color };
                    paint_layout_icon(ui, rect, color, accent, layout);
                }
            }
        },
    )
}

fn paint_layout_icon(
    ui: &Ui,
    rect: egui::Rect,
    color: egui::Color32,
    accent: egui::Color32,
    layout: Layout,
) {
    let rect = rect.shrink2(egui::vec2(0.5, 3.0));
    let (columns, index_column) = match layout {
        Layout::HeadIndex => (2, 1),
        Layout::ThreeWay => (3, 1),
        Layout::IndexWorktree => (2, 0),
    };
    let width = rect.width() / columns as f32;
    for column in 0..columns {
        let left = rect.left() + column as f32 * width;
        let pane = egui::Rect::from_min_max(
            egui::pos2(left, rect.top()),
            egui::pos2(left + width, rect.bottom()),
        );
        comparison_style::paint_document_icon(
            ui,
            pane.shrink2(egui::vec2(0.5, 0.0)),
            color,
            if column == index_column {
                accent
            } else {
                color
            },
        );
    }
}
