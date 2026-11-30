use super::line;
use crate::{
    app::{ref_management::Kind, SannyGitApp},
    branches::{ResetMode, ResetStrategy},
    ui::controls::{
        dialog_style::{self, DialogResponse},
        icons::Icon,
        tooltips::TooltipResponse,
    },
};
use eframe::egui::{self, RichText};
pub(super) fn show_tag_delete(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let busy = app.busy();
    let Some(dialog) = app.branches.ref_dialog.as_mut() else {
        return;
    };
    let Kind::DeleteTag {
        source,
        prepared,
        also_remote,
    } = &mut dialog.kind
    else {
        return;
    };
    let remotes = prepared
        .as_ref()
        .map_or(&[][..], |preview| preview.remotes.as_slice());
    let label = match remotes {
        [remote] => crate::i18n::tr_args("Delete from remote '%{remote}'", &[("remote", remote)]),
        _ => crate::i18n::tr_msg("Delete from all remotes"),
    };
    let name = source.strip_prefix("refs/tags/").unwrap_or(source);
    let mut close = false;
    let mut reload = false;
    let mut submit = false;
    dialog_style::DialogScaffold::new("ref.tag.delete", 430.0)
        .header(
            "Delete Tag",
            "This will remove the selected tag from the local repository.",
            Icon::Warning,
        )
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.panel, egui::Margin::symmetric(18, 8), |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                line(
                    ui,
                    crate::i18n::tr_args("Tag: %{name}", &[("name", name)]),
                    palette.text,
                );
                ui.add_enabled_ui(!busy, |ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    ui.add_visible(
                        !remotes.is_empty(),
                        egui::Checkbox::new(also_remote, &label),
                    )
                    .help_text(label);
                });
                let status = if dialog.running {
                    crate::i18n::tr_msg("Deleting tag…")
                } else if busy {
                    crate::i18n::tr_msg("Checking tag…")
                } else {
                    String::new()
                };
                dialog_style::text_line(ui, RichText::new(status).color(palette.muted), 18.0);
            });
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 10), |ui| {
                dialog_style::button_row(ui, |ui| {
                    close = ui
                        .add_enabled(!busy, dialog_style::button("Cancel"))
                        .dialog_close();
                    if !busy && prepared.is_none() && dialog.error.is_some() {
                        reload = ui.add(dialog_style::button("Reload Details")).clicked();
                    } else {
                        submit = ui
                            .add_enabled(
                                !busy
                                    && app.workspace.view_readiness.is_current()
                                    && prepared.is_some(),
                                dialog_style::primary("Delete", palette),
                            )
                            .clicked();
                    }
                });
            });
        });
    dialog.confirmed = submit && !close;
    if close {
        app.branches.ref_dialog = None;
    }
    if reload {
        app.reload_ref_dialog();
    }
    if submit && !close {
        app.run_ref_action();
    }
}

