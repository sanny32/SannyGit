use crate::{
    app::SannyGitApp,
    theme::{semibold_family, Palette},
    ui::controls::icons::{self, Icon},
};
use eframe::egui::{FontId, Rect, Ui, Vec2};

pub(super) fn keyboard_selection(
    ui: &mut Ui,
    app: &mut SannyGitApp,
    visible: &[usize],
    focused: bool,
) -> Option<usize> {
    use eframe::egui::{Event, Key};
    if !focused
        || eframe::egui::Popup::is_any_open(ui.ctx())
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
        let active = visible
            .iter()
            .position(|&index| index == app.workspace.selection.active);
        let last = visible.len().saturating_sub(1);
        let position = match key {
            Key::ArrowUp => active
                .map(|position| position.saturating_sub(1))
                .unwrap_or(last),
            Key::ArrowDown => active.map(|position| (position + 1).min(last)).unwrap_or(0),
            Key::End => last,
            _ => 0,
        };
        if let Some(&index) = visible.get(position) {
            app.select_change(index, false, extend, visible);
            reveal = Some(position);
        }
    }
    reveal
}

pub(super) enum ChangeRow {
    Directory {
        key: String,
        label: String,
        files: Vec<usize>,
    },
    File(usize),
    Tracked(String, crate::git::index_files::IndexFlags),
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
    let tracked = tracked_rows(app);
    if !app.settings.preferences.changes_group_directories {
        return visible
            .iter()
            .copied()
            .map(ChangeRow::File)
            .chain(tracked)
            .collect();
    }
    let mut groups: std::collections::BTreeMap<String, Vec<ChangeRow>> =
        std::collections::BTreeMap::new();
    for &index in visible {
        let key = directory_key(&app.workspace.changes[index].path);
        groups.entry(key).or_default().push(ChangeRow::File(index));
    }
    for row in tracked {
        if let ChangeRow::Tracked(path, _) = &row {
            groups.entry(directory_key(path)).or_default().push(row);
        }
    }
    let mut rows = Vec::new();
    for (key, files) in groups {
        let label = if key.is_empty() {
            crate::i18n::tr_msg("Repository root")
        } else {
            key.clone()
        };
        let expanded = !collapsed.iter().any(|item| item == &key);
        rows.push(ChangeRow::Directory {
            key,
            label,
            files: files
                .iter()
                .filter_map(|row| match row {
                    ChangeRow::File(index) => Some(*index),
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
            prefs.shows_index_entry(*flags)
                && !changed.contains(path.as_str())
                && (prefs.show_subdirectory_files || !path.contains(['/', '\\']))
                && (needle.is_empty() || path.to_lowercase().contains(&needle))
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
            font_id: FontId::new(crate::theme::ui_font_size(), semibold_family()),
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
