mod header;
mod menu;
mod rows;
mod tracked;

#[cfg(test)]
use self::header::{changes_title, MERGE_BANNER_HEIGHT};
use self::{
    header::{changes_header, file_filter_bar, merge_banner, status_color},
    menu::{apply_file_action, file_context_menu, index_flag_menu, FileAction},
    rows::{
        change_rows, directory_key, keyboard_selection, paint_directory_header, sync_display_order,
        toggle_collapsed, ChangeRow,
    },
};
use super::controls::{
    icons::{self, Icon},
    popup_menu,
    tooltips::TooltipResponse,
};
#[cfg(test)]
use crate::app::ChangeFilter;
use crate::{
    app::SannyGitApp,
    models::ChangeKind,
    theme::{semibold_family, Palette},
};
use eframe::egui::{Align, Align2, Direction, FontId, Layout, Rect, RichText, Sense, Ui, Vec2};
use egui_extras::{Column, TableBuilder};

pub fn show(ui: &mut Ui, app: &mut SannyGitApp) {
    let palette = app.palette();
    ui.spacing_mut().item_spacing.y = 0.0;
    changes_header(ui, app, palette);
    file_filter_bar(ui, app, palette);
    merge_banner(ui, app, palette);
    let operations_enabled = app.allows(crate::app::Action::MutateOpen);
    let mut staging_request = None;
    let mut file_request = None;
    let mut tracked_request = None;
    let sort_id = eframe::egui::Id::unique("files.status_sort");
    let index_sort_id = eframe::egui::Id::unique("files.index_sort");
    let status_sort = ui.data(|data| data.get_temp::<bool>(sort_id));
    let index_sort = ui.data(|data| data.get_temp::<bool>(index_sort_id));
    let display_order = sync_display_order(ui, app);
    let mut rank = std::collections::HashMap::<&str, usize>::with_capacity(display_order.len());
    for (position, path) in display_order.iter().enumerate() {
        rank.entry(path.as_str()).or_insert(position);
    }
    let path_rank = |index: usize| {
        rank.get(app.workspace.changes[index].path.as_str())
            .copied()
            .unwrap_or(usize::MAX)
    };
    let mut visible = app.visible_change_indices();
    if let Some(ascending) = index_sort {
        visible.sort_by(|&left, &right| {
            let order = app.workspace.changes[left]
                .staged
                .cmp(&app.workspace.changes[right].staged);
            let order = if ascending { order } else { order.reverse() };
            order.then_with(|| path_rank(left).cmp(&path_rank(right)))
        });
    } else if let Some(ascending) = status_sort {
        visible.sort_by(|&left, &right| {
            let order = app.workspace.changes[left]
                .kind
                .code()
                .cmp(app.workspace.changes[right].kind.code());
            let order = if ascending { order } else { order.reverse() };
            order.then_with(|| path_rank(left).cmp(&path_rank(right)))
        });
    } else {
        visible.sort_by_key(|&index| path_rank(index));
    }
    let list_region_id = eframe::egui::Id::unique("files.list.region");
    let focused = ui.memory(|memory| memory.has_focus(list_region_id));
    let reveal = keyboard_selection(ui, app, &visible, focused && !ui.ctx().text_edit_focused());
    let collapsed_id = ui.make_persistent_id((
        app.repository_list.selected_repository,
        "files.collapsed_directories",
    ));
    let mut collapsed: Vec<String> = ui
        .data_mut(|data| data.get_persisted(collapsed_id))
        .unwrap_or_default();
    if app.settings.preferences.changes_group_directories {
        if let Some(position) = reveal {
            if let Some(&index) = visible.get(position) {
                let key = directory_key(&app.workspace.changes[index].path);
                if collapsed.iter().any(|item| item == &key) {
                    collapsed.retain(|item| item != &key);
                    ui.data_mut(|data| data.insert_persisted(collapsed_id, collapsed.clone()));
                }
            }
        }
    }
    let table_rows = change_rows(app, &visible, &collapsed);
    if (focused || ui.rect_contains_pointer(ui.max_rect()))
        && !ui.ctx().text_edit_focused()
        && ui.input_mut(|input| {
            input.consume_key(eframe::egui::Modifiers::COMMAND, eframe::egui::Key::A)
        })
    {
        app.workspace.selection.paths = visible
            .iter()
            .map(|&i| app.workspace.changes[i].path.clone())
            .collect();
        if !visible.contains(&app.workspace.selection.active) {
            app.workspace.selection.active = visible.first().copied().unwrap_or(usize::MAX);
        }
    }
    let row_height = 23.0;
    let click_id = list_region_id.with("handled_click");
    let frame = ui.ctx().cumulative_frame_nr();
    let mut click_handled = ui.data(|data| data.get_temp::<u64>(click_id)) == Some(frame);
    let table_clip = ui.clip_rect().intersect(ui.available_rect_before_wrap());
    super::controls::focus::noninteractive_region(
        ui,
        list_region_id,
        table_clip,
        &crate::i18n::tr_msg("Changed files"),
    );
    // Table row backgrounds expand into cell spacing; keep them inside the panel.
    ui.shrink_clip_rect(table_clip);
    ui.spacing_mut().item_spacing.x = 4.0;
    let widths_id = eframe::egui::Id::unique("files.header_column_widths");
    let [mut index_width, mut status_width] = ui
        .data_mut(|data| data.get_persisted::<[f32; 2]>(widths_id))
        .unwrap_or([52.0, 72.0]);
    let mut table = TableBuilder::new(ui)
        .id_salt("files.columns.v3")
        .resizable(false)
        .striped(true)
        .sense(Sense::CLICK)
        .cell_layout(Layout::left_to_right(Align::Center))
        .column(Column::exact(index_width))
        .column(Column::remainder().at_least(120.0).clip(true))
        .column(Column::exact(status_width))
        .min_scrolled_height(0.0);
    if let Some(position) = reveal {
        if let Some(file) = visible.get(position) {
            if let Some(row) = table_rows
                .iter()
                .position(|row| matches!(row, ChangeRow::File(index) if index == file))
            {
                table = table.scroll_to_row(row, None);
            }
        }
    }
    table
        .header(24.0, |mut header| {
            header.col(|ui| {
                ui.add_space(super::controls::TABLE_CELL_PADDING);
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
                ui.add_space(super::controls::TABLE_CELL_PADDING);
                ui.label(crate::i18n::tr_msg("File"));
                column_separator(ui, "file", &mut status_width, -1.0, 64.0..=120.0, palette);
            });
            header.col(|ui| {
                ui.add_space(super::controls::TABLE_CELL_PADDING);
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
                if let ChangeRow::Directory { key, label, files } = &table_rows[row.index()] {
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
                            app.workspace.selection.paths = files
                                .iter()
                                .map(|&index| app.workspace.changes[index].path.clone())
                                .collect();
                            app.workspace.selection.active = files.first().copied().unwrap_or(usize::MAX);
                            app.workspace.selection.anchor = app
                                .workspace.changes
                                .get(app.workspace.selection.active)
                                .map(|change| change.path.clone());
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
                let index = match &table_rows[row.index()] {
                    ChangeRow::File(index) => *index,
                    ChangeRow::Tracked(path, flags) => {
                        let selected = app.workspace.selection.paths.contains(path);
                        let response = tracked::show(row, path, *flags, palette, selected);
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
                    ChangeRow::Directory { .. } => return,
                };
                let change = &app.workspace.changes[index];
                let conflicted = change.kind == ChangeKind::Conflicted;
                let toggle_staged = !change.staged;
                let can_toggle = app.staging_allowed(index, toggle_staged) && !conflicted;
                row.set_selected(app.change_is_selected(index));
                let mut row_rect = Rect::NOTHING;
                let mut index_toggle = None;
                row.col(|ui| {
                    row_rect = ui.max_rect();
                    ui.spacing_mut().interact_size.y = row_height;
                    let mut checked = change.staged;
                    let tooltip = if conflicted {
                        crate::i18n::tr_msg("Double-click the file to open Conflict Solver")
                    } else if !operations_enabled {
                        crate::i18n::tr_msg("Wait for the current operation or refresh the repository")
                    } else if change.staged && app.workspace.merging {
                        crate::i18n::tr_msg("Use Discard to restore the pre-merge version of this file")
                    } else if change.staged && change.unstaged {
                        crate::i18n::tr_msg("Some changes are staged. Click to unstage; use Stage to include the remaining changes")
                    } else if change.staged {
                        crate::i18n::tr_msg("Unstage this file (preserve working-tree contents)")
                    } else {
                        crate::i18n::tr_msg("Stage all changes in this file")
                    };
                    let response = ui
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
                        .inner
                        .help_text(&tooltip)
                        .disabled_help_text(&tooltip);
                    if response.changed() {
                        staging_request = Some((index, !change.staged));
                    }
                    index_toggle = Some(response);
                });
                row.col(|ui| {
                    ui.add_space(super::controls::TABLE_CELL_PADDING);
                    icons::paint(ui, Icon::for_file(&change.path), status_color(change.kind, palette), 16.0);
                    ui.add_space(4.0);
                    let display_path = if app.settings.preferences.show_rename_source {
                        if let Some(source) = &change.original_path {
                            format!("{source} → {}", change.path)
                        } else {
                            change.path.clone()
                        }
                    } else {
                        change.path.clone()
                    };
                    let mut name = RichText::new(display_path).color(palette.text);
                    if change.kind == ChangeKind::Deleted {
                        name = name.strikethrough();
                    }
                    ui.add(eframe::egui::Label::new(name).truncate().show_tooltip_when_elided(false))
                        .help_text(if let Some(source) = &change.original_path {
                            format!("{source} → {}", change.path)
                        } else {
                            change.path.clone()
                        });
                });
                row.col(|ui| {
                    ui.add_space(super::controls::TABLE_CELL_PADDING);
                    row_rect = row_rect.union(ui.max_rect());
                    let color = status_color(change.kind, palette);
                    let fill = match change.kind {
                        ChangeKind::Modified | ChangeKind::Renamed => palette.modified_background,
                        ChangeKind::Added | ChangeKind::Untracked => palette.status_added,
                        ChangeKind::Ignored => palette.border,
                        ChangeKind::Deleted | ChangeKind::Conflicted => palette.status_removed,
                    };
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(19.0, 18.0), Sense::hover());
                    ui.painter().rect_filled(rect, 4.0, fill);
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        change.kind.code(),
                        FontId::new(crate::theme::ui_font_size(), semibold_family()),
                        color,
                    );
                    response.help_text(change.kind.label());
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
                    app.select_change(index, modifiers.command, modifiers.shift, &visible);
                    response.ctx.memory_mut(|memory| memory.request_focus(list_region_id));
                    response.ctx.data_mut(|data| data.insert_temp(click_id, frame));
                    click_handled = true;
                } else if response.secondary_clicked() && !click_handled {
                    if app.change_is_selected(index) { app.workspace.selection.active = index; }
                    else { app.select_change(index, false, false, &visible); }
                    response.ctx.memory_mut(|memory| memory.request_focus(list_region_id));
                    response.ctx.data_mut(|data| data.insert_temp(click_id, frame));
                    click_handled = true;
                }
                if let Some(action) = popup_menu::context(&response, palette, || file_context_menu(app, index)) {
                    file_request = Some((index, action));
                }
                if response.double_clicked() {
                    if conflicted {
                        file_request = Some((index, FileAction::Conflict(crate::conflict::Action::Edit)));
                    } else if can_toggle
                        && app.settings.preferences.file_double_click == crate::preferences::FileDoubleClick::ToggleStage
                    {
                        staging_request = Some((index, toggle_staged));
                    }
                }
            });
        });
    ui.data_mut(|data| data.insert_persisted(widths_id, [index_width, status_width]));
    if let Some((index, staged)) = staging_request {
        if !app.change_is_selected(index) {
            app.select_change(index, false, false, &visible);
        }
        if app.selected_change_indices().len() > 1 {
            app.set_selected_staged(staged);
        } else {
            app.set_staged(index, staged);
        }
    }
    if let Some((index, action)) = file_request {
        apply_file_action(ui, app, index, action, &visible);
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

fn column_separator(
    ui: &mut Ui,
    id: &str,
    width: &mut f32,
    direction: f32,
    range: std::ops::RangeInclusive<f32>,
    palette: Palette,
) {
    let rect = ui.max_rect();
    let x = rect.right() - 0.5;
    if let Some(delta) =
        super::controls::table_header_splitter(ui, ("files.header.resize", id), x, rect, palette)
    {
        *width = (*width + direction * delta).clamp(*range.start(), *range.end());
    }
}

fn ui_line(response: &eframe::egui::Response, row: Rect, clip: Rect, palette: Palette) {
    response
        .ctx
        .layer_painter(response.layer_id)
        .with_clip_rect(clip)
        .line_segment(
            [
                row.left_bottom() - Vec2::new(0.0, 0.5),
                row.right_bottom() - Vec2::new(0.0, 0.5),
            ],
            (1.0, palette.border.gamma_multiply(0.6)),
        );
}

#[cfg(test)]
mod tests;
