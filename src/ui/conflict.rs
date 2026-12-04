mod comparison;
mod icons;
mod navigation;
mod resolution;
mod toolbar;

use self::{
    comparison::documents,
    icons::{tool, ToolIcon},
    resolution::confirm_action,
    toolbar::{
        start_editing_on_input, toolbar, working_tree_caret_id, working_tree_menu, ToolbarStyle,
    },
};
use super::controls::dialog_style::{self, DialogResponse};
use crate::{
    app::{
        conflict::{Dialog, Layout, WindowGeometry},
        SannyGitApp,
    },
    conflict::{Action, Comparison},
    theme::Palette,
};
use eframe::egui::{
    self, CentralPanel, Frame, Id, Key, Margin, Modifiers, Panel, Ui, ViewportCommand,
};

pub fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let Some(dialog) = &mut app.dialogs.conflict_dialog else {
        return;
    };
    if dialog.action != Action::Edit {
        confirm_action(ctx, app);
        return;
    }

    let title = crate::i18n::tr_args("%{file} - Conflict Solver", &[("file", &dialog.path)]);
    if ctx.embed_viewports() {
        let size = ctx.content_rect().size() - egui::vec2(36.0, 55.0);
        let mut open = true;
        egui::Window::new(title)
            .id(Id::unique("conflict_solver.embedded"))
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .open(&mut open)
            .fixed_size(size.max(egui::vec2(360.0, 240.0)))
            .show(ctx, |ui| {
                ui.take_available_space();
                workspace(ui, app);
            });
        if !open {
            request_close(ctx, app);
        }
        return;
    }

    let geometry = dialog.initial_window_geometry.get_or_insert_with(|| {
        let fallback_size = ctx.viewport_rect().size();
        ctx.input(|input| {
            let viewport = input.viewport();
            WindowGeometry {
                inner_size: viewport
                    .inner_rect
                    .map_or(fallback_size, |rect| rect.size()),
                outer_position: viewport.outer_rect.map(|rect| rect.min),
                maximized: viewport.maximized.unwrap_or(false),
            }
        })
    });
    let mut builder = crate::theme::native_viewport()
        .with_title(&title)
        .with_inner_size(geometry.inner_size)
        .with_maximized(geometry.maximized)
        .with_min_inner_size([850.0, 500.0])
        .with_clamp_size_to_monitor_size(true)
        .with_decorations(true);
    if let Some(position) = geometry.outer_position {
        builder = builder.with_position(position);
    }
    ctx.show_viewport_immediate(
        crate::branding::dialog_viewport(ctx, "sannygit.conflict_solver"),
        builder,
        |ui, _| {
            let palette = app.palette();
            crate::theme::paint_native_background(ui, palette);
            #[cfg(target_os = "windows")]
            if let Err(error) = crate::native_window::finish_first_presentation(ui.ctx()) {
                app.workspace.error = Some(error.to_string());
            }

            let requested = ui.input(|input| input.viewport().close_requested());
            if requested {
                ui.ctx().send_viewport_cmd(ViewportCommand::CancelClose);
                request_close(ui.ctx(), app);
            }
            workspace(ui, app);
            if let Some(dialog) = &mut app.dialogs.conflict_dialog {
                if !dialog.revealed {
                    dialog.revealed = true;
                    #[cfg(target_os = "windows")]
                    if let Err(error) =
                        crate::native_window::prepare_child_presentation(ui.ctx(), &title)
                    {
                        app.workspace.error = Some(error.to_string());
                    }
                    ui.ctx().send_viewport_cmd(ViewportCommand::Visible(true));
                }
                super::show_errors(ui, app);
            }
        },
    );
}

fn request_close(ctx: &egui::Context, app: &mut SannyGitApp) {
    if app.busy()
        || app.workspace.error.is_some()
        || !app.workspace.error_dialogs.pending.is_empty()
    {
        return;
    }
    if let Some(dialog) = &mut app.dialogs.conflict_dialog {
        if dialog.dirty() {
            dialog.confirm_close = true;
        } else {
            close(ctx, app);
        }
    }
}

