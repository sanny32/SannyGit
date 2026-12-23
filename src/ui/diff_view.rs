mod fragment;
mod header;
mod render;
mod sections;
mod text_selection;

pub(super) use text_selection::has_selection as has_copy_selection;

pub use self::render::{render_preview, render_side_by_side};
use self::{
    header::{conflict_bar, display_menu, file_header, line_action},
    render::{render_preview_with, render_side_by_side_with},
};
use super::controls::{icons::Icon, tooltips::TooltipResponse};
use crate::{
    app::SannyGitApp,
    diff_edit::DiffEdit,
    models::{ChangeKind, DiffLine},
};
use eframe::egui::{Align, Layout, RichText, Ui, Vec2};
use std::{collections::BTreeSet, ops::Range};

pub(super) fn line_ending_badge(
    ui: &mut Ui,
    ending: crate::models::DiffLineEnding,
    palette: crate::theme::Palette,
) {
    use crate::models::DiffLineEnding;
    use eframe::egui::{FontId, Sense};

    let fill = palette.muted.lerp_to_gamma(palette.text, 0.2);
    let badge = |ui: &mut Ui, label, background| {
        let text = ui.painter().layout_no_wrap(
            crate::i18n::tr_msg(label),
            FontId::monospace(10.0),
            palette.panel,
        );
        let padding = Vec2::new(2.0, 0.0);
        let (rect, _) = ui.allocate_exact_size(text.size() + padding * 2.0, Sense::hover());
        ui.painter().rect_filled(rect, 2.0, background);
        ui.painter().galley(rect.min + padding, text, palette.panel);
    };
    ui.add_space(2.0);
    match ending {
        DiffLineEnding::Lf => badge(ui, "LF", fill),
        DiffLineEnding::CrLf => {
            badge(ui, "CR", fill);
            ui.add_space(1.0);
            badge(ui, "LF", fill);
        }
        DiffLineEnding::None => badge(ui, "No EOL", palette.removed_text),
    }
}

#[derive(Clone, Copy, Debug, Default, Hash)]
pub(super) enum Section {
    #[default]
    Combined,
    Index,
    WorkingTree,
}

#[derive(Clone, Copy, Default)]
pub(super) struct DisplayOptions {
    pub compact: bool,
    pub line_endings: bool,
    pub section: Section,
}

impl DisplayOptions {
    fn rows(self, len: usize, boundary: Option<usize>) -> Range<usize> {
        match (self.section, boundary) {
            (Section::Index, Some(boundary)) => 1..boundary,
            (Section::WorkingTree, Some(boundary)) => boundary + 1..len,
            _ => 0..len,
        }
    }

    fn row_height(self, ui: &Ui) -> f32 {
        let minimum = if self.compact { 14.0 } else { 18.0 };
        ui.text_style_height(&eframe::egui::TextStyle::Monospace)
            .ceil()
            .max(minimum)
    }

    fn code_width(self, ui: &mut Ui, preview: &crate::models::DiffPreview) -> f32 {
        let font = eframe::egui::TextStyle::Monospace.resolve(ui.style());
        let glyph_width = ui.fonts_mut(|fonts| fonts.glyph_width(&font, 'M'));
        let columns = preview.max_columns + if self.line_endings { 8 } else { 0 };
        columns as f32 * glyph_width + 72.0
    }
}

