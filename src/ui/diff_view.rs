mod fragment;
mod header;
mod render;
mod sections;

pub use self::render::{render_preview, render_side_by_side};
use self::{
    header::{conflict_bar, file_header, line_action},
    render::{render_preview_with, render_side_by_side_with, DisplayOptions},
};
use super::controls::{icons::Icon, tooltips::TooltipResponse};
use crate::{
    app::SannyGitApp,
    diff_edit::DiffEdit,
    models::{ChangeKind, DiffLine},
};
use eframe::egui::{Align, Layout, RichText, Ui, Vec2};
use std::collections::BTreeSet;

pub fn show(ui: &mut Ui, app: &mut SannyGitApp) {
    let palette = app.palette();
    ui.spacing_mut().item_spacing.y = 0.0;
    let index = app.workspace.selection.active;
    let Some(change) = app.workspace.changes.get(index) else {
        super::header(ui, super::WORKSPACE_HEADER_HEIGHT, palette, |ui| {
            ui.label(
                RichText::new(crate::i18n::tr_msg("Changes"))
                    .family(crate::theme::semibold_family()),
            );
        });
        return;
    };
    let path = change.path.clone();
    let conflicted = change.kind == ChangeKind::Conflicted;
    let has_repository = app
        .repository_list
        .repositories
        .get(app.repository_list.selected_repository)
        .is_some();
    let external_diff_reason = if !app.settings.preferences.external_diff_tool.is_configured() {
        Some("Configure an external diff tool in Preferences")
    } else if !has_repository || app.blocks_reads() {
        Some("Wait for the current operation to finish")
    } else {
        None
    };
    let external_merge_reason = conflicted.then(|| {
        if !app.settings.preferences.external_merge_tool.is_configured() {
            Some("Configure an external merge tool in Preferences")
        } else if !has_repository || app.busy() {
            Some("Wait for the current operation to finish")
        } else {
            None
        }
    });
    let header_action = file_header(
        ui,
        &path,
        palette,
        external_diff_reason,
        external_merge_reason,
    );
    if header_action.close {
        app.workspace.selection.active = usize::MAX;
        return;
    }
    if header_action.external_diff {
        app.open_external_diff(index);
    } else if header_action.external_merge {
        app.open_external_merge(path.clone());
    }
    if conflicted {
        conflict_bar(ui, app, index);
    }
    show_changes(ui, app, &path, conflicted);
}

