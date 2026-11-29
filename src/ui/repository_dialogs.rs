use super::controls::dialog_style::DialogResponse;
use crate::app::{RepositoryDialog as Dialog, RepositoryJob as Job, SannyGitApp};
use eframe::egui::{self, Button, ComboBox, RichText, ScrollArea, Ui, Window};

fn add_worktree_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    use super::controls::dialog_style as style;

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
                super::controls::icons::Icon::Warning,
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
                            super::clone_dialog::choose_folder(ui, &mut app.manager.destination);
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

fn remove_repository_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    let Some(path) = app.manager.repository_to_remove.clone() else {
        app.manager.dialog = None;
        return;
    };
    let palette = app.palette();
    let mut remove = false;
    let mut cancel = false;
    super::controls::dialog_style::modal(ctx, palette, "repository.remove").show(ctx, |ui| {
        ui.set_width(480.0);
        super::controls::dialog_style::setup(ui);
        super::controls::dialog_style::header(
            ui,
            palette,
            "Remove Repository",
            "Remove this repository from the list? Files on disk will be kept.",
        );
        super::controls::dialog_style::section(ui, palette.header, egui::Margin::same(18), |ui| {
            ui.add(egui::Label::new(&path).truncate())
                .on_hover_text(&path);
            ui.label(crate::i18n::tr_msg(
                "Any saved commit-message draft for this repository will be discarded.",
            ));
        });
        super::controls::dialog_style::section(
            ui,
            palette.header,
            egui::Margin::symmetric(18, 12),
            |ui| {
                super::controls::dialog_style::button_row(ui, |ui| {
                    remove = ui
                        .add_enabled(!app.busy(), super::controls::dialog_style::button("Remove"))
                        .clicked();
                    cancel = ui
                        .add(super::controls::dialog_style::button("Cancel"))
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

fn rename_repository_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    use super::controls::dialog_style as style;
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

fn rename_group_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    use super::controls::dialog_style as style;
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

fn delete_group_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    use super::controls::dialog_style as style;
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

pub(super) fn group_picker(ui: &mut Ui, app: &mut SannyGitApp) {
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

fn submodules_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    use super::controls::{dialog_style as style, tooltips::TooltipResponse};
    use crate::submodules::SubmoduleStatus;

    let palette = app.palette();
    let busy = app.busy();
    let repository_root = app
        .repositories
        .get(app.selected_repository)
        .map(|repository| std::path::PathBuf::from(&repository.path));
    let mut close = false;
    let mut job = None;

    style::modal(ctx, palette, "repository.submodules").show(ctx, |ui| {
        ui.set_width(580.0);
        style::setup(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        style::header(
            ui,
            palette,
            "Submodules",
            "Add, initialize, update, or reset submodule gitlinks in this repository.",
        );
        style::section(ui, palette.header, egui::Margin::symmetric(14, 10), |ui| {
            ScrollArea::vertical()
                .id_salt("repository.submodules.body")
                .max_height((ctx.content_rect().height() - 180.0).max(200.0))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    ui.add_enabled_ui(!busy, |ui| {
                        egui::Frame::new()
                            .fill(palette.panel)
                            .stroke((1.0, palette.border))
                            .inner_margin(6)
                            .show(ui, |ui| {
                                ScrollArea::vertical()
                                    .id_salt("repository.submodules.list")
                                    .max_height(132.0)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        if !app.manager.submodules_loaded {
                                            ui.label(
                                                RichText::new(crate::i18n::tr_msg(
                                                    "Loading submodules…",
                                                ))
                                                .color(palette.muted),
                                            );
                                        } else if app.manager.submodules.is_empty() {
                                            ui.label(
                                                RichText::new(crate::i18n::tr_msg(
                                                    "No submodules registered in this repository.",
                                                ))
                                                .color(palette.muted),
                                            );
                                        } else {
                                            for entry in &app.manager.submodules {
                                                let selected = app
                                                    .manager
                                                    .selected_submodule
                                                    .as_deref()
                                                    == Some(entry.path.as_str());
                                                let status =
                                                    crate::i18n::tr_msg(entry.status.label());
                                                let describe = entry
                                                    .describe
                                                    .as_deref()
                                                    .map(|value| format!(" ({value})"))
                                                    .unwrap_or_default();
                                                let label = format!(
                                                    "{}  {}  [{status}]{describe}",
                                                    entry.path,
                                                    entry.short_commit(),
                                                );
                                                let response =
                                                    ui.selectable_label(selected, label);
                                                if let Some(url) = &entry.url {
                                                    let detail = match &entry.branch {
                                                        Some(branch) => {
                                                            format!("{url} ({branch})")
                                                        }
                                                        None => url.clone(),
                                                    };
                                                    response.clone().help_text(detail);
                                                }
                                                if response.clicked() {
                                                    app.manager.selected_submodule =
                                                        Some(entry.path.clone());
                                                    app.manager.confirm_reset_submodule = false;
                                                }
                                            }
                                        }
                                    });
                            });

                        let selected = app.manager.selected_submodule.as_deref().and_then(|path| {
                            app.manager
                                .submodules
                                .iter()
                                .find(|entry| entry.path == path)
                                .cloned()
                        });
                        let has_submodules = !app.manager.submodules.is_empty();
                        ui.horizontal_wrapped(|ui| {
                            let can_init = selected.as_ref().is_some_and(|entry| {
                                entry.status == SubmoduleStatus::Uninitialized
                            });
                            if ui
                                .add_enabled(can_init, Button::new(crate::i18n::tr_msg("Init")))
                                .help_text(crate::i18n::tr_msg(
                                    "Initialize the selected submodule in Git config",
                                ))
                                .disabled_help_text(crate::i18n::tr_msg(
                                    "Select an uninitialized submodule",
                                ))
                                .clicked()
                            {
                                if let Some(entry) = &selected {
                                    job = Some(Job::InitSubmodule(Some(entry.path.clone())));
                                }
                            }
                            if ui
                                .add_enabled(
                                    selected.is_some(),
                                    Button::new(crate::i18n::tr_msg("Update")),
                                )
                                .help_text(crate::i18n::tr_msg(
                                    "Update the selected submodule to its recorded commit",
                                ))
                                .disabled_help_text(crate::i18n::tr_msg("Select a submodule first"))
                                .clicked()
                            {
                                if let Some(entry) = &selected {
                                    job = Some(Job::UpdateSubmodule {
                                        path: Some(entry.path.clone()),
                                        init: true,
                                        recursive: app.manager.submodule_recursive,
                                    });
                                }
                            }
                            if ui
                                .add_enabled(
                                    selected.is_some(),
                                    Button::new(crate::i18n::tr_msg("Reset Gitlink…")),
                                )
                                .help_text(crate::i18n::tr_msg(
                                    "Reset the selected submodule gitlink and checkout to HEAD",
                                ))
                                .disabled_help_text(crate::i18n::tr_msg("Select a submodule first"))
                                .clicked()
                            {
                                app.manager.confirm_reset_submodule = true;
                            }
                            if ui
                                .add_enabled(
                                    has_submodules,
                                    Button::new(crate::i18n::tr_msg("Update All")),
                                )
                                .help_text(crate::i18n::tr_msg(
                                    "Initialize and update all submodules in this repository",
                                ))
                                .disabled_help_text(crate::i18n::tr_msg(
                                    "No submodules registered in this repository.",
                                ))
                                .clicked()
                            {
                                job = Some(Job::UpdateSubmodule {
                                    path: None,
                                    init: true,
                                    recursive: app.manager.submodule_recursive,
                                });
                            }
                            let can_open = repository_root.is_some()
                                && selected.as_ref().is_some_and(|entry| {
                                    entry.status != SubmoduleStatus::Uninitialized
                                });
                            if ui
                                .add_enabled(can_open, Button::new(crate::i18n::tr_msg("Open")))
                                .help_text(crate::i18n::tr_msg(
                                    "Open the selected submodule as a repository",
                                ))
                                .disabled_help_text(crate::i18n::tr_msg(
                                    "Select an initialized submodule",
                                ))
                                .clicked()
                            {
                                if let (Some(root), Some(entry)) = (&repository_root, &selected) {
                                    let path = root.join(&entry.path);
                                    job = Some(Job::AddOrCreate(
                                        path.to_string_lossy().into_owned(),
                                    ));
                                }
                            }
                        });

                        ui.checkbox(
                            &mut app.manager.submodule_recursive,
                            crate::i18n::tr_msg("Include nested submodules (--recursive)"),
                        );

                        if app.manager.confirm_reset_submodule {
                            if let Some(entry) = &selected {
                                ui.separator();
                                ui.label(crate::i18n::tr_args(
                                    "Reset gitlink for %{path} to HEAD?",
                                    &[("path", &entry.path)],
                                ));
                                ui.label(
                                    RichText::new(crate::i18n::tr_msg(
                                        "Restores the recorded gitlink in the index and checks out that commit in the submodule. Uncommitted files inside the submodule are not overwritten.",
                                    ))
                                    .small()
                                    .color(palette.muted),
                                );
                                ui.horizontal(|ui| {
                                    if ui
                                        .button(crate::i18n::tr_msg("Cancel"))
                                        .clicked()
                                    {
                                        app.manager.confirm_reset_submodule = false;
                                    }
                                    if ui
                                        .add(style::primary("Reset Gitlink", palette))
                                        .clicked()
                                    {
                                        job = Some(Job::ResetSubmoduleGitlink(entry.path.clone()));
                                    }
                                });
                            }
                        }

                        ui.separator();
                        ui.label(
                            RichText::new(crate::i18n::tr_msg("Add submodule"))
                                .family(crate::theme::semibold_family()),
                        );
                        let label_width = 72.0;
                        let field_width = (ui.available_width() - label_width - 8.0).max(160.0);
                        egui::Grid::new("submodules.add.fields")
                            .num_columns(2)
                            .min_col_width(label_width)
                            .spacing([8.0, 6.0])
                            .show(ui, |ui| {
                                ui.add(egui::Label::new(crate::i18n::tr_msg("URL:")).extend());
                                ui.add(
                                    crate::ui::controls::singleline(&mut app.manager.submodule_url)
                                        .desired_width(field_width),
                                );
                                ui.end_row();
                                ui.add(egui::Label::new(crate::i18n::tr_msg("Path:")).extend());
                                ui.add(
                                    crate::ui::controls::singleline(&mut app.manager.submodule_path)
                                        .desired_width(field_width)
                                        .hint_text("libs/example"),
                                );
                                ui.end_row();
                                ui.add(egui::Label::new(crate::i18n::tr_msg("Branch:")).extend());
                                ui.add(
                                    crate::ui::controls::singleline(
                                        &mut app.manager.submodule_branch,
                                    )
                                    .desired_width(field_width)
                                    .hint_text(crate::i18n::tr_msg("Optional")),
                                );
                                ui.end_row();
                            });
                    });
                });
        });
        style::section(ui, palette.header, egui::Margin::symmetric(14, 10), |ui| {
            style::button_row(ui, |ui| {
                let can_add = !busy
                    && !app.manager.submodule_url.trim().is_empty()
                    && !app.manager.submodule_path.trim().is_empty();
                let add_response =
                    ui.add_enabled(can_add, style::primary("Add Submodule", palette));
                let add_triggered = if app.manager.confirm_reset_submodule {
                    add_response.clicked()
                } else {
                    add_response.dialog_accept()
                };
                if add_triggered {
                    let branch = app.manager.submodule_branch.trim();
                    job = Some(Job::AddSubmodule {
                        url: app.manager.submodule_url.clone(),
                        path: app.manager.submodule_path.clone(),
                        branch: (!branch.is_empty()).then(|| branch.to_owned()),
                    });
                }
                close = ui
                    .add_enabled(!busy, style::button("Close"))
                    .dialog_cancel();
                if busy {
                    ui.spinner();
                }
            });
        });
    });

    if close {
        app.manager.dialog = None;
        app.manager.confirm_reset_submodule = false;
    } else if let Some(job) = job {
        app.run_repository_job(job);
    }
}

fn git_lfs_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    use super::controls::dialog_style as style;
    use super::controls::tooltips::TooltipResponse;

    let palette = app.palette();
    let busy = app.busy();
    let mut job = None;
    let mut close = false;
    let tab_id = egui::Id::unique("repository.git_lfs.tab");
    let mut tab = ctx.data_mut(|data| data.get_temp::<usize>(tab_id).unwrap_or(0));

    let installed = app
        .manager
        .lfs_overview
        .as_ref()
        .is_some_and(|overview| overview.installed);
    let filter_configured = app
        .manager
        .lfs_overview
        .as_ref()
        .is_some_and(|overview| overview.filter_configured);
    let version = app
        .manager
        .lfs_overview
        .as_ref()
        .and_then(|overview| overview.version.clone());

    style::modal(ctx, palette, "repository.git_lfs").show(ctx, |ui| {
        ui.set_width(580.0_f32.min(ctx.content_rect().width() - 48.0));
        style::setup(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        style::header(
            ui,
            palette,
            "Git LFS",
            "Inspect Git LFS status and manage tracked file patterns for this repository.",
        );
        style::section(ui, palette.header, egui::Margin::same(14), |ui| {
            ScrollArea::vertical()
                .id_salt("repository.git_lfs.body")
                .max_height((ctx.content_rect().height() - 210.0).max(160.0))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    ui.add_enabled_ui(!busy, |ui| {
                        let (summary_text, summary_color) = if !app.manager.lfs_loaded {
                            (
                                crate::i18n::tr_msg("Loading Git LFS status…"),
                                palette.muted,
                            )
                        } else if installed {
                            let filter_state = if filter_configured {
                                crate::i18n::tr_msg("Filters configured")
                            } else {
                                crate::i18n::tr_msg("Filters not configured")
                            };
                            let label = match &version {
                                Some(ver) => format!("{ver} — {filter_state}"),
                                None => format!(
                                    "{} — {filter_state}",
                                    crate::i18n::tr_msg("Git LFS installed")
                                ),
                            };
                            (label, palette.text)
                        } else {
                            (
                                crate::i18n::tr_msg(
                                    "Git LFS is not installed or not available in PATH.",
                                ),
                                palette.warning,
                            )
                        };

                        egui::Sides::new().show(
                            ui,
                            |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&summary_text).color(summary_color),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(&summary_text);
                            },
                            |ui| {
                                if ui
                                    .add_enabled(
                                        app.manager.lfs_loaded,
                                        Button::new(crate::i18n::tr_msg("Refresh")),
                                    )
                                    .help_text(crate::i18n::tr_msg("Reload Git LFS status and patterns"))
                                    .clicked()
                                {
                                    job = Some(Job::InspectLfs);
                                }
                                if ui
                                    .add_enabled(
                                        app.manager.lfs_loaded && installed,
                                        Button::new(crate::i18n::tr_msg("Install Local")),
                                    )
                                    .help_text(crate::i18n::tr_msg(
                                        "Configure Git LFS filters and hooks locally for this repository (git lfs install --local)",
                                    ))
                                    .disabled_help_text(crate::i18n::tr_msg(
                                        "Install Git LFS on this system to configure repository filters",
                                    ))
                                    .clicked()
                                {
                                    job = Some(Job::InstallLfsLocal);
                                }
                            },
                        );

                        egui::Sides::new().show(
                            ui,
                            |ui| {
                                ui.label(
                                    RichText::new(crate::i18n::tr_msg("Tracked patterns"))
                                        .family(crate::theme::semibold_family()),
                                );
                            },
                            |ui| {
                                let can_untrack = app.manager.lfs_loaded
                                    && installed
                                    && app.manager.selected_lfs_pattern.is_some();
                                if ui
                                    .add_enabled(
                                        can_untrack,
                                        Button::new(crate::i18n::tr_msg("Untrack Selected")),
                                    )
                                    .help_text(crate::i18n::tr_msg(
                                        "Remove the selected Git LFS pattern from .gitattributes",
                                    ))
                                    .disabled_help_text(if !installed {
                                        crate::i18n::tr_msg(
                                            "Install Git LFS on this system to edit tracked patterns",
                                        )
                                    } else {
                                        crate::i18n::tr_msg("Select a tracked pattern first")
                                    })
                                    .clicked()
                                {
                                    if let Some(pattern) =
                                        app.manager.selected_lfs_pattern.clone()
                                    {
                                        job = Some(Job::UntrackLfsPattern(pattern));
                                    }
                                }
                            },
                        );

                        egui::Frame::new()
                            .fill(palette.panel)
                            .stroke((1.0, palette.border))
                            .inner_margin(6)
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ScrollArea::vertical()
                                    .id_salt("repository.git_lfs.patterns")
                                    .auto_shrink([false, false])
                                    .max_height(92.0)
                                    .show(ui, |ui| {
                                        ui.set_min_height(88.0);
                                        if !app.manager.lfs_loaded {
                                            ui.label(
                                                RichText::new(crate::i18n::tr_msg(
                                                    "Loading Git LFS status…",
                                                ))
                                                .color(palette.muted),
                                            );
                                        } else if let Some(overview) = &app.manager.lfs_overview {
                                            if overview.tracked_patterns.is_empty() {
                                                ui.label(
                                                    RichText::new(crate::i18n::tr_msg(
                                                        "No Git LFS tracking patterns configured.",
                                                    ))
                                                    .color(palette.muted),
                                                );
                                            } else {
                                                for rule in &overview.tracked_patterns {
                                                    let selected = app
                                                        .manager
                                                        .selected_lfs_pattern
                                                        .as_deref()
                                                        == Some(rule.pattern.as_str());
                                                    let lockable = if rule.lockable {
                                                        format!(
                                                            " [{}]",
                                                            crate::i18n::tr_msg("lockable")
                                                        )
                                                    } else {
                                                        String::new()
                                                    };
                                                    let label = format!(
                                                        "{}  ({}){lockable}",
                                                        rule.pattern, rule.source
                                                    );
                                                    if ui
                                                        .selectable_label(selected, label)
                                                        .clicked()
                                                    {
                                                        app.manager.selected_lfs_pattern =
                                                            Some(rule.pattern.clone());
                                                    }
                                                }
                                            }
                                        }
                                    });
                            });

                        let status_count = app
                            .manager
                            .lfs_overview
                            .as_ref()
                            .map_or(0, |overview| overview.status_entries.len());
                        let files_count = app
                            .manager
                            .lfs_overview
                            .as_ref()
                            .map_or(0, |overview| overview.tracked_files.len());
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let status_tab = crate::i18n::tr_args(
                                "LFS Status (%{count})",
                                &[("count", &status_count.to_string())],
                            );
                            if ui.selectable_label(tab == 0, status_tab).clicked() {
                                tab = 0;
                            }
                            let files_tab = crate::i18n::tr_args(
                                "Tracked Files (%{count})",
                                &[("count", &files_count.to_string())],
                            );
                            if ui.selectable_label(tab == 1, files_tab).clicked() {
                                tab = 1;
                            }
                        });
                        ctx.data_mut(|data| data.insert_temp(tab_id, tab));

                        egui::Frame::new()
                            .fill(palette.panel)
                            .stroke((1.0, palette.border))
                            .inner_margin(6)
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ScrollArea::vertical()
                                    .id_salt(("repository.git_lfs.items", tab))
                                    .auto_shrink([false, false])
                                    .max_height(104.0)
                                    .show(ui, |ui| {
                                        ui.set_min_height(96.0);
                                        if !app.manager.lfs_loaded {
                                            ui.label(
                                                RichText::new(crate::i18n::tr_msg(
                                                    "Loading Git LFS status…",
                                                ))
                                                .color(palette.muted),
                                            );
                                        } else if let Some(overview) = &app.manager.lfs_overview {
                                            if !overview.installed {
                                                ui.label(
                                                    RichText::new(crate::i18n::tr_msg(
                                                        "Install Git LFS to inspect LFS status and tracked objects.",
                                                    ))
                                                    .color(palette.muted),
                                                );
                                            } else if tab == 0 {
                                                if overview.status_entries.is_empty() {
                                                    ui.label(
                                                        RichText::new(crate::i18n::tr_msg(
                                                            "No pending Git LFS changes.",
                                                        ))
                                                        .color(palette.muted),
                                                    );
                                                } else {
                                                    for entry in &overview.status_entries {
                                                        let line = format!(
                                                            "[{}]  {}",
                                                            entry.code(),
                                                            entry.path
                                                        );
                                                        ui.add(egui::Label::new(line).truncate())
                                                            .on_hover_text(&entry.path);
                                                    }
                                                }
                                            } else if overview.tracked_files.is_empty() {
                                                ui.label(
                                                    RichText::new(crate::i18n::tr_msg(
                                                        "No Git LFS objects tracked in HEAD.",
                                                    ))
                                                    .color(palette.muted),
                                                );
                                            } else {
                                                for file in &overview.tracked_files {
                                                    let state =
                                                        crate::i18n::tr_msg(file.state.label());
                                                    let size = file
                                                        .size
                                                        .as_deref()
                                                        .map(|value| format!(" ({value})"))
                                                        .unwrap_or_default();
                                                    let line = format!(
                                                        "{}  {}  [{state}]{size}",
                                                        file.path,
                                                        file.short_oid()
                                                    );
                                                    ui.add(egui::Label::new(line).truncate())
                                                        .on_hover_text(&file.path);
                                                }
                                            }
                                        }
                                    });
                            });

                        ui.separator();
                        ui.label(
                            RichText::new(crate::i18n::tr_msg("Track pattern"))
                                .family(crate::theme::semibold_family()),
                        );
                        let label_width = 72.0;
                        let field_width = (ui.available_width() - label_width - 8.0).max(160.0);
                        egui::Grid::new("git_lfs.track.fields")
                            .num_columns(2)
                            .min_col_width(label_width)
                            .spacing([8.0, 6.0])
                            .show(ui, |ui| {
                                ui.add(egui::Label::new(crate::i18n::tr_msg("Pattern:")).extend());
                                ui.add(
                                    crate::ui::controls::singleline(
                                        &mut app.manager.lfs_pattern_input,
                                    )
                                    .desired_width(field_width)
                                    .hint_text("*.psd"),
                                );
                                ui.end_row();
                            });
                    });
                });
        });
        style::section(ui, palette.header, egui::Margin::symmetric(14, 10), |ui| {
            style::button_row(ui, |ui| {
                let can_track = !busy
                    && app.manager.lfs_loaded
                    && installed
                    && !app.manager.lfs_pattern_input.trim().is_empty();
                let track_response = ui
                    .add_enabled(can_track, style::primary("Track Pattern", palette))
                    .help_text(crate::i18n::tr_msg(
                        "Add the pattern to .gitattributes using git lfs track",
                    ))
                    .disabled_help_text(if !installed {
                        crate::i18n::tr_msg(
                            "Install Git LFS on this system to track patterns",
                        )
                    } else {
                        crate::i18n::tr_msg("Enter a file path or pattern to track with Git LFS.")
                    });
                if track_response.dialog_accept() {
                    job = Some(Job::TrackLfsPattern(app.manager.lfs_pattern_input.clone()));
                }
                close = ui
                    .add_enabled(!busy, style::button("Close"))
                    .dialog_cancel();
                if busy {
                    ui.spinner();
                }
            });
        });
    });

    if close {
        app.manager.dialog = None;
    } else if let Some(job) = job {
        app.run_repository_job(job);
    }
}

