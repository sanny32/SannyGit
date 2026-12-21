use crate::{
    app::SannyGitApp,
    i18n,
    menu::MenuAction,
    models::RefKind,
    ui::controls::icons::Icon,
    window_size::{self, WindowKind},
};
use eframe::egui::{
    self, Align, CentralPanel, Frame, Id, Layout, Margin, Panel, RichText, ScrollArea, Sense,
    TextStyle, Ui, ViewportCommand,
};

const ROW_HEIGHT: f32 = 22.0;
const MIN_SIZE: egui::Vec2 = egui::Vec2::new(860.0, 520.0);

#[derive(Default)]
enum StandardAction {
    #[default]
    None,
    ToggleFavorite(String),
    Checkout(String),
    StartFeature,
    IntegrateMain(String),
    Pull,
    Push,
    PullRequests,
    OpenLog(String),
    Commit,
}

pub(super) fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let Some(window) = app.dialogs.standard_window.as_mut() else {
        return;
    };
    let title = i18n::tr_key("standard.title");
    let id = crate::branding::dialog_viewport(ctx, "sannygit.standard_window");
    if ctx.embed_viewports() {
        let size = ctx.content_rect().size() - egui::vec2(36.0, 55.0);
        let mut open = true;
        egui::Window::new(title)
            .id(Id::unique(("sannygit.standard_window", "embedded")))
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .open(&mut open)
            .fixed_size(size.max(egui::vec2(560.0, 380.0)))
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
            WindowKind::StandardWindow,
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
        if let Some(window) = &mut app.dialogs.standard_window {
            window.focused = focused;
        }
        if focused && app.has_error_dialog() {
            ui.disable();
        }
        contents(ui, app);
        if let Some(window) = &mut app.dialogs.standard_window {
            if window.revealed {
                window_size::record(
                    ui.ctx(),
                    &mut app.settings.window_sizes,
                    WindowKind::StandardWindow,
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
            .standard_window
            .as_ref()
            .is_some_and(|window| window.revealed)
    {
        window_size::record(
            ctx,
            &mut app.settings.window_sizes,
            WindowKind::StandardWindow,
            MIN_SIZE,
        );
    }
    app.close_standard_window();
    if !ctx.embed_viewports() {
        #[cfg(target_os = "windows")]
        crate::native_window::cancel_first_presentation(ctx);
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
}

fn contents(ui: &mut Ui, app: &mut SannyGitApp) {
    let palette = app.palette();
    let busy = app.busy();
    let current_branch = app.branches.current_branch.clone();
    let main_branch = app.standard_main_branch();
    let can_review = app.menu_action_enabled(MenuAction::ReviewPullRequests);
    let mut action = StandardAction::None;

    let modern = app.settings.interface_style == crate::theme::InterfaceStyle::Modern;
    let toolbar_height = if modern { 68.0 } else { 56.0 };
    Panel::top("standard.toolbar")
        .exact_size(toolbar_height)
        .frame(
            Frame::new()
                .fill(palette.header)
                .inner_margin(Margin::symmetric(8, 4)),
        )
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                if modern {
                    super::toolbar::brand(ui, palette);
                    ui.add_space(12.0);
                }
                let font_size = TextStyle::Body.resolve(ui.style()).size;
                let tool_btn = |ui: &mut Ui, icon: Icon, caption: String, enabled: bool| {
                    let w = super::toolbar::action_button_width(ui, &caption, font_size);
                    super::toolbar::action_button(
                        ui,
                        icon,
                        &caption,
                        caption.clone(),
                        enabled,
                        palette,
                        w,
                    )
                    .clicked()
                };
                let cap = |key| i18n::tr_key(key).trim_end_matches('…').to_owned();
                if tool_btn(ui, Icon::Pull, i18n::tr_key("toolbar.pull"), !busy) {
                    action = StandardAction::Pull;
                }
                if tool_btn(ui, Icon::Push, i18n::tr_key("toolbar.push"), !busy) {
                    action = StandardAction::Push;
                }
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);
                if tool_btn(ui, Icon::GitFork, cap("standard.start_feature"), !busy) {
                    action = StandardAction::StartFeature;
                }
                if let Some(main_name) = &main_branch {
                    let label = i18n::tr_args("standard.integrate_main", &[("branch", main_name)]);
                    if tool_btn(ui, Icon::GitMerge, label, !busy) {
                        action = StandardAction::IntegrateMain(main_name.clone());
                    }
                }
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);
                if tool_btn(
                    ui,
                    Icon::GitPullRequest,
                    cap("review.pull_requests"),
                    can_review,
                ) {
                    action = StandardAction::PullRequests;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(&current_branch)
                            .strong()
                            .color(palette.accent),
                    );
                });
            });
        });

    Panel::left("standard.branches")
        .resizable(true)
        .default_size(230.0)
        .size_range(180.0..=360.0)
        .frame(
            Frame::new()
                .fill(palette.panel)
                .stroke((1.0, palette.border))
                .inner_margin(Margin::same(8)),
        )
        .show(ui, |ui| {
            let local_branches: Vec<(String, bool)> = app
                .branches
                .entries
                .iter()
                .filter(|b| b.kind == RefKind::Local)
                .map(|b| (b.name.clone(), b.current))
                .collect();
            let Some(window) = app.dialogs.standard_window.as_ref() else {
                return;
            };
            ui.label(
                RichText::new(i18n::tr_key("standard.favorite_branches"))
                    .strong()
                    .color(palette.text),
            );
            ui.add_space(4.0);
            ScrollArea::vertical()
                .id_salt("standard.branches.scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let favs: Vec<&(String, bool)> = local_branches
                        .iter()
                        .filter(|(name, _)| window.favorite_branches.contains(name))
                        .collect();
                    if favs.is_empty() {
                        ui.label(
                            RichText::new(i18n::tr_key("standard.no_favorites"))
                                .color(palette.muted),
                        );
                    } else {
                        for (name, current) in favs {
                            ui.horizontal(|ui| {
                                if ui.small_button("★").clicked() {
                                    action = StandardAction::ToggleFavorite(name.clone());
                                }
                                let text = if *current {
                                    RichText::new(name).strong().color(palette.accent)
                                } else {
                                    RichText::new(name).color(palette.text)
                                };
                                if ui.add(egui::Button::new(text).frame(false)).clicked()
                                    && !*current
                                {
                                    action = StandardAction::Checkout(name.clone());
                                }
                            });
                        }
                    }
                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(i18n::tr_key("standard.all_branches"))
                            .strong()
                            .color(palette.muted),
                    );
                    ui.add_space(4.0);
                    for (name, current) in &local_branches {
                        let is_fav = window.favorite_branches.contains(name);
                        ui.horizontal(|ui| {
                            if ui.small_button(if is_fav { "★" } else { "☆" }).clicked() {
                                action = StandardAction::ToggleFavorite(name.clone());
                            }
                            let text = if *current {
                                RichText::new(name).strong().color(palette.accent)
                            } else {
                                RichText::new(name).color(palette.text)
                            };
                            if ui.add(egui::Button::new(text).frame(false)).clicked() && !*current {
                                action = StandardAction::Checkout(name.clone());
                            }
                        });
                    }
                });
        });

    Panel::bottom("standard.changes")
        .resizable(true)
        .default_size(150.0)
        .size_range(100.0..=320.0)
        .frame(
            Frame::new()
                .fill(palette.panel)
                .stroke((1.0, palette.border))
                .inner_margin(Margin::same(8)),
        )
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(
                    RichText::new(i18n::tr_key("standard.local_changes"))
                        .strong()
                        .color(palette.text),
                );
                let count = app.workspace.changes.len().to_string();
                ui.label(RichText::new(format!("({count})")).color(palette.muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let can_commit = app.commit_blocker().is_none();
                    if ui
                        .add_enabled(
                            can_commit,
                            super::controls::dialog_style::primary("Commit", palette),
                        )
                        .clicked()
                    {
                        action = StandardAction::Commit;
                    }
                    ui.add(
                        super::controls::singleline(&mut app.workspace.commit.message)
                            .id_salt("standard.commit_msg")
                            .desired_width(260.0)
                            .hint_text(i18n::tr_key("standard.commit_placeholder")),
                    );
                });
            });
            ui.add_space(4.0);
            if app.workspace.changes.is_empty() {
                ui.label(RichText::new(i18n::tr_key("standard.clean_tree")).color(palette.muted));
            } else {
                ScrollArea::vertical()
                    .id_salt("standard.changes.scroll")
                    .auto_shrink([false, false])
                    .show_rows(ui, ROW_HEIGHT, app.workspace.changes.len(), |ui, range| {
                        for idx in range {
                            let file = &app.workspace.changes[idx];
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                ui.label(
                                    RichText::new(file.kind.code())
                                        .monospace()
                                        .color(palette.accent),
                                );
                                ui.label(RichText::new(&file.path).color(palette.text));
                            });
                        }
                    });
            }
        });

    CentralPanel::default()
        .frame(Frame::new().fill(palette.panel).inner_margin(Margin::ZERO))
        .show(ui, |ui| {
            let Some(window) = app.dialogs.standard_window.as_mut() else {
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
                            RichText::new(i18n::tr_key("standard.my_history"))
                                .strong()
                                .color(palette.text),
                        );
                        ui.checkbox(
                            &mut window.my_history_only,
                            i18n::tr_key("standard.only_my_commits"),
                        );
                        ui.add_space(4.0);
                        ui.add(
                            super::controls::singleline(&mut window.filter)
                                .id_salt("standard.history.filter")
                                .desired_width(220.0)
                                .hint_text(i18n::tr_key("standard.filter_commits")),
                        );
                        if let Some(hash) = window.selected_commit.clone() {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button(i18n::tr_key("blame.open_in_log")).clicked() {
                                        action = StandardAction::OpenLog(hash);
                                    }
                                },
                            );
                        }
                    });
                });

            let filter_lower = window.filter.trim().to_lowercase();
            let filtered: Vec<usize> = app
                .workspace
                .history
                .commits
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    window.matches_me(&c.author, &c.email)
                        && (filter_lower.is_empty() || c.matches(&filter_lower))
                })
                .map(|(i, _)| i)
                .collect();

            if filtered.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new(i18n::tr_key("standard.no_commits")).color(palette.muted),
                    );
                });
                return;
            }
            let mono = TextStyle::Monospace.resolve(ui.style());
            ScrollArea::vertical()
                .id_salt("standard.history.scroll")
                .auto_shrink([false, false])
                .show_rows(ui, ROW_HEIGHT, filtered.len(), |ui, range| {
                    for row in range {
                        let commit = &app.workspace.history.commits[filtered[row]];
                        let selected = window.selected_commit.as_deref() == Some(&commit.hash);
                        let (rect, response) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), ROW_HEIGHT),
                            Sense::click(),
                        );
                        let bg = if selected {
                            palette.selection
                        } else if response.hovered() {
                            palette.hover
                        } else if row % 2 == 1 {
                            palette.panel_alt
                        } else {
                            palette.panel
                        };
                        ui.painter().rect_filled(rect, 0.0, bg);
                        let mut child = ui.new_child(
                            egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(8.0, 0.0))),
                        );
                        child.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            let short = commit.hash.get(..7).unwrap_or(&commit.hash);
                            ui.add_sized(
                                [66.0, ROW_HEIGHT],
                                egui::Label::new(
                                    RichText::new(short)
                                        .font(mono.clone())
                                        .color(palette.accent),
                                )
                                .selectable(false),
                            );
                            ui.add_sized(
                                [120.0, ROW_HEIGHT],
                                egui::Label::new(
                                    RichText::new(&commit.author).color(palette.muted),
                                )
                                .selectable(false),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&commit.message).color(palette.text),
                                )
                                .selectable(false),
                            );
                        });
                        if response.clicked() {
                            window.selected_commit = Some(commit.hash.clone());
                        }
                    }
                });
        });

    match action {
        StandardAction::None => {}
        StandardAction::ToggleFavorite(name) => {
            if let Some(window) = &mut app.dialogs.standard_window {
                if !window.favorite_branches.remove(&name) {
                    window.favorite_branches.insert(name);
                }
            }
        }
        StandardAction::Checkout(name) => {
            app.branches.selected_branch = format!("refs/heads/{name}");
            app.handle_menu_action(MenuAction::SwitchBranch, ui.ctx());
        }
        StandardAction::StartFeature => app.handle_menu_action(MenuAction::CreateBranch, ui.ctx()),
        StandardAction::IntegrateMain(branch) => {
            app.branches.selected_branch = format!("refs/heads/{branch}");
            app.handle_menu_action(MenuAction::Merge, ui.ctx());
        }
        StandardAction::Pull => app.handle_menu_action(MenuAction::Pull, ui.ctx()),
        StandardAction::Push => app.handle_menu_action(MenuAction::Push, ui.ctx()),
        StandardAction::PullRequests => {
            app.handle_menu_action(MenuAction::ReviewPullRequests, ui.ctx())
        }
        StandardAction::OpenLog(hash) => {
            app.open_ref_log(hash);
            super::journal::focus_history(ui.ctx());
        }
        StandardAction::Commit => app.handle_menu_action(MenuAction::Commit, ui.ctx()),
    }
}

#[cfg(test)]
mod tests;