pub(super) fn show_changes(ui: &mut Ui, app: &mut SannyGitApp, path: &str, conflicted: bool) {
    let palette = app.palette();
    if app.selected_diff().is_none() {
        if app.busy() {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new(crate::i18n::tr_msg("Loading diff…")).color(palette.muted));
            });
        }
        return;
    }
    let added = app
        .selected_diff()
        .map(|preview| preview.added)
        .unwrap_or(0);
    let removed = app
        .selected_diff()
        .map(|preview| preview.removed)
        .unwrap_or(0);
    let hunk = app.diff_selection_is_hunk();
    let stage_reason = (!conflicted).then(|| app.diff_edit_blocker(DiffEdit::Stage));
    let unstage_reason = (!conflicted).then(|| app.diff_edit_blocker(DiffEdit::Unstage));
    let discard_reason = (!conflicted).then(|| app.diff_edit_blocker(DiffEdit::Discard));

    super::header(ui, super::WORKSPACE_HEADER_HEIGHT, palette, |ui| {
        ui.spacing_mut().interact_size.y = 20.0;
        let wide = ui.available_width() >= 760.0;
        // Place the actions first so a right-to-left row pins them to the edge,
        // then fill the remaining width from the left. The row itself must not
        // take hover, or it covers the buttons and hides their tooltips.
        ui.scope_builder(
            eframe::egui::UiBuilder::new()
                .layout(Layout::right_to_left(Align::Center))
                .sense(eframe::egui::Sense::empty()),
            |ui| {
                if !conflicted {
                    let noun = crate::i18n::tr_msg(if app.workspace.diff_fragment.is_some() {
                        "fragment"
                    } else if hunk {
                        "hunk"
                    } else {
                        "lines"
                    });
                    let actions = [
                        (
                            Icon::FileCheck,
                            "Stage",
                            crate::i18n::tr_args(
                                "Stage the selected %{target}",
                                &[("target", &noun)],
                            ),
                            &stage_reason,
                            DiffEdit::Stage,
                        ),
                        (
                            Icon::File,
                            "Unstage",
                            crate::i18n::tr_args(
                                "Unstage the selected %{target}",
                                &[("target", &noun)],
                            ),
                            &unstage_reason,
                            DiffEdit::Unstage,
                        ),
                        (
                            Icon::Discard,
                            "Discard",
                            crate::i18n::tr_args(
                                "Discard the selected %{target}",
                                &[("target", &noun)],
                            ),
                            &discard_reason,
                            DiffEdit::Discard,
                        ),
                    ];
                    for (icon, label, tooltip, reason, edit) in actions.into_iter().rev() {
                        if line_action(ui, icon, label, &tooltip, reason) {
                            app.open_diff_edit(edit);
                        }
                    }
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let path_width =
                        (ui.available_width() - if wide { 524.0 } else { 130.0 }).max(64.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(path_width, 22.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.set_min_width(path_width);
                            ui.add(
                                eframe::egui::Label::new(RichText::new(path).color(palette.muted))
                                    .show_tooltip_when_elided(false),
                            )
                            .help_text(path);
                        },
                    );
                    ui.label(
                        RichText::new(format!("+{added}"))
                            .family(crate::theme::semibold_family())
                            .color(palette.added_text),
                    );
                    ui.label(
                        RichText::new(format!("−{removed}"))
                            .family(crate::theme::semibold_family())
                            .color(palette.removed_text),
                    );
                    if wide {
                        layout_options(ui, app);
                    }
                    ui.menu_button(crate::i18n::tr_msg("Display"), |ui| {
                        if !wide {
                            layout_options(ui, app);
                            ui.separator();
                        }
                        let prefs = &mut app.settings.preferences;
                        ui.checkbox(&mut prefs.diff_compact, crate::i18n::tr_msg("Compact"));
                        ui.checkbox(
                            &mut prefs.diff_show_line_endings,
                            crate::i18n::tr_msg("Show line endings"),
                        );
                    });
                });
            },
        );
    });
    let side_by_side = app.settings.preferences.diff_side_by_side;
    let selection = app.workspace.diff_line_selection.clone();
    let fragment = app.workspace.diff_fragment.as_ref();
    let display = DisplayOptions {
        compact: app.settings.preferences.diff_compact,
        line_endings: app.settings.preferences.diff_show_line_endings,
        ..Default::default()
    };
    let clicks = {
        let Some(preview) = app.selected_diff() else {
            return;
        };
        let render = if side_by_side {
            render_side_by_side_with
        } else {
            render_preview_with
        };
        if preview.section_split.is_some() {
            ui.scope(|ui| {
                sections::show(ui, palette, fragment, |ui, section, fragment| {
                    render(
                        ui,
                        preview,
                        palette,
                        path,
                        Some(&selection),
                        fragment,
                        DisplayOptions { section, ..display },
                    )
                })
            })
            .inner
        } else {
            render(
                ui,
                preview,
                palette,
                path,
                Some(&selection),
                fragment,
                display,
            )
        }
    };
    if let Some(preview) = app.selected_diff() {
        let fragment = if !clicks.lines.is_empty() || !clicks.hunks.is_empty() {
            None
        } else {
            clicks.fragment.clone()
        };
        let mut selection = selection;
        apply_diff_clicks(
            &mut selection,
            &preview.lines,
            preview.section_split.as_ref().map(|split| split.line),
            clicks,
        );
        if fragment.is_some() {
            selection.clear();
        }
        app.workspace.diff_line_selection = selection;
        app.workspace.diff_fragment = fragment;
    }
}

fn layout_options(ui: &mut Ui, app: &mut SannyGitApp) {
    let prefs = &mut app.settings.preferences;
    ui.selectable_value(
        &mut prefs.diff_side_by_side,
        false,
        crate::i18n::tr_msg("Unified"),
    )
    .help_text(crate::i18n::tr_msg("Show the diff as one column"));
    ui.selectable_value(
        &mut prefs.diff_side_by_side,
        true,
        crate::i18n::tr_msg("Side by Side"),
    )
    .help_text(crate::i18n::tr_msg("Show old and new lines in two columns"));
    if ui.checkbox(&mut prefs.diff_ignore_whitespace, crate::i18n::tr_msg("Ignore whitespace"))
        .help_text(crate::i18n::tr_msg("Hide changes that only add or remove whitespace. Line edits stay disabled while this is on."))
        .changed()
    {
        app.reload_selected_diff();
    }
}

#[derive(Default)]
pub(super) struct DiffClicks {
    lines: Vec<(usize, bool)>,
    hunks: Vec<BTreeSet<usize>>,
    fragment: Option<crate::diff_edit::Fragment>,
}

pub(super) struct LineClick<'a> {
    index: usize,
    selected: bool,
    clicks: &'a mut DiffClicks,
    lines: &'a [DiffLine],
}

fn apply_diff_clicks(
    selection: &mut BTreeSet<usize>,
    lines: &[DiffLine],
    boundary: Option<usize>,
    clicks: DiffClicks,
) {
    for (index, extend) in clicks.lines {
        if let (Some(boundary), Some(&anchor)) = (boundary, selection.first()) {
            if (anchor < boundary) != (index < boundary) {
                selection.clear();
            }
        }
        if let (true, Some(&anchor)) = (extend, selection.first()) {
            if let Some(range) = crate::diff_edit::line_range(lines, anchor, index) {
                *selection = range;
            }
            continue;
        }
        if !selection.remove(&index) {
            selection.insert(index);
        }
    }
    for hunk in clicks.hunks {
        if *selection == hunk {
            selection.clear();
        } else {
            *selection = hunk;
        }
    }
}

#[cfg(test)]
mod tests;