pub fn show(ui: &mut Ui, app: &mut SannyGitApp) {
    if app.manager.dialog == Some(Dialog::AddWorktree) {
        add_worktree_dialog(ui.ctx(), app);
        return;
    }
    if app.manager.dialog == Some(Dialog::Submodules) {
        submodules_dialog(ui.ctx(), app);
        return;
    }
    if app.manager.dialog == Some(Dialog::GitLfs) {
        git_lfs_dialog(ui.ctx(), app);
        return;
    }
    if app.network_dialog.is_some() {
        super::remote_dialog::show(ui.ctx(), app);
        return;
    }
    if app.manager.dialog == Some(Dialog::Clone) {
        super::clone_dialog::show(ui.ctx(), app);
        return;
    }
    if app.manager.dialog == Some(Dialog::Settings) {
        settings_dialog(ui.ctx(), app);
        return;
    }
    if app.manager.dialog == Some(Dialog::RemoveRepository) {
        remove_repository_dialog(ui.ctx(), app);
        return;
    }
    if app.manager.dialog == Some(Dialog::RenameRepository) {
        rename_repository_dialog(ui.ctx(), app);
        return;
    }
    if app.manager.dialog == Some(Dialog::RenameGroup) {
        rename_group_dialog(ui.ctx(), app);
        return;
    }
    if app.manager.dialog == Some(Dialog::DeleteGroup) {
        delete_group_dialog(ui.ctx(), app);
        return;
    }
    if app.manager.dialog == Some(Dialog::Search) {
        search_dialog(ui.ctx(), app);
        return;
    }
    if app.busy() && app.manager.cancel.is_some() && !app.background_progress_only {
        Window::new(crate::i18n::tr_msg("Repository operation"))
            .anchor(
                eframe::egui::Align2::CENTER_CENTER,
                eframe::egui::Vec2::ZERO,
            )
            .id(egui::Id::unique("repository.progress"))
            .collapsible(false)
            .resizable(false)
            .show(ui.ctx(), |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(crate::i18n::tr_msg(&app.status));
                });
                if ui.button(crate::i18n::tr_msg("Cancel operation")).clicked() {
                    app.cancel_repository_job();
                }
            });
    }
    let Some(dialog) = app.manager.dialog else {
        return;
    };
    let title = match dialog {
        Dialog::Group => "Add Group",
        Dialog::RenameGroup => "Rename Group",
        Dialog::DeleteGroup => "Delete Group",
        Dialog::RenameRepository => "Rename Repository",
        Dialog::Clone => "Clone Repository",
        Dialog::Search => "Search for Repositories",
        Dialog::Worktrees => "Worktrees",
        Dialog::AddWorktree => "Add Worktree",
        Dialog::Prune => "Prune Obsolete Worktrees",
        Dialog::Submodules => "Submodules",
        Dialog::GitLfs => "Git LFS",
        Dialog::Settings => "Repository Settings",
        Dialog::CloseRepository => "Close Repository",
        Dialog::RemoveRepository => "Remove Repository",
    };
    let mut close = false;
    let mut job = None;
    let palette = app.palette();
    super::controls::dialog_style::modal(ui.ctx(), palette, "repository.management")
        .show(ui.ctx(), |ui| {
            ui.set_width(540.0);
            super::controls::dialog_style::setup(ui);
            ui.spacing_mut().item_spacing.y = 0.0;
            let description = match dialog {
                Dialog::Group => "Organize repositories into a named group.",
                Dialog::RenameGroup => "Change the group name. Repositories in the group stay where they are.",
                Dialog::DeleteGroup => "Remove the group. Its repositories stay in the list.",
                Dialog::RenameRepository => "Change the name shown in the repository list. The directory name stays the same.",
                Dialog::Search => "Find Git repositories in a local directory.",
                Dialog::Worktrees => "Manage working directories attached to this repository.",
                Dialog::Prune => "Review obsolete worktree metadata before pruning.",
                Dialog::CloseRepository => "Close the active repository.",
                _ => "Manage your local repositories.",
            };
            super::controls::dialog_style::header(ui, palette, title, description);
            super::controls::dialog_style::section(ui, palette.header, egui::Margin::same(18), |ui| {
            ScrollArea::vertical()
                .id_salt(("repository.management.content", title))
                .max_height((ui.ctx().content_rect().height() - 210.0).max(120.0))
                .show(ui, |ui| {
            let busy = app.busy();
            ui.add_enabled_ui(!busy, |ui| match dialog {
                Dialog::Group => {
                    ui.label(crate::i18n::tr_msg("Group name")); ui.add(crate::ui::controls::singleline(&mut app.manager.group_name).desired_width(f32::INFINITY));
                }
                Dialog::Clone => {},
                Dialog::Search => {},
                Dialog::Worktrees => {
                    let active = app.repositories.get(app.selected_repository).map(|r| r.path.as_str());
                    ScrollArea::vertical().id_salt("repository.worktrees").max_height(180.0).show(ui, |ui| {
                        for tree in &app.manager.worktrees {
                            let label = format!("{}  {}{}{}{}", tree.path, tree.branch.as_deref().unwrap_or("detached"), if tree.main { " [main]" } else { "" }, if tree.locked { " [locked]" } else { "" }, if tree.prunable { " [missing]" } else { "" });
                            if ui.selectable_label(app.manager.selected_worktree.as_deref() == Some(&tree.path), label).clicked() { app.manager.selected_worktree = Some(tree.path.clone()); app.manager.confirm_remove = false; }
                        }
                    });
                    let removable = app.manager.worktrees.iter().find(|t| Some(&t.path) == app.manager.selected_worktree.as_ref()).is_some_and(|t| !t.main && !t.locked && !t.bare && Some(t.path.as_str()) != active && !t.prunable);
                    if ui.add_enabled(removable, Button::new(crate::i18n::tr_msg("Remove Selected…"))).clicked() { app.manager.confirm_remove = true; }
                    if app.manager.confirm_remove {
                        ui.separator();
                        ui.label(crate::i18n::tr_args(
                            "Remove worktree directory %{path}?",
                            &[("path", app.manager.selected_worktree.as_deref().unwrap_or(""))],
                        ));
                        ui.label(crate::i18n::tr_msg("Removal checks for local, untracked and ignored files. The branch is kept."));
                        ui.horizontal(|ui| {
                            if ui.button(crate::i18n::tr_msg("Cancel removal")).clicked() { app.manager.confirm_remove = false; }
                            if ui.add_enabled(removable, Button::new(crate::i18n::tr_msg("Remove Worktree"))).clicked() { if let Some(path) = app.manager.selected_worktree.clone() { job = Some(Job::RemoveWorktree(path)); } }
                        });
                    }
                    ui.separator(); ui.label(crate::i18n::tr_msg("Add worktree: destination (new directory)"));
                    ui.add(crate::ui::controls::singleline(&mut app.manager.destination).desired_width(f32::INFINITY));
                    ui.checkbox(
                        &mut app.manager.worktree_new_branch,
                        crate::i18n::tr_msg("Create a new branch from HEAD"),
                    );
                    if app.manager.worktree_new_branch {
                        ui.label(crate::i18n::tr_msg("New branch name")); ui.add(crate::ui::controls::singleline(&mut app.manager.worktree_branch).desired_width(f32::INFINITY));
                    } else {
                        ComboBox::from_id_salt("worktree.branch").selected_text(if app.manager.worktree_branch.is_empty() { crate::i18n::tr_msg("Select a local branch") } else { app.manager.worktree_branch.clone() }).show_ui(ui, |ui| {
                            for branch in app.branches.entries.iter().filter(|r| r.kind == crate::models::RefKind::Local) { ui.selectable_value(&mut app.manager.worktree_branch, branch.name.clone(), &branch.name); }
                        });
                    }
                    if ui.add_enabled(!app.manager.destination.is_empty() && !app.manager.worktree_branch.is_empty(), Button::new(crate::i18n::tr_msg("Add Worktree"))).clicked() { job = Some(Job::AddWorktree { destination: app.manager.destination.clone(), branch: app.manager.worktree_branch.clone(), new_branch: app.manager.worktree_new_branch }); }
                    if ui.button(crate::i18n::tr_msg("Reload Worktrees")).clicked() { job = Some(Job::ListWorktrees); }
                }
                Dialog::Prune => {
                    if let Some(preview) = &app.manager.prune_preview {
                        ui.label(crate::i18n::tr_msg("Only obsolete administrative metadata is removed; working directories are not deleted."));
                        ScrollArea::vertical().max_height(240.0).show(ui, |ui| { ui.add(egui::Label::new(preview).wrap().selectable(true)); });
                        if preview.is_empty() { ui.label(crate::i18n::tr_msg("No obsolete worktree metadata to prune.")); }
                        if ui.add_enabled(!preview.is_empty(), Button::new(crate::i18n::tr_msg("Prune Obsolete Metadata"))).clicked() { job = Some(Job::Prune); }
                    }
                }
                Dialog::Settings
                | Dialog::RemoveRepository
                | Dialog::AddWorktree
                | Dialog::Submodules
                | Dialog::GitLfs
                | Dialog::RenameGroup
                | Dialog::DeleteGroup
                | Dialog::RenameRepository => {}
                Dialog::CloseRepository => {
                    ui.label(crate::i18n::tr_msg("Close this repository and discard its commit message drafts?"));
                    ui.horizontal(|ui| {
                        if ui.button(crate::i18n::tr_msg("Cancel")).clicked() { app.manager.dialog = None; }
                        if ui.button(crate::i18n::tr_msg("Close Repository")).clicked() { app.close_repository(true); }
                    });
                }
            });
            });
            });
            super::controls::dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 10), |ui| {
                super::controls::dialog_style::button_row(ui, |ui| {
                    if matches!(dialog, Dialog::Group)
                        && ui.add_enabled(
                            !app.busy() && !app.manager.group_name.trim().is_empty(),
                            super::controls::dialog_style::primary("Add Group", palette),
                        ).dialog_accept()
                    {
                        app.add_group();
                    }
                    close = ui.add(super::controls::dialog_style::button("Close")).dialog_cancel();
                });
            });
        });
    if close {
        app.manager.dialog = None;
    }
    if let Some(job) = job {
        app.run_repository_job(job);
    }
}

