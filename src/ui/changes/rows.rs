use crate::{
    app::SannyGitApp,
    preferences::ChangesScope,
    theme::Palette,
    ui::controls::icons::{self, Icon},
};
use eframe::egui::{Rect, Ui, Vec2};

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
pub(super) fn sync_display_order(ui: &mut Ui, app: &SannyGitApp) -> Vec<String> {
    let order_id = ui.make_persistent_id((
        app.repository_list.selected_repository,
        "files.display_order",
    ));
    let visible_paths: Vec<String> = app
        .workspace
        .changes
        .iter()
        .filter(|change| app.change_matches_filter(change))
        .map(|change| change.path.clone())
        .collect();
    let stored: Vec<String> = ui.data_mut(|data| data.get_persisted(order_id).unwrap_or_default());
    let mut order = stored.clone();
    if order.is_empty() {
        order.clone_from(&visible_paths);
    } else {
        let extra: Vec<String> = {
            let mut seen: std::collections::HashSet<&str> =
                order.iter().map(String::as_str).collect();
            visible_paths
                .iter()
                .filter(|path| seen.insert(path.as_str()))
                .cloned()
                .collect()
        };
        order.extend(extra);
    }
    let visible: std::collections::HashSet<&str> =
        visible_paths.iter().map(String::as_str).collect();
    order.retain(|path| visible.contains(path.as_str()));
    if order != stored {
        ui.data_mut(|data| data.insert_persisted(order_id, order.clone()));
    }
    order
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
            crate::i18n::tr_msg("Repository root")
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

/// Folder headers start at the left of the row, ahead of the file names.
///
/// Table cells clip to their own column, so this paints on the row layer instead.
pub(super) fn paint_directory_header(
    ui: &Ui,
    row: Rect,
    file_right: f32,
    clip: Rect,
    label: &str,
    expanded: bool,
    palette: Palette,
) -> Rect {
    let painter = ui.ctx().layer_painter(ui.layer_id()).with_clip_rect(clip);
    let icon = 14.0;
    let center_y = row.center().y;
    let left = row.left() + 2.0;
    let chevron = Rect::from_center_size(
        eframe::egui::pos2(left + icon * 0.5, center_y),
        Vec2::splat(icon),
    );
    if ui.input(|input| {
        input
            .pointer
            .hover_pos()
            .is_some_and(|pos| chevron.expand(2.0).contains(pos))
    }) {
        painter.rect_filled(chevron.expand(2.0), 3.0, palette.hover);
    }
    let angle = if expanded {
        0.0
    } else {
        -std::f32::consts::FRAC_PI_2
    };
    icons::paint_at(ui, &painter, Icon::Chevron, palette.text, chevron, angle);
    let folder = Rect::from_center_size(
        eframe::egui::pos2(chevron.right() + 4.0 + 8.0, center_y),
        Vec2::splat(16.0),
    );
    icons::paint_at(ui, &painter, Icon::Folder, palette.muted, folder, 0.0);
    let text_x = folder.right() + 4.0;
    let mut job = eframe::egui::text::LayoutJob {
        wrap: eframe::egui::text::TextWrapping::truncate_at_width((file_right - text_x).max(1.0)),
        ..Default::default()
    };
    job.append(
        label,
        0.0,
        eframe::egui::TextFormat {
            font_id: eframe::egui::TextStyle::Heading.resolve(ui.style()),
            color: palette.text,
            ..Default::default()
        },
    );
    let galley = painter.layout_job(job);
    painter.galley(
        eframe::egui::pos2(text_x, center_y - galley.size().y * 0.5),
        galley,
        palette.text,
    );
    chevron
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
