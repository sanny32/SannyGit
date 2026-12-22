mod comparison;
mod find;
mod icons;
mod menu;
mod navigation;
mod resolution;
#[cfg(test)]
mod tests;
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
        conflict::{Dialog, Layout},
        SannyGitApp,
    },
    conflict::{Action, Comparison},
    theme::Palette,
    window_size::{self, WindowKind},
};
use eframe::egui::{self, CentralPanel, Frame, Id, Margin, Panel, Ui, ViewportCommand};

const MIN_SIZE: egui::Vec2 = egui::Vec2::new(850.0, 500.0);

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
        window_size::initial_geometry_from_parent(
            ctx,
            &app.settings.window_sizes,
            WindowKind::ConflictSolver,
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
                if dialog.revealed {
                    window_size::record(
                        ui.ctx(),
                        &mut app.settings.window_sizes,
                        WindowKind::ConflictSolver,
                        MIN_SIZE,
                    );
                } else {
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
    if !ctx.embed_viewports()
        && app
            .dialogs
            .conflict_dialog
            .as_ref()
            .is_some_and(|dialog| dialog.revealed)
    {
        window_size::record(
            ctx,
            &mut app.settings.window_sizes,
            WindowKind::ConflictSolver,
            MIN_SIZE,
        );
    }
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
    let repository_path = app
        .repository_list
        .repositories
        .get(app.repository_list.selected_repository)
        .map(|repository| repository.path.clone());
    let Some(dialog) = app.dialogs.conflict_dialog.as_ref() else {
        return;
    };
    let repository_active = repository_path.as_ref().is_some_and(|root| {
        dialog
            .root
            .to_str()
            .is_some_and(|dialog_root| crate::repository::same_path(dialog_root, root))
    });
    let blocked = dialog.confirm_close
        || app.workspace.error.is_some()
        || !app.workspace.error_dialogs.pending.is_empty();
    let mut save = false;
    let mut external_merge = false;
    let mut close_requested = false;
    let mut ai_solve = false;
    let mut cancel_ai = false;
    let mut discard = false;

    if let Some(dialog) = &mut app.dialogs.conflict_dialog {
        let shortcut_action = menu::handle_shortcuts(ui, dialog, busy, blocked, repository_active);
        save |= shortcut_action.save;
        external_merge |= shortcut_action.external_merge;
        close_requested |= shortcut_action.close;
    }
    ui.add_enabled_ui(!blocked, |ui| {
        if let Some(dialog) = &mut app.dialogs.conflict_dialog {
            let menu_action = menu::menu_bar(
                ui,
                dialog,
                palette,
                busy,
                repository_active,
                external_merge_configured,
            );
            save |= menu_action.save;
            external_merge |= menu_action.external_merge;
            close_requested |= menu_action.close;
        }
        Panel::top("conflict.toolbar")
            .frame(super::comparison_style::toolbar(palette))
            .show(ui, |ui| {
                let Some(dialog) = &mut app.dialogs.conflict_dialog else {
                    return;
                };
                let action = toolbar(
                    ui,
                    dialog,
                    palette,
                    busy,
                    repository_active,
                    ai_solver_blocker,
                );
                save |= action.save;
                ai_solve |= action.ai_solve;
            });
        if let Some(dialog) = &mut app.dialogs.conflict_dialog {
            find::find_bar(ui, dialog, palette);
        }
        cancel_ai = status_bar(ui, app, palette, busy);
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(palette.background)
                    .inner_margin(Margin::same(8)),
            )
            .show(ui, |ui| {
                ui.add_enabled_ui(!busy, |ui| {
                    let Some(dialog) = &mut app.dialogs.conflict_dialog else {
                        return;
                    };
                    documents(ui, dialog, palette);
                });
            });
    });

    let confirm_close = app
        .dialogs
        .conflict_dialog
        .as_ref()
        .is_some_and(|dialog| dialog.confirm_close);
    if confirm_close {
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
            dialog_style::footer(ui, palette, |ui| {
                discard = ui.add(dialog_style::button("Discard Draft")).clicked();
                if ui.add(dialog_style::button("Keep Editing")).dialog_cancel() {
                    if let Some(dialog) = &mut app.dialogs.conflict_dialog {
                        dialog.confirm_close = false;
                    }
                }
            });
        });
    }

    if discard {
        close(ui.ctx(), app);
    } else if close_requested {
        request_close(ui.ctx(), app);
    } else if cancel_ai {
        app.cancel_conflict_ai_solver();
    } else if external_merge {
        let path = app
            .dialogs
            .conflict_dialog
            .as_ref()
            .map(|dialog| dialog.path.clone());
        close(ui.ctx(), app);
        if let Some(path) = path {
            app.open_external_merge(path);
        }
    } else if ai_solve {
        app.solve_conflict_with_ai();
    } else if save {
        app.apply_conflict();
    }
}