fn search_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    use super::controls::dialog_style as style;

    let palette = app.palette();
    let busy = app.busy();
    let mut start = false;
    let mut accept = false;
    let mut cancel = false;
    style::modal(ctx, palette, "repository.search").show(ctx, |ui| {
        ui.set_width(620.0);
        style::setup(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        style::header(
            ui,
            palette,
            "Search existing local repositories",
            "Select a root directory where the search should start and click 'Start Search'.",
        );
        style::section(ui, palette.header, egui::Margin::symmetric(12, 10), |ui| {
            ui.add_enabled_ui(!busy, |ui| {
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr_msg("Search In:"));
                    let width = (ui.available_width() - 150.0).max(80.0);
                    ui.add(
                        crate::ui::controls::singleline(&mut app.manager.search_root)
                            .desired_width(width),
                    );
                    super::clone_dialog::choose_folder(ui, &mut app.manager.search_root);
                    start = ui
                        .add_enabled(
                            !app.manager.search_root.trim().is_empty(),
                            Button::new(crate::i18n::tr_msg("Start Search")),
                        )
                        .clicked();
                });
            });
            ui.label(crate::i18n::tr_msg(
                "Found repositories (selected ones will be remembered):",
            ));
            egui::Frame::new()
                .fill(palette.panel)
                .stroke((1.0, palette.border))
                .inner_margin(4)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.add_space(24.0);
                        ui.label(crate::i18n::tr_msg("Path"));
                    });
                    ui.separator();
                    ScrollArea::both()
                        .id_salt("repository.search.results")
                        .auto_shrink([false, false])
                        .max_height(210.0)
                        .show(ui, |ui| {
                            ui.set_min_height(210.0);
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                            ui.add_enabled_ui(!busy, |ui| {
                                for (_, path, selected) in &mut app.manager.found {
                                    ui.horizontal(|ui| {
                                        ui.checkbox(selected, "");
                                        if ui.selectable_label(*selected, path.as_str()).clicked() {
                                            *selected = !*selected;
                                        }
                                    });
                                }
                            });
                        });
                });
            ui.add_enabled_ui(!busy, |ui| group_picker(ui, app));
            let status = if busy {
                crate::i18n::tr_msg("Searching repositories…")
            } else {
                crate::i18n::tr_msg(&app.manager.search_summary)
            };
            style::text_line(
                ui,
                RichText::new(&status).small().color(palette.muted),
                18.0,
            )
            .on_hover_text(&status);
        });
        style::section(ui, palette.header, egui::Margin::symmetric(12, 10), |ui| {
            style::button_row(ui, |ui| {
                cancel = ui.add(style::button("Cancel")).dialog_cancel();
                accept = ui
                    .add_enabled(
                        !busy && app.manager.found.iter().any(|r| r.2),
                        style::primary("OK", palette),
                    )
                    .dialog_accept();
            });
        });
    });
    if cancel {
        if busy {
            app.cancel_repository_job();
        }
        app.manager.dialog = None;
    } else if accept {
        app.add_found_repositories();
    } else if start {
        app.manager.search_summary.clear();
        app.run_repository_job(Job::Search {
            root: app.manager.search_root.trim().to_owned(),
            depth: app.manager.search_depth,
        });
    }
}

