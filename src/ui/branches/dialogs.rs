use crate::{
    app::SannyGitApp,
    models::RefKind,
    ui::controls::{dialog_style::DialogResponse, icons::Icon, tooltips::TooltipResponse},
};
use eframe::egui::{RichText, TextEdit, Ui};
pub(super) fn tag_dialog(ui: &mut Ui, app: &mut SannyGitApp) {
    if !app.branches.tag_dialog_open {
        return;
    }
    let ctx = ui.ctx().clone();
    let palette = app.palette();
    let tag_names: Vec<_> = app
        .branches
        .entries
        .iter()
        .filter(|reference| reference.kind == RefKind::Tag)
        .map(|reference| reference.name.clone())
        .collect();
    let mut keep = true;
    let busy = app.busy();
    let title = if app.branches.tag_from_commit.is_some() {
        "Add tag to selected commit"
    } else {
        "Add tag to current branch (HEAD)"
    };
    crate::ui::controls::dialog_style::DialogScaffold::new("branches.add.tag", 500.0).header(title, "Enter the name of the tag to create. If entering a message, an annotated tag is created.", crate::ui::controls::icons::Icon::Repository).show(&ctx, palette, |ui| {
        crate::ui::controls::dialog_style::section(
            ui,
            palette.header,
            eframe::egui::Margin::same(18),
            |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.add_enabled_ui(!busy, |ui| {
                if let Some(hash) = &app.branches.tag_from_commit {
                    ui.label(RichText::new(&hash[..12]).monospace()).help_text(hash);
                }
                ui.horizontal(|ui| {
                        ui.label(crate::i18n::tr_msg("Tag:"));
                        let combo_width = ui.available_width();
                        crate::ui::controls::editable_combobox::show(
                            ui,
                            ui.make_persistent_id("tag.name"),
                            &mut app.branches.new_tag_name,
                            &tag_names,
                            combo_width,
                            palette,
                            "No existing tags",
                        );
                    });
                ui.label(crate::i18n::tr_msg("Annotated Tag Message:"));
                let message = ui.add_sized(
                    [ui.available_width(), 120.0],
                    TextEdit::multiline(&mut app.branches.new_tag_message)
                        .margin(eframe::egui::Margin::symmetric(6, 4)),
                );
                crate::ui::controls::dialog_style::preserve_multiline_enter(&message);
                });
            },
        );
        crate::ui::controls::dialog_style::section(
            ui,
            palette.header,
            eframe::egui::Margin::symmetric(18, 12),
            |ui| {
                crate::ui::controls::dialog_style::button_row(ui, |ui| {
                    let blocker = app.create_tag_blocker();
                    if ui.add_enabled(blocker.is_none(), crate::ui::controls::dialog_style::button("Add Tag & Push"))
                        .disabled_help_text(crate::i18n::tr_blocker(blocker))
                        .on_hover_text(crate::i18n::tr_msg("Create the tag and push it to the current remote"))
                        .clicked() {
                        app.create_tag(true);
                    }
                    if ui.add_enabled(blocker.is_none(), crate::ui::controls::dialog_style::primary("Add Tag", palette))
                        .disabled_help_text(crate::i18n::tr_blocker(blocker)).dialog_accept() {
                        app.create_tag(false);
                    }
                    if ui.add_enabled(!busy, crate::ui::controls::dialog_style::button("Cancel")).dialog_cancel() {
                        keep = false;
                    }
                });
            },
        );
    });
    if !keep {
        app.branches.tag_dialog_open = false;
        app.branches.tag_from_commit = None;
        app.branches.new_tag_name.clear();
        app.branches.new_tag_message.clear();
    }
}

