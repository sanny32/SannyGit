use super::{
    drag::{repository_drag, RepositoryDragTarget},
    menus::{repository_menu_entries, RepositoryAction},
    name_line,
};
use crate::{
    menu::MenuAction,
    theme::semibold_family,
    ui::controls::{
        icons::{self, Icon},
        popup_menu,
        tooltips::{HelpBlock, HelpCard, TooltipResponse},
    },
};
use eframe::egui::{Align, Layout, RichText, TextStyle, Ui};
pub(super) fn shown_branch(
    index: usize,
    selected: usize,
    current: &str,
    cached: Option<&str>,
) -> Option<String> {
    if index == selected && !current.is_empty() {
        Some(current.to_owned())
    } else {
        cached
            .filter(|branch| !branch.is_empty())
            .map(ToOwned::to_owned)
    }
}

/// Gap between the repository name and the path line when repository paths are shown.
const REPOSITORY_PATH_GAP: f32 = 1.0;

/// Horizontal inset for two-line repository row separators (matches row outset).
pub(super) const REPOSITORY_ROW_SEPARATOR_INSET: f32 = 8.0;
/// Vertical gap between rows when paths are shown; the separator sits on its center line.
pub(super) const REPOSITORY_SEPARATOR_GAP: f32 = 9.0;

pub(super) fn repository_row_separator(
    ui: &Ui,
    gap: eframe::egui::Rect,
    palette: crate::theme::Palette,
) {
    let y = gap.center().y;
    ui.painter().line_segment(
        [
            eframe::egui::pos2(gap.left() + REPOSITORY_ROW_SEPARATOR_INSET, y),
            eframe::egui::pos2(gap.right() - REPOSITORY_ROW_SEPARATOR_INSET, y),
        ],
        (1.0, palette.border.gamma_multiply(0.6)),
    );
}

/// Inactive repository icons are a step paler than other muted ink.
pub(super) fn inactive_repository_icon_color(
    palette: crate::theme::Palette,
) -> eframe::egui::Color32 {
    let toward = palette.panel;
    let mix = |from: u8, to: u8| -> u8 {
        (f32::from(from) + (f32::from(to) - f32::from(from)) * 0.5).round() as u8
    };
    eframe::egui::Color32::from_rgb(
        mix(palette.muted.r(), toward.r()),
        mix(palette.muted.g(), toward.g()),
        mix(palette.muted.b(), toward.b()),
    )
}

pub(super) fn repository_icon(
    ui: &mut Ui,
    icon: Icon,
    color: eframe::egui::Color32,
) -> eframe::egui::Response {
    const GUTTER: f32 = 16.0;
    // Filled provider marks cover much more of their SVG viewport than the
    // outlined Git icon. Keep their layout gutter equal while balancing weight.
    let size = match icon {
        Icon::GitHub | Icon::GitLab | Icon::Bitbucket => 13.0,
        Icon::AzureDevOps => 14.0,
        _ => GUTTER,
    };
    let (rect, response) = ui.allocate_exact_size(
        eframe::egui::Vec2::splat(GUTTER),
        eframe::egui::Sense::hover(),
    );
    icons::image(icon, color, size).paint_at(
        ui,
        eframe::egui::Rect::from_center_size(rect.center(), eframe::egui::Vec2::splat(size)),
    );
    response
}

fn repository_path_font(ui: &Ui) -> eframe::egui::FontId {
    let mut font = TextStyle::Body.resolve(ui.style());
    font.size = (font.size - 2.0).max(1.0);
    font
}

/// Compact rows are a single line. When `show_path` is enabled, rows stack the
/// path under the name and stay only as tall as those two lines, plus the row inset.
pub(super) fn repository_row_height(ui: &Ui, show_path: bool) -> f32 {
    if !show_path {
        return 24.0;
    }
    let name_height = ui.text_style_height(&TextStyle::Body);
    let path_font = repository_path_font(ui);
    let path_height = ui.fonts_mut(|fonts| fonts.row_height(&path_font));
    // `selectable_row_with_outset` insets the content by 1px on each side.
    // One more pixel above and below keeps the glyphs off the selection edge.
    (name_height + REPOSITORY_PATH_GAP + path_height + 4.0).ceil()
}

