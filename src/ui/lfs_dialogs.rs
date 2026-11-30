#[cfg(test)]
use crate::app::LfsTrackMode;
mod track;

use self::track::track_dialog;
use eframe::egui::{self, RichText, ScrollArea};

use super::controls::dialog_style::{self as style, DialogResponse};
use super::controls::tooltips::TooltipResponse;
use crate::{
    app::{LfsDialogKind, RepositoryJob as Job, SannyGitApp},
    lfs::{InstallOptions, PruneOptions},
};

pub fn show(ctx: &egui::Context, app: &mut SannyGitApp, kind: LfsDialogKind) {
    match kind {
        LfsDialogKind::Install => install_dialog(ctx, app),
        LfsDialogKind::Track => track_dialog(ctx, app),
        LfsDialogKind::Prune => prune_dialog(ctx, app),
    }
}

fn install_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let busy = app.busy();
    let loaded = app.manager.lfs_loaded;
    let installed = app
        .manager
        .lfs_overview
        .as_ref()
        .is_some_and(|overview| overview.installed);
    let configured = app
        .manager
        .lfs_overview
        .as_ref()
        .is_some_and(|overview| overview.repo_configured);
    let version = app
        .manager
        .lfs_overview
        .as_ref()
        .and_then(|overview| overview.version.clone());

    let mut close = false;
    let mut submit = false;
    let response = style::modal(ctx, palette, "local.lfs.install").show(ctx, |ui| {
        ui.set_width(480.0_f32.min(ctx.content_rect().width() - 48.0));
        style::setup(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        style::header(
            ui,
            palette,
            "Install Git LFS",
            "Configure Git LFS filters and hooks locally for this repository.",
        );
        style::section(ui, palette.header, egui::Margin::same(16), |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.add_enabled_ui(!busy, |ui| {
                let (summary_text, summary_color) = if !loaded {
                    (
                        crate::i18n::tr_msg("Loading Git LFS status…"),
                        palette.muted,
                    )
                } else if installed {
                    let filter_state = if configured {
                        crate::i18n::tr_msg("Filters configured")
                    } else {
                        crate::i18n::tr_msg("Filters not configured")
                    };
                    let label = match &version {
                        Some(ver) => format!("{ver} — {filter_state}"),
                        None => format!(
                            "{} — {filter_state}",
                            crate::i18n::tr_msg("Git LFS installed")
                        ),
                    };
                    (label, palette.text)
                } else {
                    (
                        crate::i18n::tr_msg("Git LFS is not installed or not available in PATH."),
                        palette.warning,
                    )
                };

                style::text_line(ui, RichText::new(&summary_text).color(summary_color), 22.0)
                    .on_hover_text(&summary_text);

                ui.checkbox(
                    &mut app.manager.lfs_install_force,
                    crate::i18n::tr_msg("Force overwrite existing hooks (--force)"),
                )
                .help_text(crate::i18n::tr_msg(
                    "Replace existing Git hooks with Git LFS hooks if they already exist",
                ));
                ui.checkbox(
                    &mut app.manager.lfs_install_skip_smudge,
                    crate::i18n::tr_msg("Skip smudge filter (--skip-smudge)"),
                )
                .help_text(crate::i18n::tr_msg(
                    "Leave LFS files as pointers on checkout until explicitly pulled",
                ));
            });
        });
        style::section(ui, palette.header, egui::Margin::symmetric(16, 10), |ui| {
            style::button_row(ui, |ui| {
                let can_install = !busy && loaded && installed;
                submit = ui
                    .add_enabled(can_install, style::primary("Install", palette))
                    .help_text(crate::i18n::tr_msg(
                        "Configure Git LFS filters and hooks locally for this repository (git lfs install --local)",
                    ))
                    .disabled_help_text(if !loaded {
                        crate::i18n::tr_msg("Loading Git LFS status…")
                    } else {
                        crate::i18n::tr_msg(
                            "Install Git LFS on this system to configure repository filters",
                        )
                    })
                    .dialog_accept();
                close = ui
                    .add_enabled(!busy, style::button("Cancel"))
                    .dialog_cancel();
                if busy {
                    ui.spinner();
                }
            });
        });
    });

    if !busy && (close || response.should_close()) {
        app.manager.dialog = None;
    } else if submit {
        app.run_repository_job(Job::InstallLfs(InstallOptions {
            force: app.manager.lfs_install_force,
            skip_smudge: app.manager.lfs_install_skip_smudge,
        }));
    }
}

