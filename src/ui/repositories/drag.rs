use super::row::{repository_icon, REPOSITORY_ROW_SEPARATOR_INSET};
use crate::ui::controls::icons::Icon;
use eframe::egui::{RichText, Ui};
/// Drag payload for one bookmark. The path is the bookmark identity.
#[derive(Clone)]
pub(super) struct RepositoryDrag {
    path: String,
    in_favorites: bool,
}

#[derive(Clone)]
pub(super) struct RepositoryReorder {
    pub(super) path: String,
    pub(super) target: String,
    pub(super) before: bool,
    pub(super) in_favorites: bool,
}

pub(super) fn repository_reorder_id() -> eframe::egui::Id {
    eframe::egui::Id::unique("sannygit.repository-reorder")
}

pub(super) fn repository_drag_id() -> eframe::egui::Id {
    eframe::egui::Id::unique("sannygit.repository-drag")
}

pub(super) fn is_favorite(
    preferences: &crate::repository::BookmarkPreferences,
    path: &str,
) -> bool {
    preferences
        .favorites
        .iter()
        .any(|candidate| crate::repository::same_path(candidate, path))
}

/// `None` is the ungrouped section. Group membership follows bookmark paths.
fn repository_section(
    preferences: &crate::repository::BookmarkPreferences,
    path: &str,
) -> Option<String> {
    preferences
        .groups
        .iter()
        .find(|group| {
            group
                .paths
                .iter()
                .any(|candidate| crate::repository::same_path(candidate, path))
        })
        .map(|group| group.name.clone())
}

fn same_repository_section(
    preferences: &crate::repository::BookmarkPreferences,
    left: &str,
    right: &str,
) -> bool {
    !is_favorite(preferences, left)
        && !is_favorite(preferences, right)
        && repository_section(preferences, left) == repository_section(preferences, right)
}

/// Move `path` before or after `target` inside the Favorites list.
pub(super) fn reorder_favorite_repositories(
    favorites: &mut Vec<String>,
    path: &str,
    target: &str,
    before: bool,
) -> bool {
    if path == target {
        return false;
    }
    let Some(from) = favorites
        .iter()
        .position(|entry| crate::repository::same_path(entry, path))
    else {
        return false;
    };
    let Some(target_at) = favorites
        .iter()
        .position(|entry| crate::repository::same_path(entry, target))
    else {
        return false;
    };
    let mut dest = if before { target_at } else { target_at + 1 };
    if from < dest {
        dest -= 1;
    }
    if from == dest {
        return false;
    }
    let item = favorites.remove(from);
    favorites.insert(dest, item);
    true
}

/// Move `path` before or after `target` inside their shared section.
///
/// Rows are drawn in bookmark order, filtered by group. Swapping only the
/// slots of that section keeps every other section where it is. The open
/// repository stays selected by path.
pub(super) fn reorder_listed_repositories(
    repositories: &mut [crate::models::Repository],
    preferences: &crate::repository::BookmarkPreferences,
    selected: &mut usize,
    path: &str,
    target: &str,
    before: bool,
) -> bool {
    if path == target || !same_repository_section(preferences, path, target) {
        return false;
    }
    let slots: Vec<usize> = repositories
        .iter()
        .enumerate()
        .filter(|(_, repository)| same_repository_section(preferences, &repository.path, path))
        .map(|(index, _)| index)
        .collect();
    let Some(from) = slots
        .iter()
        .position(|&index| crate::repository::same_path(&repositories[index].path, path))
    else {
        return false;
    };
    let Some(target_at) = slots
        .iter()
        .position(|&index| crate::repository::same_path(&repositories[index].path, target))
    else {
        return false;
    };
    let mut dest = if before { target_at } else { target_at + 1 };
    if from < dest {
        dest -= 1;
    }
    if from == dest {
        return false;
    }
    let selected_path = repositories
        .get(*selected)
        .map(|repository| repository.path.clone());
    if from < dest {
        for index in from..dest {
            repositories.swap(slots[index], slots[index + 1]);
        }
    } else {
        for index in (dest..from).rev() {
            repositories.swap(slots[index], slots[index + 1]);
        }
    }
    if let Some(selected_path) = selected_path {
        if let Some(index) = repositories
            .iter()
            .position(|repository| crate::repository::same_path(&repository.path, &selected_path))
        {
            *selected = index;
        }
    }
    true
}

fn repository_drop_line(
    ui: &Ui,
    rect: eframe::egui::Rect,
    before: bool,
    color: eframe::egui::Color32,
) {
    let y = if before {
        rect.top() + 1.0
    } else {
        rect.bottom() - 1.0
    };
    let inset = REPOSITORY_ROW_SEPARATOR_INSET;
    let left = rect.left() + inset;
    let right = rect.right() - inset;
    if right <= left {
        return;
    }
    ui.painter()
        .hline(left..=right, y, eframe::egui::Stroke::new(2.0, color));
}

pub(super) struct RepositoryDragTarget<'a> {
    pub(super) path: &'a str,
    pub(super) label: &'a str,
    pub(super) icon: Icon,
    pub(super) icon_color: eframe::egui::Color32,
    pub(super) in_favorites: bool,
}

