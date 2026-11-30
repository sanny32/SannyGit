use self::controls::dialog_style::DialogResponse;
#[cfg(all(target_os = "macos", not(test)))]
pub(crate) use controls::popup_menu::Entry as PopupMenuEntry;
mod about;
mod branches;
#[cfg(not(target_os = "macos"))]
pub(crate) use branches::branch_shortcut_handles;
pub(crate) use branches::handle_branch_shortcuts;
mod changes;
mod clone_dialog;
mod commit_panel;
mod commit_revert;
mod conflict;
mod controls;
mod diff_actions;
mod diff_view;
mod discard;
mod gitflow_dialog;
mod ignore;
mod journal;
mod lfs_dialogs;
mod merge;
mod push_up_to;
mod ref_management;
mod remote_dialog;
mod repositories;
mod repository_dialogs;
mod settings;
mod stash;
mod status_bar;
mod toolbar;
mod workspace;

use controls::dialog_style;

use crate::{app::SannyGitApp, theme::Palette};
use eframe::egui::{
    Align, CentralPanel, Frame, InnerResponse, Layout, Margin, Panel, Sense, Ui, UiBuilder, Vec2,
};

const PANEL_GAP: i8 = 2;
/// Default branches panel height as a fraction of the left sidebar (`repositories` uses the rest).
const SIDEBAR_BRANCHES_SHARE: f32 = 1.0 / 3.0;
const WORKSPACE_HEADER_HEIGHT: f32 = 34.0;

fn sync_badge(
    marks: &[crate::tracking::SyncMark],
    palette: Palette,
) -> eframe::egui::text::LayoutJob {
    use crate::tracking::SyncMark;
    use eframe::egui::{text::LayoutJob, FontId, TextFormat};
    let mut job = LayoutJob::default();
    for (index, mark) in marks.iter().enumerate() {
        if index > 0 {
            job.append(
                " ",
                0.0,
                TextFormat {
                    font_id: FontId::proportional(crate::theme::ui_font_size()),
                    color: palette.muted,
                    ..Default::default()
                },
            );
        }
        let color = match mark {
            SyncMark::Outgoing(_) => palette.outgoing,
            SyncMark::Incoming(_) | SyncMark::Synced => palette.incoming,
            SyncMark::Unknown => palette.muted,
        };
        job.append(
            &crate::tracking::format_marks(&[*mark]),
            0.0,
            TextFormat {
                font_id: FontId::proportional(crate::theme::ui_font_size()),
                color,
                ..Default::default()
            },
        );
    }
    job
}

