//! SmartGit-style Git-Flow dialogs: Configure (Light/Full), Overview, Start, Integrate, Finish.

mod actions;
mod overview;

use self::{
    actions::{finish_dialog, integrate_dialog, start_dialog},
    overview::overview_dialog,
};
use super::controls::{
    dialog_style::{self as style, DialogResponse},
    icons::Icon,
};
#[cfg(test)]
use crate::gitflow::{FlowKind, GitFlowState};
use crate::{
    app::{GitFlowDialogKind, RepositoryJob as Job, SannyGitApp},
    gitflow::{GitFlowConfig, GitFlowMode},
};
use eframe::egui::{self, ComboBox, RichText, Ui};

pub fn show(ctx: &egui::Context, app: &mut SannyGitApp, kind: GitFlowDialogKind) {
    match kind {
        GitFlowDialogKind::Configure => configure_dialog(ctx, app),
        GitFlowDialogKind::Overview => overview_dialog(ctx, app),
        GitFlowDialogKind::Start(flow_kind) => start_dialog(ctx, app, flow_kind),
        GitFlowDialogKind::IntegrateDevelop => integrate_dialog(ctx, app),
        GitFlowDialogKind::Finish(flow_kind) => finish_dialog(ctx, app, flow_kind),
    }
}

fn labeled_row(ui: &mut Ui, label_width: f32, label: &str, content: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.allocate_ui_with_layout(
            egui::vec2(label_width, 24.0),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                if !label.is_empty() {
                    ui.add(egui::Label::new(crate::i18n::tr_msg(label)).selectable(false));
                }
            },
        );
        content(ui);
    });
}

