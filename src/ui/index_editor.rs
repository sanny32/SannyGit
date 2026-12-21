use self::toolbar::ToolbarAction;
use crate::{
    app::SannyGitApp,
    i18n,
    theme::Palette,
    window_size::{self, WindowKind},
};
use eframe::egui::{self, CentralPanel, Frame, Id, Margin, Panel, RichText, Ui, ViewportCommand};

const MIN_SIZE: egui::Vec2 = egui::Vec2::new(850.0, 500.0);

mod toolbar;
mod versions;

pub(super) fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    show_with_id(ctx, app, "sannygit.index_editor");
}

pub(super) fn show_with_id(ctx: &egui::Context, app: &mut SannyGitApp, name: &'static str) {
    let Some(editor) = app.dialogs.index_editor.as_mut() else {
        return;
    };
    let title = if editor.changes {
        format!("{} - {}", editor.path, i18n::tr_msg("Changes"))
    } else {
        i18n::tr_args("%{file} - Index Editor", &[("file", &editor.path)])
    };
    let id = crate::branding::dialog_viewport(ctx, name);
    if ctx.embed_viewports() {
        let size = ctx.content_rect().size() - egui::vec2(36.0, 55.0);
        let mut open = true;
        egui::Window::new(title)
            .id(Id::unique((name, "embedded")))
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .open(&mut open)
            .fixed_size(size.max(egui::vec2(360.0, 240.0)))
            .show(ctx, |ui| {
                ui.take_available_space();
                contents(ui, app);
            });
        if !open {
            close(ctx, app);
        }
        return;
    }

    let geometry = editor.initial_window_geometry.get_or_insert_with(|| {
        window_size::initial_geometry_from_parent(
            ctx,
            &app.settings.window_sizes,
            WindowKind::IndexEditor,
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
        if let Some(editor) = &mut app.dialogs.index_editor {
            editor.focused = focused;
        }
        if focused && app.has_error_dialog() {
            ui.disable();
        }
        contents(ui, app);
        if let Some(editor) = &mut app.dialogs.index_editor {
            if editor.revealed {
                window_size::record(
                    ui.ctx(),
                    &mut app.settings.window_sizes,
                    WindowKind::IndexEditor,
                    MIN_SIZE,
                );
            } else {
                editor.revealed = true;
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
            .index_editor
            .as_ref()
            .is_some_and(|editor| editor.revealed)
    {
        window_size::record(
            ctx,
            &mut app.settings.window_sizes,
            WindowKind::IndexEditor,
            MIN_SIZE,
        );
    }
    app.close_index_editor();
    if !ctx.embed_viewports() {
        #[cfg(target_os = "windows")]
        crate::native_window::cancel_first_presentation(ctx);
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
}

fn contents(ui: &mut Ui, app: &mut SannyGitApp) {
    let palette = app.palette();
    let enabled = !app.modal_dialog_open();
    let mut toolbar_action = ToolbarAction::default();

    ui.add_enabled_ui(enabled, |ui| {
        Panel::top("index_editor.toolbar")
            .frame(super::comparison_style::toolbar(palette))
            .show(ui, |ui| {
                toolbar_action = toolbar::show(ui, app, palette);
            });
        status_bar(ui, app, palette);
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(palette.background)
                    .inner_margin(Margin::same(8)),
            )
            .show(ui, |ui| {
                let Some(editor) = app.dialogs.index_editor.as_ref() else {
                    return;
                };
                if editor.changes {
                    let path = editor.path.clone();
                    show_changes(ui, app, &path, palette);
                } else {
                    versions::show(ui, app);
                }
            });
    });

    if toolbar_action.refresh {
        app.refresh_index_editor();
        if app.dialogs.index_editor.as_ref().is_some_and(|editor| {
            app.workspace
                .changes
                .get(app.workspace.selection.active)
                .is_some_and(|change| change.path == editor.path)
        }) {
            app.reload_selected_diff();
        }
    } else if let Some((edit, selection)) = toolbar_action.edit {
        versions::apply_edit(app, edit, selection);
    }

    if app
        .dialogs
        .index_editor
        .as_ref()
        .is_some_and(|editor| editor.reviewing_discard)
    {
        super::diff_actions::show_discard(ui.ctx(), app);
        if app.dialogs.diff_discard.is_none() {
            if let Some(editor) = &mut app.dialogs.index_editor {
                editor.reviewing_discard = false;
            }
        }
    }
}

fn status_bar(ui: &mut Ui, app: &SannyGitApp, palette: Palette) {
    let Some(editor) = app.dialogs.index_editor.as_ref() else {
        return;
    };
    let state = if app.busy() {
        i18n::tr_msg(app.workspace.status.as_str())
    } else if editor.loading() {
        i18n::tr_msg("Waiting for file versions")
    } else {
        i18n::tr_msg("Ready")
    };
    let indicator = status_indicator(app, editor);

    Panel::bottom("index_editor.status")
        .exact_size(22.0)
        .frame(super::comparison_style::status(palette))
        .show(ui, |ui| {
            let rect = ui.max_rect();
            ui.painter()
                .hline(ui.clip_rect().x_range(), rect.top(), (1.0, palette.border));
            ui.horizontal_centered(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(110.0, rect.height()),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            if let Some((text, tooltip, muted)) = indicator {
                                let label = if muted {
                                    RichText::new(text).color(palette.muted)
                                } else {
                                    RichText::new(text)
                                };
                                let response = ui.label(label);
                                if let Some(tooltip) = tooltip {
                                    response.on_hover_text(i18n::tr_msg(tooltip));
                                }
                            }
                        },
                    );
                    ui.separator();
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let text_width = ui.available_width().max(0.0);
                        ui.scope(|ui| {
                            ui.set_max_width(text_width);
                            ui.add(
                                egui::Label::new(state.clone())
                                    .truncate()
                                    .show_tooltip_when_elided(false),
                            )
                            .on_hover_text(&state);
                        });
                    });
                });
            });
        });
}

