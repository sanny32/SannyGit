use crate::{
    app::SannyGitApp,
    models::RefKind,
    ui::controls::{dialog_style::DialogResponse, icons::Icon, tooltips::TooltipResponse},
};
use eframe::egui::{self, RichText, Ui};
pub(super) fn remote_dialog(ui: &mut Ui, app: &mut SannyGitApp) {
    let palette = app.palette();
    let busy = app.busy();
    let Some(dialog) = app.branches.remote_checkout.as_mut() else {
        return;
    };
    let ctx = ui.ctx().clone();
    let mut checkout = None;
    let mut keep = true;
    crate::ui::controls::dialog_style::DialogScaffold::new("branch.remote.checkout", 600.0).header("Check out commit", "Switch to a local branch, create a tracking branch, or check out without creating a branch.", crate::ui::controls::icons::Icon::Repository).show(&ctx, palette, |ui| {
        crate::ui::controls::dialog_style::section(ui, palette.header, eframe::egui::Margin::same(18), |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.label(dialog.remote.strip_prefix("refs/remotes/").unwrap_or(&dialog.remote));
            ui.add_enabled_ui(!busy, |ui| {
                eframe::egui::Grid::new("remote.checkout.options").min_col_width(155.0).spacing([12.0, 10.0]).show(ui, |ui| {
                    ui.radio_value(
                    &mut dialog.mode,
                    0,
                    crate::i18n::tr_msg("Checkout local branch:"),
                );
                    ui.add_enabled_ui(dialog.mode == 0, |ui| {
                        let selected_label = app
                            .branches
                            .entries
                            .iter()
                            .find(|r| r.kind == RefKind::Local && r.full_name == dialog.local)
                            .map(|branch| {
                                if branch.worktree_path.is_some() {
                                    crate::i18n::tr_args(
                                        "%{name} (worktree)",
                                        &[("name", &branch.name)],
                                    )
                                } else {
                                    branch.name.clone()
                                }
                            })
                            .unwrap_or_else(|| {
                                dialog
                                    .local
                                    .strip_prefix("refs/heads/")
                                    .unwrap_or(&dialog.local)
                                    .to_owned()
                            });
                        eframe::egui::ComboBox::from_id_salt("remote.local")
                            .width(280.0)
                            .selected_text(selected_label)
                            .show_ui(ui, |ui| {
                                for branch in app
                                    .branches
                                    .entries
                                    .iter()
                                    .filter(|r| r.kind == RefKind::Local)
                                {
                                    let label = if branch.worktree_path.is_some() {
                                        crate::i18n::tr_args(
                                            "%{name} (worktree)",
                                            &[("name", &branch.name)],
                                        )
                                    } else {
                                        branch.name.clone()
                                    };
                                    ui.selectable_value(
                                        &mut dialog.local,
                                        branch.full_name.clone(),
                                        label,
                                    );
                                }
                            });
                    });
                    ui.end_row();
                    ui.radio_value(
                        &mut dialog.mode,
                        1,
                        crate::i18n::tr_msg("Create local branch:"),
                    );
                    ui.add_enabled(dialog.mode == 1, crate::ui::controls::singleline(&mut dialog.new_name).desired_width(280.0));
                    ui.end_row();
                });
                ui.radio_value(
                    &mut dialog.mode,
                    2,
                    crate::i18n::tr_msg("Don't create local branch (detached HEAD)"),
                );
            });
        });
        crate::ui::controls::dialog_style::section(ui, palette.header, eframe::egui::Margin::symmetric(18, 12), |ui| {
            crate::ui::controls::dialog_style::button_row(ui, |ui| {
                let valid = match dialog.mode {
                    0 => app.branches.entries.iter().any(|r| r.kind == RefKind::Local && r.full_name == dialog.local),
                    1 => crate::branches::name_hint(&dialog.new_name).is_none() && !app.branches.entries.iter().any(|r| r.full_name == format!("refs/heads/{}", dialog.new_name)),
                    _ => true,
                };
                if ui.add_enabled(valid && !busy, crate::ui::controls::dialog_style::primary("Checkout", palette)).dialog_accept() {
                    let choice = match dialog.mode { 0 => crate::branches::RemoteChoice::Local(dialog.local.clone()), 1 => crate::branches::RemoteChoice::Create(dialog.new_name.clone()), _ => crate::branches::RemoteChoice::Detached };
                    checkout = Some((dialog.remote.clone(), choice));
                }
                if ui.add_enabled(!busy, crate::ui::controls::dialog_style::button("Cancel")).dialog_cancel() { keep = false; }
            });
        });
    });
    if !keep {
        app.branches.remote_checkout = None;
    } else if let Some((remote, choice)) = checkout {
        app.checkout_remote(remote, choice);
    }
}