fn configure_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let busy = app.busy();
    let mut job = None;
    let mut close = false;

    let remotes = app
        .manager
        .gitflow_state
        .as_ref()
        .map(|state| state.remotes.clone())
        .unwrap_or_default();
    let default_master = app
        .manager
        .gitflow_state
        .as_ref()
        .map(|state| state.default_master.clone())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "master".into());
    let default_remote = app
        .manager
        .gitflow_state
        .as_ref()
        .map(|state| state.default_remote.clone())
        .unwrap_or_default();

    style::modal(ctx, palette, "repository.git_flow.configure").show(ctx, |ui| {
        ui.set_width(540.0_f32.min(ctx.content_rect().width() - 48.0));
        style::setup(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        style::header_with_icon(
            ui,
            palette,
            "Configure the branch naming scheme",
            "Configure how your feature, release and hotfix branches should be named.",
            Icon::Branch,
        );
        style::section(ui, palette.header, egui::Margin::same(14), |ui| {
            let body_width = ui.available_width();
            let label_width = 195.0;
            let input_width = (body_width - label_width - 8.0).max(160.0);
            ui.allocate_ui_with_layout(
                egui::vec2(body_width, 384.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_min_height(384.0);
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.add_enabled_ui(!busy && app.manager.gitflow_loaded, |ui| {
                        let prev_mode = app.manager.gitflow_config_draft.mode;
                        labeled_row(ui, label_width, "Git-Flow Type:", |ui| {
                            ui.radio_value(
                                &mut app.manager.gitflow_config_draft.mode,
                                GitFlowMode::Light,
                                crate::i18n::tr_msg("Light (just feature branches)"),
                            );
                        });
                        labeled_row(ui, label_width, "", |ui| {
                            ui.radio_value(
                                &mut app.manager.gitflow_config_draft.mode,
                                GitFlowMode::Full,
                                crate::i18n::tr_msg(
                                    "Full (feature, release, hotfix, support branches)",
                                ),
                            );
                        });

                        if app.manager.gitflow_config_draft.mode != prev_mode {
                            match app.manager.gitflow_config_draft.mode {
                                GitFlowMode::Light => {
                                    if app.manager.gitflow_config_draft.develop == "develop"
                                        && !app
                                            .manager
                                            .gitflow_config_draft
                                            .master
                                            .trim()
                                            .is_empty()
                                    {
                                        app.manager.gitflow_config_draft.develop =
                                            app.manager.gitflow_config_draft.master.clone();
                                    }
                                }
                                GitFlowMode::Full => {
                                    if app.manager.gitflow_config_draft.master.trim().is_empty()
                                        || app.manager.gitflow_config_draft.develop
                                            == app.manager.gitflow_config_draft.master
                                    {
                                        app.manager.gitflow_config_draft.master = if app
                                            .manager
                                            .gitflow_config_draft
                                            .develop
                                            == "develop"
                                        {
                                            default_master.clone()
                                        } else {
                                            app.manager.gitflow_config_draft.develop.clone()
                                        };
                                        app.manager.gitflow_config_draft.develop = "develop".into();
                                    }
                                }
                            }
                        }

                        ui.add_space(4.0);

                        let remote_combo = |ui: &mut Ui, remote: &mut String| {
                            ui.add_enabled_ui(!remotes.is_empty(), |ui| {
                                let selected_label = if remotes.is_empty() {
                                    crate::i18n::tr_msg("No configured remotes.")
                                } else {
                                    remote.clone()
                                };
                                ComboBox::from_id_salt("git_flow.configure.remote")
                                    .width(input_width)
                                    .selected_text(selected_label)
                                    .show_ui(ui, |ui| {
                                        for name in &remotes {
                                            ui.selectable_value(remote, name.clone(), name);
                                        }
                                    })
                                    .response
                            })
                            .inner
                            .on_disabled_hover_text(crate::i18n::tr_msg(
                                "No configured remotes. Add one through Remote → Manage Remotes, then reopen this dialog.",
                            ));
                        };

                        match app.manager.gitflow_config_draft.mode {
                            GitFlowMode::Light => {
                                labeled_row(ui, label_width, "Main Development Branch:", |ui| {
                                    ui.add(
                                        crate::ui::controls::singleline(
                                            &mut app.manager.gitflow_config_draft.develop,
                                        )
                                        .desired_width(input_width),
                                    );
                                });
                                labeled_row(
                                    ui,
                                    label_width,
                                    "Prefix for Feature Branches:",
                                    |ui| {
                                        ui.add(
                                            crate::ui::controls::singleline(
                                                &mut app
                                                    .manager
                                                    .gitflow_config_draft
                                                    .feature_prefix,
                                            )
                                            .desired_width(input_width),
                                        );
                                    },
                                );
                                labeled_row(ui, label_width, "Remote:", |ui| {
                                    remote_combo(ui, &mut app.manager.gitflow_config_draft.remote);
                                });
                            }
                            GitFlowMode::Full => {
                                labeled_row(ui, label_width, "Develop Branch:", |ui| {
                                    ui.add(
                                        crate::ui::controls::singleline(
                                            &mut app.manager.gitflow_config_draft.develop,
                                        )
                                        .desired_width(input_width),
                                    );
                                });
                                labeled_row(ui, label_width, "Master Branch:", |ui| {
                                    ui.add(
                                        crate::ui::controls::singleline(
                                            &mut app.manager.gitflow_config_draft.master,
                                        )
                                        .desired_width(input_width),
                                    );
                                });
                                labeled_row(ui, label_width, "Remote:", |ui| {
                                    remote_combo(ui, &mut app.manager.gitflow_config_draft.remote);
                                });

                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(crate::i18n::tr_msg("Prefixes")).strong(),
                                    );
                                    ui.add(egui::Separator::default().horizontal());
                                });

                                labeled_row(ui, label_width, "Feature Branches:", |ui| {
                                    ui.add(
                                        crate::ui::controls::singleline(
                                            &mut app.manager.gitflow_config_draft.feature_prefix,
                                        )
                                        .desired_width(input_width),
                                    );
                                });
                                labeled_row(ui, label_width, "Release Branches:", |ui| {
                                    ui.add(
                                        crate::ui::controls::singleline(
                                            &mut app.manager.gitflow_config_draft.release_prefix,
                                        )
                                        .desired_width(input_width),
                                    );
                                });
                                labeled_row(ui, label_width, "Hot-Fix Branches:", |ui| {
                                    ui.add(
                                        crate::ui::controls::singleline(
                                            &mut app.manager.gitflow_config_draft.hotfix_prefix,
                                        )
                                        .desired_width(input_width),
                                    );
                                });
                                labeled_row(ui, label_width, "Support Branches:", |ui| {
                                    ui.add(
                                        crate::ui::controls::singleline(
                                            &mut app.manager.gitflow_config_draft.support_prefix,
                                        )
                                        .desired_width(input_width),
                                    );
                                });
                                labeled_row(ui, label_width, "Version Tags:", |ui| {
                                    ui.add(
                                        crate::ui::controls::singleline(
                                            &mut app
                                                .manager
                                                .gitflow_config_draft
                                                .version_tag_prefix,
                                        )
                                        .desired_width(input_width),
                                    );
                                });
                            }
                        }
                    });
                },
            );
        });

        style::section(ui, palette.header, egui::Margin::symmetric(14, 10), |ui| {
            let draft = &app.manager.gitflow_config_draft;
            let can_save = !busy
                && app.manager.gitflow_loaded
                && match draft.mode {
                    GitFlowMode::Light => {
                        !draft.develop.trim().is_empty() && !draft.feature_prefix.trim().is_empty()
                    }
                    GitFlowMode::Full => {
                        !draft.master.trim().is_empty()
                            && !draft.develop.trim().is_empty()
                            && !draft.feature_prefix.trim().is_empty()
                            && !draft.release_prefix.trim().is_empty()
                            && !draft.hotfix_prefix.trim().is_empty()
                            && !draft.support_prefix.trim().is_empty()
                    }
                };
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !busy && app.manager.gitflow_loaded,
                        style::button("Reset to Defaults"),
                    )
                    .clicked()
                {
                    let mode = app.manager.gitflow_config_draft.mode;
                    app.manager.gitflow_config_draft =
                        GitFlowConfig::defaults(mode, &default_master, &default_remote);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.set_width(ui.available_width());
                    if ui
                        .add_enabled(can_save, style::primary("OK", palette))
                        .dialog_accept()
                    {
                        job = Some(Job::ConfigureGitFlow(
                            app.manager.gitflow_config_draft.clone(),
                        ));
                    }
                    close = ui
                        .add_enabled(!busy, style::button("Cancel"))
                        .dialog_cancel();
                    if busy {
                        ui.spinner();
                    }
                });
            });
        });
    });

    if close {
        app.manager.dialog = None;
    } else if let Some(job) = job {
        app.run_repository_job(job);
    }
}

#[cfg(test)]
mod tests;