fn settings_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let busy = app.busy();
    let mut job = None;
    let mut close = false;
    super::controls::dialog_style::modal(ctx, palette, "repository.settings").show(ctx, |ui| {
        ui.set_width(660.0_f32.min(ctx.content_rect().width() - 48.0));
        super::controls::dialog_style::setup(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        super::controls::dialog_style::header(
            ui,
            palette,
            "Edit the repository settings",
            "Here you can edit the Git settings for the repository. The default settings can be found in the Preferences.",
        );
        super::controls::dialog_style::section(ui, palette.header, egui::Margin::same(12), |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let tab_id = egui::Id::unique("repository.settings.tab");
            let mut tab = ctx.data_mut(|data| data.get_temp::<usize>(tab_id).unwrap_or(0));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (index, label) in [
                    "User", "Fetch and Pull", "Push", "Signing", "Encoding",
                ].iter().enumerate() {
                    if ui.selectable_label(tab == index, crate::i18n::tr_msg(label)).clicked() {
                        tab = index;
                    }
                }
            });
            ctx.data_mut(|data| data.insert_temp(tab_id, tab));
            egui::Frame::new()
                .fill(palette.panel)
                .stroke((1.0, palette.border))
                .inner_margin(10)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ScrollArea::vertical()
                        .id_salt("repository.settings.content")
                        .auto_shrink([false, false])
                        .max_height(160.0)
                        .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    if tab == 0 {
                        if let Some(settings) = &mut app.manager.settings {
                            ui.add_enabled_ui(!busy, |ui| {
                                let field_width = ui.available_width() - 118.0;
                                egui::Grid::new("repository.settings.identity")
                                    .num_columns(2)
                                    .min_col_width(110.0)
                                    .spacing([8.0, 4.0])
                                    .show(ui, |ui| {
                                        ui.label(crate::i18n::tr_msg("Full Name:"));
                                        ui.add(crate::ui::controls::singleline(&mut settings.name)
                                            .desired_width(field_width));
                                        ui.end_row();
                                        ui.label(crate::i18n::tr_msg("Git Email:"));
                                        ui.add(crate::ui::controls::singleline(&mut settings.email)
                                            .desired_width(field_width));
                                        ui.end_row();
                                    });
                            });
                            ui.label(RichText::new(crate::i18n::tr_msg("Leave a field empty to use the inherited Git setting.")).small().color(palette.muted));
                        } else if app.error.is_none() {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(crate::i18n::tr_msg("Loading repository settings…"));
                            });
                        }
                    } else {
                        ui.add_enabled_ui(false, |ui| {
                            match tab {
                                1 => {
                                    let _ = ui.radio(true, crate::i18n::tr_msg("Merge fetched remote changes"));
                                    let _ = ui.radio(false, crate::i18n::tr_msg("Rebase local branch onto fetched changes"));
                                    ui.add_space(4.0);
                                    ui.checkbox(&mut true, crate::i18n::tr_msg("Prune obsolete remote tracked branches"));
                                    ui.add_space(4.0);
                                    ui.checkbox(&mut false, crate::i18n::tr_msg("Always fetch new commits, tags and branches from submodule"));
                                    ui.checkbox(&mut true, crate::i18n::tr_msg("Update registered submodules"));
                                    ui.checkbox(&mut true, crate::i18n::tr_msg("Initialize new submodules"));
                                }
                                2 => {
                                    ui.horizontal(|ui| {
                                        ui.label(crate::i18n::tr_msg("Submodule handling*:"));
                                        ComboBox::from_id_salt("repository.settings.push")
                                            .selected_text(crate::i18n::tr_msg("abort if any needs to be pushed"))
                                            .show_ui(ui, |ui| {
                                                for label in ["ignore submodules", "abort if any needs to be pushed", "push submodules first"] {
                                                    ui.label(crate::i18n::tr_msg(label));
                                                }
                                            });
                                    });
                                    ui.label(crate::i18n::tr_msg("* if repository commit references non-pushed submodule commit"));
                                }
                                3 => {
                                    let mut program = String::new();
                                    let mut key = String::new();
                                    let field_width = ui.available_width() - 118.0;
                                    egui::Grid::new("repository.settings.signing")
                                        .num_columns(2)
                                        .min_col_width(110.0)
                                        .spacing([8.0, 4.0])
                                        .show(ui, |ui| {
                                            ui.label(crate::i18n::tr_msg("GPG Program:"));
                                            ui.horizontal(|ui| {
                                                let width = field_width
                                                    - super::controls::icons::BUTTON_SIZE
                                                    - ui.spacing().item_spacing.x;
                                                ui.add(crate::ui::controls::singleline(&mut program).desired_width(width));
                                                super::controls::icons::button(
                                                    ui, super::controls::icons::Icon::Folder,
                                                    "Choose GPG program",
                                                );
                                            });
                                            ui.end_row();
                                            ui.label(crate::i18n::tr_msg("Signing Key:"));
                                            ui.add(crate::ui::controls::singleline(&mut key)
                                                .desired_width(field_width));
                                            ui.end_row();
                                            ui.label(crate::i18n::tr_msg(""));
                                            ui.checkbox(&mut false, crate::i18n::tr_msg("Sign all commits"));
                                            ui.end_row();
                                        });
                                }
                                4 => {
                                    ui.horizontal(|ui| {
                                        ui.label(crate::i18n::tr_msg("Text File Encoding:"));
                                        ComboBox::from_id_salt("repository.settings.encoding")
                                            .selected_text(crate::i18n::tr_msg("System Default (UTF-8)"))
                                            .show_ui(ui, |_| {});
                                    });
                                }
                                _ => {}
                            }
                        });
                    }
                        });
                });
        });
        super::controls::dialog_style::section(
            ui,
            palette.header,
            egui::Margin::symmetric(12, 8),
            |ui| {
                super::controls::dialog_style::button_row(ui, |ui| {
                        let settings = app.manager.settings.clone();
                        if ui
                            .add_enabled(
                                !busy && settings.is_some(),
                                super::controls::dialog_style::primary("OK", palette),
                            )
                            .dialog_accept()
                        {
                            if let Some(settings) = settings {
                                job = Some(Job::SaveSettings(settings));
                            }
                        }
                        if ui.add(super::controls::dialog_style::button("Cancel")).dialog_cancel() {
                            close = true;
                        }
                    },
                );
            },
        );
    });
    if close {
        app.manager.dialog = None;
    }
    if let Some(job) = job {
        app.run_repository_job(job);
    }
}

