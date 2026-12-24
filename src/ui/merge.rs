mod graph;

use self::graph::{branches, graph};
use super::controls::{
    dialog_style::{self, DialogResponse},
    icons::Icon,
    tooltips::TooltipResponse,
};
use crate::{
    app::{
        merge::{Dialog, Operation},
        SannyGitApp,
    },
    merge::Mode,
    theme::Palette,
};
use eframe::egui::{self, Button, RichText};

const COMMIT_ROW_HEIGHT: f32 = 22.0;
const GRAPH_LANE_WIDTH: f32 = 14.0;
const DIALOG_DEFAULT_SIZE: egui::Vec2 = egui::vec2(780.0, 544.0);
const MERGE_DIALOG_MIN_SIZE: egui::Vec2 = egui::vec2(720.0, 340.0);
const REBASE_DIALOG_MIN_SIZE: egui::Vec2 = egui::vec2(480.0, 340.0);
/// Footer bar: vertical margin 10 + 10 and a 28px action row.
const FOOTER_HEIGHT: f32 = 48.0;
const SECTION_ITEM_SPACING: f32 = 6.0;
const STATUS_LINE_HEIGHT: f32 = 20.0;
const GRAPH_MIN_HEIGHT: f32 = 120.0;

pub fn show_abort(ctx: &egui::Context, app: &mut SannyGitApp) {
    if app.dialogs.abort_merge_dialog.is_none() {
        return;
    }
    let palette = app.palette();
    let mut cancel = false;
    let mut abort = false;
    dialog_style::DialogScaffold::new("merge.abort", 440.0).header("Abort merge?", "Git will attempt to restore the working tree and index to their state before the merge. Conflict resolutions and changes made during the merge may be lost.", Icon::Warning).show(ctx, palette, |ui| {
        dialog_style::footer(ui, palette, |ui| {
            cancel = ui.add(dialog_style::button("Cancel")).dialog_cancel();
            abort = ui
                .add_enabled(app.abort_merge_allowed(), dialog_style::button("Abort Merge"))
                .clicked();
        });
    });
    if cancel {
        app.dialogs.abort_merge_dialog = None;
    } else if abort {
        app.confirm_abort_merge();
    }
}

