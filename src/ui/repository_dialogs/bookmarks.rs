use crate::{
    app::{RepositoryJob as Job, SannyGitApp},
    ui::controls::dialog_style::DialogResponse,
};
use eframe::egui::{self, ComboBox, Ui};
pub(super) fn add_worktree_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    use crate::ui::controls::dialog_style as style;

    let palette = app.palette();
    if app.manager.worktree_branches.is_empty() {
        let mut close = false;
        style::modal(ctx, palette, "repository.add_worktree.unavailable").show(ctx, |ui| {
            ui.set_width(370.0);
            style::setup(ui);
            ui.spacing_mut().item_spacing.y = 0.0;
            style::header_with_icon(
                ui,
                palette,
                "No (more) local branches available.",
                "You only can create worktrees for existing local branches that don't yet have an associated worktree.",
                crate::ui::controls::icons::Icon::Warning,
            );
            style::section(ui, palette.header, egui::Margin::symmetric(12, 10), |ui| {
                style::button_row(ui, |ui| {
                    close = ui.add(style::primary("OK", palette)).dialog_close();
                });
            });
        });
        if close {
            app.manager.dialog = None;
        }
        return;
    }
    let busy = app.busy();
    let mut accept = false;
    let mut cancel = false;
    style::modal(ctx, palette, "repository.add_worktree").show(ctx, |ui| {
        ui.set_width(480.0);
        style::setup(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        style::header(
            ui,
            palette,
            "Create another worktree from this repository",
            "Select the branch and directory to use for the new worktree.",
        );
        style::section(ui, palette.header, egui::Margin::symmetric(12, 10), |ui| {
            ui.add_enabled_ui(!busy, |ui| {
                egui::Grid::new("worktree.fields")
                    .num_columns(2)
                    .spacing([8.0, 8.0])
                    .show(ui, |ui| {
                        ui.label(crate::i18n::tr_msg("Branch:"));
                        ComboBox::from_id_salt("worktree.add.branch")
                            .width(ui.available_width())
                            .truncate()
                            .selected_text(if app.manager.worktree_branch.is_empty() {
                                crate::i18n::tr_msg("Select a local branch")
                            } else {
                                app.manager.worktree_branch.clone()
                            })
                            .show_ui(ui, |ui| {
                                for branch in &app.manager.worktree_branches {
                                    ui.selectable_value(
                                        &mut app.manager.worktree_branch,
                                        branch.clone(),
                                        branch,
                                    );
                                }
                            });
                        ui.end_row();
                        ui.label(crate::i18n::tr_msg("Directory:"));
                        ui.horizontal(|ui| {
                            let width = (ui.available_width() - 36.0).max(80.0);
                            ui.add(
                                crate::ui::controls::singleline(&mut app.manager.destination)
                                    .desired_width(width),
                            );
                            crate::ui::clone_dialog::choose_folder(
                                ui,
                                &mut app.manager.destination,
                            );
                        });
                        ui.end_row();
                    });
            });
        });
        style::section(ui, palette.header, egui::Margin::symmetric(12, 10), |ui| {
            style::button_row(ui, |ui| {
                cancel = ui
                    .add_enabled(!busy, style::button("Cancel"))
                    .dialog_cancel();
                accept = ui
                    .add_enabled(
                        !busy
                            && !app.manager.destination.trim().is_empty()
                            && app
                                .manager
                                .worktree_branches
                                .contains(&app.manager.worktree_branch),
                        style::primary("OK", palette),
                    )
                    .dialog_accept();
                if busy {
                    ui.spinner();
                }
            });
        });
    });
    if cancel {
        app.manager.dialog = None;
    } else if accept {
        app.run_repository_job(Job::AddWorktree {
            destination: app.manager.destination.clone(),
            branch: app.manager.worktree_branch.clone(),
            new_branch: false,
        });
    }
}

pub(super) fn remove_repository_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    let Some(path) = app.manager.repository_to_remove.clone() else {
        app.manager.dialog = None;
        return;
    };
    let palette = app.palette();
    let mut remove = false;
    let mut cancel = false;
    crate::ui::controls::dialog_style::modal(ctx, palette, "repository.remove").show(ctx, |ui| {
        ui.set_width(480.0);
        crate::ui::controls::dialog_style::setup(ui);
        crate::ui::controls::dialog_style::header(
            ui,
            palette,
            "Remove Repository",
            "Remove this repository from the list? Files on disk will be kept.",
        );
        crate::ui::controls::dialog_style::section(
            ui,
            palette.header,
            egui::Margin::same(18),
            |ui| {
                ui.add(egui::Label::new(&path).truncate())
                    .on_hover_text(&path);
                ui.label(crate::i18n::tr_msg(
                    "Any saved commit-message draft for this repository will be discarded.",
                ));
            },
        );
        crate::ui::controls::dialog_style::section(
            ui,
            palette.header,
            egui::Margin::symmetric(18, 12),
            |ui| {
                crate::ui::controls::dialog_style::button_row(ui, |ui| {
                    remove = ui
                        .add_enabled(
                            !app.busy(),
                            crate::ui::controls::dialog_style::button("Remove"),
                        )
                        .clicked();
                    cancel = ui
                        .add(crate::ui::controls::dialog_style::button("Cancel"))
                        .dialog_cancel();
                });
            },
        );
    });
    if cancel {
        app.manager.dialog = None;
        app.manager.repository_to_remove = None;
    } else if remove {
        app.confirm_remove_repository();
    }
}

