mod directory;
mod header;
mod label;
pub(super) mod menu;
mod rows;
mod submodule;
mod table;
mod tracked;

#[cfg(test)]
use self::header::{changes_title, MERGE_BANNER_HEIGHT};
use self::{
    header::{changes_header, file_filter_bar, merge_banner},
    rows::{
        change_rows, collapse_key, directory_key, keyboard_selection, set_scope,
        sync_display_order, ChangeRow, FileTarget,
    },
};
#[cfg(test)]
use crate::{app::ChangeFilter, models::ChangeKind};
use crate::{app::SannyGitApp, preferences::ChangesScope};
use eframe::egui::Ui;
#[cfg(test)]
use eframe::egui::{Rect, Vec2};

pub fn show(ui: &mut Ui, app: &mut SannyGitApp) {
    let palette = app.palette();
    ui.spacing_mut().item_spacing.y = 0.0;
    changes_header(ui, app, palette);
    file_filter_bar(ui, app, palette);
    merge_banner(ui, app, palette);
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
    app.sync_submodule_file_selection();
    rows::sync_scope(app);
    let focused = ui.memory(|memory| memory.has_focus(list_region_id));
    let split = app.settings.preferences.separate_working_tree_and_index;
    let collapsed_id = ui.make_persistent_id((
        app.repository_list.selected_repository,
        if split {
            "files.split_collapsed_directories"
        } else {
            "files.collapsed_directories"
        },
    ));
    let mut collapsed: Vec<String> = ui
        .data_mut(|data| data.get_persisted(collapsed_id))
        .unwrap_or_default();
    let mut reveal = None;
    let mut table_rows = change_rows(app, &visible, &collapsed);
    if focused && !ui.ctx().text_edit_focused() {
        let targets = if split || app.settings.preferences.show_submodule_files {
            table_rows
                .iter()
                .filter_map(ChangeRow::target)
                .collect::<Vec<_>>()
        } else {
            visible
                .iter()
                .map(|&index| (FileTarget::Parent(index), ChangesScope::All))
                .collect()
        };
        if let Some((file, scope)) = keyboard_selection(ui, app, &targets, &visible) {
            if let FileTarget::Parent(index) = file {
                let key = collapse_key(scope, &directory_key(&app.workspace.changes[index].path));
                if app.settings.preferences.changes_group_directories && collapsed.contains(&key) {
                    collapsed.retain(|item| item != &key);
                    ui.data_mut(|data| data.insert_persisted(collapsed_id, collapsed.clone()));
                    table_rows = change_rows(app, &visible, &collapsed);
                }
            }
            reveal = table_rows
                .iter()
                .position(|row| row.target() == Some((file, scope)));
        }
    }
    if (focused || ui.rect_contains_pointer(ui.max_rect()))
        && !ui.ctx().text_edit_focused()
        && ui.input_mut(|input| {
            input.consume_key(eframe::egui::Modifiers::COMMAND, eframe::egui::Key::A)
        })
    {
        app.clear_submodule_file_selection();
        app.workspace.selection.paths = visible
            .iter()
            .map(|&i| app.workspace.changes[i].path.clone())
            .collect();
        if !visible.contains(&app.workspace.selection.active) {
            app.diff_closed = false;
            app.workspace.selection.active = visible.first().copied().unwrap_or(usize::MAX);
            set_scope(app, ChangesScope::All);
        }
    }
    super::controls::focus::noninteractive_region(
        ui,
        list_region_id,
        ui.clip_rect().intersect(ui.available_rect_before_wrap()),
        &crate::i18n::tr_msg("Changed files"),
    );
    let mut draw = |ui: &mut Ui, start: usize, end: usize, scope| {
        let local_reveal = reveal
            .filter(|&row| (start..end).contains(&row))
            .map(|row| row - start);
        table::show(
            ui,
            app,
            &table_rows[start..end],
            table::Options {
                scope,
                visible: &visible,
                collapsed: &collapsed,
                collapsed_id,
                list_region_id,
                reveal: local_reveal,
            },
        );
    };
    if let Some(ChangeRow::Section(first)) = table_rows.first() {
        let second = table_rows
            .iter()
            .enumerate()
            .skip(1)
            .find_map(|(index, row)| {
                if let ChangeRow::Section(scope) = row {
                    Some((index, *scope))
                } else {
                    None
                }
            });
        if let Some((index, second)) = second {
            let height = ui.available_height().max(0.0);
            let minimum = 72.0_f32.min(height / 2.0);
            eframe::egui::Panel::top(ui.scope_id().with("files.working_tree"))
                .resizable(true)
                .default_size(height / 2.0)
                .size_range(minimum..=height - minimum)
                .frame(eframe::egui::Frame::NONE.fill(palette.panel))
                .show(ui, |ui| draw(ui, 1, index, *first));
            draw(ui, index + 1, table_rows.len(), second);
        } else {
            draw(ui, 1, table_rows.len(), *first);
        }
    } else {
        draw(ui, 0, table_rows.len(), ChangesScope::All);
    }
}

#[cfg(test)]
mod tests;
