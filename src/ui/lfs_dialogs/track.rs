use crate::{
    app::{LfsTrackMode, RepositoryJob as Job, SannyGitApp},
    lfs::TrackOptions,
    ui::controls::{
        self,
        dialog_style::{self as style, DialogResponse},
        tooltips::TooltipResponse,
    },
};
use eframe::egui::{self, Button, RichText, ScrollArea};
pub(super) fn track_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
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
                            controls::singleline(&mut app.manager.lfs_pattern_input)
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
                                controls::singleline(&mut app.manager.lfs_pattern_input)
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