fn close(ctx: &egui::Context, app: &mut SannyGitApp) {
    app.dialogs.conflict_dialog = None;
    if !ctx.embed_viewports() {
        #[cfg(target_os = "windows")]
        crate::native_window::cancel_first_presentation(ctx);
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
}

fn workspace(ui: &mut Ui, app: &mut SannyGitApp) {
    let busy = app.busy();
    let palette = app.palette();
    let external_merge_configured = app.settings.preferences.external_merge_tool.is_configured();
    let ai_solver_blocker = app.conflict_ai_solver_blocker();
    let repository = app
        .repository_list
        .repositories
        .get(app.repository_list.selected_repository);
    let Some(dialog) = &mut app.dialogs.conflict_dialog else {
        return;
    };
    let repository_active = repository.is_some_and(|repository| {
        dialog
            .root
            .to_str()
            .is_some_and(|root| crate::repository::same_path(root, &repository.path))
    });
    let mut save = false;
    let mut external_merge = false;
    let mut ai_solve = false;
    let mut cancel_ai = false;
    let mut discard = false;
    let blocked = dialog.confirm_close
        || app.workspace.error.is_some()
        || !app.workspace.error_dialogs.pending.is_empty();

    if !busy && !blocked && !egui::Popup::is_any_open(ui.ctx()) {
        let shortcut = egui::KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
        save = repository_active
            && dialog.ready()
            && ui.input_mut(|input| input.consume_shortcut(&shortcut));
    }
    ui.add_enabled_ui(!blocked, |ui| {
        Panel::top("conflict.toolbar")
            .frame(
                Frame::new()
                    .fill(palette.header)
                    .inner_margin(Margin::symmetric(8, 4)),
            )
            .show(ui, |ui| {
                let action = toolbar(
                    ui,
                    dialog,
                    palette,
                    busy,
                    repository_active,
                    external_merge_configured,
                    ai_solver_blocker,
                );
                save |= action.save;
                external_merge |= action.external_merge;
                ai_solve |= action.ai_solve;
            });
        cancel_ai = status_bar(ui, dialog, palette, busy);
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(palette.background)
                    .inner_margin(Margin::same(8)),
            )
            .show(ui, |ui| {
                ui.add_enabled_ui(!busy, |ui| documents(ui, dialog, palette));
            });
    });

    if dialog.confirm_close {
        dialog_style::modal(ui.ctx(), palette, "conflict.discard_draft").show(ui.ctx(), |ui| {
            ui.set_width(420.0);
            dialog_style::setup(ui);
            ui.spacing_mut().item_spacing.y = 0.0;
            dialog_style::header(
                ui,
                palette,
                "Discard resolution draft?",
                "Your changes in Conflict Solver will be lost.",
            );
            dialog_style::section(ui, palette.header, Margin::symmetric(18, 10), |ui| {
                dialog_style::button_row(ui, |ui| {
                    discard = ui.add(dialog_style::button("Discard Draft")).clicked();
                    if ui.add(dialog_style::button("Keep Editing")).dialog_cancel() {
                        dialog.confirm_close = false;
                    }
                });
            });
        });
    }

    if discard {
        close(ui.ctx(), app);
    } else if cancel_ai {
        app.cancel_conflict_ai_solver();
    } else if external_merge {
        let path = dialog.path.clone();
        close(ui.ctx(), app);
        app.open_external_merge(path);
    } else if ai_solve {
        app.solve_conflict_with_ai();
    } else if save {
        app.apply_conflict();
    }
}

fn status_bar(ui: &mut Ui, dialog: &Dialog, palette: Palette, busy: bool) -> bool {
    let mut cancel_ai = false;
    Panel::bottom("conflict.status")
        .exact_size(22.0)
        .frame(
            Frame::new()
                .fill(palette.panel_alt)
                .inner_margin(Margin::symmetric(8, 0)),
        )
        .show(ui, |ui| {
            let rect = ui.max_rect();
            ui.painter()
                .hline(ui.clip_rect().x_range(), rect.top(), (1.0, palette.border));
            ui.horizontal_centered(|ui| {
                let state = if dialog.ai_solving {
                    crate::i18n::tr_msg("Resolving conflict with AI…")
                } else if busy {
                    if dialog.review.is_some() {
                        crate::i18n::tr_msg("Saving...")
                    } else {
                        crate::i18n::tr_msg("Loading conflict...")
                    }
                } else if let Some(status) = dialog.ai_status.as_deref() {
                    crate::i18n::tr_msg(status)
                } else {
                    crate::i18n::tr_msg("Ready")
                };
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(90.0, rect.height()),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            if let Some((line, column)) = dialog.cursor_position {
                                ui.label(format!("{line}:{column}"))
                                    .on_hover_text(crate::i18n::tr_msg("Line and column"));
                            }
                        },
                    );
                    ui.separator();
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let cancel_size = egui::Vec2::splat(14.0);
                        let reserve = if dialog.ai_solving {
                            8.0 + cancel_size.x
                        } else {
                            0.0
                        };
                        let text_width = (ui.available_width() - reserve).max(0.0);
                        ui.scope(|ui| {
                            ui.set_max_width(text_width);
                            ui.add(
                                egui::Label::new(state.clone())
                                    .truncate()
                                    .show_tooltip_when_elided(false),
                            )
                            .on_hover_text(&state);
                        });
                        if dialog.ai_solving {
                            ui.add_space(8.0);
                            if super::controls::icons::circled_button(
                                ui,
                                super::controls::icons::Icon::Cancel,
                                palette.muted,
                                "Cancel AI conflict resolution",
                                cancel_size,
                            )
                            .clicked()
                            {
                                cancel_ai = true;
                            }
                        }
                    });
                });
            });
        });
    cancel_ai
}
