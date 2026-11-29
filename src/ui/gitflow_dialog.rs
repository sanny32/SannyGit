//! SmartGit-style Git-Flow dialogs: Configure (Light/Full), Overview, Start, Integrate, Finish.
use super::controls::{
    dialog_style::{self as style, DialogResponse},
    icons::Icon,
};
use crate::{
    app::{GitFlowDialogKind, RepositoryJob as Job, SannyGitApp},
    gitflow::{FinishOptions, FlowKind, GitFlowConfig, GitFlowMode, GitFlowState},
};
use eframe::egui::{self, Button, ComboBox, RichText, ScrollArea, Ui};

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
                            let selected_label = if remote.is_empty() {
                                crate::i18n::tr_msg("(None)")
                            } else {
                                remote.clone()
                            };
                            ComboBox::from_id_salt("git_flow.configure.remote")
                                .width(input_width)
                                .selected_text(selected_label)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        remote,
                                        String::new(),
                                        crate::i18n::tr_msg("(None)"),
                                    );
                                    for name in &remotes {
                                        ui.selectable_value(remote, name.clone(), name);
                                    }
                                });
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

fn overview_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let busy = app.busy();
    let mut close = false;
    let mut next_dialog = None;

    let state = app.manager.gitflow_state.clone();

    style::modal(ctx, palette, "repository.git_flow.overview").show(ctx, |ui| {
        ui.set_width(500.0_f32.min(ctx.content_rect().width() - 48.0));
        style::setup(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        style::header_with_icon(
            ui,
            palette,
            "Git-Flow",
            "Start, integrate, finish, or configure Git-Flow branches.",
            Icon::Branch,
        );
        style::section(ui, palette.header, egui::Margin::same(14), |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.add_enabled_ui(!busy, |ui| {
                let Some(state) = &state else {
                    ui.label(
                        RichText::new(crate::i18n::tr_msg("Loading Git-Flow configuration…"))
                            .color(palette.muted),
                    );
                    return;
                };
                let summary = match state.config.mode {
                    GitFlowMode::Light => crate::i18n::tr_args(
                        "Light · Main Development Branch: %{develop}",
                        &[("develop", &state.config.develop)],
                    ),
                    GitFlowMode::Full => crate::i18n::tr_args(
                        "Full · Develop: %{develop} · Master: %{master}",
                        &[
                            ("develop", &state.config.develop),
                            ("master", &state.config.master),
                        ],
                    ),
                };
                ui.add(egui::Label::new(RichText::new(&summary).color(palette.text)).truncate())
                    .on_hover_text(&summary);

                ui.separator();

                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            state.initialized,
                            Button::new(crate::i18n::tr_key("branch.git_flow_start_feature")),
                        )
                        .clicked()
                    {
                        next_dialog = Some(GitFlowDialogKind::Start(FlowKind::Feature));
                    }
                    if ui
                        .add_enabled(
                            state.on_feature_branch(),
                            Button::new(crate::i18n::tr_key("branch.git_flow_integrate_develop")),
                        )
                        .clicked()
                    {
                        next_dialog = Some(GitFlowDialogKind::IntegrateDevelop);
                    }
                    if ui
                        .add_enabled(
                            state.initialized && state.has_active(FlowKind::Feature),
                            Button::new(crate::i18n::tr_key("branch.git_flow_finish_feature")),
                        )
                        .clicked()
                    {
                        next_dialog = Some(GitFlowDialogKind::Finish(FlowKind::Feature));
                    }
                });

                if state.is_full() {
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add(Button::new(crate::i18n::tr_key(
                                "branch.git_flow_start_hotfix",
                            )))
                            .clicked()
                        {
                            next_dialog = Some(GitFlowDialogKind::Start(FlowKind::Hotfix));
                        }
                        if ui
                            .add_enabled(
                                state.has_active(FlowKind::Hotfix),
                                Button::new(crate::i18n::tr_key("branch.git_flow_finish_hotfix")),
                            )
                            .clicked()
                        {
                            next_dialog = Some(GitFlowDialogKind::Finish(FlowKind::Hotfix));
                        }
                        if ui
                            .add(Button::new(crate::i18n::tr_key(
                                "branch.git_flow_start_release",
                            )))
                            .clicked()
                        {
                            next_dialog = Some(GitFlowDialogKind::Start(FlowKind::Release));
                        }
                        if ui
                            .add_enabled(
                                state.has_active(FlowKind::Release),
                                Button::new(crate::i18n::tr_key("branch.git_flow_finish_release")),
                            )
                            .clicked()
                        {
                            next_dialog = Some(GitFlowDialogKind::Finish(FlowKind::Release));
                        }
                        if ui
                            .add(Button::new(crate::i18n::tr_key(
                                "branch.git_flow_start_support",
                            )))
                            .clicked()
                        {
                            next_dialog = Some(GitFlowDialogKind::Start(FlowKind::Support));
                        }
                    });
                }

                egui::Frame::new()
                    .fill(palette.panel)
                    .stroke((1.0, palette.border))
                    .inner_margin(8)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ScrollArea::vertical()
                            .id_salt("repository.git_flow.overview.branches")
                            .auto_shrink([false, false])
                            .max_height(110.0)
                            .show(ui, |ui| {
                                ui.set_min_height(110.0);
                                if state.active_branches.is_empty() {
                                    ui.label(
                                        RichText::new(crate::i18n::tr_msg(
                                            "No active Git-Flow branches.",
                                        ))
                                        .color(palette.muted),
                                    );
                                } else {
                                    for branch in &state.active_branches {
                                        let suffix = if branch.current {
                                            format!(" ({})", crate::i18n::tr_msg("current"))
                                        } else {
                                            String::new()
                                        };
                                        ui.label(format!(
                                            "[{}] {}{}",
                                            crate::i18n::tr_msg(branch.kind.label()),
                                            branch.full_branch,
                                            suffix
                                        ));
                                    }
                                }
                            });
                    });
            });
        });

        style::section(ui, palette.header, egui::Margin::symmetric(14, 10), |ui| {
            ui.horizontal(|ui| {
                if ui.add_enabled(!busy, style::button("Configure…")).clicked() {
                    next_dialog = Some(GitFlowDialogKind::Configure);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.set_width(ui.available_width());
                    close = ui
                        .add_enabled(!busy, style::button("Close"))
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
    } else if let Some(dialog_kind) = next_dialog {
        app.open_git_flow_dialog(dialog_kind);
    }
}

fn start_dialog(ctx: &egui::Context, app: &mut SannyGitApp, kind: FlowKind) {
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

fn integrate_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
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

fn finish_dialog(ctx: &egui::Context, app: &mut SannyGitApp, kind: FlowKind) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::RepositoryDialog as Dialog,
        gitflow::FlowBranch,
        theme::{install_fonts, ThemeChoice},
    };

    fn sample_state(mode: GitFlowMode) -> GitFlowState {
        GitFlowState {
            initialized: true,
            config: GitFlowConfig {
                mode,
                master: "master".into(),
                develop: if mode == GitFlowMode::Light {
                    "master".into()
                } else {
                    "develop".into()
                },
                remote: "origin".into(),
                version_tag_prefix: "v".into(),
                ..GitFlowConfig::default()
            },
            remotes: vec!["origin".into()],
            default_master: "master".into(),
            default_remote: "origin".into(),
            current_branch: Some("feature/login".into()),
            has_master: true,
            has_develop: true,
            active_branches: vec![
                FlowBranch {
                    kind: FlowKind::Feature,
                    short_name: "login".into(),
                    full_branch: "feature/login".into(),
                    current: true,
                },
                FlowBranch {
                    kind: FlowKind::Release,
                    short_name: "1.2.0".into(),
                    full_branch: "release/1.2.0".into(),
                    current: false,
                },
                FlowBranch {
                    kind: FlowKind::Hotfix,
                    short_name: "1.2.1".into(),
                    full_branch: "hotfix/1.2.1".into(),
                    current: false,
                },
            ],
            support_bases: vec!["master".into(), "v1.0.0".into()],
        }
    }

    #[test]
    fn configure_dialog_keeps_identical_size_between_light_and_full_modes_and_fits_both_themes() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = egui::Context::default();
                install_fonts(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                app.manager.dialog = Some(Dialog::GitFlow(GitFlowDialogKind::Configure));
                app.manager.gitflow_loaded = true;
                let state = sample_state(GitFlowMode::Light);
                app.manager.gitflow_config_draft = state.config.clone();
                app.manager.gitflow_state = Some(state);

                let mut light_rect = None;
                let mut full_rect = None;

                for mode in [GitFlowMode::Light, GitFlowMode::Full] {
                    app.manager.gitflow_config_draft.mode = mode;
                    for frame in 0..4 {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    size,
                                )),
                                ..Default::default()
                            },
                            |ui| show(ui.ctx(), &mut app, GitFlowDialogKind::Configure),
                        );
                        output.textures_delta.clear();
                        if frame == 3 {
                            let labels: &[&str] = match mode {
                                GitFlowMode::Light => &[
                                    "Git-Flow Type:",
                                    "Main Development Branch:",
                                    "Prefix for Feature Branches:",
                                    "Remote:",
                                ],
                                GitFlowMode::Full => &[
                                    "Git-Flow Type:",
                                    "Develop Branch:",
                                    "Master Branch:",
                                    "Remote:",
                                    "Feature Branches:",
                                    "Release Branches:",
                                    "Hot-Fix Branches:",
                                    "Support Branches:",
                                    "Version Tags:",
                                ],
                            };
                            for label in labels {
                                let text = output
                                    .shapes
                                    .iter()
                                    .find_map(|shape| match &shape.shape {
                                        egui::Shape::Text(text)
                                            if text.galley.job.text == *label =>
                                        {
                                            Some(text)
                                        }
                                        _ => None,
                                    })
                                    .unwrap_or_else(|| panic!("Missing {label}"));
                                assert_eq!(
                                    text.galley.rows.len(),
                                    1,
                                    "Wrapped {label} in {mode:?} {theme:?} {size:?}"
                                );
                            }
                        }
                    }
                    let rect = ctx
                        .memory(|memory| {
                            memory.area_rect(egui::Id::unique("repository.git_flow.configure"))
                        })
                        .unwrap();
                    assert!(
                        egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect),
                        "{theme:?} {size:?} {mode:?}: {rect:?}"
                    );
                    assert!(rect.width() <= 560.0, "{rect:?}");
                    match mode {
                        GitFlowMode::Light => light_rect = Some(rect),
                        GitFlowMode::Full => full_rect = Some(rect),
                    }
                }
                assert_eq!(
                    light_rect.unwrap().size(),
                    full_rect.unwrap().size(),
                    "Configure dialog resized between Light and Full modes ({theme:?} {size:?})"
                );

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
                    |ui| show(ui.ctx(), &mut app, GitFlowDialogKind::Configure),
                );
                output.textures_delta.clear();
                assert!(app.manager.dialog.is_none());
            }
        }
    }

    #[test]
    fn action_dialogs_fit_both_themes_and_close_on_escape() {
        let kinds = [
            (GitFlowDialogKind::Overview, "repository.git_flow.overview"),
            (
                GitFlowDialogKind::Start(FlowKind::Feature),
                "repository.git_flow.start",
            ),
            (
                GitFlowDialogKind::Start(FlowKind::Support),
                "repository.git_flow.start",
            ),
            (
                GitFlowDialogKind::IntegrateDevelop,
                "repository.git_flow.integrate",
            ),
            (
                GitFlowDialogKind::Finish(FlowKind::Release),
                "repository.git_flow.finish",
            ),
        ];

        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            let size = egui::vec2(1100.0, 700.0);
            for (kind, modal_id) in kinds {
                let ctx = egui::Context::default();
                install_fonts(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                let state = sample_state(GitFlowMode::Full);
                app.manager.dialog = Some(Dialog::GitFlow(kind));
                app.manager.gitflow_loaded = true;
                app.manager.gitflow_config_draft = state.config.clone();
                app.manager.gitflow_support_base = "master".into();
                app.manager.gitflow_selected_branch = Some("release/1.2.0".into());
                app.manager.gitflow_state = Some(state);

                for _ in 0..3 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| show(ui.ctx(), &mut app, kind),
                    );
                    output.textures_delta.clear();
                }
                let rect = ctx
                    .memory(|memory| memory.area_rect(egui::Id::unique(modal_id)))
                    .unwrap();
                assert!(
                    egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect),
                    "{kind:?} {theme:?}: {rect:?}"
                );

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
                    |ui| show(ui.ctx(), &mut app, kind),
                );
                output.textures_delta.clear();
                assert!(app.manager.dialog.is_none());
            }
        }
    }
}