#[cfg(test)]
mod removal_tests {
    use super::*;

    #[test]
    fn removal_dialog_fits_both_window_sizes_and_escape_cancels() {
        for theme in [
            crate::theme::ThemeChoice::Light,
            crate::theme::ThemeChoice::Dark,
        ] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = egui::Context::default();
                crate::theme::install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                app.repositories = crate::mock_data::repositories();
                let path = app.repositories[0].path.clone();
                app.request_remove_repository(path);
                for _ in 0..4 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| remove_repository_dialog(ui.ctx(), &mut app),
                    );
                    output.textures_delta.clear();
                }
                let rect = ctx
                    .memory(|m| m.area_rect(egui::Id::unique("repository.remove")))
                    .unwrap();
                assert!(egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect));
                assert!(rect.height() < 320.0);
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        events: vec![egui::Event::Key {
                            key: egui::Key::Escape,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: egui::Modifiers::NONE,
                        }],
                        ..Default::default()
                    },
                    |ui| remove_repository_dialog(ui.ctx(), &mut app),
                );
                output.textures_delta.clear();
                assert!(app.manager.dialog.is_none());
                assert!(app.manager.repository_to_remove.is_none());
                assert_eq!(app.repositories.len(), 4);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{install_fonts, ThemeChoice};

    #[test]
    fn settings_dialog_stays_compact_and_stable_when_switching_tabs() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = egui::Context::default();
                install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                let mut expected_rect = None;
                // Include the initial loading state and the return to the User tab.
                for tab in [0usize, 0, 1, 2, 3, 4, 0] {
                    ctx.data_mut(|data| {
                        data.insert_temp(egui::Id::unique("repository.settings.tab"), tab);
                    });
                    for frame in 0..4 {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    size,
                                )),
                                ..Default::default()
                            },
                            |ui| settings_dialog(ui.ctx(), &mut app),
                        );
                        output.textures_delta.clear();
                        let rect = ctx
                            .memory(|m| m.area_rect(egui::Id::unique("repository.settings")))
                            .unwrap();
                        if let Some(expected) = expected_rect {
                            assert_eq!(rect, expected, "Tab {tab}: {theme:?} {size:?}");
                        } else if frame == 3 {
                            assert!(rect.height() < 390.0, "{rect:?}");
                            assert!(rect.width() <= 664.0, "{rect:?}");
                            assert!(egui::Rect::from_min_size(egui::Pos2::ZERO, size)
                                .contains_rect(rect));
                            expected_rect = Some(rect);
                        }
                    }
                    app.manager.settings = Some(crate::repository::Settings::default());
                }
            }
        }
    }

    #[test]
    fn settings_labels_fit_one_line_in_both_themes_and_window_sizes() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                for (tab, labels) in [
                    (0usize, ["Full Name:", "Git Email:"]),
                    (3, ["GPG Program:", "Signing Key:"]),
                ] {
                    let ctx = egui::Context::default();
                    install_fonts(&ctx);
                    egui_extras::install_image_loaders(&ctx);
                    theme.apply(&ctx);
                    ctx.data_mut(|data| {
                        data.insert_temp(egui::Id::unique("repository.settings.tab"), tab);
                    });
                    let mut app = SannyGitApp::with_theme(theme);
                    app.manager.settings = Some(crate::repository::Settings::default());
                    for frame in 0..4 {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    size,
                                )),
                                ..Default::default()
                            },
                            |ui| settings_dialog(ui.ctx(), &mut app),
                        );
                        output.textures_delta.clear();
                        if frame == 3 {
                            for label in labels {
                                let text = output
                                    .shapes
                                    .iter()
                                    .find_map(|shape| match &shape.shape {
                                        egui::Shape::Text(text)
                                            if text.galley.job.text == label =>
                                        {
                                            Some(text)
                                        }
                                        _ => None,
                                    })
                                    .unwrap_or_else(|| panic!("Missing {label}"));
                                assert_eq!(
                                    text.galley.rows.len(),
                                    1,
                                    "Wrapped {label}: {theme:?} {size:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod search_tests {
    use super::*;
    use crate::theme::{install_fonts, ThemeChoice};

    #[test]
    fn add_worktree_stays_compact_with_long_fields_and_errors_in_both_themes() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = egui::Context::default();
                install_fonts(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                app.manager.dialog = Some(Dialog::AddWorktree);
                app.manager.worktree_branches = vec!["main".into()];
                let mut expected_size = None;
                for long in [false, true, false] {
                    app.manager.worktree_branch = if long {
                        "feature/".repeat(50)
                    } else {
                        "main".into()
                    };
                    app.manager.destination = if long {
                        "C:/work/".repeat(100)
                    } else {
                        "C:/work/project-main".into()
                    };
                    app.error = long.then(|| "Creation failed ".repeat(100));
                    for _ in 0..4 {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    size,
                                )),
                                ..Default::default()
                            },
                            |ui| add_worktree_dialog(ui.ctx(), &mut app),
                        );
                        output.textures_delta.clear();
                    }
                    let rect = ctx
                        .memory(|memory| {
                            memory.area_rect(egui::Id::unique("repository.add_worktree"))
                        })
                        .unwrap();
                    assert!(egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect));
                    assert!(rect.height() < 260.0, "{rect:?}");
                    if let Some(expected) = expected_size {
                        assert_eq!(rect.size(), expected);
                    } else {
                        expected_size = Some(rect.size());
                    }
                }
            }
        }
    }

    #[test]
    fn search_dialog_fits_both_themes_and_keeps_results_geometry_stable() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = egui::Context::default();
                install_fonts(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                app.manager.dialog = Some(Dialog::Search);
                let mut empty_size = None;
                for count in [0, 100, 0] {
                    app.manager.found = (0..count)
                        .map(|i| {
                            (
                                format!("repository-{i}"),
                                format!(
                                    "C:/repositories/{}/repository-{i}",
                                    "long-path/".repeat(20)
                                ),
                                true,
                            )
                        })
                        .collect();
                    app.manager.search_summary = if count == 0 {
                        String::new()
                    } else {
                        "Search complete ".repeat(100)
                    };
                    for _ in 0..4 {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    size,
                                )),
                                ..Default::default()
                            },
                            |ui| search_dialog(ui.ctx(), &mut app),
                        );
                        output.textures_delta.clear();
                    }
                    let rect = ctx
                        .memory(|memory| memory.area_rect(egui::Id::unique("repository.search")))
                        .unwrap();
                    assert!(
                        egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect),
                        "{rect:?}"
                    );
                    if let Some(expected) = empty_size {
                        assert_eq!(rect.size(), expected);
                    } else {
                        empty_size = Some(rect.size());
                    }
                }
            }
        }
    }

    #[test]
    fn submodules_dialog_fits_in_both_themes_and_handles_reset_confirmation_and_escape() {
        use crate::submodules::{Submodule, SubmoduleStatus};

        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = egui::Context::default();
                install_fonts(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                app.manager.dialog = Some(Dialog::Submodules);
                app.manager.submodules_loaded = true;
                app.manager.submodules = vec![
                    Submodule {
                        path: "libs/core".into(),
                        commit: "1234567890abcdef1234567890abcdef12345678".into(),
                        describe: Some("v1.0.0".into()),
                        url: Some("https://example.com/core.git".into()),
                        branch: Some("main".into()),
                        status: SubmoduleStatus::Clean,
                    },
                    Submodule {
                        path: "libs/extra".into(),
                        commit: "abcdef1234567890abcdef1234567890abcdef12".into(),
                        describe: None,
                        url: Some("https://example.com/extra.git".into()),
                        branch: None,
                        status: SubmoduleStatus::Uninitialized,
                    },
                ];
                app.manager.selected_submodule = Some("libs/core".into());
                app.manager.confirm_reset_submodule = false;

                for frame in 0..4 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| submodules_dialog(ui.ctx(), &mut app),
                    );
                    output.textures_delta.clear();
                    if frame == 3 {
                        for label in ["URL:", "Path:", "Branch:"] {
                            let text = output
                                .shapes
                                .iter()
                                .find_map(|shape| match &shape.shape {
                                    egui::Shape::Text(text) if text.galley.job.text == label => {
                                        Some(text)
                                    }
                                    _ => None,
                                })
                                .unwrap_or_else(|| panic!("Missing {label}"));
                            assert_eq!(
                                text.galley.rows.len(),
                                1,
                                "Wrapped {label}: {theme:?} {size:?}"
                            );
                        }
                    }
                }

                app.manager.confirm_reset_submodule = true;
                for _ in 0..4 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| submodules_dialog(ui.ctx(), &mut app),
                    );
                    output.textures_delta.clear();
                }

                let rect = ctx
                    .memory(|memory| memory.area_rect(egui::Id::unique("repository.submodules")))
                    .unwrap();
                assert!(
                    egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect),
                    "{theme:?} {size:?}: {rect:?}"
                );
                assert!(rect.width() <= 600.0, "{rect:?}");

                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        events: vec![egui::Event::Key {
                            key: egui::Key::Escape,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: egui::Modifiers::NONE,
                        }],
                        ..Default::default()
                    },
                    |ui| submodules_dialog(ui.ctx(), &mut app),
                );
                output.textures_delta.clear();
                assert!(app.manager.dialog.is_none());
            }
        }
    }

    #[test]
    fn git_lfs_dialog_fits_both_themes_stays_stable_and_closes_on_escape() {
        use crate::lfs::{
            LfsObjectState, LfsOverview, LfsStatusEntry, LfsTrackRule, LfsTrackedFile,
        };

        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = egui::Context::default();
                install_fonts(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                app.manager.dialog = Some(Dialog::GitLfs);

                let states = [
                    (false, None),
                    (
                        true,
                        Some(LfsOverview {
                            installed: false,
                            version: None,
                            filter_configured: false,
                            tracked_patterns: vec![LfsTrackRule {
                                pattern: "*.psd".into(),
                                source: ".gitattributes".into(),
                                lockable: true,
                            }],
                            status_entries: Vec::new(),
                            tracked_files: Vec::new(),
                        }),
                    ),
                    (
                        true,
                        Some(LfsOverview {
                            installed: true,
                            version: Some("git-lfs/3.5.1 (GitHub; darwin arm64)".into()),
                            filter_configured: true,
                            tracked_patterns: vec![
                                LfsTrackRule {
                                    pattern: "*.psd".into(),
                                    source: ".gitattributes".into(),
                                    lockable: true,
                                },
                                LfsTrackRule {
                                    pattern: "assets/video/*.mp4".into(),
                                    source: "assets/.gitattributes".into(),
                                    lockable: false,
                                },
                            ],
                            status_entries: vec![LfsStatusEntry {
                                index_status: 'M',
                                worktree_status: ' ',
                                path: "assets/hero.psd".into(),
                            }],
                            tracked_files: vec![LfsTrackedFile {
                                oid: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".into(),
                                path: "assets/hero.psd".into(),
                                state: LfsObjectState::Present,
                                size: Some("12.5 MB".into()),
                            }],
                        }),
                    ),
                ];

                let mut expected_size = None;
                for (loaded, overview) in states {
                    app.manager.lfs_loaded = loaded;
                    app.manager.lfs_overview = overview;
                    app.manager.selected_lfs_pattern = Some("*.psd".into());
                    for tab in [0usize, 1usize] {
                        ctx.data_mut(|data| {
                            data.insert_temp(egui::Id::unique("repository.git_lfs.tab"), tab);
                        });
                        for frame in 0..4 {
                            let mut output = ctx.run_ui(
                                egui::RawInput {
                                    screen_rect: Some(egui::Rect::from_min_size(
                                        egui::Pos2::ZERO,
                                        size,
                                    )),
                                    ..Default::default()
                                },
                                |ui| git_lfs_dialog(ui.ctx(), &mut app),
                            );
                            output.textures_delta.clear();
                            if frame == 3 {
                                let text = output
                                    .shapes
                                    .iter()
                                    .find_map(|shape| match &shape.shape {
                                        egui::Shape::Text(text)
                                            if text.galley.job.text == "Pattern:" =>
                                        {
                                            Some(text)
                                        }
                                        _ => None,
                                    })
                                    .expect("Missing Pattern: label");
                                assert_eq!(
                                    text.galley.rows.len(),
                                    1,
                                    "Wrapped Pattern: {theme:?} {size:?}"
                                );
                            }
                        }
                        let rect = ctx
                            .memory(|memory| {
                                memory.area_rect(egui::Id::unique("repository.git_lfs"))
                            })
                            .unwrap();
                        assert!(
                            egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect),
                            "{theme:?} {size:?}: {rect:?}"
                        );
                        assert!(rect.width() <= 600.0, "{rect:?}");
                        if let Some(expected) = expected_size {
                            assert_eq!(rect.size(), expected, "{theme:?} {size:?} tab={tab}");
                        } else {
                            expected_size = Some(rect.size());
                        }
                    }
                }

                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        events: vec![egui::Event::Key {
                            key: egui::Key::Escape,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: egui::Modifiers::NONE,
                        }],
                        ..Default::default()
                    },
                    |ui| git_lfs_dialog(ui.ctx(), &mut app),
                );
                output.textures_delta.clear();
                assert!(app.manager.dialog.is_none());
            }
        }
    }
}
