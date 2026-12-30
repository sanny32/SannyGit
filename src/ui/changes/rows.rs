use crate::{app::SannyGitApp, preferences::ChangesScope, theme::Palette};
use eframe::egui::{Checkbox, Direction, Layout, Rect, Response, Ui, UiBuilder, Vec2};

pub(super) fn index_checkbox(
    ui: &mut Ui,
    cell_rect: Rect,
    center_x: f32,
    enabled: bool,
    checked: &mut bool,
    indeterminate: bool,
) -> Response {
    let icon = ui.spacing().icon_width;
    let rect = Rect::from_center_size(
        eframe::egui::pos2(center_x, cell_rect.center().y),
        Vec2::new(icon + 4.0, cell_rect.height()),
    );
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::centered_and_justified(Direction::LeftToRight)),
        |ui| {
            ui.spacing_mut().interact_size = Vec2::new(icon, cell_rect.height());
            ui.spacing_mut().button_padding = Vec2::ZERO;
            ui.add_enabled(
                enabled,
                Checkbox::without_text(checked).indeterminate(indeterminate),
            )
        },
    )
    .inner
}

pub(super) fn file_checkbox_center_x(cell_rect: Rect, grouped: bool) -> f32 {
    if grouped {
        (cell_rect.left() + 39.0).min((cell_rect.right() - 12.0).max(cell_rect.center().x))
    } else {
        cell_rect.center().x
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FileTarget {
    Parent(usize),
    Submodule(usize),
}

pub(super) fn keyboard_selection(
    ui: &mut Ui,
    app: &mut SannyGitApp,
    targets: &[(FileTarget, ChangesScope)],
    visible: &[usize],
) -> Option<(FileTarget, ChangesScope)> {
    use eframe::egui::{Event, Key};
    if eframe::egui::Popup::is_any_open(ui.ctx())
        || ui.memory(|memory| memory.top_modal_layer().is_some())
    {
        return None;
    }
    let keys = ui.input_mut(|input| {
        let mut keys = Vec::new();
        input.events.retain(|event| {
            if let Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            {
                if !modifiers.alt
                    && !modifiers.command
                    && matches!(key, Key::ArrowUp | Key::ArrowDown | Key::Home | Key::End)
                {
                    keys.push((*key, modifiers.shift));
                    return false;
                }
            }
            true
        });
        keys
    });
    let mut reveal = None;
    for (key, extend) in keys {
        let selection = &app.workspace.selection;
        let submodules = &app.workspace.submodule_changes;
        let (file, scope) = submodules
            .selected
            .as_ref()
            .and_then(|(key, scope)| {
                submodules
                    .entries
                    .iter()
                    .position(|entry| &entry.key == key)
                    .map(|index| (FileTarget::Submodule(index), *scope))
            })
            .unwrap_or((FileTarget::Parent(selection.active), selection.scope));
        let active = targets
            .iter()
            .position(|&target| target == (file, scope))
            .or_else(|| targets.iter().position(|&(target, _)| target == file));
        let last = targets.len().saturating_sub(1);
        let position = match key {
            Key::ArrowUp => active
                .map(|position| position.saturating_sub(1))
                .unwrap_or(last),
            Key::ArrowDown => active.map(|position| (position + 1).min(last)).unwrap_or(0),
            Key::End => last,
            _ => 0,
        };
        if let Some(&(file, scope)) = targets.get(position) {
            match file {
                FileTarget::Parent(index) => select_row(app, index, scope, false, extend, visible),
                FileTarget::Submodule(index) => app.select_submodule_file(index, scope, ui.ctx()),
            }
            reveal = Some((file, scope));
        }
    }
    reveal
}

pub(super) fn select_row(
    app: &mut SannyGitApp,
    index: usize,
    scope: ChangesScope,
    toggle: bool,
    extend: bool,
    visible: &[usize],
) {
    if extend && scope != ChangesScope::All {
        let section: Vec<_> = visible
            .iter()
            .copied()
            .filter(|&index| in_scope(app, index, scope))
            .collect();
        app.select_change(index, toggle, extend, &section);
    } else {
        app.select_change(index, toggle, extend, visible);
    }
    let scope = if app.workspace.selection.active == index {
        scope
    } else {
        ChangesScope::All
    };
    set_scope(app, scope);
}

pub(super) fn sync_scope(app: &mut SannyGitApp) {
    let scope = app.workspace.selection.scope;
    if !app.settings.preferences.separate_working_tree_and_index {
        set_scope(app, ChangesScope::All);
        return;
    }
    let index = app.workspace.selection.active;
    if index >= app.workspace.changes.len() {
        set_scope(app, ChangesScope::All);
        return;
    }
    let filter = app.settings.preferences.changes_scope;
    if filter != ChangesScope::All && in_scope(app, index, filter) {
        set_scope(app, filter);
    } else if scope != ChangesScope::All && !in_scope(app, index, scope) {
        let other = if scope == ChangesScope::Staged {
            ChangesScope::Unstaged
        } else {
            ChangesScope::Staged
        };
        set_scope(app, other);
    }
}

pub(super) fn set_scope(app: &mut SannyGitApp, scope: ChangesScope) {
    if app.workspace.selection.scope != scope {
        app.workspace.selection.scope = scope;
        app.workspace.clear_diff_selection();
    }
}

fn in_scope(app: &SannyGitApp, index: usize, scope: ChangesScope) -> bool {
    change_in_scope(&app.workspace.changes[index], scope)
}

fn change_in_scope(change: &crate::models::ChangeFile, scope: ChangesScope) -> bool {
    match scope {
        ChangesScope::All => true,
        ChangesScope::Staged => change.staged,
        ChangesScope::Unstaged => change.unstaged || !change.staged,
    }
}

pub(super) enum ChangeRow {
    Section(ChangesScope),
    Directory {
        key: String,
        label: String,
        files: Vec<usize>,
        scope: ChangesScope,
    },
    File(usize, ChangesScope),
    Submodule(usize, ChangesScope),
    Tracked(String, crate::git::index_files::IndexFlags),
}

impl ChangeRow {
    pub(super) fn target(&self) -> Option<(FileTarget, ChangesScope)> {
        match *self {
            Self::File(index, scope) => Some((FileTarget::Parent(index), scope)),
            Self::Submodule(index, scope) => Some((FileTarget::Submodule(index), scope)),
            _ => None,
        }
    }
}

pub(super) fn directory_key(path: &str) -> String {
    match path.rfind('/') {
        Some(index) => path[..index].to_owned(),
        None => String::new(),
    }
}

/// Preserve row order while the working tree refreshes after staging or unstaging.
pub(super) fn sync_display_order(ui: &mut Ui, app: &SannyGitApp, visible: &mut [usize]) {
    let order_id = ui.make_persistent_id((
        app.repository_list.selected_repository,
        "files.display_order",
    ));
    let path = |index: usize| app.workspace.changes[index].path.as_str();
    ui.data_mut(|data| {
        let order = data.get_persisted_mut_or_default::<Vec<String>>(order_id);
        let matches_order = |indices: &[usize]| {
            order.len() == indices.len()
                && order
                    .iter()
                    .zip(indices)
                    .all(|(name, &index)| name == path(index))
        };
        if matches_order(visible) {
            return;
        }
        if !order.is_empty() {
            // New paths sort last, in their original order.
            let mut rank = std::collections::HashMap::with_capacity(order.len());
            for (position, name) in order.iter().enumerate() {
                rank.entry(name.as_str()).or_insert(position);
            }
            visible
                .sort_by_cached_key(|&index| rank.get(path(index)).copied().unwrap_or(usize::MAX));
        }
        if !matches_order(visible) {
            order.clear();
            order.extend(visible.iter().map(|&index| path(index).to_owned()));
        }
    });
}

pub(super) fn change_rows(
    app: &SannyGitApp,
    visible: &[usize],
    collapsed: &[String],
) -> Vec<ChangeRow> {
    if !app.settings.preferences.separate_working_tree_and_index {
        return section_rows(app, visible, collapsed, ChangesScope::All);
    }

    let mut rows = Vec::new();
    let filter = app.settings.preferences.changes_scope;
    for scope in [ChangesScope::Unstaged, ChangesScope::Staged] {
        if filter != ChangesScope::All && filter != scope {
            continue;
        }
        let section = section_rows(app, visible, collapsed, scope);
        if !section.is_empty() {
            rows.push(ChangeRow::Section(scope));
            rows.extend(section);
        }
    }
    rows
}

pub(super) fn collapse_key(scope: ChangesScope, directory: &str) -> String {
    match scope {
        ChangesScope::All => directory.to_owned(),
        ChangesScope::Staged => format!("staged:{directory}"),
        ChangesScope::Unstaged => format!("unstaged:{directory}"),
    }
}

fn section_rows(
    app: &SannyGitApp,
    visible: &[usize],
    collapsed: &[String],
    scope: ChangesScope,
) -> Vec<ChangeRow> {
    let files = visible
        .iter()
        .copied()
        .filter(|&index| in_scope(app, index, scope));
    let tracked = (scope != ChangesScope::Staged)
        .then(|| tracked_rows(app))
        .into_iter()
        .flatten();
    let submodules = app
        .workspace
        .submodule_changes
        .entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| {
            app.submodule_file_visible(entry) && change_in_scope(&entry.change, scope)
        })
        .map(|(index, _)| ChangeRow::Submodule(index, scope));
    if !app.settings.preferences.changes_group_directories {
        return files
            .map(|index| ChangeRow::File(index, scope))
            .chain(tracked)
            .chain(submodules)
            .collect();
    }
    let mut groups: std::collections::BTreeMap<String, Vec<ChangeRow>> =
        std::collections::BTreeMap::new();
    for index in files {
        let key = directory_key(&app.workspace.changes[index].path);
        groups
            .entry(key)
            .or_default()
            .push(ChangeRow::File(index, scope));
    }
    for row in tracked {
        if let ChangeRow::Tracked(path, _) = &row {
            groups.entry(directory_key(path)).or_default().push(row);
        }
    }
    for row in submodules {
        if let ChangeRow::Submodule(index, _) = row {
            let path = &app.workspace.submodule_changes.entries[index].display_path;
            groups.entry(directory_key(path)).or_default().push(row);
        }
    }
    let mut rows = Vec::new();
    for (directory, files) in groups {
        let key = collapse_key(scope, &directory);
        let label = if directory.is_empty() {
            "/".to_owned()
        } else {
            directory
        };
        let expanded = !collapsed.iter().any(|item| item == &key);
        rows.push(ChangeRow::Directory {
            key,
            label,
            scope,
            files: files
                .iter()
                .filter_map(|row| match row {
                    ChangeRow::File(index, _) => Some(*index),
                    _ => None,
                })
                .collect(),
        });
        if expanded {
            rows.extend(files);
        }
    }
    rows
}

fn tracked_rows(app: &SannyGitApp) -> impl Iterator<Item = ChangeRow> + '_ {
    let prefs = &app.settings.preferences;
    let show = prefs.shows_index_files()
        && prefs.changes_scope == crate::preferences::ChangesScope::All
        && app.workspace.change_filter == crate::app::ChangeFilter::All;
    let changed: std::collections::HashSet<_> = if show {
        app.workspace
            .changes
            .iter()
            .map(|change| change.path.as_str())
            .collect()
    } else {
        Default::default()
    };
    let needle = app.workspace.file_filter.trim().to_lowercase();
    show.then_some(&app.workspace.index_files)
        .into_iter()
        .flatten()
        .filter(move |&(path, flags)| {
            !changed.contains(path.as_str()) && app.index_file_matches_filter(path, *flags, &needle)
        })
        .map(|(path, flags)| ChangeRow::Tracked(path.clone(), *flags))
}

pub(super) fn toggle_collapsed(ctx: &eframe::egui::Context, id: eframe::egui::Id, key: &str) {
    ctx.data_mut(|data| {
        let mut collapsed: Vec<String> = data.get_persisted(id).unwrap_or_default();
        if let Some(index) = collapsed.iter().position(|item| item == key) {
            collapsed.remove(index);
        } else {
            collapsed.push(key.to_owned());
        }
        data.insert_persisted(id, collapsed);
    });
}

pub(super) fn column_separator(
    ui: &mut Ui,
    id: &str,
    width: &mut f32,
    direction: f32,
    range: std::ops::RangeInclusive<f32>,
    palette: Palette,
) {
    let rect = ui.max_rect();
    let x = rect.right() - 0.5;
    if let Some(delta) = crate::ui::controls::table_header_splitter(
        ui,
        ("files.header.resize", id),
        x,
        rect,
        palette,
    ) {
        *width = (*width + direction * delta).clamp(*range.start(), *range.end());
    }
}

pub(super) fn ui_line(response: &eframe::egui::Response, row: Rect, clip: Rect, palette: Palette) {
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
