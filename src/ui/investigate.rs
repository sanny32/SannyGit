use crate::{
    app::{investigate::InvestigateModeKind, SannyGitApp},
    i18n,
    theme::Palette,
    window_size::{self, WindowKind},
};
use chrono::{DateTime, Local};
use eframe::egui::{
    self, CentralPanel, ComboBox, Frame, Id, Margin, Panel, RichText, ScrollArea, Sense, TextStyle,
    Ui, ViewportCommand,
};

const COMMIT_ROW_HEIGHT: f32 = 22.0;
const PATCH_ROW_HEIGHT: f32 = 18.0;
const MIN_SIZE: egui::Vec2 = egui::Vec2::new(820.0, 500.0);

#[derive(Default)]
enum InvestigateAction {
    #[default]
    None,
    Run,
    Blame {
        root: String,
        path: String,
        revision: Option<String>,
    },
    OpenLog(String),
    CopyText(String),
}

pub(super) fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let Some(window) = app.dialogs.investigate.as_mut() else {
        return;
    };
    let title = i18n::tr_args("%{file} - Investigate", &[("file", &window.path)]);
    let id = crate::branding::dialog_viewport(ctx, "sannygit.investigate");
    if ctx.embed_viewports() {
        let size = ctx.content_rect().size() - egui::vec2(36.0, 55.0);
        let mut open = true;
        egui::Window::new(title)
            .id(Id::unique(("sannygit.investigate", "embedded")))
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .open(&mut open)
            .fixed_size(size.max(egui::vec2(480.0, 320.0)))
            .show(ctx, |ui| {
                ui.take_available_space();
                contents(ui, app);
            });
        if !open {
            close(ctx, app);
        }
        return;
    }

    let geometry = window.initial_window_geometry.get_or_insert_with(|| {
        window_size::initial_geometry_from_parent(
            ctx,
            &app.settings.window_sizes,
            WindowKind::Investigate,
            MIN_SIZE,
        )
    });
    let mut builder = crate::theme::native_viewport()
        .with_title(&title)
        .with_inner_size(geometry.inner_size)
        .with_maximized(geometry.maximized)
        .with_min_inner_size([MIN_SIZE.x, MIN_SIZE.y])
        .with_clamp_size_to_monitor_size(true)
        .with_decorations(true);
    if let Some(position) = geometry.outer_position {
        builder = builder.with_position(position);
    }
    ctx.show_viewport_immediate(id, builder, |ui, _| {
        let palette = app.palette();
        crate::theme::paint_native_background(ui, palette);
        #[cfg(target_os = "windows")]
        if let Err(error) = crate::native_window::finish_first_presentation(ui.ctx()) {
            app.workspace.error = Some(error.to_string());
        }
        if ui.input(|input| input.viewport().close_requested()) {
            close(ui.ctx(), app);
            return;
        }
        let focused = ui.input(|input| input.focused);
        if let Some(window) = &mut app.dialogs.investigate {
            window.focused = focused;
        }
        if focused && app.has_error_dialog() {
            ui.disable();
        }
        contents(ui, app);
        if let Some(window) = &mut app.dialogs.investigate {
            if window.revealed {
                window_size::record(
                    ui.ctx(),
                    &mut app.settings.window_sizes,
                    WindowKind::Investigate,
                    MIN_SIZE,
                );
            } else {
                window.revealed = true;
                #[cfg(target_os = "windows")]
                if let Err(error) =
                    crate::native_window::prepare_child_presentation(ui.ctx(), &title)
                {
                    app.workspace.error = Some(error.to_string());
                }
                ui.ctx().send_viewport_cmd(ViewportCommand::Visible(true));
            }
        }
        if focused {
            super::show_errors(ui, app);
        }
    });
}

