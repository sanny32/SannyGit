use super::labeled_row;
use crate::{
    app::{RepositoryJob as Job, SannyGitApp},
    gitflow::{FinishOptions, FlowKind, GitFlowState},
    ui::controls::{
        dialog_style::{self as style, DialogResponse},
        icons::Icon,
    },
};
use eframe::egui::{self, ComboBox, RichText};
pub(super) fn start_dialog(ctx: &egui::Context, app: &mut SannyGitApp, kind: FlowKind) {
    let palette = app.palette();
    let busy = app.busy();
    let mut job = None;
    let mut close = false;

    let config = app
        .manager
        .gitflow_state
        .as_ref()
        .map(|state| state.config.clone())
        .unwrap_or_else(|| app.manager.gitflow_config_draft.clone());
    let support_bases = app
        .manager
        .gitflow_state
        .as_ref()
        .map(|state| state.support_bases.clone())
        .unwrap_or_default();
    if kind == FlowKind::Support && app.manager.gitflow_support_base.trim().is_empty() {
        app.manager.gitflow_support_base = config.master.clone();
    }

    let description = match kind {
        FlowKind::Feature => "Create and switch to a new feature branch.",
        FlowKind::Hotfix => "Create and switch to a new hotfix branch from the master branch.",
        FlowKind::Release => "Create and switch to a new release branch from the develop branch.",
        FlowKind::Support => "Create and switch to a new support branch from a base revision.",
    };

    style::modal(ctx, palette, "repository.git_flow.start").show(ctx, |ui| {
        ui.set_width(480.0_f32.min(ctx.content_rect().width() - 48.0));
        style::setup(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        style::header_with_icon(ui, palette, kind.start_title(), description, Icon::Branch);
        style::section(ui, palette.header, egui::Margin::same(14), |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            let body_width = ui.available_width();
            let label_width = 115.0;
            let input_width = (body_width - label_width - 8.0).max(180.0);

            ui.add_enabled_ui(!busy && app.manager.gitflow_loaded, |ui| {
                if kind == FlowKind::Support {
                    labeled_row(ui, label_width, "Start from:", |ui| {
                        let selected = if app.manager.gitflow_support_base.is_empty() {
                            config.master.clone()
                        } else {
                            app.manager.gitflow_support_base.clone()
                        };
                        ComboBox::from_id_salt("git_flow.start.support_base")
                            .width(input_width)
                            .selected_text(selected)
                            .show_ui(ui, |ui| {
                                for base in &support_bases {
                                    ui.selectable_value(
                                        &mut app.manager.gitflow_support_base,
                                        base.clone(),
                                        base,
                                    );
                                }
                            });
                    });
                } else {
                    labeled_row(ui, label_width, "Base branch:", |ui| {
                        ui.label(RichText::new(kind.base_branch(&config)).strong());
                    });
                }

                let hint = match kind {
                    FlowKind::Feature => "my-feature",
                    FlowKind::Release => "1.0.0",
                    FlowKind::Hotfix => "1.0.1",
                    FlowKind::Support => "1.x",
                };
                labeled_row(ui, label_width, "Name:", |ui| {
                    ui.add(
                        crate::ui::controls::singleline(&mut app.manager.gitflow_start_name)
                            .hint_text(hint)
                            .desired_width(input_width),
                    );
                });

                let prefix = kind.prefix(&config);
                let trimmed = app.manager.gitflow_start_name.trim();
                let preview = if trimmed.is_empty() {
                    crate::i18n::tr_args("New branch: %{prefix}<name>", &[("prefix", prefix)])
                } else {
                    let full = format!("{prefix}{trimmed}");
                    crate::i18n::tr_args("New branch: %{branch}", &[("branch", &full)])
                };
                labeled_row(ui, label_width, "", |ui| {
                    ui.label(RichText::new(preview).small().color(palette.muted));
                });
            });
        });

        style::section(ui, palette.header, egui::Margin::symmetric(14, 10), |ui| {
            style::button_row(ui, |ui| {
                let can_start = !busy
                    && app.manager.gitflow_loaded
                    && !app.manager.gitflow_start_name.trim().is_empty();
                if ui
                    .add_enabled(can_start, style::primary(kind.start_title(), palette))
                    .dialog_accept()
                {
                    job = Some(if kind == FlowKind::Support {
                        Job::StartGitFlowSupport {
                            name: app.manager.gitflow_start_name.clone(),
                            base_ref: app.manager.gitflow_support_base.clone(),
                        }
                    } else {
                        Job::StartGitFlow {
                            kind,
                            name: app.manager.gitflow_start_name.clone(),
                        }
                    });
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

    if close {
        app.manager.dialog = None;
    } else if let Some(job) = job {
        app.run_repository_job(job);
    }
}

pub(super) fn integrate_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let busy = app.busy();
    let mut job = None;
    let mut close = false;

    let state = app.manager.gitflow_state.clone();
    let can_integrate = !busy
        && app.manager.gitflow_loaded
        && state.as_ref().is_some_and(GitFlowState::on_feature_branch);

    style::modal(ctx, palette, "repository.git_flow.integrate").show(ctx, |ui| {
        ui.set_width(480.0_f32.min(ctx.content_rect().width() - 48.0));
        style::setup(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        style::header_with_icon(
            ui,
            palette,
            "Integrate Develop",
            "Merge the development branch into the current feature branch.",
            Icon::Branch,
        );
        style::section(ui, palette.header, egui::Margin::same(14), |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            if let Some(state) = &state {
                let target = state
                    .current_flow_branch()
                    .map(|branch| branch.full_branch.as_str())
                    .unwrap_or("-");
                ui.label(crate::i18n::tr_args(
                    "Merge '%{source}' into '%{target}'.",
                    &[("source", &state.config.develop), ("target", target)],
                ));
                ui.label(
                    RichText::new(crate::i18n::tr_msg(
                        "If merge conflicts occur, resolve them in Conflict Solver and commit.",
                    ))
                    .small()
                    .color(palette.muted),
                );
            } else {
                ui.label(
                    RichText::new(crate::i18n::tr_msg("Loading Git-Flow configuration…"))
                        .color(palette.muted),
                );
            }
        });

        style::section(ui, palette.header, egui::Margin::symmetric(14, 10), |ui| {
            style::button_row(ui, |ui| {
                if ui
                    .add_enabled(can_integrate, style::primary("Integrate", palette))
                    .dialog_accept()
                {
                    job = Some(Job::IntegrateGitFlowDevelop);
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

    if close {
        app.manager.dialog = None;
    } else if let Some(job) = job {
        app.run_repository_job(job);
    }
}

pub(super) fn finish_dialog(ctx: &egui::Context, app: &mut SannyGitApp, kind: FlowKind) {
    let palette = app.palette();
    let busy = app.busy();
    let mut job = None;
    let mut close = false;

    let state = app.manager.gitflow_state.clone();
    let config = state
        .as_ref()
        .map(|s| s.config.clone())
        .unwrap_or_else(|| app.manager.gitflow_config_draft.clone());
    let branches: Vec<_> = state
        .as_ref()
        .map(|s| {
            s.active_branches
                .iter()
                .filter(|branch| branch.kind == kind)
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let selected = app
        .manager
        .gitflow_selected_branch
        .as_deref()
        .and_then(|name| branches.iter().find(|branch| branch.full_branch == name))
        .or_else(|| branches.iter().find(|branch| branch.current))
        .or_else(|| branches.first())
        .cloned();
    if let Some(branch) = &selected {
        if app.manager.gitflow_selected_branch.as_deref() != Some(branch.full_branch.as_str()) {
            app.manager.gitflow_selected_branch = Some(branch.full_branch.clone());
        }
    }

    let description = match kind {
        FlowKind::Feature => "Merge the feature branch back into the development branch.",
        FlowKind::Hotfix => {
            "Merge the hotfix branch into master and develop, with an optional version tag."
        }
        FlowKind::Release => {
            "Merge the release branch into master and develop, with an optional version tag."
        }
        FlowKind::Support => "Finish the selected Git-Flow branch.",
    };

    style::modal(ctx, palette, "repository.git_flow.finish").show(ctx, |ui| {
        ui.set_width(500.0_f32.min(ctx.content_rect().width() - 48.0));
        style::setup(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        style::header_with_icon(ui, palette, kind.finish_title(), description, Icon::Branch);
        style::section(ui, palette.header, egui::Margin::same(14), |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            let body_width = ui.available_width();
            let label_width = 115.0;
            let input_width = (body_width - label_width - 8.0).max(180.0);

            ui.add_enabled_ui(!busy && app.manager.gitflow_loaded, |ui| {
                if branches.is_empty() {
                    ui.label(
                        RichText::new(crate::i18n::tr_msg("No active Git-Flow branches."))
                            .color(palette.muted),
                    );
                } else {
                    labeled_row(ui, label_width, "Branch:", |ui| {
                        let current_label = selected
                            .as_ref()
                            .map(|branch| branch.full_branch.clone())
                            .unwrap_or_default();
                        ComboBox::from_id_salt("git_flow.finish.branch")
                            .width(input_width)
                            .selected_text(current_label)
                            .show_ui(ui, |ui| {
                                for branch in &branches {
                                    let suffix = if branch.current {
                                        format!(" ({})", crate::i18n::tr_msg("current"))
                                    } else {
                                        String::new()
                                    };
                                    let label = format!("{}{}", branch.full_branch, suffix);
                                    let is_selected =
                                        app.manager.gitflow_selected_branch.as_deref()
                                            == Some(branch.full_branch.as_str());
                                    if ui.selectable_label(is_selected, label).clicked() {
                                        app.manager.gitflow_selected_branch =
                                            Some(branch.full_branch.clone());
                                    }
                                }
                            });
                    });

                    let target_summary = match kind {
                        FlowKind::Feature => crate::i18n::tr_args(
                            "Merge into '%{develop}'.",
                            &[("develop", &config.develop)],
                        ),
                        FlowKind::Release | FlowKind::Hotfix => crate::i18n::tr_args(
                            "Merge into '%{master}' and '%{develop}'.",
                            &[("master", &config.master), ("develop", &config.develop)],
                        ),
                        FlowKind::Support => String::new(),
                    };
                    if !target_summary.is_empty() {
                        labeled_row(ui, label_width, "", |ui| {
                            ui.label(RichText::new(target_summary).small().color(palette.muted));
                        });
                    }

                    labeled_row(ui, label_width, "", |ui| {
                        ui.checkbox(
                            &mut app.manager.gitflow_finish_delete,
                            crate::i18n::tr_msg("Delete branch after finishing"),
                        );
                    });

                    if kind.supports_tag() {
                        labeled_row(ui, label_width, "", |ui| {
                            ui.checkbox(
                                &mut app.manager.gitflow_finish_create_tag,
                                crate::i18n::tr_msg("Create version tag"),
                            );
                        });
                        let tag_hint = selected
                            .as_ref()
                            .map(|branch| {
                                format!("{}{}", config.version_tag_prefix, branch.short_name)
                            })
                            .unwrap_or_default();
                        labeled_row(ui, label_width, "Tag name:", |ui| {
                            ui.add_enabled(
                                app.manager.gitflow_finish_create_tag,
                                crate::ui::controls::singleline(
                                    &mut app.manager.gitflow_finish_tag_name,
                                )
                                .hint_text(tag_hint)
                                .desired_width(input_width),
                            );
                        });
                    }
                }
            });
        });

        style::section(ui, palette.header, egui::Margin::symmetric(14, 10), |ui| {
            style::button_row(ui, |ui| {
                let can_finish = !busy && app.manager.gitflow_loaded && selected.is_some();
                if ui
                    .add_enabled(can_finish, style::primary(kind.finish_title(), palette))
                    .dialog_accept()
                {
                    if let Some(branch) = &selected {
                        let custom_tag = app.manager.gitflow_finish_tag_name.trim();
                        job = Some(Job::FinishGitFlow {
                            kind: branch.kind,
                            branch: branch.full_branch.clone(),
                            options: FinishOptions {
                                delete_branch: app.manager.gitflow_finish_delete,
                                create_tag: branch.kind.supports_tag()
                                    && app.manager.gitflow_finish_create_tag,
                                tag_name: (!custom_tag.is_empty()).then(|| custom_tag.to_owned()),
                            },
                        });
                    }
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

    if close {
        app.manager.dialog = None;
    } else if let Some(job) = job {
        app.run_repository_job(job);
    }
}
