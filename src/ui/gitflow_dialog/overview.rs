use crate::{
    app::{GitFlowDialogKind, SannyGitApp},
    gitflow::{FlowKind, GitFlowMode},
    ui::controls::{
        dialog_style::{self as style, DialogResponse},
        icons::Icon,
    },
};
use eframe::egui::{self, Button, RichText, ScrollArea};
pub(super) fn overview_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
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
                        crate::ui::controls::spinner::show(ui);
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
