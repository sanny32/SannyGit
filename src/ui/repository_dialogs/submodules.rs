use crate::{
    app::{RepositoryJob as Job, SannyGitApp},
    ui::controls::dialog_style::DialogResponse,
};
use eframe::egui::{self, Button, RichText, ScrollArea};
pub(super) fn submodules_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    use crate::submodules::SubmoduleStatus;
    use crate::ui::controls::{dialog_style as style, tooltips::TooltipResponse};

    let palette = app.palette();
    let busy = app.busy();
    let repository_root = app
        .repository_list
        .repositories
        .get(app.repository_list.selected_repository)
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