pub(crate) fn ai_cancel_id() -> Id {
    Id::unique("conflict.status.ai_cancel")
}

struct StatusSnapshot {
    path: String,
    ai_solving: bool,
    review_loaded: bool,
    cursor: Option<(usize, usize)>,
    ai_status: Option<String>,
    tokens: Option<crate::llm::TokenUsage>,
}

fn status_bar(ui: &mut Ui, app: &mut SannyGitApp, palette: Palette, busy: bool) -> bool {
    let Some(snapshot) = app
        .dialogs
        .conflict_dialog
        .as_ref()
        .map(|dialog| StatusSnapshot {
            path: dialog.root.to_string_lossy().into_owned(),
            ai_solving: dialog.ai_solving,
            review_loaded: dialog.review.is_some(),
            cursor: dialog.cursor_position,
            ai_status: dialog.ai_status.clone(),
            tokens: dialog.last_ai_tokens,
        })
    else {
        return false;
    };
    let mut cancel_ai = false;
    Panel::bottom("conflict.status")
        .exact_size(22.0)
        .frame(super::comparison_style::status(palette))
        .show(ui, |ui| {
            let rect = ui.max_rect();
            ui.painter()
                .hline(ui.clip_rect().x_range(), rect.top(), (1.0, palette.border));
            ui.horizontal_centered(|ui| {
                let state = if snapshot.ai_solving {
                    crate::i18n::tr_msg("Resolving conflict with AI…")
                } else if busy {
                    if snapshot.review_loaded {
                        crate::i18n::tr_msg("Saving...")
                    } else {
                        crate::i18n::tr_msg("Loading conflict...")
                    }
                } else if let Some(status) = snapshot.ai_status.as_deref() {
                    crate::i18n::tr_msg(status)
                } else {
                    crate::i18n::tr_msg("Ready")
                };
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if super::ai_status::show_dialog_cluster(
                        ui,
                        app,
                        &snapshot.path,
                        snapshot.tokens,
                        Id::unique("conflict.status.provider"),
                    ) {
                        ui.separator();
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let cancel_size = egui::Vec2::splat(14.0);
                        let mut reserve = if snapshot.ai_solving {
                            8.0 + cancel_size.x
                        } else {
                            0.0
                        };
                        if snapshot.cursor.is_some() {
                            reserve += 8.0 + 90.0;
                        }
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
                        if snapshot.ai_solving {
                            ui.add_space(8.0);
                            let response = super::controls::icons::circled_button(
                                ui,
                                super::controls::icons::Icon::Cancel,
                                palette.muted,
                                "Cancel AI conflict resolution",
                                cancel_size,
                            );
                            ui.ctx()
                                .data_mut(|data| data.insert_temp(ai_cancel_id(), response.rect));
                            if response.clicked() {
                                cancel_ai = true;
                            }
                        }
                        if let Some((line, column)) = snapshot.cursor {
                            ui.separator();
                            ui.allocate_ui_with_layout(
                                egui::vec2(90.0, rect.height()),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.label(format!("{line}:{column}"))
                                        .on_hover_text(crate::i18n::tr_msg("Line and column"));
                                },
                            );
                        }
                    });
                });
            });
        });
    cancel_ai
}