pub(super) fn show_tag_reset(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let busy = app.busy();
    let Some(dialog) = app.branches.ref_dialog.as_mut() else {
        return;
    };
    let Kind::Reset {
        source,
        prepared,
        choose_changes,
        ..
    } = &dialog.kind
    else {
        return;
    };
    let enabled = !busy && app.workspace.view_readiness.is_current() && prepared.is_some();
    let target = reset_target_text(source, prepared.as_ref());
    let mut close = false;
    let mut reload = false;
    let mut mode = None;
    dialog_style::DialogScaffold::new("ref.tag.reset", 490.0)
        .header(
            reset_heading(source),
            "Move HEAD, the index and the working tree to the selected commit.",
            Icon::Warning,
        )
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.panel, egui::Margin::symmetric(18, 10), |ui| {
                line(
                    ui,
                    crate::i18n::tr_args("Target: %{target}", &[("target", &target)]),
                    palette.text,
                );
                let details = if dialog.running {
                    crate::i18n::tr_msg("Resetting HEAD…")
                } else if *choose_changes {
                    crate::i18n::tr_msg(
                        "Save the staged and unstaged changes to a stash, or discard them.",
                    )
                } else if prepared.is_none() && busy {
                    crate::i18n::tr_msg("Checking the target and working tree…")
                } else {
                    crate::i18n::tr_msg(
                        "Reset will discard any staged and unstaged changes unless you save them.",
                    )
                };
                line(ui, details, palette.text);
                line(
                    ui,
                    crate::i18n::tr_msg(
                        "Untracked or ignored files in the way may be overwritten or removed.",
                    ),
                    palette.muted,
                );
            });
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 10), |ui| {
                dialog_style::button_row(ui, |ui| {
                    let step = egui::Id::unique("ref.tag.reset.choose_changes");
                    let entering_choices = ui.data_mut(|data| {
                        let was_choosing = data.get_temp::<bool>(step).unwrap_or_default();
                        data.insert_temp(step, *choose_changes);
                        *choose_changes && !was_choosing
                    });
                    close = ui
                        .add_enabled(!busy, dialog_style::button("Cancel"))
                        .dialog_cancel();
                    if *choose_changes {
                        if ui
                            .push_id("reset.discard", |ui| {
                                ui.add_enabled(enabled, dialog_style::button("Discard"))
                            })
                            .inner
                            .clicked()
                        {
                            mode = Some(ResetMode::Discard);
                        }
                        let save = ui
                            .push_id("reset.save_stash", |ui| {
                                ui.add_enabled(
                                    enabled,
                                    dialog_style::primary("Save Stash", palette),
                                )
                            })
                            .inner;
                        if entering_choices && enabled {
                            save.request_focus();
                        }
                        if save.dialog_accept() {
                            mode = Some(ResetMode::SaveStash);
                        }
                    } else if !busy && prepared.is_none() && dialog.error.is_some() {
                        reload = ui.add(dialog_style::button("Reload Details")).clicked();
                    } else if ui
                        .push_id("reset.confirm", |ui| {
                            ui.add_enabled(enabled, dialog_style::primary("Reset", palette))
                        })
                        .inner
                        .dialog_accept()
                    {
                        mode = Some(ResetMode::Clean);
                    }
                });
            });
        });
    if close {
        app.branches.ref_dialog = None;
    }
    if reload {
        app.reload_ref_dialog();
    }
    if let Some(mode) = mode {
        app.confirm_tag_reset(mode);
    }
}