fn header<R>(
    ui: &mut Ui,
    height: f32,
    palette: Palette,
    contents: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    ui.painter().rect_filled(
        rect,
        eframe::egui::CornerRadius {
            nw: palette.panel_radius,
            ne: palette.panel_radius,
            sw: 0,
            se: 0,
        },
        palette.header,
    );
    header_separator(ui, rect, palette);
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink2(Vec2::new(8.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    InnerResponse::new(contents(&mut child), response)
}

fn header_separator(ui: &Ui, rect: eframe::egui::Rect, palette: Palette) {
    ui.painter().line_segment(
        [
            rect.left_bottom() - Vec2::new(0.0, 0.5),
            rect.right_bottom() - Vec2::new(0.0, 0.5),
        ],
        (1.0, palette.border),
    );
}

fn panel_frame(palette: Palette) -> Frame {
    Frame::new()
        .fill(palette.panel)
        .stroke((1.0, palette.border))
        .corner_radius(palette.panel_radius)
}

fn sidebar_contents(ui: &mut Ui, app: &mut SannyGitApp) -> eframe::egui::Rect {
    let palette = app.palette();
    let branches = Panel::bottom("working_tree.v3.branches")
        .resizable(true)
        .show_separator_line(false)
        .default_size(ui.available_height() * SIDEBAR_BRANCHES_SHARE)
        .size_range(130.0..=(ui.available_height() - 120.0).max(130.0))
        .frame(
            panel_frame(palette)
                .inner_margin(Margin {
                    top: 0,
                    ..Margin::same(8)
                })
                .outer_margin(Margin {
                    top: PANEL_GAP,
                    ..Margin::ZERO
                }),
        )
        .show(ui, |ui| {
            // Persist the allocated height, not the smaller content height.
            ui.take_available_space();
            branches::show(ui, app);
        });
    CentralPanel::default()
        .frame(panel_frame(palette).inner_margin(Margin {
            top: 0,
            ..Margin::same(8)
        }))
        .show(ui, |ui| repositories::show(ui, app));
    branches.response.rect
}

pub fn show(ui: &mut Ui, app: &mut SannyGitApp) {
    crate::i18n::activate(app.settings.preferences.language);
    #[cfg(target_os = "windows")]
    crate::native_window::repair_root_focus(ui.ctx(), app.modal_dialog_open());
    // Rows that are scrolled out of view do not rebuild their menu. Close any
    // open context menu here before the panels paint.
    controls::popup_menu::dismiss_on_focus_loss(ui.ctx());
    branches::pick_pending_tag_patch(ui.ctx(), app);
    if app.modal_dialog_open() {
        ui.disable();
    }
    // Keep dense panel rows compact without truncating floating tooltips.
    ui.style_mut().wrap_mode = Some(eframe::egui::TextWrapMode::Truncate);
    let context = ui.ctx().clone();
    let palette = app.palette();
    toolbar::show(ui, app);
    settings::show(ui, app);
    if !app.workspace.background_progress_only {
        repository_dialogs::show(ui, app);
        stash::show(ui.ctx(), app);
        discard::show(ui.ctx(), app);
        diff_actions::show(ui.ctx(), app);
        ignore::show(ui.ctx(), app);
        ref_management::show(ui.ctx(), app);
        merge::show(ui.ctx(), app);
        merge::show_abort(ui.ctx(), app);
        commit_revert::show(ui.ctx(), app);
        push_up_to::show(ui.ctx(), app);
        conflict::show(ui.ctx(), app);
    }
    welcome(ui, app);
    about::show(ui.ctx(), app);
    status_bar::show(ui, app);

    // Outer margins are transparent. Paint the complete workspace first so
    // resize gutters never expose the native window's clear color.
    ui.painter()
        .rect_filled(ui.available_rect_before_wrap(), 0.0, palette.background);

    Panel::left("working_tree.v3.sidebar")
        .resizable(true)
        .show_separator_line(false)
        .default_size((context.content_rect().width() * 0.17).clamp(200.0, 270.0))
        .size_range(190.0..=(ui.available_width() - 740.0).max(190.0))
        .frame(
            Frame::new()
                .fill(palette.background)
                .inner_margin(Margin {
                    left: PANEL_GAP,
                    right: 0,
                    top: PANEL_GAP,
                    bottom: PANEL_GAP,
                })
                .outer_margin(Margin {
                    right: PANEL_GAP,
                    ..Margin::ZERO
                }),
        )
        .show(ui, |ui| {
            ui.take_available_space();
            sidebar_contents(ui, app);
        });

    if app.settings.interface_style == crate::theme::InterfaceStyle::Modern {
        modern_workspace(ui, app);
        if !app.settings.settings_window.open
            && (context.embed_viewports()
                || (!app.history_window().commit_details_open
                    && !app.dialogs.about_dialog
                    && !app.conflict_solver_open()))
        {
            show_errors(ui, app);
        }
        return;
    }

    CentralPanel::default()
        .frame(Frame::new().fill(palette.background).inner_margin(Margin {
            left: 0,
            right: PANEL_GAP,
            top: PANEL_GAP,
            bottom: PANEL_GAP,
        }))
        .show(ui, |ui| {
            Panel::bottom("working_tree.v3.journal")
                .resizable(true)
                .show_separator_line(false)
                .default_size(180.0)
                .size_range(150.0..=(ui.available_height() - 380.0).max(150.0))
                .frame(panel_frame(palette))
                .show(ui, |ui| {
                    ui.take_available_space();
                    journal::show(ui, app);
                });
            Panel::top("working_tree.v3.files")
                .resizable(true)
                .show_separator_line(false)
                .default_size((context.content_rect().height() * 0.38).max(300.0))
                .size_range(180.0..=(ui.available_height() - 160.0).max(180.0))
                .frame(Frame::new().fill(palette.background).inner_margin(Margin {
                    bottom: PANEL_GAP,
                    ..Margin::ZERO
                }))
                .show(ui, |ui| {
                    ui.take_available_space();
                    Panel::right("working_tree.v3.commit")
                        .resizable(true)
                        .show_separator_line(false)
                        .default_size(ui.available_width() * 0.29)
                        .size_range(260.0..=(ui.available_width() - 310.0).max(260.0))
                        .frame(panel_frame(palette).outer_margin(Margin {
                            left: PANEL_GAP,
                            ..Margin::ZERO
                        }))
                        .show(ui, |ui| {
                            ui.take_available_space();
                            commit_panel::show(ui, app);
                        });
                    CentralPanel::default()
                        .frame(panel_frame(palette))
                        .show(ui, |ui| changes::show(ui, app));
                });
            CentralPanel::default()
                .frame(panel_frame(palette).outer_margin(Margin {
                    bottom: PANEL_GAP,
                    ..Margin::ZERO
                }))
                .show(ui, |ui| diff_view::show(ui, app));
        });
    if !app.settings.settings_window.open
        && (context.embed_viewports()
            || (!app.history_window().commit_details_open
                && !app.dialogs.about_dialog
                && !app.conflict_solver_open()))
    {
        show_errors(ui, app);
    }
}

fn welcome(ui: &mut Ui, app: &mut SannyGitApp) {
    use crate::app::WelcomeAction;
    use eframe::egui::{Button, RichText, ScrollArea};

    if !app.dialogs.welcome_open {
        return;
    }
    if app.repository_list.repositories.is_empty()
        && app.dialogs.welcome_action == WelcomeAction::Reopen
    {
        app.dialogs.welcome_action = WelcomeAction::Add;
    }
    if !app.repository_list.repositories.iter().any(|repository| {
        app.dialogs.welcome_repository.as_deref() == Some(repository.path.as_str())
    }) {
        app.dialogs.welcome_repository = app
            .repository_list
            .repositories
            .first()
            .map(|repository| repository.path.clone());
    }
    let palette = app.palette();
    let busy = app.busy();
    let mut accept = false;
    dialog_style::DialogScaffold::new("application.welcome", 640.0).header("What do you want to do?", "Select whether to open or create a local repository, clone a remote repository, or reopen a previously used repository.", controls::icons::Icon::Repository).show(ui.ctx(), palette, |ui| {
        dialog_style::section(ui, palette.header, Margin::same(18), |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.add_enabled_ui(!busy, |ui| {
                ui.radio_value(
                    &mut app.dialogs.welcome_action,
                    WelcomeAction::Add,
                    crate::i18n::tr_msg("Add an existing local or create a new repository"),
                );
                ui.radio_value(
                    &mut app.dialogs.welcome_action,
                    WelcomeAction::Clone,
                    crate::i18n::tr_msg("Clone existing repository"),
                );
                ui.add_enabled_ui(!app.repository_list.repositories.is_empty(), |ui| {
                    ui.radio_value(
                        &mut app.dialogs.welcome_action,
                        WelcomeAction::Reopen,
                        crate::i18n::tr_msg("Reopen previously used repository:"),
                    );
                })
                .response
                .on_disabled_hover_text(crate::i18n::tr_msg("No previously used repositories. Open or clone a repository first."));
                controls::tree_indent(ui, "welcome.repositories.indent", |ui| {
                    Frame::new()
                        .fill(palette.editor)
                        .stroke((1.0, palette.border))
                        .inner_margin(2)
                        .show(ui, |ui| {
                            ScrollArea::vertical()
                                .id_salt("welcome.repositories")
                                .max_height(176.0)
                                .min_scrolled_height(176.0)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 0.0;
                                    if app.repository_list.repositories.is_empty() {
                                        ui.label(RichText::new(crate::i18n::tr_msg("No previously used repositories")).color(palette.muted));
                                    }
                                    for repository in &app.repository_list.repositories {
                                        ui.push_id(&repository.path, |ui| {
                                            let selected = app.dialogs.welcome_action == WelcomeAction::Reopen
                                                && app.dialogs.welcome_repository.as_deref() == Some(repository.path.as_str());
                                            let response = ui.add_sized(
                                                [ui.available_width(), 24.0],
                                                Button::selectable(selected, (
                                                    RichText::new(&repository.name),
                                                    RichText::new(format!("({})", repository.path)).color(palette.muted),
                                                    eframe::egui::Atom::grow(),
                                                )).gap(5.0).truncate(),
                                            ).on_hover_text(&repository.path);
                                            if response.clicked() {
                                                app.dialogs.welcome_action = WelcomeAction::Reopen;
                                                app.dialogs.welcome_repository = Some(repository.path.clone());
                                            }
                                            accept |= response.double_clicked();
                                        });
                                    }
                                });
                        });
                });
            });
        });
        dialog_style::section(ui, palette.header, Margin::symmetric(18, 12), |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(
                    &mut app.settings.preferences.show_welcome,
                    crate::i18n::tr_msg("Show this dialog if no repository was opened"),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let can_accept = !busy && (app.dialogs.welcome_action != WelcomeAction::Reopen
                        || app.dialogs.welcome_repository.is_some());
                    accept |= ui.add_enabled(can_accept, dialog_style::primary("OK", palette)).dialog_accept();
                    if ui.add(dialog_style::button("Close")).dialog_cancel() {
                        app.dialogs.welcome_open = false;
                    }
                });
            });
        });
    });
    if accept && !busy {
        app.dialogs.welcome_open = false;
        match app.dialogs.welcome_action {
            WelcomeAction::Add => app.repository_list.open_dialog = true,
            WelcomeAction::Clone => {
                app.handle_menu_action(crate::menu::MenuAction::Clone, ui.ctx())
            }
            WelcomeAction::Reopen => {
                if let Some(path) = app.dialogs.welcome_repository.clone() {
                    app.open_repository(path);
                }
            }
        }
    }
}