fn status_indicator(
    app: &SannyGitApp,
    editor: &crate::app::index_editor::Editor,
) -> Option<(String, Option<&'static str>, bool)> {
    if editor.changes {
        let active_matches = app
            .workspace
            .changes
            .get(app.workspace.selection.active)
            .is_some_and(|change| change.path == editor.path);
        if active_matches {
            let preview = app.selected_diff()?;
            return Some((
                format!("+{} -{}", preview.added, preview.removed),
                Some("Added and removed lines"),
                false,
            ));
        }
        return None;
    }
    let versions = editor.versions.as_ref()?;
    let visible = versions::visible_block_indices(versions, editor.layout);
    if visible.is_empty() {
        return Some((i18n::tr_msg("No changes"), None, true));
    }
    if let Some(pos) = editor
        .selected_block
        .and_then(|sel| visible.iter().position(|&idx| idx == sel))
    {
        return Some((
            format!("{} / {}", pos + 1, visible.len()),
            Some("Selected change block"),
            false,
        ));
    }
    let label = if visible.len() == 1 {
        i18n::tr_msg("1 change")
    } else {
        i18n::tr_args("%{count} changes", &[("count", &visible.len().to_string())])
    };
    Some((label, Some("Change blocks in view"), true))
}

fn show_changes(ui: &mut Ui, app: &mut SannyGitApp, path: &str, palette: Palette) {
    let Some(index) = app
        .workspace
        .changes
        .iter()
        .position(|change| change.path == path)
    else {
        ui.centered_and_justified(|ui| {
            ui.label(
                RichText::new(i18n::tr_msg("No pending changes for this file."))
                    .color(palette.muted),
            );
        });
        return;
    };
    if app.workspace.selection.active != index {
        ui.centered_and_justified(|ui| {
            if ui.button(i18n::tr_msg("Select file in Changes")).clicked() {
                app.select_change(index, false, false, &[]);
                app.reload_selected_diff();
            }
        });
        return;
    }
    if app.selected_diff().is_none() {
        ui.centered_and_justified(|ui| {
            ui.label(RichText::new(i18n::tr_msg("Loading diff…")).color(palette.muted));
        });
        return;
    }
    let conflicted = app.workspace.changes[index].kind == crate::models::ChangeKind::Conflicted;
    let had_discard = app.dialogs.diff_discard.is_some();
    ui.push_id("index_editor.changes", |ui| {
        super::diff_view::show_changes(ui, app, path, !conflicted)
    });
    if !had_discard && app.dialogs.diff_discard.is_some() {
        if let Some(editor) = &mut app.dialogs.index_editor {
            editor.reviewing_discard = true;
        }
    }
}

#[cfg(test)]
mod tests;