fn close(ctx: &egui::Context, app: &mut SannyGitApp) {
    if !ctx.embed_viewports()
        && app
            .dialogs
            .investigate
            .as_ref()
            .is_some_and(|window| window.revealed)
    {
        window_size::record(
            ctx,
            &mut app.settings.window_sizes,
            WindowKind::Investigate,
            MIN_SIZE,
        );
    }
    app.close_investigate();
    if !ctx.embed_viewports() {
        #[cfg(target_os = "windows")]
        crate::native_window::cancel_first_presentation(ctx);
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
}

fn mode_label(kind: InvestigateModeKind) -> String {
    match kind {
        InvestigateModeKind::LineRange => i18n::tr_key("investigate.mode_lines"),
        InvestigateModeKind::Text => i18n::tr_key("investigate.mode_text"),
        InvestigateModeKind::Regex => i18n::tr_key("investigate.mode_regex"),
        InvestigateModeKind::Symbol => i18n::tr_key("investigate.mode_symbol"),
    }
}

fn format_date(timestamp: i64, pattern: &str) -> String {
    if timestamp <= 0 {
        return String::new();
    }
    DateTime::from_timestamp(timestamp, 0)
        .map(|dt| dt.with_timezone(&Local).format(pattern).to_string())
        .unwrap_or_default()
}

fn contents(ui: &mut Ui, app: &mut SannyGitApp) {
    let palette = app.palette();
    let date_pattern = app.settings.preferences.date_format.pattern().to_owned();
    let mut action = InvestigateAction::None;

    Panel::top("investigate.toolbar")
        .frame(super::comparison_style::toolbar(palette))
        .show(ui, |ui| {
            let Some(window) = app.dialogs.investigate.as_mut() else {
                return;
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ComboBox::from_id_salt("investigate.mode")
                    .selected_text(mode_label(window.mode_kind))
                    .show_ui(ui, |ui| {
                        for kind in [
                            InvestigateModeKind::LineRange,
                            InvestigateModeKind::Text,
                            InvestigateModeKind::Regex,
                            InvestigateModeKind::Symbol,
                        ] {
                            ui.selectable_value(&mut window.mode_kind, kind, mode_label(kind));
                        }
                    });

                ui.add_space(2.0);
                let mut submitted = false;
                match window.mode_kind {
                    InvestigateModeKind::LineRange => {
                        ui.label(i18n::tr_key("investigate.from_line"));
                        let r1 = ui.add(
                            super::controls::singleline(&mut window.start_line)
                                .id_salt("investigate.start_line")
                                .desired_width(54.0),
                        );
                        ui.add_space(2.0);
                        ui.label(i18n::tr_key("investigate.to_line"));
                        let r2 = ui.add(
                            super::controls::singleline(&mut window.end_line)
                                .id_salt("investigate.end_line")
                                .desired_width(54.0),
                        );
                        if (r1.lost_focus() || r2.lost_focus())
                            && ui.input(|i| i.key_pressed(egui::Key::Enter))
                        {
                            submitted = true;
                        }
                    }
                    InvestigateModeKind::Text
                    | InvestigateModeKind::Regex
                    | InvestigateModeKind::Symbol => {
                        let hint = match window.mode_kind {
                            InvestigateModeKind::Text => "investigate.query_placeholder_text",
                            InvestigateModeKind::Regex => "investigate.query_placeholder_regex",
                            InvestigateModeKind::Symbol => "investigate.query_placeholder_symbol",
                            InvestigateModeKind::LineRange => "",
                        };
                        let resp = ui.add(
                            super::controls::singleline(&mut window.search_text)
                                .id_salt("investigate.search_text")
                                .desired_width(240.0)
                                .hint_text(i18n::tr_key(hint)),
                        );
                        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            submitted = true;
                        }
                    }
                }

                ui.separator();
                ui.checkbox(
                    &mut window.ignore_whitespace,
                    i18n::tr_key("investigate.ignore_whitespace"),
                );
                ui.add_space(4.0);

                if ui
                    .add_enabled(
                        !window.loading(),
                        egui::Button::new(i18n::tr_key("investigate.run")),
                    )
                    .clicked()
                    || submitted
                {
                    action = InvestigateAction::Run;
                }

                if let Some(result) = &window.result {
                    let count = result.entries.len().to_string();
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(i18n::tr_args(
                                "investigate.commits_found",
                                &[("count", &count)],
                            ))
                            .color(palette.muted),
                        );
                    });
                }
            });
        });

    Panel::top("investigate.commits")
        .resizable(true)
        .default_size(190.0)
        .size_range(110.0..=380.0)
        .frame(
            Frame::new()
                .fill(palette.panel)
                .stroke((1.0, palette.border))
                .inner_margin(Margin::ZERO),
        )
        .show(ui, |ui| {
            let Some(window) = app.dialogs.investigate.as_mut() else {
                return;
            };
            if window.loading() && window.result.is_none() {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new(i18n::tr_key("investigate.loading")).color(palette.muted),
                    );
                });
                return;
            }
            let Some(result) = window.result.as_ref() else {
                return;
            };
            if result.entries.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.label(RichText::new(i18n::tr_key("investigate.empty")).color(palette.muted));
                });
                return;
            }
            let mono = TextStyle::Monospace.resolve(ui.style());
            ScrollArea::vertical()
                .id_salt("investigate.commits.scroll")
                .auto_shrink([false, false])
                .show_rows(ui, COMMIT_ROW_HEIGHT, result.entries.len(), |ui, range| {
                    for idx in range {
                        let entry = &result.entries[idx];
                        let selected = window.selected_entry == Some(idx);
                        let (rect, response) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), COMMIT_ROW_HEIGHT),
                            Sense::click(),
                        );
                        let bg = if selected {
                            palette.selection
                        } else if response.hovered() {
                            palette.hover
                        } else if idx % 2 == 1 {
                            palette.panel_alt
                        } else {
                            palette.panel
                        };
                        ui.painter().rect_filled(rect, 0.0, bg);
                        let mut child = ui.new_child(
                            egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(8.0, 0.0))),
                        );
                        child.horizontal(|ui| {
                            ui.add_sized(
                                [70.0, COMMIT_ROW_HEIGHT],
                                egui::Label::new(
                                    RichText::new(&entry.short_oid)
                                        .font(mono.clone())
                                        .color(palette.accent),
                                )
                                .selectable(false),
                            );
                            ui.add_sized(
                                [88.0, COMMIT_ROW_HEIGHT],
                                egui::Label::new(
                                    RichText::new(format_date(entry.author_time, &date_pattern))
                                        .color(palette.muted),
                                )
                                .selectable(false),
                            );
                            ui.add_sized(
                                [130.0, COMMIT_ROW_HEIGHT],
                                egui::Label::new(RichText::new(&entry.author).color(palette.muted))
                                    .selectable(false),
                            );
                            ui.add(
                                egui::Label::new(RichText::new(&entry.subject).color(palette.text))
                                    .selectable(false),
                            );
                        });
                        if response.clicked() {
                            window.selected_entry = Some(idx);
                        }
                    }
                });
        });

    CentralPanel::default()
        .frame(Frame::new().fill(palette.panel).inner_margin(Margin::ZERO))
        .show(ui, |ui| {
            let Some(window) = app.dialogs.investigate.as_ref() else {
                return;
            };
            let entry = window
                .selected_entry
                .and_then(|idx| window.result.as_ref()?.entries.get(idx));
            let Some(entry) = entry else {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new(i18n::tr_key("investigate.select_commit_hint"))
                            .color(palette.muted),
                    );
                });
                return;
            };

            Frame::new()
                .fill(palette.header)
                .stroke((1.0, palette.border))
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.label(
                            RichText::new(&entry.short_oid)
                                .monospace()
                                .strong()
                                .color(palette.accent),
                        );
                        ui.label(RichText::new(&entry.subject).strong().color(palette.text));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button(i18n::tr_key("investigate.copy_id")).clicked() {
                                action = InvestigateAction::CopyText(entry.oid.clone());
                            }
                            if ui.button(i18n::tr_key("investigate.open_in_log")).clicked() {
                                action = InvestigateAction::OpenLog(entry.oid.clone());
                            }
                            if let Some(parent) = entry.parents.first() {
                                if ui
                                    .button(i18n::tr_key("investigate.blame_parent"))
                                    .clicked()
                                {
                                    action = InvestigateAction::Blame {
                                        root: window.root.clone(),
                                        path: window.path.clone(),
                                        revision: Some(parent.clone()),
                                    };
                                }
                            }
                            if ui
                                .button(i18n::tr_key("investigate.blame_at_commit"))
                                .clicked()
                            {
                                action = InvestigateAction::Blame {
                                    root: window.root.clone(),
                                    path: window.path.clone(),
                                    revision: Some(entry.oid.clone()),
                                };
                            }
                        });
                    });
                    if !entry.body.is_empty() {
                        ui.add_space(2.0);
                        ui.label(RichText::new(&entry.body).color(palette.muted));
                    }
                });

            if entry.patch.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new(i18n::tr_key("investigate.no_patch")).color(palette.muted),
                    );
                });
                return;
            }

            let patch_lines: Vec<&str> = entry.patch.lines().collect();
            let mono = TextStyle::Monospace.resolve(ui.style());
            ScrollArea::both()
                .id_salt("investigate.patch")
                .auto_shrink([false, false])
                .show_rows(ui, PATCH_ROW_HEIGHT, patch_lines.len(), |ui, range| {
                    for idx in range {
                        let line = patch_lines[idx];
                        let (bg, fg) = patch_line_colors(line, palette);
                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width().max(640.0), PATCH_ROW_HEIGHT),
                            Sense::hover(),
                        );
                        if bg != palette.panel {
                            ui.painter().rect_filled(rect, 0.0, bg);
                        }
                        let mut child = ui.new_child(
                            egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(8.0, 0.0))),
                        );
                        child.add(
                            egui::Label::new(RichText::new(line).font(mono.clone()).color(fg))
                                .selectable(false),
                        );
                    }
                });
        });

    match action {
        InvestigateAction::None => {}
        InvestigateAction::Run => app.run_investigate_query(),
        InvestigateAction::Blame {
            root,
            path,
            revision,
        } => app.open_blame_for(ui.ctx(), root, path, revision),
        InvestigateAction::OpenLog(oid) => {
            app.open_ref_log(oid);
            super::journal::focus_history(ui.ctx());
        }
        InvestigateAction::CopyText(text) => ui.ctx().copy_text(text),
    }
}

fn patch_line_colors(line: &str, palette: Palette) -> (egui::Color32, egui::Color32) {
    if line.starts_with("@@") {
        (palette.hunk_background, palette.accent)
    } else if line.starts_with('+') && !line.starts_with("+++") {
        (palette.added_background, palette.added_text)
    } else if line.starts_with('-') && !line.starts_with("---") {
        (palette.removed_background, palette.removed_text)
    } else if line.starts_with("diff ")
        || line.starts_with("index ")
        || line.starts_with("---")
        || line.starts_with("+++")
    {
        (palette.panel_alt, palette.muted)
    } else {
        (palette.panel, palette.text)
    }
}

#[cfg(test)]
mod tests;
