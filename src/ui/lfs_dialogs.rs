use eframe::egui::{self, Button, RichText, ScrollArea};

use super::controls::dialog_style::{self as style, DialogResponse};
use super::controls::tooltips::TooltipResponse;
use crate::{
    app::{LfsDialogKind, LfsTrackMode, RepositoryJob as Job, SannyGitApp},
    lfs::{InstallOptions, PruneOptions, TrackOptions},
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

fn track_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let busy = app.busy();
    let loaded = app.manager.lfs_loaded;
    let installed = app
        .manager
        .lfs_overview
        .as_ref()
        .is_some_and(|overview| overview.installed);

    let mut close = false;
    let mut job = None;

    let response = style::modal(ctx, palette, "local.lfs.track").show(ctx, |ui| {
        ui.set_width(520.0_f32.min(ctx.content_rect().width() - 48.0));
        style::setup(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        style::header(
            ui,
            palette,
            "Track with Git LFS",
            "Add matching files to .gitattributes so Git LFS manages them.",
        );
        style::section(ui, palette.header, egui::Margin::same(16), |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.add_enabled_ui(!busy, |ui| {
                let (status_text, status_color) = if !loaded {
                    (
                        crate::i18n::tr_msg("Loading Git LFS status…"),
                        palette.muted,
                    )
                } else if !installed {
                    (
                        crate::i18n::tr_msg("Git LFS is not installed or not available in PATH."),
                        palette.warning,
                    )
                } else {
                    (
                        crate::i18n::tr_msg(
                            "Select a file pattern to add to .gitattributes using git lfs track.",
                        ),
                        palette.muted,
                    )
                };
                style::text_line(ui, RichText::new(&status_text).color(status_color), 22.0)
                    .on_hover_text(&status_text);

                let has_selection = !app.manager.lfs_track_paths.is_empty();
                let extension = app.manager.lfs_track_extension.clone();
                if has_selection {
                    if let Some(ext) = &extension {
                        let ext_label = crate::i18n::tr_args(
                            "All '%{pattern}' files",
                            &[("pattern", ext.as_str())],
                        );
                        ui.radio_value(
                            &mut app.manager.lfs_track_mode,
                            LfsTrackMode::Extension,
                            ext_label,
                        );
                    }
                    let files_label = if app.manager.lfs_track_paths.len() == 1 {
                        crate::i18n::tr_args(
                            "Only '%{path}'",
                            &[("path", app.manager.lfs_track_paths[0].as_str())],
                        )
                    } else {
                        crate::i18n::tr_args(
                            "Selected files (%{count})",
                            &[("count", &app.manager.lfs_track_paths.len().to_string())],
                        )
                    };
                    ui.radio_value(
                        &mut app.manager.lfs_track_mode,
                        LfsTrackMode::SelectedPaths,
                        files_label,
                    );
                    ui.horizontal(|ui| {
                        ui.radio_value(
                            &mut app.manager.lfs_track_mode,
                            LfsTrackMode::Custom,
                            crate::i18n::tr_msg("Custom pattern:"),
                        );
                        let field_width = ui.available_width().max(160.0);
                        let edit = ui.add(
                            super::controls::singleline(&mut app.manager.lfs_pattern_input)
                                .desired_width(field_width)
                                .hint_text("*.psd"),
                        );
                        if edit.changed() || edit.gained_focus() {
                            app.manager.lfs_track_mode = LfsTrackMode::Custom;
                        }
                    });
                } else {
                    app.manager.lfs_track_mode = LfsTrackMode::Custom;
                    let label_width = 72.0;
                    let field_width = (ui.available_width() - label_width - 8.0).max(160.0);
                    egui::Grid::new("local.lfs.track.fields")
                        .num_columns(2)
                        .min_col_width(label_width)
                        .spacing([8.0, 6.0])
                        .show(ui, |ui| {
                            ui.add(egui::Label::new(crate::i18n::tr_msg("Pattern:")).extend());
                            ui.add(
                                super::controls::singleline(&mut app.manager.lfs_pattern_input)
                                    .desired_width(field_width)
                                    .hint_text("*.psd"),
                            );
                            ui.end_row();
                        });
                }

                ui.checkbox(
                    &mut app.manager.lfs_track_lockable,
                    crate::i18n::tr_msg("Lockable (mark matching files read-only until locked)"),
                )
                .help_text(crate::i18n::tr_msg(
                    "Pass --lockable so Git LFS marks matching files read-only until you lock them",
                ));

                ui.separator();
                egui::Sides::new().show(
                    ui,
                    |ui| {
                        ui.label(
                            RichText::new(crate::i18n::tr_msg("Tracked patterns"))
                                .family(crate::theme::semibold_family()),
                        );
                    },
                    |ui| {
                        let can_untrack =
                            loaded && installed && app.manager.selected_lfs_pattern.is_some();
                        if ui
                            .add_enabled(
                                can_untrack,
                                Button::new(crate::i18n::tr_msg("Untrack Selected")),
                            )
                            .help_text(crate::i18n::tr_msg(
                                "Remove the selected Git LFS pattern from .gitattributes",
                            ))
                            .disabled_help_text(if !installed {
                                crate::i18n::tr_msg(
                                    "Install Git LFS on this system to edit tracked patterns",
                                )
                            } else {
                                crate::i18n::tr_msg("Select a tracked pattern first")
                            })
                            .clicked()
                        {
                            if let Some(pattern) = app.manager.selected_lfs_pattern.clone() {
                                job = Some(Job::UntrackLfsPattern(pattern));
                            }
                        }
                    },
                );

                egui::Frame::new()
                    .fill(palette.panel)
                    .stroke((1.0, palette.border))
                    .inner_margin(6)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ScrollArea::vertical()
                            .id_salt("local.lfs.track.patterns")
                            .auto_shrink([false, false])
                            .max_height(92.0)
                            .show(ui, |ui| {
                                ui.set_min_height(88.0);
                                if !loaded {
                                    ui.label(
                                        RichText::new(crate::i18n::tr_msg(
                                            "Loading Git LFS status…",
                                        ))
                                        .color(palette.muted),
                                    );
                                } else if let Some(overview) = &app.manager.lfs_overview {
                                    if overview.tracked_patterns.is_empty() {
                                        ui.label(
                                            RichText::new(crate::i18n::tr_msg(
                                                "No Git LFS tracking patterns configured.",
                                            ))
                                            .color(palette.muted),
                                        );
                                    } else {
                                        for rule in &overview.tracked_patterns {
                                            let selected =
                                                app.manager.selected_lfs_pattern.as_deref()
                                                    == Some(rule.pattern.as_str());
                                            let lockable = if rule.lockable {
                                                format!(" [{}]", crate::i18n::tr_msg("lockable"))
                                            } else {
                                                String::new()
                                            };
                                            let label = format!(
                                                "{}  ({}){lockable}",
                                                rule.pattern, rule.source
                                            );
                                            if ui.selectable_label(selected, label).clicked() {
                                                app.manager.selected_lfs_pattern =
                                                    Some(rule.pattern.clone());
                                            }
                                        }
                                    }
                                }
                            });
                    });
            });
        });
        style::section(ui, palette.header, egui::Margin::symmetric(16, 10), |ui| {
            style::button_row(ui, |ui| {
                let patterns = resolved_track_patterns(app);
                let can_track = !busy && loaded && installed && !patterns.is_empty();
                if ui
                    .add_enabled(can_track, style::primary("Track", palette))
                    .help_text(crate::i18n::tr_msg(
                        "Add the pattern to .gitattributes using git lfs track",
                    ))
                    .disabled_help_text(if !loaded {
                        crate::i18n::tr_msg("Loading Git LFS status…")
                    } else if !installed {
                        crate::i18n::tr_msg("Install Git LFS on this system to track patterns")
                    } else {
                        crate::i18n::tr_msg("Enter a file path or pattern to track with Git LFS.")
                    })
                    .dialog_accept()
                {
                    job = Some(Job::TrackLfs {
                        patterns,
                        options: TrackOptions {
                            lockable: app.manager.lfs_track_lockable,
                        },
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

    if !busy && (close || response.should_close()) {
        app.manager.dialog = None;
    } else if let Some(job) = job {
        app.run_repository_job(job);
    }
}

fn resolved_track_patterns(app: &SannyGitApp) -> Vec<String> {
    match app.manager.lfs_track_mode {
        LfsTrackMode::Extension => app.manager.lfs_track_extension.iter().cloned().collect(),
        LfsTrackMode::SelectedPaths => app.manager.lfs_track_paths.clone(),
        LfsTrackMode::Custom => {
            let trimmed = app.manager.lfs_pattern_input.trim();
            if trimmed.is_empty() {
                Vec::new()
            } else {
                vec![trimmed.to_owned()]
            }
        }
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
mod tests {
    use super::*;
    use crate::{
        app::RepositoryDialog as Dialog,
        lfs::{LfsOverview, LfsTrackRule},
        theme::{install_fonts, ThemeChoice},
    };

    #[test]
    fn install_dialog_fits_both_themes_stays_stable_and_closes_on_escape() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = egui::Context::default();
                install_fonts(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                app.manager.dialog = Some(Dialog::Lfs(LfsDialogKind::Install));
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                let mut baseline = None;

                for (loaded, overview) in [
                    (false, None),
                    (
                        true,
                        Some(LfsOverview {
                            installed: false,
                            ..Default::default()
                        }),
                    ),
                    (
                        true,
                        Some(LfsOverview {
                            installed: true,
                            version: Some("git-lfs/3.5.1 (GitHub; darwin arm64)".into()),
                            filter_configured: true,
                            repo_configured: true,
                            ..Default::default()
                        }),
                    ),
                ] {
                    app.manager.lfs_loaded = loaded;
                    app.manager.lfs_overview = overview;
                    for _ in 0..4 {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(screen),
                                ..Default::default()
                            },
                            |ui| show(ui.ctx(), &mut app, LfsDialogKind::Install),
                        );
                        output.textures_delta.clear();
                    }
                    let rect = ctx
                        .memory(|memory| memory.area_rect(egui::Id::unique("local.lfs.install")))
                        .unwrap();
                    assert!(screen.contains_rect(rect), "{theme:?} {size:?}: {rect:?}");
                    if let Some(expected) = baseline {
                        assert_eq!(rect.size(), expected, "{theme:?} {size:?}");
                    } else {
                        baseline = Some(rect.size());
                    }
                }

                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(screen),
                        events: vec![egui::Event::Key {
                            key: egui::Key::Escape,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: egui::Modifiers::NONE,
                        }],
                        ..Default::default()
                    },
                    |ui| show(ui.ctx(), &mut app, LfsDialogKind::Install),
                );
                output.textures_delta.clear();
                assert!(app.manager.dialog.is_none());
            }
        }
    }

    #[test]
    fn track_dialog_fits_both_themes_stays_stable_and_closes_on_escape() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = egui::Context::default();
                install_fonts(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                app.manager.dialog = Some(Dialog::Lfs(LfsDialogKind::Track));
                app.manager.lfs_track_paths = vec!["assets/hero.psd".into()];
                app.manager.lfs_track_extension = Some("*.psd".into());
                app.manager.lfs_track_mode = LfsTrackMode::Extension;
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                let mut baseline = None;

                for (loaded, overview) in [
                    (false, None),
                    (
                        true,
                        Some(LfsOverview {
                            installed: true,
                            repo_configured: true,
                            tracked_patterns: vec![LfsTrackRule {
                                pattern: "*.psd".into(),
                                source: ".gitattributes".into(),
                                lockable: true,
                            }],
                            ..Default::default()
                        }),
                    ),
                ] {
                    app.manager.lfs_loaded = loaded;
                    app.manager.lfs_overview = overview;
                    for mode in [
                        LfsTrackMode::Extension,
                        LfsTrackMode::SelectedPaths,
                        LfsTrackMode::Custom,
                    ] {
                        app.manager.lfs_track_mode = mode;
                        for _ in 0..4 {
                            let mut output = ctx.run_ui(
                                egui::RawInput {
                                    screen_rect: Some(screen),
                                    ..Default::default()
                                },
                                |ui| show(ui.ctx(), &mut app, LfsDialogKind::Track),
                            );
                            output.textures_delta.clear();
                        }
                        let rect = ctx
                            .memory(|memory| memory.area_rect(egui::Id::unique("local.lfs.track")))
                            .unwrap();
                        assert!(screen.contains_rect(rect), "{theme:?} {size:?}: {rect:?}");
                        if let Some(expected) = baseline {
                            assert_eq!(rect.size(), expected, "{theme:?} {size:?} {mode:?}");
                        } else {
                            baseline = Some(rect.size());
                        }
                    }
                }

                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(screen),
                        events: vec![egui::Event::Key {
                            key: egui::Key::Escape,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: egui::Modifiers::NONE,
                        }],
                        ..Default::default()
                    },
                    |ui| show(ui.ctx(), &mut app, LfsDialogKind::Track),
                );
                output.textures_delta.clear();
                assert!(app.manager.dialog.is_none());
            }
        }
    }

    #[test]
    fn prune_dialog_fits_both_themes_stays_stable_and_closes_on_escape() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = egui::Context::default();
                install_fonts(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                app.manager.dialog = Some(Dialog::Lfs(LfsDialogKind::Prune));
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                let mut baseline = None;

                for (loaded, preview) in [
                    (false, None),
                    (true, Some(String::new())),
                    (
                        true,
                        Some(
                            "4 local objects, 2 retained, done.\n2 files would be pruned (12.5 MB)"
                                .into(),
                        ),
                    ),
                ] {
                    app.manager.lfs_prune_loaded = loaded;
                    app.manager.lfs_prune_preview = preview;
                    for _ in 0..4 {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(screen),
                                ..Default::default()
                            },
                            |ui| show(ui.ctx(), &mut app, LfsDialogKind::Prune),
                        );
                        output.textures_delta.clear();
                    }
                    let rect = ctx
                        .memory(|memory| memory.area_rect(egui::Id::unique("local.lfs.prune")))
                        .unwrap();
                    assert!(screen.contains_rect(rect), "{theme:?} {size:?}: {rect:?}");
                    if let Some(expected) = baseline {
                        assert_eq!(rect.size(), expected, "{theme:?} {size:?}");
                    } else {
                        baseline = Some(rect.size());
                    }
                }

                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(screen),
                        events: vec![egui::Event::Key {
                            key: egui::Key::Escape,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: egui::Modifiers::NONE,
                        }],
                        ..Default::default()
                    },
                    |ui| show(ui.ctx(), &mut app, LfsDialogKind::Prune),
                );
                output.textures_delta.clear();
                assert!(app.manager.dialog.is_none());
            }
        }
    }
}