pub fn show(ui: &mut Ui, app: &mut SannyGitApp) {
    if app.workspace.submodule_changes.selected.is_some() {
        show_submodule_file(ui, app);
        return;
    }
    let palette = app.palette();
    ui.spacing_mut().item_spacing.y = 0.0;
    let index = app.workspace.selection.active;
    let Some(change) = app.workspace.changes.get(index) else {
        super::panel_header(ui, super::WORKSPACE_HEADER_HEIGHT, palette, |ui| {
            ui.label(
                RichText::new(crate::i18n::tr_msg("Changes"))
                    .family(crate::theme::semibold_family()),
            )
            .rect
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
    let wait_reason = "Wait for the current operation to finish";
    let preferences = &app.settings.preferences;
    let external_diff_reason = preferences
        .external_diff_tool
        .is_configured()
        .then(|| (!has_repository || app.blocks_reads()).then_some(wait_reason));
    let external_merge_reason = (conflicted && preferences.external_merge_tool.is_configured())
        .then(|| (!has_repository || app.busy()).then_some(wait_reason));
    let explain_diff_reason = Some(app.ai_explain_diff_blocker());
    let header_action = file_header(
        ui,
        &path,
        palette,
        external_diff_reason,
        external_merge_reason,
        explain_diff_reason,
    );
    if header_action.close {
        app.close_diff_view();
        return;
    }
    if header_action.external_diff {
        app.open_external_diff(index);
    } else if header_action.external_merge {
        app.open_external_merge(path.clone());
    } else if header_action.explain_diff {
        app.start_ai_explain_diff(ui.ctx(), path.clone());
    }
    if conflicted {
        conflict_bar(ui, app, index);
    }
    show_changes(ui, app, &path, false);
}

fn show_submodule_file(ui: &mut Ui, app: &mut SannyGitApp) {
    use crate::preferences::ChangesScope;
    let palette = app.palette();
    let Some((key, scope)) = app.workspace.submodule_changes.selected.clone() else {
        return;
    };
    let Some(entry) = app
        .workspace
        .submodule_changes
        .entries
        .iter()
        .find(|entry| entry.key == key)
    else {
        return;
    };
    let path = entry.display_path.clone();
    if file_header(ui, &path, palette, None, None, None).close {
        app.clear_submodule_file_selection();
        return;
    }
    let Some(preview) = app.workspace.submodule_changes.preview.as_ref() else {
        return;
    };
    let render = if app.settings.preferences.diff_side_by_side {
        render_side_by_side_with
    } else {
        render_preview_with
    };
    let section = match scope {
        ChangesScope::All => Section::Combined,
        ChangesScope::Staged => Section::Index,
        ChangesScope::Unstaged => Section::WorkingTree,
    };
    let display = DisplayOptions {
        compact: app.settings.preferences.diff_compact,
        line_endings: app.settings.preferences.diff_show_line_endings,
        section,
    };
    if preview.section_split.is_some() && matches!(section, Section::Combined) {
        sections::show(ui, palette, None, |ui, section, fragment| {
            render(
                ui,
                preview,
                palette,
                &path,
                None,
                fragment,
                DisplayOptions { section, ..display },
            )
        });
    } else {
        render(ui, preview, palette, &path, None, None, display);
    }
}

pub(super) fn show_changes(ui: &mut Ui, app: &mut SannyGitApp, path: &str, editable: bool) {
    let palette = app.palette();
    let Some(preview) = app.selected_diff() else {
        if app.busy() {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new(crate::i18n::tr_msg("Loading diff…")).color(palette.muted));
            });
        }
        return;
    };
    let section = if !editable
        && app.settings.preferences.separate_working_tree_and_index
        && preview.section_split.is_some()
    {
        match app.workspace.selection.scope {
            crate::preferences::ChangesScope::All => Section::Combined,
            crate::preferences::ChangesScope::Staged => Section::Index,
            crate::preferences::ChangesScope::Unstaged => Section::WorkingTree,
        }
    } else {
        Section::Combined
    };
    let display = DisplayOptions {
        compact: app.settings.preferences.diff_compact,
        line_endings: app.settings.preferences.diff_show_line_endings,
        section,
    };
    let (added, removed) = if matches!(section, Section::Combined) {
        (preview.added, preview.removed)
    } else {
        let rows = display.rows(
            preview.lines.len(),
            preview.section_split.as_ref().map(|split| split.line),
        );
        preview.lines[rows]
            .iter()
            .fold((0, 0), |(added, removed), line| {
                use crate::models::DiffLineKind;
                (
                    added + usize::from(line.kind == DiffLineKind::Added),
                    removed + usize::from(line.kind == DiffLineKind::Removed),
                )
            })
    };

    let modern = !editable && app.settings.interface_style == crate::theme::InterfaceStyle::Modern;
    let count_label = |sign, count, color| {
        RichText::new(format!("{sign}{count}"))
            .family(crate::theme::semibold_family())
            .color(color)
    };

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
                display_menu(ui, app);
                if modern {
                    if wide {
                        header::ignore_whitespace(ui, app);
                    }
                    layout_option(ui, app, true);
                    layout_option(ui, app, false);
                    ui.label(count_label('−', removed, palette.removed_text));
                    ui.label(count_label('+', added, palette.added_text));
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(
                            eframe::egui::Label::new(RichText::new(path).color(palette.muted))
                                .truncate()
                                .show_tooltip_when_elided(false),
                        )
                        .help_text(path);
                    });
                    return;
                }
                if editable {
                    let hunk = app.diff_selection_is_hunk();
                    let stage_reason = Some(app.diff_edit_blocker(DiffEdit::Stage));
                    let unstage_reason = Some(app.diff_edit_blocker(DiffEdit::Unstage));
                    let discard_reason = Some(app.diff_edit_blocker(DiffEdit::Discard));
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
                    let controls_width = match (wide, editable) {
                        (true, true) => 524.0,
                        (true, false) => 360.0,
                        (false, _) => 130.0,
                    };
                    let path_width = (ui.available_width() - controls_width).max(64.0);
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
                    ui.label(count_label('+', added, palette.added_text));
                    ui.label(count_label('−', removed, palette.removed_text));
                    if wide {
                        layout_option(ui, app, false);
                        layout_option(ui, app, true);
                        header::ignore_whitespace(ui, app);
                    }
                });
            },
        );
    });
    let side_by_side = app.settings.preferences.diff_side_by_side;
    let selection = editable.then(|| app.workspace.diff_line_selection.clone());
    let fragment = app.workspace.diff_fragment.as_ref().filter(|_| editable);
    let clicks = {
        let Some(preview) = app.selected_diff() else {
            return;
        };
        let render = if side_by_side {
            render_side_by_side_with
        } else {
            render_preview_with
        };
        if preview.section_split.is_some() && matches!(section, Section::Combined) {
            ui.scope(|ui| {
                sections::show(ui, palette, fragment, |ui, section, fragment| {
                    render(
                        ui,
                        preview,
                        palette,
                        path,
                        selection.as_ref(),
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
                selection.as_ref(),
                fragment,
                display,
            )
        }
    };
    if let (Some(mut selection), Some(preview)) = (selection, app.selected_diff()) {
        let fragment = if !clicks.lines.is_empty() || !clicks.hunks.is_empty() {
            None
        } else {
            clicks.fragment.clone()
        };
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

fn layout_option(ui: &mut Ui, app: &mut SannyGitApp, side_by_side: bool) {
    let (label, help) = if side_by_side {
        ("Side by Side", "Show old and new lines in two columns")
    } else {
        ("Unified", "Show the diff as one column")
    };
    ui.selectable_value(
        &mut app.settings.preferences.diff_side_by_side,
        side_by_side,
        crate::i18n::tr_msg(label),
    )
    .help_text(crate::i18n::tr_msg(help));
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
