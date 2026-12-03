use super::bookmarks::group_picker;
use crate::{
    app::{RepositoryJob as Job, SannyGitApp},
    ui::controls::dialog_style::DialogResponse,
};
use eframe::egui::{self, Button, ComboBox, RichText, ScrollArea};
pub(super) fn search_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    use crate::ui::controls::dialog_style as style;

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
                    crate::ui::clone_dialog::choose_folder(ui, &mut app.manager.search_root);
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
            let preferences = &mut app.manager.preferences;
            if !preferences.groups.is_empty() {
                ui.add_enabled_ui(!busy, |ui| {
                    group_picker(ui, &preferences.groups, &mut preferences.selected_group);
                });
            }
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

pub(super) fn settings_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let busy = app.busy();
    let mut job = None;
    let mut close = false;
    crate::ui::controls::dialog_style::DialogScaffold::new("repository.settings", 660.0_f32.min(ctx.content_rect().width() - 48.0)).header("Edit the repository settings", "Here you can edit the Git settings for the repository. The default settings can be found in the Preferences.", crate::ui::controls::icons::Icon::Repository).show(ctx, palette, |ui| {
        crate::ui::controls::dialog_style::section(ui, palette.header, egui::Margin::same(12), |ui| {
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
                        } else if app.workspace.error.is_none() {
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
                                                    - crate::ui::controls::icons::BUTTON_SIZE
                                                    - ui.spacing().item_spacing.x;
                                                ui.add(crate::ui::controls::singleline(&mut program).desired_width(width));
                                                crate::ui::controls::icons::button(
                                                    ui, crate::ui::controls::icons::Icon::Folder,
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
        crate::ui::controls::dialog_style::section(
            ui,
            palette.header,
            egui::Margin::symmetric(12, 8),
            |ui| {
                crate::ui::controls::dialog_style::button_row(ui, |ui| {
                        let settings = app.manager.settings.clone();
                        if ui
                            .add_enabled(
                                !busy && settings.is_some(),
                                crate::ui::controls::dialog_style::primary("OK", palette),
                            )
                            .dialog_accept()
                        {
                            if let Some(settings) = settings {
                                job = Some(Job::SaveSettings(settings));
                            }
                        }
                        if ui.add(crate::ui::controls::dialog_style::button("Cancel")).dialog_cancel() {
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