fn prune_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let busy = app.busy();
    let loaded = app.manager.lfs_prune_loaded;
    let mut close = false;
    let mut job = None;

    let response = style::modal(ctx, palette, "local.lfs.prune").show(ctx, |ui| {
        ui.set_width(500.0_f32.min(ctx.content_rect().width() - 48.0));
        style::setup(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        style::header(
            ui,
            palette,
            "Prune Git LFS",
            "Delete old and unreferenced Git LFS objects from local storage.",
        );
        style::section(ui, palette.header, egui::Margin::same(16), |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.add_enabled_ui(!busy, |ui| {
                egui::Frame::new()
                    .fill(palette.panel)
                    .stroke((1.0, palette.border))
                    .inner_margin(8)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ScrollArea::vertical()
                            .id_salt("local.lfs.prune.preview")
                            .auto_shrink([false, false])
                            .max_height(104.0)
                            .show(ui, |ui| {
                                ui.set_min_height(96.0);
                                if !loaded {
                                    ui.label(
                                        RichText::new(crate::i18n::tr_msg(
                                            "Calculating prunable Git LFS objects…",
                                        ))
                                        .color(palette.muted),
                                    );
                                } else {
                                    let preview = app
                                        .manager
                                        .lfs_prune_preview
                                        .as_deref()
                                        .unwrap_or_default();
                                    if preview.is_empty() {
                                        ui.label(
                                            RichText::new(crate::i18n::tr_msg(
                                                "No old Git LFS objects to prune.",
                                            ))
                                            .color(palette.muted),
                                        );
                                    } else {
                                        ui.add(egui::Label::new(preview).wrap().selectable(true));
                                    }
                                }
                            });
                    });

                let recent_changed = ui
                    .checkbox(
                        &mut app.manager.lfs_prune_recent,
                        crate::i18n::tr_msg("Also prune recent objects (--recent)"),
                    )
                    .help_text(crate::i18n::tr_msg(
                        "Prune recent local LFS objects instead of keeping the recent retention window",
                    ))
                    .changed();
                if recent_changed {
                    app.manager.lfs_prune_loaded = false;
                    app.manager.lfs_prune_preview = None;
                    job = Some(Job::PreviewLfsPrune {
                        recent: app.manager.lfs_prune_recent,
                    });
                }

                ui.checkbox(
                    &mut app.manager.lfs_prune_verify_remote,
                    crate::i18n::tr_msg(
                        "Verify objects exist on remote before deleting (--verify-remote)",
                    ),
                )
                .help_text(crate::i18n::tr_msg(
                    "Contact the remote LFS server to verify every object before removing its local copy",
                ));
            });
        });
        style::section(ui, palette.header, egui::Margin::symmetric(16, 10), |ui| {
            style::button_row(ui, |ui| {
                let can_prune = !busy && loaded;
                if ui
                    .add_enabled(can_prune, style::primary("Prune", palette))
                    .help_text(crate::i18n::tr_msg(
                        "Run git lfs prune to remove old local LFS objects",
                    ))
                    .disabled_help_text(crate::i18n::tr_msg(
                        "Calculating prunable Git LFS objects…",
                    ))
                    .dialog_accept()
                {
                    job = Some(Job::PruneLfs(PruneOptions {
                        recent: app.manager.lfs_prune_recent,
                        verify_remote: app.manager.lfs_prune_verify_remote,
                    }));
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

    if !busy && (close || response.should_close()) {
        app.manager.dialog = None;
    } else if let Some(job) = job {
        app.run_repository_job(job);
    }
}

#[cfg(test)]
mod tests;