pub(super) fn worktree_checkout_dialog(ui: &mut Ui, app: &mut SannyGitApp) {
    let Some(dialog) = app.branches.worktree_checkout.clone() else {
        return;
    };
    let ctx = ui.ctx().clone();
    let palette = app.palette();
    let busy = app.busy();
    let already_listed = app
        .repository_list
        .repositories
        .iter()
        .any(|repository| crate::repository::same_path(&repository.path, &dialog.path));
    let mut open = None;
    let mut cancel = false;
    crate::ui::controls::dialog_style::modal(&ctx, palette, "branches.worktree.open").show(
        &ctx,
        |ui| {
            ui.set_width(520.0);
            crate::ui::controls::dialog_style::setup(ui);
            ui.spacing_mut().item_spacing.y = 0.0;
            crate::ui::controls::dialog_style::header_with_icon(
                ui,
                palette,
                "Open Worktree",
                "This branch is already checked out in another worktree.",
                Icon::Folder,
            );
            crate::ui::controls::dialog_style::section(
                ui,
                palette.header,
                eframe::egui::Margin::same(18),
                |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    let value_width = (ui.available_width() - 124.0).max(160.0);
                    egui::Grid::new("branches.worktree.fields")
                        .num_columns(2)
                        .min_col_width(86.0)
                        .max_col_width(value_width)
                        .spacing([12.0, 6.0])
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(crate::i18n::tr_msg("Branch:"))
                                        .color(palette.muted),
                                )
                                .wrap_mode(egui::TextWrapMode::Extend),
                            );
                            ui.add(
                                egui::Label::new(&dialog.branch)
                                    .truncate()
                                    .show_tooltip_when_elided(false),
                            )
                            .help_text(&dialog.branch);
                            ui.end_row();
                            ui.add(
                                egui::Label::new(
                                    RichText::new(crate::i18n::tr_msg("Worktree:"))
                                        .color(palette.muted),
                                )
                                .wrap_mode(egui::TextWrapMode::Extend),
                            );
                            ui.add(
                                egui::Label::new(&dialog.path)
                                    .truncate()
                                    .show_tooltip_when_elided(false),
                            )
                            .help_text(&dialog.path);
                            ui.end_row();
                        });
                    let note = crate::i18n::tr_msg(if already_listed {
                        "Opening will switch the active repository to this worktree."
                    } else {
                        "Opening will add and open this worktree in the repository list."
                    });
                    crate::ui::controls::dialog_style::text_line(
                        ui,
                        RichText::new(&note).small().color(palette.muted),
                        20.0,
                    )
                    .help_text(&note);
                },
            );
            crate::ui::controls::dialog_style::section(
                ui,
                palette.header,
                eframe::egui::Margin::symmetric(18, 12),
                |ui| {
                    crate::ui::controls::dialog_style::button_row(ui, |ui| {
                        if ui
                            .add_enabled(
                                !busy,
                                crate::ui::controls::dialog_style::primary(
                                    "Open Worktree",
                                    palette,
                                ),
                            )
                            .dialog_accept()
                        {
                            open = Some(false);
                        }
                        if ui
                            .add_enabled(
                                !busy,
                                crate::ui::controls::dialog_style::button("Open in New Window"),
                            )
                            .clicked()
                        {
                            open = Some(true);
                        }
                        if ui
                            .add_enabled(!busy, crate::ui::controls::dialog_style::button("Cancel"))
                            .dialog_cancel()
                        {
                            cancel = true;
                        }
                    });
                },
            );
        },
    );
    if let Some(new_window) = open {
        app.open_checked_out_worktree(new_window);
    } else if cancel {
        app.branches.worktree_checkout = None;
    }
}
