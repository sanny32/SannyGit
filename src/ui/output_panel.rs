use super::{
    controls::{
        icons::{self, Icon},
        tooltips::TooltipResponse,
    },
    panel_frame,
};
use crate::{
    app::SannyGitApp,
    git::output_log::{self, OutputOutcome},
};
use eframe::egui::{
    Align, Button, Frame, Label, Layout, Margin, Panel, RichText, ScrollArea, Ui, Vec2,
};

pub(super) fn show(ui: &mut Ui, app: &mut SannyGitApp) {
    if !app.settings.preferences.show_output_panel {
        return;
    }
    let palette = app.palette();
    let max_height = (ui.available_height() * 0.45).max(120.0);
    Panel::bottom("working_tree.output")
        .resizable(true)
        .show_separator_line(false)
        .default_size(150.0)
        .size_range(96.0..=max_height)
        .frame(
            Frame::new()
                .fill(palette.background)
                .inner_margin(Margin::symmetric(2, 2)),
        )
        .show(ui, |ui| {
            panel_frame(palette).show(ui, |ui| {
                let entries = output_log::entries();
                let mut close = false;
                let mut clear = false;
                let mut copy = false;
                super::header(ui, 26.0, palette, |ui| {
                    ui.spacing_mut().interact_size.y = 20.0;
                    ui.heading(crate::i18n::tr_msg("output_panel.title"));
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(crate::i18n::tr_args(
                            "%{count} commands",
                            &[("count", &entries.len().to_string())],
                        ))
                        .small()
                        .color(palette.muted),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        close = ui
                            .add(
                                Button::image(icons::image(Icon::Close, palette.text, 14.0))
                                    .frame(true)
                                    .frame_when_inactive(false)
                                    .min_size(Vec2::splat(20.0)),
                            )
                            .help_text(crate::i18n::tr_msg("Hide Output panel"))
                            .clicked();
                        clear = ui
                            .add_enabled(
                                !entries.is_empty(),
                                Button::new(crate::i18n::tr_msg("Clear Output")),
                            )
                            .help_text(crate::i18n::tr_msg("Clear recorded Git command output"))
                            .clicked();
                        copy = ui
                            .add_enabled(
                                !entries.is_empty(),
                                Button::new(crate::i18n::tr_msg("Copy")),
                            )
                            .help_text(crate::i18n::tr_msg("Copy Git command output to clipboard"))
                            .clicked();
                    });
                });
                if copy {
                    let text: String = entries
                        .iter()
                        .map(|entry| {
                            if entry.details.is_empty() {
                                format!(
                                    "[{}] {} ({} ms)\n",
                                    entry.timestamp, entry.command, entry.duration_ms
                                )
                            } else {
                                format!(
                                    "[{}] {} ({} ms)\n  {}\n",
                                    entry.timestamp,
                                    entry.command,
                                    entry.duration_ms,
                                    entry.details
                                )
                            }
                        })
                        .collect();
                    ui.ctx().copy_text(text);
                }
                if clear {
                    output_log::clear();
                }
                if close {
                    app.settings.preferences.show_output_panel = false;
                }
                Frame::new()
                    .fill(palette.editor)
                    .inner_margin(Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ScrollArea::both()
                            .id_salt("working_tree.output.scroll")
                            .auto_shrink([false, false])
                            .stick_to_bottom(true)
                            .show(ui, |ui| {
                                if entries.is_empty() {
                                    ui.label(
                                        RichText::new(crate::i18n::tr_msg(
                                            "No Git commands recorded yet.",
                                        ))
                                        .color(palette.muted),
                                    );
                                    return;
                                }
                                for entry in &entries {
                                    ui.horizontal(|ui| {
                                        let status_color = match entry.outcome {
                                            OutputOutcome::Ok => palette.incoming,
                                            OutputOutcome::Error => palette.removed_text,
                                        };
                                        let mark = match entry.outcome {
                                            OutputOutcome::Ok => "✓",
                                            OutputOutcome::Error => "✕",
                                        };
                                        ui.label(
                                            RichText::new(mark).monospace().color(status_color),
                                        );
                                        ui.label(
                                            RichText::new(format!("[{}]", entry.timestamp))
                                                .monospace()
                                                .color(palette.muted),
                                        );
                                        ui.add(
                                            Label::new(RichText::new(&entry.command).monospace())
                                                .extend(),
                                        )
                                        .help_text(&entry.repo);
                                        ui.label(
                                            RichText::new(format!("({} ms)", entry.duration_ms))
                                                .monospace()
                                                .color(palette.muted),
                                        );
                                    });
                                    if !entry.details.is_empty() {
                                        ui.indent(entry.sequence, |ui| {
                                            ui.add(
                                                Label::new(
                                                    RichText::new(&entry.details)
                                                        .monospace()
                                                        .color(palette.removed_text),
                                                )
                                                .wrap(),
                                            );
                                        });
                                    }
                                }
                            });
                    });
            });
        });
}