// Separate panel IDs preserve each style's user-adjusted split positions.
fn modern_workspace(ui: &mut Ui, app: &mut SannyGitApp) {
    let palette = app.palette();
    CentralPanel::default()
        .frame(Frame::new().fill(palette.background).inner_margin(Margin {
            left: 0,
            right: PANEL_GAP,
            top: PANEL_GAP,
            bottom: PANEL_GAP,
        }))
        .show(ui, |ui| {
            workspace::show(ui, app);
        });
}

/// Show errors above every other dialog in the active viewport.
fn show_errors(ui: &mut Ui, app: &mut SannyGitApp) {
    app.collect_errors();
    let palette = app.palette();
    if let Some(error) = app.workspace.error_dialogs.pending.front().cloned() {
        let (summary, details) = error
            .split_once("\n\nGit diagnostic:\n")
            .map_or((error.as_str(), None), |(summary, details)| {
                (summary, Some(details.trim_end()))
            });
        let mut dismiss = false;
        dialog_style::DialogScaffold::new("application.error", 460.0)
            .header(
                "Attention required",
                "The operation could not be completed.",
                controls::icons::Icon::Warning,
            )
            .show(ui.ctx(), palette, |ui| {
                dialog_style::section(ui, palette.panel, Margin::same(18), |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    eframe::egui::ScrollArea::vertical()
                        .id_salt("application.error.message")
                        .max_height(240.0)
                        .show(ui, |ui| {
                            ui.add(eframe::egui::Label::new(summary).wrap().selectable(true));
                            if let Some(details) = details {
                                ui.add_space(12.0);
                                ui.label(crate::i18n::tr_msg("Git details"));
                                ui.add_space(4.0);
                                eframe::egui::Frame::new()
                                    .fill(palette.header)
                                    .stroke((1.0, palette.border))
                                    .inner_margin(8)
                                    .show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        ui.add(
                                            eframe::egui::Label::new(
                                                eframe::egui::RichText::new(details).monospace(),
                                            )
                                            .wrap()
                                            .selectable(true),
                                        );
                                    });
                            }
                        });
                });
                dialog_style::section(ui, palette.header, Margin::symmetric(18, 12), |ui| {
                    dialog_style::button_row(ui, |ui| {
                        if ui.add(dialog_style::primary("OK", palette)).dialog_close() {
                            dismiss = true;
                        }
                    });
                });
            });
        if dismiss {
            app.dismiss_error();
        }
    }
}

#[cfg(test)]
mod tests;