pub fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let busy = app.busy();
    let Some(dialog) = app.dialogs.merge_dialog.as_mut() else {
        return;
    };
    if let Some(tag) = &dialog.tag {
        let name = tag
            .strip_prefix("refs/tags/")
            .or_else(|| tag.strip_prefix("refs/heads/"))
            .unwrap_or(tag)
            .to_owned();
        if dialog.operation == Operation::Rebase {
            let (close, rebase) = rebase_confirmation(ctx, dialog, &name, busy, palette);
            if close {
                app.dialogs.merge_dialog = None;
            }
            if rebase {
                app.submit_rebase();
            }
            return;
        }
        let (close, mode) = tag_confirmation(ctx, dialog, &name, busy, palette);
        if close {
            app.dialogs.merge_dialog = None;
        }
        if let Some(mode) = mode {
            app.submit_merge(mode);
        }
        return;
    }
    let mut close = false;
    let mut submit = None;
    let mut rebase = false;
    let operation = dialog.operation;
    let (title, description, icon, min_size) = match operation {
        Operation::Merge => (
            "Merge",
            "Select the branch or commit to merge and how it should be merged into the Working Tree.",
            Icon::Merge,
            MERGE_DIALOG_MIN_SIZE,
        ),
        Operation::Rebase => (
            "Rebase HEAD to",
            "Select the commit to which the HEAD commits should be rebased.",
            Icon::Rebase,
            REBASE_DIALOG_MIN_SIZE,
        ),
    };
    dialog_style::DialogScaffold::new(operation.id(), DIALOG_DEFAULT_SIZE.x)
        .resizable(DIALOG_DEFAULT_SIZE, min_size)
        .header(title, description, icon)
        .show(ctx, palette, |ui| {
            let body_height = (ui.available_height() - FOOTER_HEIGHT).max(GRAPH_MIN_HEIGHT);
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), body_height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_min_height(body_height);
                    dialog_style::section(
                        ui,
                        palette.header,
                        egui::Margin::symmetric(12, 10),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = SECTION_ITEM_SPACING;
                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    [
                                        (ui.available_width() - 94.0).max(80.0),
                                        crate::theme::CONTROL_HEIGHT,
                                    ],
                                    super::controls::singleline(&mut dialog.filter)
                                        .hint_text(crate::i18n::tr_msg("Filter loaded commits…")),
                                );
                                let branches_button =
                                    Button::new(crate::i18n::tr_msg("Branches…"))
                                        .wrap_mode(egui::TextWrapMode::Extend)
                                        .min_size(egui::vec2(86.0, crate::theme::CONTROL_HEIGHT));
                                if ui
                                    .add_enabled(
                                        dialog.snapshot.is_some() && !busy,
                                        branches_button,
                                    )
                                    .clicked()
                                {
                                    dialog.branches_open = true;
                                }
                            });
                            let graph_height = (ui.available_height()
                                - STATUS_LINE_HEIGHT
                                - SECTION_ITEM_SPACING)
                                .max(GRAPH_MIN_HEIGHT);
                            graph(
                                ui,
                                dialog,
                                palette,
                                &app.settings.preferences,
                                busy,
                                graph_height,
                            );
                            let status = match &dialog.snapshot {
                                None if busy => crate::i18n::tr_msg("Loading commits…"),
                                None => crate::i18n::tr_msg(
                                    "Close and reopen the dialog to retry loading commits.",
                                ),
                                Some(_) if busy => crate::i18n::tr_msg(
                                    if operation == Operation::Rebase {
                                        "Rebasing…"
                                    } else {
                                        "Merging…"
                                    },
                                ),
                                Some(snapshot) => {
                                    let limit = if snapshot.history.truncated {
                                        crate::i18n::tr_msg(" (10,000 limit)")
                                    } else {
                                        String::new()
                                    };
                                    let select = crate::i18n::tr_msg("select a commit");
                                    let target = dialog
                                        .selected
                                        .as_deref()
                                        .map(|hash| hash.get(..8).unwrap_or(hash))
                                        .unwrap_or(&select);
                                    crate::i18n::tr_args(
                                        "%{count} commits loaded%{limit} · Target: %{target}",
                                        &[
                                            ("count", &snapshot.history.commits.len().to_string()),
                                            ("limit", &limit),
                                            ("target", target),
                                        ],
                                    )
                                }
                            };
                            dialog_style::text_line(
                                ui,
                                RichText::new(status).color(palette.muted),
                                STATUS_LINE_HEIGHT,
                            );
                        },
                    );
                },
            );
            dialog_style::footer(ui, palette, |ui| {
                close = ui
                    .add_enabled(!busy && !dialog.branches_open, dialog_style::button("Cancel"))
                    .dialog_cancel();
                let enabled = !busy
                    && !dialog.branches_open
                    && dialog.snapshot.as_ref().is_some_and(|snapshot| {
                        dialog
                            .selected
                            .as_ref()
                            .is_some_and(|hash| hash != &snapshot.head)
                    });
                if operation == Operation::Rebase {
                    rebase = ui
                        .add_enabled(enabled, dialog_style::primary("Rebase HEAD to", palette))
                        .help_text(crate::i18n::tr_msg("Replay HEAD commits onto the selected commit. Rewrites commit history; commit or stash local changes first."))
                        .clicked();
                } else {
                    if ui
                        .add_enabled(
                            enabled,
                            dialog_style::primary("Merge to Working Tree", palette),
                        )
                        .help_text(crate::i18n::tr_msg("Start the merge and leave it open. Review changes and resolve conflicts before creating the merge commit."))
                        .clicked()
                    {
                        submit = Some(Mode::WorkingTree);
                    }
                    if ui
                        .add_enabled(enabled, dialog_style::button("Create Merge-Commit"))
                        .help_text(crate::i18n::tr_msg("Merge the selected commit and create a merge commit, even when a fast-forward is possible. Uses your Git identity, hooks and signing configuration."))
                        .clicked()
                    {
                        submit = Some(Mode::Commit);
                    }
                    if ui
                        .add_enabled(enabled, dialog_style::button("Fast-Forward"))
                        .help_text(crate::i18n::tr_msg("Move the current branch to the selected commit when it is a descendant of HEAD."))
                        .clicked()
                    {
                        submit = Some(Mode::FastForward);
                    }
                    if ui
                        .add_enabled(enabled, dialog_style::button("Squash Merge"))
                        .help_text(crate::i18n::tr_msg("Squash the selected commit into staged changes. Review and commit when ready."))
                        .clicked()
                    {
                        submit = Some(Mode::Squash);
                    }
                }
            });
        });
    if dialog.branches_open {
        branches(ctx, dialog, palette);
    }
    if close {
        app.dialogs.merge_dialog = None;
    }
    if let Some(mode) = submit {
        app.submit_merge(mode);
    }
    if rebase {
        app.submit_rebase();
    }
}