pub(super) fn rename_repository_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    use crate::ui::controls::dialog_style as style;
    let palette = app.palette();
    let busy = app.busy();
    let mut rename = false;
    let mut cancel = false;
    style::modal(ctx, palette, "repository.rename").show(ctx, |ui| {
        ui.set_width(480.0);
        style::setup(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        style::header(
            ui,
            palette,
            "Rename repository",
            "Change the name shown in the repository list. The directory name stays the same.",
        );
        style::section(ui, palette.header, egui::Margin::same(18), |ui| {
            ui.add_enabled_ui(!busy, |ui| {
                ui.label(crate::i18n::tr_msg("Name"));
                ui.add(
                    crate::ui::controls::singleline(&mut app.manager.bookmark_name)
                        .desired_width(f32::INFINITY),
                );
            });
        });
        style::section(ui, palette.header, egui::Margin::symmetric(18, 12), |ui| {
            style::button_row(ui, |ui| {
                rename = ui
                    .add_enabled(
                        !busy && !app.manager.bookmark_name.trim().is_empty(),
                        style::primary("Rename", palette),
                    )
                    .dialog_accept();
                cancel = ui
                    .add_enabled(!busy, style::button("Cancel"))
                    .dialog_cancel();
            });
        });
    });
    if cancel {
        app.manager.dialog = None;
        app.manager.repository_rename_path = None;
    } else if rename {
        app.confirm_rename_repository();
    }
}

pub(super) fn rename_group_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    use crate::ui::controls::dialog_style as style;
    let palette = app.palette();
    let busy = app.busy();
    let mut rename = false;
    let mut cancel = false;
    style::modal(ctx, palette, "repository.group.rename").show(ctx, |ui| {
        ui.set_width(480.0);
        style::setup(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        style::header(
            ui,
            palette,
            "Rename group",
            "Change the group name. Repositories in the group stay where they are.",
        );
        style::section(ui, palette.header, egui::Margin::same(18), |ui| {
            ui.add_enabled_ui(!busy, |ui| {
                ui.label(crate::i18n::tr_msg("Group name"));
                ui.add(
                    crate::ui::controls::singleline(&mut app.manager.group_name)
                        .desired_width(f32::INFINITY),
                );
            });
        });
        style::section(ui, palette.header, egui::Margin::symmetric(18, 12), |ui| {
            style::button_row(ui, |ui| {
                rename = ui
                    .add_enabled(
                        !busy && !app.manager.group_name.trim().is_empty(),
                        style::primary("Rename", palette),
                    )
                    .dialog_accept();
                cancel = ui
                    .add_enabled(!busy, style::button("Cancel"))
                    .dialog_cancel();
            });
        });
    });
    if cancel {
        app.manager.dialog = None;
        app.manager.group_rename_from = None;
    } else if rename {
        app.confirm_rename_group();
    }
}

pub(super) fn delete_group_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    use crate::ui::controls::dialog_style as style;
    let palette = app.palette();
    let busy = app.busy();
    let name = app.manager.group_rename_from.clone().unwrap_or_default();
    let mut delete = false;
    let mut cancel = false;
    style::modal(ctx, palette, "repository.group.delete").show(ctx, |ui| {
        ui.set_width(480.0);
        style::setup(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        style::header(
            ui,
            palette,
            "Delete group",
            "Remove the group. Its repositories stay in the list.",
        );
        style::section(ui, palette.header, egui::Margin::same(18), |ui| {
            ui.label(crate::i18n::tr_args(
                "Delete group %{name}?",
                &[("name", &name)],
            ));
        });
        style::section(ui, palette.header, egui::Margin::symmetric(18, 12), |ui| {
            style::button_row(ui, |ui| {
                delete = ui
                    .add_enabled(!busy, style::primary("Delete", palette))
                    .dialog_accept();
                cancel = ui
                    .add_enabled(!busy, style::button("Cancel"))
                    .dialog_cancel();
            });
        });
    });
    if cancel {
        app.manager.dialog = None;
        app.manager.group_rename_from = None;
    } else if delete {
        app.confirm_delete_group();
    }
}

pub(crate) fn group_picker(ui: &mut Ui, app: &mut SannyGitApp) {
    if app.manager.preferences.groups.is_empty() {
        return;
    }
    ComboBox::from_id_salt("repository.group")
        .selected_text(
            app.manager
                .preferences
                .selected_group
                .as_deref()
                .unwrap_or(&crate::i18n::tr_msg("Ungrouped")),
        )
        .show_ui(ui, |ui| {
            ui.selectable_value(
                &mut app.manager.preferences.selected_group,
                None,
                crate::i18n::tr_msg("Ungrouped"),
            );
            for group in &app.manager.preferences.groups {
                ui.selectable_value(
                    &mut app.manager.preferences.selected_group,
                    Some(group.name.clone()),
                    &group.name,
                );
            }
        });
}