/// Click, double-click, and the context menu stay on the row. A drag past the
/// click threshold reorders within Favorites, within the same group, or within
/// the ungrouped list.
///
/// The pointer stays the arrow. A small copy of the row follows it, offset
/// down and to the right, the way a Windows drag image does.
pub(super) fn repository_drag(
    ui: &mut Ui,
    response: eframe::egui::Response,
    target: &RepositoryDragTarget<'_>,
    preferences: &crate::repository::BookmarkPreferences,
    palette: crate::theme::Palette,
) -> eframe::egui::Response {
    let RepositoryDragTarget {
        path,
        label,
        icon,
        icon_color,
        in_favorites,
    } = *target;
    if ui.input(|input| input.key_pressed(eframe::egui::Key::Escape)) {
        ui.data_mut(|data| data.remove::<RepositoryDrag>(repository_drag_id()));
        return response;
    }
    if response.dragged() {
        ui.data_mut(|data| {
            data.insert_temp(
                repository_drag_id(),
                RepositoryDrag {
                    path: path.to_owned(),
                    in_favorites,
                },
            );
        });
        if let Some(pointer) = ui.input(|input| input.pointer.interact_pos()) {
            paint_repository_drag_image(ui, pointer, icon, icon_color, label, palette);
        }
    }
    if let Some(drag) = ui.data(|data| data.get_temp::<RepositoryDrag>(repository_drag_id())) {
        let same_scope = drag.in_favorites == in_favorites
            && (in_favorites || same_repository_section(preferences, &drag.path, path));
        if response.contains_pointer() && same_scope {
            if let Some(pointer) = ui.input(|input| input.pointer.interact_pos()) {
                let before = pointer.y < response.rect.center().y;
                repository_drop_line(ui, response.rect, before, palette.accent);
                if !crate::repository::same_path(&drag.path, path)
                    && ui.input(|input| input.pointer.any_released())
                {
                    ui.data_mut(|data| {
                        data.insert_temp(
                            repository_reorder_id(),
                            RepositoryReorder {
                                path: drag.path.clone(),
                                target: path.to_owned(),
                                before,
                                in_favorites,
                            },
                        );
                    });
                }
            }
        }
    }
    response
}

#[derive(Clone)]
pub(super) struct GroupDrag {
    name: String,
}

#[derive(Clone)]
pub(super) struct GroupReorder {
    pub(super) name: String,
    pub(super) target: String,
    pub(super) before: bool,
}

pub(super) fn group_reorder_id() -> eframe::egui::Id {
    eframe::egui::Id::unique("sannygit.group-reorder")
}

pub(super) fn group_drag_id() -> eframe::egui::Id {
    eframe::egui::Id::unique("sannygit.group-drag")
}

/// Click toggles the group section and selects it. A drag past the click
/// threshold reorders repository groups.
pub(super) fn group_drag(
    ui: &mut Ui,
    response: eframe::egui::Response,
    name: &str,
    palette: crate::theme::Palette,
) -> eframe::egui::Response {
    if ui.input(|input| input.key_pressed(eframe::egui::Key::Escape)) {
        ui.data_mut(|data| data.remove::<GroupDrag>(group_drag_id()));
        return response;
    }
    let response = response.interact(eframe::egui::Sense::drag());
    if response.dragged() {
        ui.data_mut(|data| {
            data.insert_temp(
                group_drag_id(),
                GroupDrag {
                    name: name.to_owned(),
                },
            );
        });
        if let Some(pointer) = ui.input(|input| input.pointer.interact_pos()) {
            paint_repository_drag_image(ui, pointer, Icon::Folder, palette.muted, name, palette);
        }
    }
    if let Some(drag) = ui.data(|data| data.get_temp::<GroupDrag>(group_drag_id())) {
        let row_rect = eframe::egui::Rect::from_min_max(
            eframe::egui::pos2(ui.max_rect().left(), response.rect.top()),
            eframe::egui::pos2(ui.max_rect().right(), response.rect.bottom()),
        );
        if let Some(pointer) = ui.input(|input| input.pointer.interact_pos()) {
            if row_rect.contains(pointer) {
                let before = pointer.y < row_rect.center().y;
                repository_drop_line(ui, row_rect, before, palette.accent);
                if drag.name != name && ui.input(|input| input.pointer.any_released()) {
                    ui.data_mut(|data| {
                        data.insert_temp(
                            group_reorder_id(),
                            GroupReorder {
                                name: drag.name.clone(),
                                target: name.to_owned(),
                                before,
                            },
                        );
                    });
                }
            }
        }
    }
    response
}

/// Windows keeps the arrow and draws the dragged item just below and to the right of it.
fn paint_repository_drag_image(
    ui: &Ui,
    pointer: eframe::egui::Pos2,
    icon: Icon,
    icon_color: eframe::egui::Color32,
    label: &str,
    palette: crate::theme::Palette,
) {
    let font = eframe::egui::TextStyle::Body.resolve(ui.style());
    let text_width = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, palette.text)
        .size()
        .x
        .min(200.0);
    eframe::egui::Area::new(eframe::egui::Id::unique("sannygit.repository-drag-image"))
        .order(eframe::egui::Order::Tooltip)
        .fixed_pos(pointer + eframe::egui::vec2(12.0, 16.0))
        .interactable(false)
        .fade_in(false)
        .show(ui.ctx(), |ui| {
            ui.set_opacity(0.92);
            eframe::egui::Frame::new()
                .fill(palette.panel)
                .stroke(eframe::egui::Stroke::new(1.0, palette.border))
                .corner_radius(4)
                .shadow(eframe::egui::Shadow {
                    offset: [1, 2],
                    blur: 8,
                    spread: 0,
                    color: palette.drag_shadow,
                })
                .inner_margin(eframe::egui::Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.horizontal(|ui| {
                        repository_icon(ui, icon, icon_color);
                        ui.add_sized(
                            [text_width, 16.0],
                            eframe::egui::Label::new(RichText::new(label).color(palette.text))
                                .truncate(),
                        );
                    });
                });
        });
}
