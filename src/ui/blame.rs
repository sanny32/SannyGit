mod table;

use crate::{
    app::SannyGitApp,
    git::investigate::InvestigateMode,
    i18n,
    theme::Palette,
    window_size::{self, WindowKind},
};
use chrono::{DateTime, Local};
use eframe::egui::{
    self, CentralPanel, Color32, Frame, Id, Margin, Panel, RichText, Ui, ViewportCommand,
};

const ROW_HEIGHT: f32 = 20.0;
const MIN_SIZE: egui::Vec2 = egui::Vec2::new(800.0, 480.0);

#[derive(Default)]
enum BlameAction {
    #[default]
    None,
    Back,
    Forward,
    ResetHead,
    Reload,
    Navigate {
        revision: Option<String>,
        path: String,
    },
    InvestigateLine {
        root: String,
        path: String,
        revision: Option<String>,
        line: usize,
    },
    OpenLog(String),
    CopyText(String),
}

pub(super) fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let Some(window) = app.dialogs.blame.as_mut() else {
        return;
    };
    let title = i18n::tr_args("%{file} - Blame", &[("file", &window.path)]);
    let id = crate::branding::dialog_viewport(ctx, "sannygit.blame");
    if ctx.embed_viewports() {
        let size = ctx.content_rect().size() - egui::vec2(36.0, 55.0);
        let mut open = true;
        egui::Window::new(title)
            .id(Id::unique(("sannygit.blame", "embedded")))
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
            WindowKind::Blame,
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
        if let Some(window) = &mut app.dialogs.blame {
            window.focused = focused;
        }
        if focused && app.has_error_dialog() {
            ui.disable();
        }
        contents(ui, app);
        if let Some(window) = &mut app.dialogs.blame {
            if window.revealed {
                window_size::record(
                    ui.ctx(),
                    &mut app.settings.window_sizes,
                    WindowKind::Blame,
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
            .blame
            .as_ref()
            .is_some_and(|window| window.revealed)
    {
        window_size::record(
            ctx,
            &mut app.settings.window_sizes,
            WindowKind::Blame,
            MIN_SIZE,
        );
    }
    app.close_blame();
    if !ctx.embed_viewports() {
        #[cfg(target_os = "windows")]
        crate::native_window::cancel_first_presentation(ctx);
        ctx.send_viewport_cmd(ViewportCommand::Close);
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

fn age_color(timestamp: i64, min_time: i64, max_time: i64, palette: Palette) -> Color32 {
    if timestamp <= 0 || max_time <= min_time {
        return palette.muted;
    }
    let ratio = ((timestamp - min_time) as f32 / (max_time - min_time) as f32).clamp(0.0, 1.0);
    let lerp = |a: u8, b: u8| -> u8 { (a as f32 + (b as f32 - a as f32) * ratio).round() as u8 };
    Color32::from_rgb(
        lerp(palette.muted.r(), palette.accent.r()),
        lerp(palette.muted.g(), palette.accent.g()),
        lerp(palette.muted.b(), palette.accent.b()),
    )
}

fn contents(ui: &mut Ui, app: &mut SannyGitApp) {
    let palette = app.palette();
    let date_pattern = app.settings.preferences.date_format.pattern().to_owned();
    let mut action = BlameAction::None;

    Panel::top("blame.toolbar")
        .frame(super::comparison_style::toolbar(palette))
        .show(ui, |ui| {
            let Some(window) = app.dialogs.blame.as_mut() else {
                return;
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if ui
                    .add_enabled(
                        !window.back_stack.is_empty(),
                        egui::Button::new(i18n::tr_key("blame.back")),
                    )
                    .clicked()
                {
                    action = BlameAction::Back;
                }
                if ui
                    .add_enabled(
                        !window.forward_stack.is_empty(),
                        egui::Button::new(i18n::tr_key("blame.forward")),
                    )
                    .clicked()
                {
                    action = BlameAction::Forward;
                }
                if ui
                    .add_enabled(
                        window.revision.is_some(),
                        egui::Button::new(i18n::tr_key("blame.head")),
                    )
                    .clicked()
                {
                    action = BlameAction::ResetHead;
                }
                ui.separator();
                if ui
                    .checkbox(
                        &mut window.ignore_whitespace,
                        i18n::tr_key("blame.ignore_whitespace"),
                    )
                    .changed()
                {
                    action = BlameAction::Reload;
                }
                ui.add_space(4.0);
                if ui
                    .checkbox(&mut window.detect_moves, i18n::tr_key("blame.detect_moves"))
                    .changed()
                {
                    action = BlameAction::Reload;
                }
                ui.separator();
                ui.add(
                    super::controls::singleline(&mut window.filter)
                        .id_salt("blame.filter")
                        .desired_width(220.0)
                        .hint_text(i18n::tr_key("blame.filter_placeholder")),
                );
                if let Some(rev) = &window.revision {
                    let short = rev.get(..7).unwrap_or(rev);
                    ui.label(
                        RichText::new(format!("@{short}"))
                            .monospace()
                            .color(palette.accent),
                    );
                }
            });
        });

    Panel::bottom("blame.details")
        .resizable(true)
        .default_size(120.0)
        .size_range(84.0..=280.0)
        .frame(
            Frame::new()
                .fill(palette.panel)
                .stroke((1.0, palette.border))
                .inner_margin(Margin::symmetric(10, 8)),
        )
        .show(ui, |ui| {
            let Some(window) = app.dialogs.blame.as_ref() else {
                return;
            };
            let selected = window.selected_line.and_then(|idx| {
                let res = window.result.as_ref()?;
                let line = res.lines.get(idx)?;
                let commit = res.commits.get(&line.oid)?;
                Some((line, commit))
            });
            let Some((line, commit)) = selected else {
                ui.label(
                    RichText::new(i18n::tr_key("blame.select_line_hint")).color(palette.muted),
                );
                return;
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(
                    RichText::new(commit.short_oid())
                        .monospace()
                        .strong()
                        .color(palette.accent),
                );
                let author = if commit.is_uncommitted {
                    i18n::tr_key("blame.uncommitted")
                } else if commit.author_mail.is_empty() {
                    commit.author.clone()
                } else {
                    format!("{} <{}>", commit.author, commit.author_mail)
                };
                ui.label(RichText::new(author).color(palette.text));
                if !commit.is_uncommitted {
                    ui.label(
                        RichText::new(format_date(commit.author_time, &date_pattern))
                            .color(palette.muted),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !commit.is_uncommitted && ui.button(i18n::tr_key("blame.copy_id")).clicked()
                    {
                        action = BlameAction::CopyText(commit.oid.clone());
                    }
                    if !commit.is_uncommitted
                        && ui.button(i18n::tr_key("blame.open_in_log")).clicked()
                    {
                        action = BlameAction::OpenLog(commit.oid.clone());
                    }
                    if ui.button(i18n::tr_key("blame.investigate_line")).clicked() {
                        action = BlameAction::InvestigateLine {
                            root: window.root.clone(),
                            path: window.path.clone(),
                            revision: window.revision.clone(),
                            line: line.line_no,
                        };
                    }
                    if let Some(prev_oid) = &commit.previous_oid {
                        if ui.button(i18n::tr_key("blame.blame_parent")).clicked() {
                            action = BlameAction::Navigate {
                                revision: Some(prev_oid.clone()),
                                path: commit
                                    .previous_filename
                                    .clone()
                                    .unwrap_or_else(|| commit.filename.clone()),
                            };
                        }
                    }
                });
            });
            ui.add_space(4.0);
            ui.label(RichText::new(&commit.summary).color(palette.text));
        });

    CentralPanel::default()
        .frame(Frame::new().fill(palette.panel).inner_margin(Margin::ZERO))
        .show(ui, |ui| {
            if let Some(window) = app.dialogs.blame.as_mut() {
                table::show(ui, window, palette, &date_pattern);
            }
        });

    match action {
        BlameAction::None => {}
        BlameAction::Back => app.blame_back(),
        BlameAction::Forward => app.blame_forward(),
        BlameAction::ResetHead => {
            if let Some(path) = app.dialogs.blame.as_ref().map(|w| w.path.clone()) {
                app.blame_navigate(None, path);
            }
        }
        BlameAction::Reload => app.blame_reload(),
        BlameAction::Navigate { revision, path } => app.blame_navigate(revision, path),
        BlameAction::InvestigateLine {
            root,
            path,
            revision,
            line,
        } => {
            app.open_investigate_for(
                ui.ctx(),
                root,
                path,
                revision,
                Some(InvestigateMode::LineRange {
                    start: line,
                    end: line,
                }),
            );
        }
        BlameAction::OpenLog(oid) => {
            app.open_ref_log(oid);
            super::journal::focus_history(ui.ctx());
        }
        BlameAction::CopyText(text) => ui.ctx().copy_text(text),
    }
}

#[cfg(test)]
mod tests;