pub(super) fn show_advanced_reset(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let busy = app.busy();
    let Some(dialog) = app.branches.ref_dialog.as_mut() else {
        return;
    };
    let Kind::Reset {
        source,
        prepared,
        advanced: Some(options),
        ..
    } = &mut dialog.kind
    else {
        return;
    };
    ctx.data_mut(|data| {
        data.remove::<bool>(egui::Id::unique("ref.tag.reset.choose_changes"));
    });
    let enabled = !busy && app.workspace.view_readiness.is_current() && prepared.is_some();
    let target = reset_target_text(source, prepared.as_ref());
    let mut close = false;
    let mut reload = false;
    let mut submit = false;
    dialog_style::DialogScaffold::new("ref.tag.reset.advanced", 560.0).header("Reset Advanced", "Move HEAD to the selected commit. Choose what to update in the index and working tree.", Icon::Warning).show(ctx, palette, |ui| {
        dialog_style::section(ui, palette.panel, egui::Margin::symmetric(18, 8), |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.spacing_mut().interact_size.y = 18.0;
            ui.spacing_mut().button_padding.y = 1.0;
            let target = crate::i18n::tr_args("Target: %{target}", &[("target", &target)]);
            dialog_style::text_line(ui, RichText::new(&target).color(palette.text), 20.0)
                .help_text(&target);
            ui.add_space(3.0);
            ui.add_enabled_ui(!busy, |ui| {
                for (strategy, label, description) in [
                    (
                        ResetStrategy::Mixed,
                        "Mixed · Reset the index",
                        "Keep working files. Replace staged changes with the target commit.",
                    ),
                    (
                        ResetStrategy::Soft,
                        "Soft · Keep the index and working tree",
                        "Staged changes are shown relative to the new HEAD.",
                    ),
                    (
                        ResetStrategy::Hard,
                        "Hard · Reset the index and working tree",
                        "Save tracked changes to a stash or discard them before resetting.",
                    ),
                    (
                        ResetStrategy::Keep,
                        "Keep · Preserve local changes",
                        "Abort if updating a file would overwrite local changes.",
                    ),
                    (
                        ResetStrategy::Merge,
                        "Merge · Preserve unstaged changes",
                        "Abort if a file that needs updating has conflicting unstaged changes.",
                    ),
                ] {
                    ui.radio_value(
                        &mut options.strategy,
                        strategy,
                        crate::i18n::tr_msg(label),
                    );
                    ui.horizontal(|ui| {
                        ui.add_space(20.0);
                        dialog_style::text_line(
                            ui,
                            RichText::new(crate::i18n::tr_msg(description))
                                .color(palette.muted),
                            17.0,
                        )
                        .help_text(crate::i18n::tr_msg(description));
                    });
                    if strategy == ResetStrategy::Hard {
                        ui.horizontal(|ui| {
                            ui.add_space(20.0);
                            let hard = options.strategy == ResetStrategy::Hard;
                            ui.add_enabled(
                                hard,
                                egui::Checkbox::new(
                                    &mut options.fix_line_endings,
                                    crate::i18n::tr_msg("Refresh line endings using .gitattributes"),
                                ),
                            );
                        });
                    }
                    ui.add_space(5.0);
                }
            });
            let notice = if dialog.running {
                crate::i18n::tr_msg("Resetting HEAD…")
            } else if prepared.is_none() && busy {
                crate::i18n::tr_msg("Checking the target and working tree…")
            } else if options.strategy == ResetStrategy::Hard {
                crate::i18n::tr_msg("Untracked or ignored files in the way may be overwritten or removed.")
            } else {
                String::new()
            };
            dialog_style::text_line(ui, RichText::new(&notice).color(palette.muted), 18.0)
                .help_text(&notice);
        });
        dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 10), |ui| {
            dialog_style::button_row(ui, |ui| {
                close = ui
                    .add_enabled(!busy, dialog_style::button("Cancel"))
                    .dialog_cancel();
                if !busy && prepared.is_none() && dialog.error.is_some() {
                    reload = ui.add(dialog_style::button("Reload Details")).clicked();
                } else {
                    submit = ui
                        .add_enabled(enabled, dialog_style::primary("Reset", palette))
                        .dialog_accept();
                }
            });
        });
    });
    if close {
        app.branches.ref_dialog = None;
    }
    if reload {
        app.reload_ref_dialog();
    }
    if submit {
        app.confirm_tag_reset(ResetMode::Clean);
    }
}

fn reset_target_label(source: &str) -> String {
    if crate::branches::is_commit_id(source) {
        source.get(..12).unwrap_or(source).to_owned()
    } else {
        source
            .strip_prefix("refs/tags/")
            .or_else(|| source.strip_prefix("refs/remotes/"))
            .or_else(|| source.strip_prefix("refs/heads/"))
            .unwrap_or(source)
            .to_owned()
    }
}

fn reset_heading(source: &str) -> &'static str {
    if source.starts_with("refs/tags/") {
        "Reset to Tag"
    } else if crate::branches::is_commit_id(source) {
        "Reset to Commit"
    } else {
        "Reset to Branch"
    }
}

fn reset_target_text(source: &str, prepared: Option<&crate::branches::ResetPreview>) -> String {
    let name = reset_target_label(source);
    match prepared {
        Some(preview) if crate::branches::is_commit_id(source) => preview.target.clone(),
        Some(preview) => format!(
            "{name} · {}",
            preview.target.get(..8).unwrap_or(&preview.target)
        ),
        None => name,
    }
}
