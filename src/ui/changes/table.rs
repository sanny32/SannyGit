use super::{
    header::{status_badge, status_color},
    label::{grouped_file_label, paint_truncated_label},
    menu::{
        apply_file_action, file_context_menu, index_flag_menu, submodule_file_context_menu,
        FileAction,
    },
    rows::{
        column_separator, paint_directory_header, select_row, set_scope, toggle_collapsed, ui_line,
        ChangeRow,
    },
    submodule, tracked,
};
use crate::{
    app::SannyGitApp,
    models::ChangeKind,
    preferences::ChangesScope,
    ui::controls::{
        self,
        icons::{self, Icon},
        popup_menu,
        tooltips::TooltipResponse,
    },
};
use eframe::egui::{Align, Direction, Id, Layout, Rect, RichText, Sense, Ui, Vec2};
use egui_extras::{Column, TableBuilder};

pub(super) struct Options<'a> {
    pub scope: ChangesScope,
    pub visible: &'a [usize],
    pub collapsed: &'a [String],
    pub collapsed_id: Id,
    pub list_region_id: Id,
    pub reveal: Option<usize>,
}

pub(super) fn show(
    ui: &mut Ui,
    app: &mut SannyGitApp,
    table_rows: &[ChangeRow],
    options: Options<'_>,
) {
    let Options {
        scope,
        visible,
        collapsed,
        collapsed_id,
        list_region_id,
        reveal,
    } = options;
    let palette = app.palette();
    let label = match scope {
        ChangesScope::All => "File",
        ChangesScope::Staged => "Staged",
        ChangesScope::Unstaged => "Unstaged",
    };
    let sort_id = Id::unique("files.status_sort");
    let index_sort_id = Id::unique("files.index_sort");
    let status_sort = ui.data(|data| data.get_temp::<bool>(sort_id));
    let index_sort = ui.data(|data| data.get_temp::<bool>(index_sort_id));
    let operations_enabled = app.allows(crate::app::Action::MutateOpen);
    let mut staging_request = None;
    let mut submodule_request = None;
    let mut file_request = None;
    let mut tracked_request = None;
    let row_height = 23.0;
    let click_id = list_region_id.with("handled_click");
    let frame = ui.ctx().cumulative_frame_nr();
    let mut click_handled = ui.data(|data| data.get_temp::<u64>(click_id)) == Some(frame);
    let table_clip = ui.clip_rect().intersect(ui.available_rect_before_wrap());
    // Table row backgrounds expand into cell spacing; keep them inside the panel.
    ui.shrink_clip_rect(table_clip);
    ui.spacing_mut().item_spacing.x = 4.0;
    let widths_id = eframe::egui::Id::unique("files.header_column_widths");
    let [mut index_width, mut status_width] = ui
        .data_mut(|data| data.get_persisted::<[f32; 2]>(widths_id))
        .unwrap_or([52.0, 72.0]);
    let mut table = TableBuilder::new(ui)
        .id_salt(("files.columns.v3", label))
        .auto_shrink([true, scope == ChangesScope::All])
        .resizable(false)
        .striped(true)
        .sense(Sense::CLICK)
        .cell_layout(Layout::left_to_right(Align::Center))
        .column(Column::exact(index_width))
        .column(Column::remainder().at_least(120.0).clip(true))
        .column(Column::exact(status_width))
        .min_scrolled_height(0.0);
    if let Some(row) = reveal {
        table = table.scroll_to_row(row, None);
    }
    table
        .header(24.0, |mut header| {
            header.col(|ui| {
                ui.add_space(controls::TABLE_CELL_PADDING);
                let label = match index_sort {
                    None => "Index",
                    Some(true) => "Index ↑",
                    Some(false) => "Index ↓",
                };
                if ui
                    .add(eframe::egui::Button::new(label).frame(false))
                    .help_text(crate::i18n::tr_msg("Sort by staged state"))
                    .clicked()
                {
                    ui.data_mut(|data| {
                        data.remove::<bool>(sort_id);
                        data.insert_temp(index_sort_id, index_sort != Some(true));
                    });
                    ui.ctx().request_repaint();
                }
                column_separator(ui, "index", &mut index_width, 1.0, 44.0..=80.0, palette);
            });
            header.col(|ui| {
                ui.add_space(controls::TABLE_CELL_PADDING);
                ui.label(crate::i18n::tr_msg(label));
                column_separator(ui, "file", &mut status_width, -1.0, 64.0..=120.0, palette);
            });
            header.col(|ui| {
                ui.add_space(controls::TABLE_CELL_PADDING);
                let label = match status_sort {
                    None => "Status",
                    Some(true) => "Status ↑",
                    Some(false) => "Status ↓",
                };
                if ui.add(eframe::egui::Button::new(label).frame(false))
                    .help_text(crate::i18n::tr_msg("Sort by file status"))
                    .clicked()
                {
                    ui.data_mut(|data| {
                        data.remove::<bool>(index_sort_id);
                        data.insert_temp(sort_id, status_sort != Some(true));
                    });
                    ui.ctx().request_repaint();
                }
            });
        })
        .body(|mut body| {
            body.ui_mut().style_mut().interaction.selectable_labels = false;
            body.rows(row_height, table_rows.len(), |mut row| {
                if let ChangeRow::Directory { key, label, files, scope } = &table_rows[row.index()] {
                    let files = files.clone();
                    let label = label.clone();
                    let key = key.clone();
                    let expanded = !collapsed.iter().any(|item| item == &key);
                    row.set_selected(false);
                    let mut row_rect = Rect::NOTHING;
                    let mut file_right = 0.0;
                    row.col(|ui| {
                        row_rect = ui.max_rect();
                    });
                    row.col(|ui| {
                        file_right = ui.max_rect().right();
                        row_rect = row_rect.union(ui.max_rect());
                    });
                    let mut chevron = Rect::NOTHING;
                    row.col(|ui| {
                        row_rect = row_rect.union(ui.max_rect());
                        chevron = paint_directory_header(
                            ui,
                            row_rect,
                            file_right,
                            table_clip,
                            &label,
                            expanded,
                            palette,
                        );
                    });
                    let response = row.response();
                    ui_line(&response, row_rect, table_clip, palette);
                    let chevron_hit = Rect::from_min_max(
                        row_rect.left_top(),
                        eframe::egui::pos2(chevron.right() + 4.0, row_rect.bottom()),
                    );
                    if response.clicked() && !click_handled {
                        let toggle = response
                            .interact_pointer_pos()
                            .is_some_and(|pos| chevron_hit.contains(pos));
                        if toggle || files.is_empty() {
                            toggle_collapsed(&response.ctx, collapsed_id, &key);
                        } else {
                            app.clear_submodule_file_selection();
                            app.workspace.selection.paths = files
                                .iter()
                                .map(|&index| app.workspace.changes[index].path.clone())
                                .collect();
                            app.diff_closed = false;
                            app.workspace.selection.active = files.first().copied().unwrap_or(usize::MAX);
                            app.workspace.selection.anchor = app
                                .workspace.changes
                                .get(app.workspace.selection.active)
                                .map(|change| change.path.clone());
                            set_scope(app, *scope);
                            app.workspace.clear_diff_selection();
                            response.ctx.memory_mut(|memory| {
                                memory.request_focus(list_region_id);
                            });
                        }
                        response
                            .ctx
                            .data_mut(|data| data.insert_temp(click_id, frame));
                        click_handled = true;
                    }
                    return;
                }
                let (index, scope) = match &table_rows[row.index()] {
                    ChangeRow::File(index, scope) => (*index, *scope),
                    ChangeRow::Submodule(index, scope) => {
                        let (response, toggle, checkbox_clicked) = submodule::show(row, app, *index, *scope, palette);
                        if !click_handled && toggle.is_some() {
                            submodule_request = toggle.map(|stage| (*index, *scope, if stage { FileAction::Stage } else { FileAction::Unstage }));
                            response.ctx.data_mut(|data| data.insert_temp(click_id, frame));
                            click_handled = true;
                        } else if !click_handled && ((response.clicked() && !checkbox_clicked) || response.secondary_clicked()) {
                            app.select_submodule_file(*index, *scope, &response.ctx);
                            response.ctx.memory_mut(|memory| memory.request_focus(list_region_id));
                            response.ctx.data_mut(|data| data.insert_temp(click_id, frame));
                            click_handled = true;
                        }
                        if response.double_clicked()
                            && !checkbox_clicked
                            && app.settings.preferences.file_double_click
                                == crate::preferences::FileDoubleClick::ShowDiff
                        {
                            submodule_request = Some((*index, *scope, FileAction::ShowChanges));
                        }
                        if let Some(action) = popup_menu::context(&response, palette, || submodule_file_context_menu(app, *index)) {
                            submodule_request = Some((*index, *scope, action));
                        }
                        return;
                    }
                    ChangeRow::Tracked(path, flags) => {
                        let selected = app.workspace.selection.paths.contains(path);
                        let response = tracked::show(
                            row,
                            path,
                            *flags,
                            palette,
                            selected,
                            app.settings.preferences.changes_group_directories,
                        );
                        if !click_handled && (response.clicked() || (response.secondary_clicked() && !selected)) {
                            let toggle = response.clicked() && response.ctx.input(|input| input.modifiers.command);
                            app.select_index_file(path, toggle);
                            response.ctx.data_mut(|data| data.insert_temp(click_id, frame));
                            click_handled = true;
                        }
                        if let Some(action) = popup_menu::context(&response, palette, || {
                            use crate::git::index_files::IndexFlag;
                            vec![
                                popup_menu::Entry::item(
                                    crate::i18n::tr_key("local.index_editor"),
                                    app.can_open_index_editor(),
                                    FileAction::IndexEditor,
                                ),
                                popup_menu::Entry::item(
                                    crate::i18n::tr_key("local.fix_case_change"),
                                    app.case_change_available(),
                                    FileAction::FixCaseChange,
                                ),
                                index_flag_menu(app, IndexFlag::AssumeUnchanged),
                                index_flag_menu(app, IndexFlag::SkipWorktree),
                            ]
                        }) {
                            tracked_request = Some((path.clone(), action));
                        }
                        return;
                    }
                    ChangeRow::Directory { .. } | ChangeRow::Section(_) => return,
                };
                let change = &app.workspace.changes[index];
                let conflicted = change.kind == ChangeKind::Conflicted;
                let checked = match scope {
                    ChangesScope::All => change.staged,
                    ChangesScope::Staged => true,
                    ChangesScope::Unstaged => false,
                };
                let toggle_staged = !checked;
                let can_toggle = app.staging_allowed(index, toggle_staged) && !conflicted;
                let selection = &app.workspace.selection;
                row.set_selected(app.change_is_selected(index)
                    && (selection.active != index || selection.scope == ChangesScope::All
                        || selection.scope == scope));
                let mut row_rect = Rect::NOTHING;
                let mut index_toggle = None;
                row.col(|ui| {
                    row_rect = ui.max_rect();
                    ui.spacing_mut().interact_size.y = row_height;
                    let mut checked = checked;
                    let tooltip = if conflicted {
                        Some(crate::i18n::tr_msg(
                            "Double-click the file to open Conflict Solver",
                        ))
                    } else if !operations_enabled {
                        Some(crate::i18n::tr_msg(
                            "Wait for the current operation or refresh the repository",
                        ))
                    } else if change.staged && app.workspace.merging {
                        Some(crate::i18n::tr_msg(
                            "Use Discard to restore the pre-merge version of this file",
                        ))
                    } else if change.staged && change.unstaged {
                        Some(crate::i18n::tr_msg(
                            "Some changes are staged. Click to unstage; use Stage to include the remaining changes",
                        ))
                    } else {
                        None
                    };
                    let mut response = ui
                        .allocate_ui_with_layout(
                            Vec2::new(ui.available_width(), row_height),
                            Layout::centered_and_justified(Direction::LeftToRight),
                            |ui| {
                                ui.add_enabled(
                                    can_toggle,
                                    eframe::egui::Checkbox::without_text(&mut checked),
                                )
                            },
                        )
                        .inner;
                    if let Some(tooltip) = &tooltip {
                        response = response
                            .help_text(tooltip)
                            .disabled_help_text(tooltip);
                    }
                    if response.changed() {
                        staging_request = Some((index, toggle_staged));
                    }
                    index_toggle = Some(response);
                });
                row.col(|ui| {
                    ui.add_space(controls::TABLE_CELL_PADDING);
                    icons::paint(ui, Icon::for_file(&change.path), status_color(change.kind, palette), 16.0);
                    ui.add_space(4.0);
                    let display_path = grouped_file_label(
                        &change.path,
                        change.original_path.as_deref(),
                        app.settings.preferences.show_rename_source,
                        app.settings.preferences.changes_group_directories,
                    );
                    let mut name = RichText::new(display_path).color(palette.text);
                    if change.kind == ChangeKind::Deleted {
                        name = name.strikethrough();
                    }
                    paint_truncated_label(ui, name, || {
                        if let Some(source) = &change.original_path {
                            format!("{source} → {}", change.path)
                        } else {
                            change.path.clone()
                        }
                    });
                });
                row.col(|ui| {
                    ui.add_space(controls::TABLE_CELL_PADDING);
                    row_rect = row_rect.union(ui.max_rect());
                    status_badge(ui, change.kind, palette);
                    if let Some((_, lfs)) = app.manager.lfs_availability.as_ref() {
                        if lfs.locked_paths.contains(&change.path) {
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new("LFS Locked")
                                    .small()
                                    .strong()
                                    .color(palette.warning),
                            )
                            .help_text(crate::i18n::tr_msg("Locked in Git LFS"));
                        } else if lfs.is_tracked(&change.path) {
                            ui.add_space(4.0);
                            ui.label(RichText::new("LFS").small().color(palette.accent))
                                .help_text(crate::i18n::tr_msg("Tracked by Git LFS"));
                        }
                    }
                    if let Some(&flags) = app.workspace.index_files.get(&change.path) {
                        let prefs = &app.settings.preferences;
                        if prefs.shows_index_entry(flags) {
                            tracked::flag_labels(ui, flags, palette);
                        }
                    }
                });
                let response = row.response();
                ui_line(&response, row_rect, table_clip, palette);
                let index_clicked = index_toggle.as_ref().is_some_and(|toggle| {
                    toggle.clicked() || toggle.changed()
                });
                if response.clicked() && !click_handled && !index_clicked {
                    let modifiers = response.ctx.input(|input| input.modifiers);
                    select_row(app, index, scope, modifiers.command, modifiers.shift, visible);
                    response.ctx.memory_mut(|memory| memory.request_focus(list_region_id));
                    response.ctx.data_mut(|data| data.insert_temp(click_id, frame));
                    click_handled = true;
                } else if response.secondary_clicked() && !click_handled {
                    if app.change_is_selected(index) {
                        if app.workspace.selection.active != index {
                            app.workspace.selection.active = index;
                            app.workspace.clear_diff_selection();
                        }
                        set_scope(app, scope);
                    } else {
                        select_row(app, index, scope, false, false, visible);
                    }
                    response.ctx.memory_mut(|memory| memory.request_focus(list_region_id));
                    response.ctx.data_mut(|data| data.insert_temp(click_id, frame));
                    click_handled = true;
                }
                if let Some(action) = popup_menu::context(&response, palette, || file_context_menu(app, index)) {
                    file_request = Some((index, action));
                }
                if response.double_clicked() && !index_clicked {
                    if conflicted {
                        file_request = Some((index, FileAction::Conflict(crate::conflict::Action::Edit)));
                    } else if app.settings.preferences.file_double_click
                        == crate::preferences::FileDoubleClick::ShowDiff
                    {
                        file_request = Some((index, FileAction::ShowChanges));
                    } else if can_toggle {
                        staging_request = Some((index, toggle_staged));
                    }
                }
            });
        });
    ui.data_mut(|data| data.insert_persisted(widths_id, [index_width, status_width]));
    if let Some((index, scope, action)) = submodule_request {
        submodule::apply_menu_action(app, ui.ctx(), index, scope, action);
    }
    if let Some((index, staged)) = staging_request {
        if !app.change_is_selected(index) {
            app.select_change(index, false, false, visible);
        }
        if app.selected_change_indices().len() > 1 {
            app.set_selected_staged(staged);
        } else {
            app.set_staged(index, staged);
        }
    }
    if let Some((index, action)) = file_request {
        apply_file_action(ui.ctx(), app, index, action, visible);
    }
    match tracked_request {
        Some((path, FileAction::FixCaseChange)) => app.review_case_change(vec![path]),
        Some((_, FileAction::IndexEditor)) => app.open_index_editor(ui.ctx()),
        Some((_, FileAction::IndexFlag(flag, enabled))) => {
            app.set_selected_index_flag(flag, enabled)
        }
        _ => {}
    }
}