pub(super) fn rename_dialog(ui: &mut Ui, app: &mut SannyGitApp) {
    if app.branches.rename_branch_dialog.is_none() {
        return;
    }
    let ctx = ui.ctx().clone();
    let palette = app.palette();
    let mut cancel = false;
    crate::ui::controls::dialog_style::DialogScaffold::new("branches.rename", 440.0)
        .header(
            "Rename local branch",
            "Choose a new local name. The remote branch keeps its name.",
            Icon::Branch,
        )
        .show(&ctx, palette, |ui| {
            let busy = app.busy();
            crate::ui::controls::dialog_style::section(
                ui,
                palette.header,
                eframe::egui::Margin::same(18),
                |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    if let Some(dialog) = &mut app.branches.rename_branch_dialog {
                        ui.add(
                            eframe::egui::Label::new(
                                dialog
                                    .source
                                    .strip_prefix("refs/heads/")
                                    .unwrap_or(&dialog.source),
                            )
                            .truncate()
                            .show_tooltip_when_elided(false),
                        )
                        .help_text(&dialog.source);
                        ui.add_enabled(
                            !busy,
                            crate::ui::controls::singleline(&mut dialog.name)
                                .desired_width(f32::INFINITY),
                        );
                    }
                    let blocker = app.rename_branch_blocker();
                    let status = crate::i18n::tr_or(blocker, "Ready to rename");
                    ui.add(
                        eframe::egui::Label::new(
                            RichText::new(&status).small().color(palette.muted),
                        )
                        .truncate()
                        .show_tooltip_when_elided(false),
                    )
                    .help_text(status);
                },
            );
            crate::ui::controls::dialog_style::section(
                ui,
                palette.header,
                eframe::egui::Margin::symmetric(18, 12),
                |ui| {
                    crate::ui::controls::dialog_style::button_row(ui, |ui| {
                        let blocker = app.rename_branch_blocker();
                        if ui
                            .add_enabled(
                                blocker.is_none(),
                                crate::ui::controls::dialog_style::primary("Rename", palette),
                            )
                            .disabled_help_text(crate::i18n::tr_blocker(blocker))
                            .dialog_accept()
                        {
                            app.rename_branch();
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
        });
    if cancel {
        app.branches.rename_branch_dialog = None;
    }
}

pub(super) fn create_dialog(ui: &mut Ui, app: &mut SannyGitApp) {
    if !app.branches.branch_dialog_open {
        return;
    }
    let ctx = ui.ctx().clone();
    let palette = app.palette();
    let busy = app.busy();
    let mut cancel = false;
    let description = if app.branches.create_from_commit.is_some() {
        "Create a local branch from the selected commit."
    } else {
        "Create a local branch from the current HEAD."
    };
    crate::ui::controls::dialog_style::DialogScaffold::new("branches.create", 440.0)
        .header("Create branch", description, Icon::Branch)
        .show(&ctx, palette, |ui| {
            crate::ui::controls::dialog_style::section(
                ui,
                palette.header,
                eframe::egui::Margin::same(18),
                |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    let source = if let Some(hash) = &app.branches.create_from_commit {
                        crate::i18n::tr_args("Create from commit %{commit}", &[("commit", hash)])
                    } else {
                        crate::i18n::tr_args(
                            "Create from HEAD (%{branch})",
                            &[("branch", &app.branches.current_branch)],
                        )
                    };
                    ui.add(
                        eframe::egui::Label::new(&source)
                            .truncate()
                            .show_tooltip_when_elided(false),
                    )
                    .help_text(&source);
                    ui.add_enabled_ui(!busy, |ui| {
                        ui.add(
                            crate::ui::controls::singleline(&mut app.branches.new_branch_name)
                                .hint_text("feature/my-change")
                                .desired_width(f32::INFINITY),
                        );
                        ui.checkbox(
                            &mut app.branches.switch_to_new_branch,
                            crate::i18n::tr_msg("Switch to the new branch"),
                        );
                    });
                    let blocker = app.create_branch_blocker();
                    let status = crate::i18n::tr_or(blocker, "Ready to create");
                    ui.add(
                        eframe::egui::Label::new(
                            RichText::new(&status).small().color(palette.muted),
                        )
                        .truncate()
                        .show_tooltip_when_elided(false),
                    )
                    .help_text(status);
                },
            );
            crate::ui::controls::dialog_style::section(
                ui,
                palette.header,
                eframe::egui::Margin::symmetric(18, 12),
                |ui| {
                    crate::ui::controls::dialog_style::button_row(ui, |ui| {
                        let blocker = app.create_branch_blocker();
                        if ui
                            .add_enabled(
                                blocker.is_none(),
                                crate::ui::controls::dialog_style::primary("Create", palette),
                            )
                            .disabled_help_text(crate::i18n::tr_blocker(blocker))
                            .dialog_accept()
                        {
                            app.create_branch();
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
        });
    if cancel {
        app.branches.branch_dialog_open = false;
        app.branches.create_from_commit = None;
    }
}
