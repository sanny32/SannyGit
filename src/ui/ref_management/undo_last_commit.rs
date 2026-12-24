use eframe::egui;

use super::{dialog_style, line, DialogResponse, Icon, Kind, SannyGitApp, TooltipResponse};
use crate::{
    app::ref_management::LOADING_STATUS,
    branches::UndoRetention,
    i18n::{tr_args, tr_key, tr_msg},
};

pub(super) fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let Some(dialog) = &app.branches.ref_dialog else {
        return;
    };
    let Kind::UndoLastCommit { prepared } = &dialog.kind else {
        return;
    };
    let palette = app.palette();
    let enabled = app.can_undo_last_commit() && prepared.is_some();
    let has_staged_changes = prepared
        .as_ref()
        .is_some_and(|value| value.has_staged_changes);
    let placeholder = tr_msg(if dialog.status == LOADING_STATUS {
        "Checking…"
    } else {
        "Not available"
    });
    let mut close = false;
    let mut reload = false;
    let mut retention = None;
    dialog_style::DialogScaffold::new("ref.undo_last_commit", 580.0)
        .header(
            &tr_key("local.undo_last_commit"),
            "Move the current branch to the parent commit and keep the changes.",
            Icon::Warning,
        )
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.panel, egui::Margin::symmetric(18, 10), |ui| {
                for (key, argument, value) in [
                    (
                        "Branch: %{branch}",
                        "branch",
                        prepared.as_ref().map(|value| &value.branch),
                    ),
                    (
                        "Current HEAD: %{head}",
                        "head",
                        prepared.as_ref().map(|value| &value.head),
                    ),
                    (
                        "Target: %{target}",
                        "target",
                        prepared.as_ref().map(|value| &value.target),
                    ),
                ] {
                    line(
                        ui,
                        tr_args(key, &[(argument, value.unwrap_or(&placeholder))]),
                        palette.text,
                    );
                }
            });
            dialog_style::footer_with_left(
                ui,
                palette,
                |ui| {
                    reload = ui
                        .add_enabled(!app.busy(), dialog_style::button("Reload Details"))
                        .clicked();
                },
                |ui| {
                    close = ui.add(dialog_style::button("Cancel")).dialog_cancel();
                    let unstaged = ui.add_enabled(
                        enabled && !has_staged_changes,
                        dialog_style::button("Keep Unstaged"),
                    );
                    if has_staged_changes {
                        unstaged.clone().disabled_help_text(tr_msg(
                            "The index contains staged changes. Choose Keep Staged to preserve them.",
                        ));
                    }
                    if unstaged.clicked() {
                        retention = Some(UndoRetention::Unstaged);
                    }
                    if ui
                        .add_enabled(enabled, dialog_style::primary("Keep Staged", palette))
                        .clicked()
                    {
                        retention = Some(UndoRetention::Staged);
                    }
                },
            );
        });
    if close {
        app.branches.ref_dialog = None;
    } else if reload {
        app.reload_ref_dialog();
    } else if let Some(retention) = retention {
        app.confirm_undo_last_commit(retention);
    }
}
