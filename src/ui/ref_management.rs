mod branch_action;
mod remote_editor;
mod tag_reset;
mod undo_last_commit;

use self::{
    branch_action::show_branch_action,
    remote_editor::{remote_editor, remote_form},
    tag_reset::{show_advanced_reset, show_tag_delete, show_tag_reset},
};
use super::controls::{
    dialog_style::{self, DialogResponse},
    icons::Icon,
    tooltips::TooltipResponse,
};
#[cfg(test)]
use crate::app::ref_management::BranchAction;
use crate::app::{ref_management::Kind, SannyGitApp};
#[cfg(test)]
use crate::branches::ResetStrategy;
use eframe::egui::{self, ComboBox, RichText};

pub fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let busy = app.busy();
    let current = app.workspace.view_readiness.is_current();
    let Some(dialog) = app.branches.ref_dialog.as_ref() else {
        return;
    };
    let palette = app.palette();
    let (id, title, description, icon, width) = match &dialog.kind {
        Kind::Branch { .. } => {
            show_branch_action(ctx, app);
            return;
        }
        Kind::Delete { .. } => ("ref.delete", "Delete Local Branch", "Delete a local branch. An unmerged branch is removed only after confirmation. The current branch and branches checked out in a worktree are protected.", Icon::Branch, 580.0),
        Kind::DeleteTag { .. } => {
            show_tag_delete(ctx, app);
            return;
        }
        Kind::Tag { .. } => ("ref.tag.push", "Push Selected Tag", "Push exactly one tag object to one reviewed push address. Other branches and tags are not sent. Existing remote tags are not replaced.", Icon::Tag, 580.0),
        Kind::AddTagRemote => ("ref.tag.add_remote", "Add a Remote?", "Configure a remote for this repository, then run Push again to send the tag.", Icon::Tag, 440.0),
        Kind::Reset { advanced: Some(_), choose_changes: false, .. } => {
            show_advanced_reset(ctx, app);
            return;
        }
        Kind::Reset { .. } => {
            show_tag_reset(ctx, app);
            return;
        }
        Kind::UndoLastCommit { .. } => {
            undo_last_commit::show(ctx, app);
            return;
        }
        Kind::Remotes(_) => ("remote.manager", "Manage Remotes", "Edit fetch and push URLs for this repository.", Icon::Repository, 620.0),
    };
    let Some(dialog) = app.branches.ref_dialog.as_mut() else {
        return;
    };
    if let Kind::Remotes(editor) = &mut dialog.kind {
        if let Some(form) = editor.form {
            match remote_form(ctx, editor, form, !busy, current, palette) {
                dialog_style::DialogOutcome::Submitted(remove) => app.change_remote(remove),
                dialog_style::DialogOutcome::Reload => app.reload_ref_dialog(),
                dialog_style::DialogOutcome::Open | dialog_style::DialogOutcome::Closed => {}
            }
            return;
        }
    }
    let mut cancel_job = false;
    let mut close = false;
    let mut reload = false;
    let mut submit = false;
    let mut add_remote = false;
    let needs_remote = matches!(dialog.kind, Kind::AddTagRemote);
    dialog_style::DialogScaffold::new(id, width)
        .header(title, description, icon)
        .show(ctx, palette, |ui| {
            if needs_remote {
                dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 10), |ui| {
                    dialog_style::button_row(ui, |ui| {
                        add_remote = ui
                            .add_enabled(
                                !busy && current,
                                dialog_style::primary("Add Remote", palette),
                            )
                            .dialog_accept();
                        let cancel = ui.add(dialog_style::button("Cancel")).dialog_cancel();
                        close = add_remote || cancel;
                    });
                });
                return;
            }
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 10), |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                if !matches!(dialog.kind, Kind::Remotes(_)) {
                    line(
                        ui,
                        crate::i18n::tr_args(
                            "Repository: %{path}",
                            &[("path", &format!("{:?}", dialog.root))],
                        ),
                        palette.muted,
                    );
                }
                match &mut dialog.kind {
                    Kind::Delete { source, prepared } => {
                        line(
                            ui,
                            crate::i18n::tr_args("Branch: %{branch}", &[("branch", source)]),
                            palette.text,
                        );
                        let loading = prepared.is_none()
                            && dialog.error.is_none()
                            && dialog.status == crate::app::ref_management::LOADING_STATUS;
                        let unavailable = if loading {
                            crate::i18n::tr_msg("Checking…")
                        } else {
                            crate::i18n::tr_msg("Not available")
                        };
                        line(
                            ui,
                            crate::i18n::tr_args(
                                "Branch object: %{object}",
                                &[(
                                    "object",
                                    prepared
                                        .as_ref()
                                        .map(|value| value.oid.as_str())
                                        .unwrap_or(&unavailable),
                                )],
                            ),
                            palette.muted,
                        );
                        line(
                            ui,
                            crate::i18n::tr_args(
                                "Current HEAD: %{head}",
                                &[(
                                    "head",
                                    prepared
                                        .as_ref()
                                        .map(|value| value.head.as_str())
                                        .unwrap_or(&unavailable),
                                )],
                            ),
                            palette.muted,
                        );
                        let confirm_label = crate::i18n::tr_msg(
                            if prepared.as_ref().is_some_and(|value| !value.merged) {
                                "Confirm deleting this unmerged local branch"
                            } else {
                                "Confirm deleting this merged local branch"
                            },
                        );
                        let confirm = ui.add_enabled(
                            !busy && prepared.is_some(),
                            egui::Checkbox::new(&mut dialog.confirmed, confirm_label),
                        );
                        if prepared.is_none() && !loading {
                            confirm.disabled_help_text(dialog.status.clone());
                        }
                    }
                    Kind::Tag {
                        source,
                        names,
                        remote,
                        prepared,
                    } => {
                        line(ui, source.clone(), palette.text);
                        line(
                            ui,
                            crate::i18n::tr_args(
                                "Tag object: %{object}",
                                &[(
                                    "object",
                                    prepared
                                        .as_ref()
                                        .map(|value| value.oid.as_str())
                                        .unwrap_or(&crate::i18n::tr_msg("Checking…")),
                                )],
                            ),
                            palette.muted,
                        );
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr_msg("Remote:"));
                            ui.add_enabled_ui(!busy && !names.is_empty(), |ui| {
                                ComboBox::from_id_salt("ref.tag.remote")
                                    .width(320.0)
                                    .truncate()
                                    .selected_text(remote.as_str())
                                    .show_ui(ui, |ui| {
                                        for name in names {
                                            if ui
                                                .selectable_value(
                                                    remote,
                                                    name.clone(),
                                                    name.as_str(),
                                                )
                                                .changed()
                                            {
                                                *prepared = None;
                                                dialog.confirmed = false;
                                                reload = true;
                                            }
                                        }
                                    });
                            });
                        });
                        line(
                            ui,
                            crate::i18n::tr_args(
                                "Push address: %{address}",
                                &[(
                                    "address",
                                    prepared
                                        .as_ref()
                                        .map(|value| value.endpoint_display.as_str())
                                        .unwrap_or(&crate::i18n::tr_msg("Not yet verified")),
                                )],
                            ),
                            palette.muted,
                        );
                        ui.add_enabled(
                            !busy && prepared.is_some(),
                            egui::Checkbox::new(
                                &mut dialog.confirmed,
                                crate::i18n::tr_msg(
                                    "Confirm pushing only this tag to the displayed address",
                                ),
                            ),
                        );
                    }
                    Kind::Remotes(editor) => {
                        remote_editor(ui, editor, busy, current, palette);
                    }
                    Kind::AddTagRemote
                    | Kind::Reset { .. }
                    | Kind::UndoLastCommit { .. }
                    | Kind::DeleteTag { .. }
                    | Kind::Branch { .. } => {}
                }
                if !matches!(dialog.kind, Kind::Remotes(_)) {
                    let message = if dialog.running {
                        app.workspace.status.as_str()
                    } else {
                        dialog.status.as_str()
                    };
                    line(ui, message.into(), palette.muted);
                }
            });
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 10), |ui| {
                dialog_style::button_row(ui, |ui| {
                    let ready = match &dialog.kind {
                        Kind::Delete { prepared, .. } => prepared.is_some(),
                        Kind::Tag { prepared, .. } => prepared.is_some(),
                        Kind::AddTagRemote
                        | Kind::Reset { .. }
                        | Kind::UndoLastCommit { .. }
                        | Kind::Remotes(_)
                        | Kind::DeleteTag { .. }
                        | Kind::Branch { .. } => false,
                    };
                    if !matches!(dialog.kind, Kind::Remotes(_))
                        && ui
                            .add_enabled(
                                !busy && current && ready && dialog.confirmed,
                                dialog_style::primary(
                                    if matches!(dialog.kind, Kind::Delete { .. }) {
                                        "Delete Branch"
                                    } else {
                                        "Push Tag"
                                    },
                                    palette,
                                ),
                            )
                            .dialog_accept()
                    {
                        submit = true;
                    }
                    if ui
                        .add_enabled(
                            !dialog.running || matches!(dialog.kind, Kind::Tag { .. }),
                            dialog_style::button(if matches!(dialog.kind, Kind::Remotes(_)) {
                                "Close"
                            } else {
                                "Cancel"
                            }),
                        )
                        .dialog_cancel()
                    {
                        if dialog.running && matches!(dialog.kind, Kind::Tag { .. }) {
                            cancel_job = true;
                        } else {
                            close = true;
                        }
                    }
                    if ui
                        .add_enabled(!busy, dialog_style::button("Reload details"))
                        .clicked()
                    {
                        reload = true;
                    }
                });
            });
        });
    if close {
        app.branches.ref_dialog = None;
    }
    if cancel_job {
        app.cancel_repository_job();
    }
    if add_remote {
        app.open_remote_manager();
    }
    if reload {
        app.reload_ref_dialog();
    }
    if submit {
        app.run_ref_action();
    }
}

fn line(ui: &mut egui::Ui, text: String, color: egui::Color32) {
    dialog_style::text_line(ui, RichText::new(&text).color(color), 26.0).help_text(text);
}

#[cfg(test)]
mod tests;