fn tag_confirmation(
    ctx: &egui::Context,
    dialog: &Dialog,
    name: &str,
    busy: bool,
    palette: Palette,
) -> (bool, Option<Mode>) {
    let commit = dialog
        .tag
        .as_deref()
        .is_some_and(crate::branches::is_commit_id);
    let branch = !commit
        && dialog
            .tag
            .as_ref()
            .is_some_and(|reference| reference.starts_with("refs/heads/"));
    let fast_forward_only = dialog.fast_forward_only;
    let target = dialog
        .snapshot
        .as_ref()
        .and_then(|snapshot| snapshot.tag.as_ref());
    let enabled = !busy && target.is_some_and(|tag| !tag.already_merged);
    let fast_forward = enabled && target.is_some_and(|tag| tag.fast_forward);
    let mut close = false;
    let mut mode = None;
    dialog_style::DialogScaffold::new("merge.tag", 575.0).header(if fast_forward_only {
                "Fast-Forward Merge"
            } else if commit {
                "Merge Commit"
            } else {
                "Merge Tag"
            }, if branch {
                "Move the current branch to the selected branch’s commit without creating a merge commit."
            } else if fast_forward_only {
                "Move the current branch to the tagged commit without creating a merge commit."
            } else if commit {
                "Choose how to merge the selected commit into the current branch."
            } else {
                "Choose how to merge the selected tag into the current branch."
            }, Icon::Merge).show(ctx, palette, |ui| {
        dialog_style::section(ui, palette.header, egui::Margin::symmetric(14, 12), |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let tag_name = if commit {
                crate::i18n::tr_args("Commit: %{name}", &[("name", name)])
            } else if branch {
                crate::i18n::tr_args("Branch: %{name}", &[("name", name)])
            } else {
                crate::i18n::tr_args("Tag: %{name}", &[("name", name)])
            };
            dialog_style::text_line(ui, &tag_name, 20.0).help_text(&tag_name);
            let status = match target {
                Some(_) if busy => crate::i18n::tr_msg("Merging…"),
                Some(tag) if tag.already_merged => crate::i18n::tr_msg("The current branch already contains the selected commit."),
                Some(tag) if tag.fast_forward => crate::i18n::tr_msg("Fast-forward can move the current branch to the selected commit."),
                Some(_) => crate::i18n::tr_msg("Fast-forward is unavailable for the selected commit."),
                None if busy => crate::i18n::tr_msg("Checking merge options…"),
                None => crate::i18n::tr_msg("Close and reopen Merge to retry."),
            };
            dialog_style::text_line(ui, RichText::new(status).color(palette.muted), 20.0);
        });
        dialog_style::footer(ui, palette, |ui| {
            close = ui.add_enabled(!busy, dialog_style::button("Cancel")).dialog_cancel();
            if !fast_forward_only && ui.add_enabled(enabled, dialog_style::button("Merge to Working Tree"))
                .help_text(crate::i18n::tr_msg("Start the merge and leave it open for review and conflict resolution."))
                .clicked() {
                mode = Some(Mode::WorkingTree);
            }
            if !fast_forward_only && ui.add_enabled(enabled, dialog_style::button("Create Merge-Commit"))
                .help_text(crate::i18n::tr_msg("Create a merge commit even when fast-forward is possible."))
                .clicked() {
                mode = Some(Mode::Commit);
            }
            let forward = ui.add_enabled(fast_forward, dialog_style::primary("Fast-Forward", palette))
                .help_text(crate::i18n::tr_msg("Move the current branch to the selected commit without creating a merge commit."));
            let confirmed = if fast_forward_only {
                forward.dialog_accept()
            } else {
                forward.clicked()
            };
            if confirmed {
                mode = Some(Mode::FastForward);
            }
        });
    });
    (close, mode)
}

fn rebase_confirmation(
    ctx: &egui::Context,
    dialog: &Dialog,
    name: &str,
    busy: bool,
    palette: Palette,
) -> (bool, bool) {
    let target = dialog.snapshot.as_ref().and_then(|snapshot| {
        snapshot
            .tag
            .as_ref()
            .map(|tag| (tag, snapshot.head.as_str()))
    });
    let same_commit = target.is_some_and(|(tag, head)| tag.commit == head);
    let enabled = !busy && target.is_some() && !same_commit;
    let mut close = false;
    let mut rebase = false;
    dialog_style::DialogScaffold::new("rebase.commit", 575.0).header("Rebase HEAD to", "Replay commits that are on the current branch and not in the selected commit. This rewrites those commits.", Icon::Rebase).show(ctx, palette, |ui| {
        dialog_style::section(ui, palette.header, egui::Margin::symmetric(14, 12), |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let commit_name = crate::i18n::tr_args("Commit: %{name}", &[("name", name)]);
            dialog_style::text_line(ui, &commit_name, 20.0).help_text(&commit_name);
            let status = match target {
                Some(_) if busy => crate::i18n::tr_msg("Rebasing…"),
                Some(_) if same_commit => crate::i18n::tr_msg("HEAD is already at the selected commit."),
                Some((tag, _)) if tag.already_merged => {
                    crate::i18n::tr_msg("Rebase will replay the current branch onto an earlier commit.")
                }
                Some(_) => crate::i18n::tr_msg("Rebase will replay the current branch onto the selected commit."),
                None if busy => crate::i18n::tr_msg("Checking the selected commit…"),
                None => crate::i18n::tr_msg("Close and reopen Rebase to retry."),
            };
            dialog_style::text_line(ui, RichText::new(status).color(palette.muted), 20.0);
        });
        dialog_style::footer(ui, palette, |ui| {
            close = ui
                .add_enabled(!busy, dialog_style::button("Cancel"))
                .dialog_cancel();
            if ui
                .add_enabled(enabled, dialog_style::primary("Rebase HEAD to", palette))
                .help_text(crate::i18n::tr_msg("Commit or stash local changes first. The branch picker stays available from the toolbar."))
                .dialog_accept()
            {
                rebase = true;
            }
        });
    });
    (close, rebase)
}

#[cfg(test)]
mod tests;