#[allow(clippy::too_many_arguments)]
#[cfg(test)]
pub(super) fn repository_row(
    ui: &mut Ui,
    index: usize,
    repository: &crate::models::Repository,
    branch: Option<&str>,
    icon: Icon,
    selected: usize,
    merging: bool,
    conflicted: bool,
    branch_status: Option<(
        &str,
        &crate::ui::controls::tooltips::HelpCard,
        &[crate::tracking::SyncMark],
    )>,
    highlighted: &mut Option<String>,
    palette: crate::theme::Palette,
    groups: &[String],
    preferences: &crate::repository::BookmarkPreferences,
    requested: &mut Option<String>,
    move_to: &mut Option<(String, Option<String>)>,
    height: f32,
    enabled: &[MenuAction],
    draw_separator: bool,
    show_path: bool,
    status_error: Option<&str>,
) -> Option<RepositoryAction> {
    repository_row_in_section(
        ui,
        index,
        repository,
        branch,
        icon,
        selected,
        merging,
        conflicted,
        branch_status,
        highlighted,
        palette,
        groups,
        preferences,
        requested,
        move_to,
        height,
        enabled,
        draw_separator,
        show_path,
        false,
        false,
        status_error,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn repository_row_with_pending_clone(
    ui: &mut Ui,
    index: usize,
    repository: &crate::models::Repository,
    branch: Option<&str>,
    icon: Icon,
    selected: usize,
    merging: bool,
    conflicted: bool,
    branch_status: Option<(
        &str,
        &crate::ui::controls::tooltips::HelpCard,
        &[crate::tracking::SyncMark],
    )>,
    highlighted: &mut Option<String>,
    palette: crate::theme::Palette,
    groups: &[String],
    preferences: &crate::repository::BookmarkPreferences,
    requested: &mut Option<String>,
    move_to: &mut Option<(String, Option<String>)>,
    height: f32,
    enabled: &[MenuAction],
    draw_separator: bool,
    show_path: bool,
    status_error: Option<&str>,
    pending_clone: bool,
) -> Option<RepositoryAction> {
    repository_row_in_section(
        ui,
        index,
        repository,
        branch,
        icon,
        selected,
        merging,
        conflicted,
        branch_status,
        highlighted,
        palette,
        groups,
        preferences,
        requested,
        move_to,
        height,
        enabled,
        draw_separator,
        show_path,
        false,
        pending_clone,
        status_error,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn repository_row_in_section(
    ui: &mut Ui,
    index: usize,
    repository: &crate::models::Repository,
    branch: Option<&str>,
    icon: Icon,
    selected: usize,
    merging: bool,
    conflicted: bool,
    branch_status: Option<(
        &str,
        &crate::ui::controls::tooltips::HelpCard,
        &[crate::tracking::SyncMark],
    )>,
    highlighted: &mut Option<String>,
    palette: crate::theme::Palette,
    groups: &[String],
    preferences: &crate::repository::BookmarkPreferences,
    requested: &mut Option<String>,
    move_to: &mut Option<(String, Option<String>)>,
    height: f32,
    enabled: &[MenuAction],
    draw_separator: bool,
    show_path: bool,
    in_favorites: bool,
    pending_clone: bool,
    status_error: Option<&str>,
) -> Option<RepositoryAction> {
    let branch = if pending_clone { None } else { branch };
    let merging = merging && !pending_clone;
    let conflicted = conflicted && !pending_clone;
    let branch_status = if pending_clone { None } else { branch_status };
    let active = selected == index;
    let favorite = preferences
        .favorites
        .iter()
        .any(|path| path == &repository.path);
    let label = preferences
        .names
        .get(&repository.path)
        .map(String::as_str)
        .unwrap_or(repository.name.as_str());
    let selected_row = highlighted.as_deref().map_or(active, |path| {
        crate::repository::same_path(path, &repository.path)
    });
    let icon_color = if status_error.is_some() {
        palette.removed_text
    } else if active && branch_status.is_some_and(|(badge, _, _)| badge.contains(['↑', '↓'])) {
        palette.accent
    } else if active {
        palette.text
    } else {
        inactive_repository_icon_color(palette)
    };
    let badge = branch_status.map(|(badge, _, _)| badge).unwrap_or("");
    let marks = branch_status.map(|(_, _, marks)| marks).unwrap_or(&[]);
    let suffix = badge.to_owned();
    let suffix_width = ui
        .painter()
        .layout_no_wrap(
            suffix.clone(),
            TextStyle::Body.resolve(ui.style()),
            palette.muted,
        )
        .size()
        .x;
    let name_height = ui.text_style_height(&TextStyle::Body);
    let path_font = repository_path_font(ui);
    let path_height = ui.fonts_mut(|f| f.row_height(&path_font));
    let text_height = if show_path {
        name_height + REPOSITORY_PATH_GAP + path_height
    } else {
        20.0
    };
    let mut name_elided = false;
    let mut path_elided = false;
    let response = crate::ui::controls::selectable_row_with_outset(
        ui,
        selected_row,
        height,
        8.0,
        eframe::egui::Sense::click_and_drag(),
        |ui| {
            if show_path {
                ui.spacing_mut().item_spacing.y = REPOSITORY_PATH_GAP;
            }
            let mut icon_response = if pending_clone {
                super::pending_clone::spinner(ui)
            } else {
                repository_icon(ui, icon, icon_color)
            };
            if status_error.is_some() || (active && conflicted) {
                let mut tip = status_error.unwrap_or("").to_owned();
                if active && conflicted {
                    if !tip.is_empty() {
                        tip.push('\n');
                    }
                    tip.push_str(&crate::i18n::tr_msg("Unresolved conflicts"));
                }
                icon_response = icon_response.help_text(tip);
            }
            if active && conflicted {
                let badge = eframe::egui::Rect::from_min_size(
                    icon_response.rect.right_bottom() - eframe::egui::Vec2::splat(10.0),
                    eframe::egui::Vec2::splat(10.0),
                );
                ui.painter().rect_filled(badge, 2.0, palette.removed_text);
                ui.painter().text(
                    badge.center(),
                    eframe::egui::Align2::CENTER_CENTER,
                    "!",
                    eframe::egui::FontId::new(9.0, semibold_family()),
                    palette.editor,
                );
                icon_response.help_text(crate::i18n::tr_msg("Unresolved conflicts"));
            }
            let suffix_reserve = if suffix.is_empty() {
                0.0
            } else {
                suffix_width + ui.spacing().item_spacing.x
            };
            let width = (ui.available_width() - suffix_reserve).max(20.0);
            ui.allocate_ui_with_layout(
                eframe::egui::vec2(width, text_height),
                if show_path {
                    Layout::top_down(Align::Min)
                } else {
                    Layout::left_to_right(Align::Center).with_main_align(Align::Min)
                },
                |ui| {
                    ui.set_min_width(width);
                    let status_marker = if pending_clone {
                        Some(name_line::StatusMarker::Cloning)
                    } else if active && merging {
                        Some(name_line::StatusMarker::Merging)
                    } else {
                        None
                    };
                    name_elided = name_line::show(
                        ui,
                        label,
                        active,
                        branch,
                        favorite && status_marker.is_none(),
                        status_marker,
                        palette,
                        if show_path {
                            name_height
                        } else {
                            ui.available_height()
                        },
                    );
                    if show_path {
                        let full_path_width = ui
                            .painter()
                            .layout_no_wrap(
                                repository.path.clone(),
                                path_font.clone(),
                                palette.muted,
                            )
                            .size()
                            .x;
                        path_elided = full_path_width > ui.available_width();
                        ui.add(
                            eframe::egui::Label::new(
                                RichText::new(&repository.path)
                                    .font(path_font)
                                    .color(palette.muted),
                            )
                            .truncate()
                            .show_tooltip_when_elided(false),
                        );
                    }
                },
            );
            if !suffix.is_empty() {
                let job = if active {
                    crate::ui::sync_badge(ui, marks, palette)
                } else {
                    crate::ui::sync_badge_muted(ui, marks, palette)
                };
                ui.add(eframe::egui::Label::new(job).sense(eframe::egui::Sense::hover()));
            }
        },
    );
    if show_path && draw_separator {
        let (gap, _) = ui.allocate_exact_size(
            eframe::egui::Vec2::new(ui.available_width(), REPOSITORY_SEPARATOR_GAP),
            eframe::egui::Sense::hover(),
        );
        repository_row_separator(ui, gap, palette);
    }
    response.widget_info(|| {
        eframe::egui::WidgetInfo::selected(
            eframe::egui::Role::Button,
            response.enabled(),
            selected_row,
            label,
        )
    });
    let tip = repository_help(
        show_path,
        path_elided,
        name_elided,
        label,
        &repository.path,
        branch_status.map(|(_, help, _)| help),
        status_error,
    );
    let response = if tip.is_empty() {
        response
    } else {
        response.help_card(tip)
    };
    let response = if pending_clone {
        response
    } else {
        repository_drag(
            ui,
            response,
            &RepositoryDragTarget {
                path: &repository.path,
                label,
                icon,
                icon_color,
                in_favorites,
            },
            preferences,
            palette,
        )
    };
    let mut action = (!pending_clone)
        .then(|| {
            popup_menu::context(&response, palette, || {
                repository_menu_entries(active, favorite, groups, enabled)
            })
            .flatten()
        })
        .flatten();
    if matches!(action, Some(RepositoryAction::MoveTo(_))) {
        if let Some(RepositoryAction::MoveTo(group)) = action.take() {
            *move_to = Some((repository.path.clone(), group));
        }
    }
    if response.secondary_clicked() {
        *highlighted = Some(repository.path.clone());
    }
    if response.clicked() {
        *highlighted = Some(repository.path.clone());
    }
    if !pending_clone
        && (response.double_clicked()
            || (response.clicked() && !response.clicked_by(eframe::egui::PointerButton::Primary)))
    {
        *requested = Some(repository.path.clone());
    }
    action
}

fn repository_help(
    show_path: bool,
    path_elided: bool,
    name_elided: bool,
    label: &str,
    path: &str,
    tracking: Option<&HelpCard>,
    status_error: Option<&str>,
) -> HelpCard {
    let mut card = HelpCard::default();
    if name_elided {
        card.title = label.to_owned();
    }
    if !show_path || path_elided {
        if card.title.is_empty() {
            card.title = path.to_owned();
        } else if card.title != path {
            card.blocks.push(HelpBlock::text(path, 0));
        }
    }
    // A visible path already names the repository, so the tracking card is the
    // hover content only while the path itself is hidden.
    if !show_path {
        if let Some(tracking) = tracking {
            card.append(tracking);
        }
    }
    if let Some(error) = status_error.filter(|error| !error.is_empty()) {
        card.notes.push(error.to_owned());
    }
    card
}
