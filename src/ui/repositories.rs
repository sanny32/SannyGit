mod add_dialog;
mod drag;
mod menus;
mod name_line;
mod row;

#[cfg(test)]
use self::row::{inactive_repository_icon_color, repository_icon, REPOSITORY_ROW_SEPARATOR_INSET};
use self::{
    drag::{
        group_drag, group_drag_id, group_reorder_id, is_favorite, reorder_favorite_repositories,
        reorder_listed_repositories, repository_drag_id, repository_reorder_id, GroupDrag,
        GroupReorder, RepositoryDrag, RepositoryReorder,
    },
    menus::{apply_group_action, group_menu_entries, GroupAction, RepositoryAction},
    row::{
        repository_row, repository_row_height, repository_row_in_section, repository_row_separator,
        shown_branch, REPOSITORY_SEPARATOR_GAP,
    },
};
use super::controls::{
    icons::{self, Icon},
    popup_menu, section_header,
};
#[cfg(test)]
use crate::theme::semibold_family;
use crate::{
    app::{RepositoryJob, SannyGitApp},
    menu::MenuAction,
};
use eframe::egui::{Align, Layout, ScrollArea, Ui};
pub fn show(ui: &mut Ui, app: &mut SannyGitApp) {
    let palette = app.palette();
    add_dialog::show(ui, app, palette);
    let header = ui.allocate_ui_with_layout(
        eframe::egui::vec2(ui.available_width(), super::WORKSPACE_HEADER_HEIGHT),
        Layout::left_to_right(Align::Center),
        |ui| {
            let title = ui.heading(crate::i18n::tr_msg("Repositories")).rect;
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if app.busy() {
                    icons::unavailable(
                        ui,
                        Icon::Chevron,
                        "Wait for the current operation to finish",
                    );
                } else {
                    let groups: Vec<_> = app
                        .manager
                        .preferences
                        .groups
                        .iter()
                        .map(|group| group.name.clone())
                        .collect();
                    if let Some(action) =
                        popup_menu::button(ui, Icon::Chevron, "Manage repository groups", || {
                            use popup_menu::Entry as E;
                            let mut entries = vec![E::item("Add Group…", true, GroupAction::Add)];
                            if !groups.is_empty() {
                                entries.push(E::Separator);
                            }
                            let group_count = groups.len();
                            for (index, group) in groups.iter().enumerate() {
                                entries.push(E::submenu(
                                    group.clone(),
                                    group_menu_entries(group, index, group_count, true),
                                ));
                            }
                            entries
                        })
                    {
                        apply_group_action(app, action);
                    }
                }
                if icons::button(ui, Icon::Plus, "Open repository").clicked() {
                    app.open_add_repository_dialog();
                }
            });
            title
        },
    );
    super::header_separator(
        ui,
        header.response.rect.expand2(eframe::egui::vec2(8.0, 0.0)),
        palette,
    );
    super::panel_focus_underline(ui, header.response.rect, header.inner, palette);
    let marks = app.tracking.marks();
    let badge = app.tracking.badge();
    let tracking_help = app.tracking.description();
    let active_branch_status = Some((badge.as_str(), tracking_help.as_str(), marks.as_slice()));
    let inactive_statuses: Vec<(String, String, String, Vec<crate::tracking::SyncMark>)> =
        if app.settings.preferences.auto_fetch_inactive_repositories {
            app.repository_list
                .repositories
                .iter()
                .enumerate()
                .filter(|(index, _)| *index != app.repository_list.selected_repository)
                .filter_map(|(_, repo)| {
                    let status = app.inactive_tracking.status(&repo.path)?;
                    let marks = status.marks();
                    if marks.is_empty() {
                        return None;
                    }
                    let badge = crate::tracking::format_marks(&marks);
                    let help = status.description();
                    Some((repo.path.clone(), badge, help, marks))
                })
                .collect()
        } else {
            Vec::new()
        };
    let selected_repository = app.repository_list.selected_repository;
    let branch_status_for = |index: usize, path: &str| {
        if index == selected_repository {
            active_branch_status
        } else {
            inactive_statuses
                .iter()
                .find(|(stored, _, _, _)| crate::repository::same_path(stored, path))
                .map(|(_, badge, help, marks)| (badge.as_str(), help.as_str(), marks.as_slice()))
        }
    };
    let conflicted = app
        .workspace
        .changes
        .iter()
        .any(|change| change.kind == crate::models::ChangeKind::Conflicted);
    let show_path = app.settings.preferences.show_repository_path;
    let degraded_status: Vec<(String, String)> = app
        .repository_list
        .status_degraded
        .iter()
        .map(|entry| (entry.path.clone(), entry.summary.clone()))
        .collect();
    let status_error_for = |path: &str| {
        degraded_status
            .iter()
            .find(|(stored, _)| crate::repository::same_path(stored, path))
            .map(|(_, summary)| summary.as_str())
    };
    let height = repository_row_height(ui, show_path);
    let ungrouped_exists = app.repository_list.repositories.iter().any(|repository| {
        !is_favorite(&app.manager.preferences, &repository.path)
            && !app
                .manager
                .preferences
                .groups
                .iter()
                .any(|group| group.paths.contains(&repository.path))
    });
    let mut requested = None;
    let mut move_to = None;
    let mut context_action = None;
    let mut group_context_action = None;
    let enabled_actions: Vec<_> = [
        MenuAction::NewWindow,
        MenuAction::CloseRepository,
        MenuAction::ReloadHistory,
        MenuAction::Pull,
        MenuAction::Push,
        MenuAction::Synchronize,
        MenuAction::Refresh,
        MenuAction::RepositorySettings,
    ]
    .into_iter()
    .filter(|action| app.menu_action_enabled(*action))
    .collect();
    ScrollArea::vertical()
        .id_salt("repositories")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let group_names: Vec<_> = app
                .manager
                .preferences
                .groups
                .iter()
                .map(|g| g.name.clone())
                .collect();
            let favorite_repositories: Vec<_> = app
                .manager
                .preferences
                .favorites
                .iter()
                .filter_map(|fav_path| {
                    app.repository_list
                        .repositories
                        .iter()
                        .enumerate()
                        .find(|(_, r)| crate::repository::same_path(&r.path, fav_path))
                })
                .collect();
            if !favorite_repositories.is_empty() {
                let favorites_count = favorite_repositories.len();
                let _ = section_header(crate::i18n::tr_msg("Favorites"))
                    .id_salt("repository.favorites")
                    .default_open(true)
                    .show_unindented(ui, |ui| {
                        super::controls::tree_indent(ui, "repository.favorites.body", |ui| {
                            for (position, (index, repository)) in
                                favorite_repositories.into_iter().enumerate()
                            {
                                let draw_separator = show_path && position + 1 < favorites_count;
                                let branch = shown_branch(
                                    index,
                                    app.repository_list.selected_repository,
                                    &app.branches.current_branch,
                                    app.manager
                                        .repository_branches
                                        .get(&repository.path)
                                        .map(String::as_str),
                                );
                                let status_error = status_error_for(&repository.path);
                                if let Some(action) = repository_row_in_section(
                                    ui,
                                    index,
                                    repository,
                                    branch.as_deref(),
                                    app.manager
                                        .hosting
                                        .get(&repository.path)
                                        .copied()
                                        .map_or(Icon::Repository, Icon::for_provider),
                                    app.repository_list.selected_repository,
                                    app.workspace.merging,
                                    conflicted,
                                    branch_status_for(index, &repository.path),
                                    &mut app.manager.highlighted_repository,
                                    palette,
                                    &group_names,
                                    &app.manager.preferences,
                                    &mut requested,
                                    &mut move_to,
                                    height,
                                    &enabled_actions,
                                    draw_separator,
                                    show_path,
                                    true,
                                    status_error,
                                ) {
                                    context_action = Some((repository.path.clone(), action));
                                }
                            }
                        })
                    });
                if show_path && group_names.is_empty() && ungrouped_exists {
                    let (gap, _) = ui.allocate_exact_size(
                        eframe::egui::Vec2::new(ui.available_width(), REPOSITORY_SEPARATOR_GAP),
                        eframe::egui::Sense::hover(),
                    );
                    repository_row_separator(ui, gap, palette);
                }
            }
            let total_groups = group_names.len();
            let idle = !app.busy();
            for (group_index, group) in app
                .manager
                .preferences
                .groups
                .clone()
                .into_iter()
                .enumerate()
            {
                let response = section_header(group.name.as_str())
                    .id_salt(("repository.group", &group.name))
                    .default_open(true)
                    .show_unindented(ui, |ui| {
                        super::controls::tree_indent(
                            ui,
                            ("repository.group.body", &group.name),
                            |ui| {
                                let group_repositories: Vec<_> = app
                                    .repository_list
                                    .repositories
                                    .iter()
                                    .enumerate()
                                    .filter(|(_, r)| {
                                        !is_favorite(&app.manager.preferences, &r.path)
                                            && group.paths.contains(&r.path)
                                    })
                                    .collect();
                                let group_count = group_repositories.len();
                                for (position, (index, repository)) in
                                    group_repositories.into_iter().enumerate()
                                {
                                    let draw_separator = show_path
                                        && (position + 1 < group_count
                                            || (position + 1 == group_count && ungrouped_exists));
                                    let branch = shown_branch(
                                        index,
                                        app.repository_list.selected_repository,
                                        &app.branches.current_branch,
                                        app.manager
                                            .repository_branches
                                            .get(&repository.path)
                                            .map(String::as_str),
                                    );
                                    let status_error = status_error_for(&repository.path);
                                    if let Some(action) = repository_row(
                                        ui,
                                        index,
                                        repository,
                                        branch.as_deref(),
                                        app.manager
                                            .hosting
                                            .get(&repository.path)
                                            .copied()
                                            .map_or(Icon::Repository, Icon::for_provider),
                                        app.repository_list.selected_repository,
                                        app.workspace.merging,
                                        conflicted,
                                        branch_status_for(index, &repository.path),
                                        &mut app.manager.highlighted_repository,
                                        palette,
                                        &group_names,
                                        &app.manager.preferences,
                                        &mut requested,
                                        &mut move_to,
                                        height,
                                        &enabled_actions,
                                        draw_separator,
                                        show_path,
                                        status_error,
                                    ) {
                                        context_action = Some((repository.path.clone(), action));
                                    }
                                }
                            },
                        )
                    });
                let header_response = if idle && total_groups > 1 {
                    group_drag(ui, response.header_response, &group.name, palette)
                } else {
                    response.header_response
                };
                if let Some(action) = popup_menu::context(&header_response, palette, || {
                    group_menu_entries(&group.name, group_index, total_groups, idle)
                }) {
                    group_context_action = Some(action);
                }
                if header_response.clicked() || header_response.secondary_clicked() {
                    app.manager.preferences.selected_group = Some(group.name);
                }
            }
            let ungrouped_repositories: Vec<_> = app
                .repository_list
                .repositories
                .iter()
                .enumerate()
                .filter(|(_, r)| {
                    !is_favorite(&app.manager.preferences, &r.path)
                        && !app
                            .manager
                            .preferences
                            .groups
                            .iter()
                            .any(|g| g.paths.contains(&r.path))
                })
                .collect();
            let ungrouped_count = ungrouped_repositories.len();
            for (position, (index, repository)) in ungrouped_repositories.into_iter().enumerate() {
                let draw_separator = show_path && position + 1 < ungrouped_count;
                let branch = shown_branch(
                    index,
                    app.repository_list.selected_repository,
                    &app.branches.current_branch,
                    app.manager
                        .repository_branches
                        .get(&repository.path)
                        .map(String::as_str),
                );
                let status_error = status_error_for(&repository.path);
                if let Some(action) = repository_row(
                    ui,
                    index,
                    repository,
                    branch.as_deref(),
                    app.manager
                        .hosting
                        .get(&repository.path)
                        .copied()
                        .map_or(Icon::Repository, Icon::for_provider),
                    app.repository_list.selected_repository,
                    app.workspace.merging,
                    conflicted,
                    branch_status_for(index, &repository.path),
                    &mut app.manager.highlighted_repository,
                    palette,
                    &group_names,
                    &app.manager.preferences,
                    &mut requested,
                    &mut move_to,
                    height,
                    &enabled_actions,
                    draw_separator,
                    show_path,
                    status_error,
                ) {
                    context_action = Some((repository.path.clone(), action));
                }
            }
        });
    if let Some((path, action)) = context_action {
        match action {
            RepositoryAction::MoveTo(group) => app.assign_group(&path, group),
            RepositoryAction::Open => app.open_repository(path),
            RepositoryAction::NewWindow => {
                app.run_repository_job(RepositoryJob::NewRepositoryWindow(path))
            }
            RepositoryAction::Reveal => app.run_repository_job(RepositoryJob::Reveal(path)),
            RepositoryAction::OpenInTerminal => {
                app.run_repository_job(RepositoryJob::OpenInTerminal(path))
            }
            RepositoryAction::OpenInVsCode => {
                app.run_repository_job(RepositoryJob::OpenInVsCode(path))
            }
            RepositoryAction::CopyPath => {
                ui.ctx()
                    .copy_text(crate::repository::native_path_string(std::path::Path::new(
                        &path,
                    )))
            }
            RepositoryAction::Remove => app.request_remove_repository(path),
            RepositoryAction::Commit => ui.ctx().memory_mut(|memory| {
                memory.request_focus(eframe::egui::Id::unique("commit.message"))
            }),
            RepositoryAction::Log => {
                if app
                    .repository_list
                    .repositories
                    .get(app.repository_list.selected_repository)
                    .is_some_and(|repository| crate::repository::same_path(&repository.path, &path))
                {
                    app.open_repository_log(ui.ctx());
                }
            }
            RepositoryAction::Menu(action) => {
                if app
                    .repository_list
                    .repositories
                    .get(app.repository_list.selected_repository)
                    .is_some_and(|repository| crate::repository::same_path(&repository.path, &path))
                {
                    app.handle_menu_action(action, ui.ctx());
                }
            }
            RepositoryAction::Favorite => app.toggle_favorite(&path),
            RepositoryAction::Rename => app.open_rename_repository(path),
        }
    }
    if let Some(action) = group_context_action {
        apply_group_action(app, action);
    }
    if let Some((path, group)) = move_to {
        app.assign_group(&path, group);
    }
    let reorder = ui.data(|data| data.get_temp::<RepositoryReorder>(repository_reorder_id()));
    ui.data_mut(|data| data.remove::<RepositoryReorder>(repository_reorder_id()));
    if let Some(reorder) = reorder {
        if reorder.in_favorites {
            reorder_favorite_repositories(
                &mut app.manager.preferences.favorites,
                &reorder.path,
                &reorder.target,
                reorder.before,
            );
        } else {
            reorder_listed_repositories(
                &mut app.repository_list.repositories,
                &app.manager.preferences,
                &mut app.repository_list.selected_repository,
                &reorder.path,
                &reorder.target,
                reorder.before,
            );
        }
    }
    let group_reorder = ui.data(|data| data.get_temp::<GroupReorder>(group_reorder_id()));
    ui.data_mut(|data| data.remove::<GroupReorder>(group_reorder_id()));
    if let Some(reorder) = group_reorder {
        app.reorder_group(&reorder.name, &reorder.target, reorder.before);
    }
    if ui.input(|input| input.pointer.any_released()) {
        ui.data_mut(|data| {
            data.remove::<RepositoryDrag>(repository_drag_id());
            data.remove::<GroupDrag>(group_drag_id());
        });
    }
    if let Some(path) = requested {
        app.open_repository(path);
    }
}

#[cfg(test)]
mod tests;
