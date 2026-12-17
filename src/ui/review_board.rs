use crate::{
    app::SannyGitApp,
    i18n,
    menu::MenuAction,
    review::{MergeMethod, PrStateFilter, Target},
    ui::controls::icons::Icon,
    window_size::{self, WindowKind},
};
use eframe::egui::{
    self, CentralPanel, ComboBox, Frame, Id, Margin, Panel, RichText, ScrollArea, Sense, TextStyle,
    Ui, ViewportCommand,
};

const ROW_HEIGHT: f32 = 24.0;
const DEFAULT_SIZE: egui::Vec2 = egui::Vec2::new(1200.0, 800.0);
const MIN_SIZE: egui::Vec2 = egui::Vec2::new(1100.0, 700.0);

#[derive(Default)]
enum BoardAction {
    #[default]
    None,
    Reload,
    Select(usize),
    CreatePr,
    Configure,
    OpenUrl(String),
    PostComment,
    Merge,
}

pub(super) fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let Some(board) = app.dialogs.review_board.as_mut() else {
        return;
    };
    let title = i18n::tr_key("review.board_title");
    let id = crate::branding::dialog_viewport(ctx, "sannygit.review_board");
    if ctx.embed_viewports() {
        let mut open = true;
        egui::Window::new(title)
            .id(Id::unique(("sannygit.review_board", "embedded")))
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .open(&mut open)
            .default_size([1000.0, 600.0])
            .min_size([900.0, 540.0])
            .max_size(ctx.content_rect().size() - egui::Vec2::splat(40.0))
            .show(ctx, |ui| {
                ui.take_available_space();
                contents(ui, app);
            });
        if !open {
            close(ctx, app);
        }
        return;
    }

    let geometry = board.initial_window_geometry.get_or_insert_with(|| {
        window_size::initial_centered_geometry(
            ctx,
            &app.settings.window_sizes,
            WindowKind::ReviewBoard,
            DEFAULT_SIZE,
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
        if let Some(board) = &mut app.dialogs.review_board {
            board.focused = focused;
        }
        super::review::show_over_board(ui, app, contents);
        if let Some(board) = &mut app.dialogs.review_board {
            if board.revealed {
                window_size::record(
                    ui.ctx(),
                    &mut app.settings.window_sizes,
                    WindowKind::ReviewBoard,
                    MIN_SIZE,
                );
            } else {
                board.revealed = true;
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
            .review_board
            .as_ref()
            .is_some_and(|board| board.revealed)
    {
        window_size::record(
            ctx,
            &mut app.settings.window_sizes,
            WindowKind::ReviewBoard,
            MIN_SIZE,
        );
    }
    app.close_review_board();
    if !ctx.embed_viewports() {
        #[cfg(target_os = "windows")]
        crate::native_window::cancel_first_presentation(ctx);
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
}

fn filter_label(filter: PrStateFilter) -> String {
    match filter {
        PrStateFilter::Open => i18n::tr_key("review.state_open"),
        PrStateFilter::Closed => i18n::tr_key("review.state_closed"),
        PrStateFilter::All => i18n::tr_key("review.state_all"),
    }
}

fn merge_method_label(method: MergeMethod) -> String {
    match method {
        MergeMethod::Merge => i18n::tr_key("review.merge_commit"),
        MergeMethod::Squash => i18n::tr_key("review.merge_squash"),
        MergeMethod::Rebase => i18n::tr_key("review.merge_rebase"),
    }
}

fn contents(ui: &mut Ui, app: &mut SannyGitApp) {
    let palette = app.palette();
    let modern = app.settings.interface_style == crate::theme::InterfaceStyle::Modern;
    let toolbar_height = if modern { 68.0 } else { 56.0 };
    let mut action = BoardAction::None;

    Panel::top("review_board.toolbar")
        .exact_size(toolbar_height)
        .frame(
            Frame::new()
                .fill(palette.header)
                .inner_margin(Margin::symmetric(8, 4)),
        )
        .show(ui, |ui| {
            let Some(board) = app.dialogs.review_board.as_mut() else {
                return;
            };
            ui.horizontal_centered(|ui| {
                if modern {
                    super::toolbar::brand(ui, palette);
                    ui.add_space(12.0);
                }
                let font_size = TextStyle::Body.resolve(ui.style()).size;
                let cap = |key| i18n::tr_key(key).trim_end_matches('…').to_owned();
                let tool_btn =
                    |ui: &mut Ui, icon: Icon, caption: String, enabled: bool, selected: bool| {
                        let w = super::toolbar::action_button_width(ui, &caption, font_size);
                        super::toolbar::toolbar_button(
                            ui,
                            (&caption, font_size, Some(caption.clone())),
                            enabled,
                            palette,
                            w,
                            selected,
                            |ui, rect, color| {
                                super::controls::icons::image(icon, color, rect.width())
                                    .paint_at(ui, rect);
                            },
                        )
                        .clicked()
                    };
                if tool_btn(
                    ui,
                    Icon::Fetch,
                    cap("review.refresh"),
                    !board.loading_list(),
                    false,
                ) {
                    action = BoardAction::Reload;
                }
                if tool_btn(ui, Icon::GitPullRequest, cap("review.create"), true, false) {
                    action = BoardAction::CreatePr;
                }
                if tool_btn(ui, Icon::Settings, cap("review.configure"), true, false) {
                    action = BoardAction::Configure;
                }
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);
                for (state, icon) in [
                    (PrStateFilter::Open, Icon::GitPullRequest),
                    (PrStateFilter::Closed, Icon::GitPullRequestClosed),
                    (PrStateFilter::All, Icon::List),
                ] {
                    if tool_btn(ui, icon, filter_label(state), true, board.filter == state)
                        && board.filter != state
                    {
                        board.filter = state;
                        action = BoardAction::Reload;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if let Some(target) = &board.target {
                        ui.label(
                            RichText::new(format!("{}/{}", target.owner, target.repo))
                                .color(palette.muted),
                        );
                        ui.label(
                            RichText::new(target.provider_name())
                                .strong()
                                .color(palette.accent),
                        );
                    }
                    if let Some(status) = &board.status_message {
                        ui.label(RichText::new(status).color(palette.muted));
                    }
                });
            });
        });

    Panel::top("review_board.list")
        .resizable(true)
        .default_size(200.0)
        .size_range(120.0..=380.0)
        .frame(
            Frame::new()
                .fill(palette.panel)
                .stroke((1.0, palette.border))
                .inner_margin(Margin::ZERO),
        )
        .show(ui, |ui| {
            let Some(board) = app.dialogs.review_board.as_ref() else {
                return;
            };
            if board.loading_list() && board.pulls.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new(i18n::tr_key("review.loading_prs")).color(palette.muted),
                    );
                });
                return;
            }
            if let Some(target) = &board.target {
                if !target.supports_integrated_api() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(((ui.available_height() - 56.0) / 2.0).max(8.0));
                        ui.label(
                            RichText::new(i18n::tr_key("review.api_browser_only"))
                                .color(palette.muted),
                        );
                        ui.add_space(6.0);
                        if ui.button(i18n::tr_key("review.open_browser")).clicked() {
                            action = BoardAction::OpenUrl(target.web_url());
                        }
                    });
                    return;
                }
            }
            if board.pulls.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.label(RichText::new(i18n::tr_key("review.no_prs")).color(palette.muted));
                });
                return;
            }
            let mono = TextStyle::Monospace.resolve(ui.style());
            ScrollArea::vertical()
                .id_salt("review_board.prs.scroll")
                .auto_shrink([false, false])
                .show_rows(ui, ROW_HEIGHT, board.pulls.len(), |ui, range| {
                    for idx in range {
                        let pr = &board.pulls[idx];
                        let selected = board.selected == Some(idx);
                        let (rect, response) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), ROW_HEIGHT),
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
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.add_sized(
                                [54.0, ROW_HEIGHT],
                                egui::Label::new(
                                    RichText::new(format!("#{}", pr.number))
                                        .font(mono.clone())
                                        .color(palette.accent),
                                )
                                .selectable(false),
                            );
                            ui.add_sized(
                                [110.0, ROW_HEIGHT],
                                egui::Label::new(RichText::new(&pr.author).color(palette.muted))
                                    .selectable(false),
                            );
                            ui.add_sized(
                                [180.0, ROW_HEIGHT],
                                egui::Label::new(
                                    RichText::new(format!(
                                        "{} → {}",
                                        pr.head_branch, pr.base_branch
                                    ))
                                    .color(palette.muted),
                                )
                                .selectable(false),
                            );
                            let label = if pr.draft {
                                format!("[Draft] {}", pr.title)
                            } else {
                                pr.title.clone()
                            };
                            ui.add(
                                egui::Label::new(RichText::new(label).color(palette.text))
                                    .selectable(false),
                            );
                        });
                        if response.clicked() {
                            action = BoardAction::Select(idx);
                        }
                    }
                });
        });

    CentralPanel::default()
        .frame(Frame::new().fill(palette.panel).inner_margin(Margin::ZERO))
        .show(ui, |ui| {
            let Some(board) = app.dialogs.review_board.as_mut() else {
                return;
            };
            let Some(pr) = board.selected.and_then(|idx| board.pulls.get(idx)).cloned() else {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new(i18n::tr_key("review.select_pr_hint")).color(palette.muted),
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
                            RichText::new(format!("#{}", pr.number))
                                .monospace()
                                .strong()
                                .color(palette.accent),
                        );
                        ui.label(RichText::new(&pr.title).strong().color(palette.text));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if ui.button(i18n::tr_key("review.open_browser")).clicked() {
                                action = BoardAction::OpenUrl(pr.html_url.clone());
                            }
                            let can_merge = board.has_token
                                && !board.running_action()
                                && pr.state != "closed"
                                && pr.state != "merged";
                            if ui
                                .add_enabled(
                                    can_merge,
                                    super::controls::dialog_style::primary(
                                        "review.merge_pr",
                                        palette,
                                    ),
                                )
                                .clicked()
                            {
                                action = BoardAction::Merge;
                            }
                            ComboBox::from_id_salt("review_board.merge_method")
                                .selected_text(merge_method_label(board.merge_method))
                                .show_ui(ui, |ui| {
                                    for m in [
                                        MergeMethod::Merge,
                                        MergeMethod::Squash,
                                        MergeMethod::Rebase,
                                    ] {
                                        ui.selectable_value(
                                            &mut board.merge_method,
                                            m,
                                            merge_method_label(m),
                                        );
                                    }
                                });
                        });
                    });
                });

            Panel::bottom("review_board.comment_composer")
                .frame(
                    Frame::new()
                        .fill(palette.header)
                        .stroke((1.0, palette.border))
                        .inner_margin(Margin::symmetric(10, 6)),
                )
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let enabled = board.has_token && !board.running_action();
                        ui.add_enabled(
                            enabled,
                            super::controls::singleline(&mut board.comment_draft)
                                .id_salt("review_board.comment_input")
                                .desired_width((ui.available_width() - 130.0).max(160.0))
                                .hint_text(i18n::tr_key(if board.has_token {
                                    "review.comment_placeholder"
                                } else {
                                    "review.token_required"
                                })),
                        );
                        if ui
                            .add_enabled(
                                enabled && !board.comment_draft.trim().is_empty(),
                                egui::Button::new(i18n::tr_key("review.post_comment")),
                            )
                            .clicked()
                        {
                            action = BoardAction::PostComment;
                        }
                    });
                });

            ScrollArea::vertical()
                .id_salt("review_board.body_and_comments")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    Frame::new().inner_margin(Margin::same(10)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 8.0;
                        if !pr.body.trim().is_empty() {
                            ui.add(
                                egui::Label::new(RichText::new(&pr.body).color(palette.text))
                                    .wrap(),
                            );
                            ui.separator();
                        }
                        if board.loading_comments() {
                            ui.label(
                                RichText::new(i18n::tr_key("review.loading_comments"))
                                    .color(palette.muted),
                            );
                        } else if board.comments.is_empty() {
                            ui.label(
                                RichText::new(i18n::tr_key("review.no_comments"))
                                    .color(palette.muted),
                            );
                        } else {
                            for comment in &board.comments {
                                Frame::new()
                                    .fill(palette.panel_alt)
                                    .stroke((1.0, palette.border))
                                    .corner_radius(4)
                                    .inner_margin(Margin::same(8))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(&comment.author)
                                                    .strong()
                                                    .color(palette.text),
                                            );
                                            ui.label(
                                                RichText::new(&comment.created_at)
                                                    .color(palette.muted),
                                            );
                                        });
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&comment.body).color(palette.text),
                                            )
                                            .wrap(),
                                        );
                                    });
                            }
                        }
                    });
                });
        });

    match action {
        BoardAction::None => {}
        BoardAction::Reload => app.review_board_reload(),
        BoardAction::Select(idx) => app.review_board_select(idx),
        BoardAction::CreatePr => {
            app.handle_menu_action(MenuAction::ReviewCreatePullRequest, ui.ctx())
        }
        BoardAction::Configure => app.handle_menu_action(MenuAction::ReviewConfigure, ui.ctx()),
        BoardAction::OpenUrl(url) => {
            if let Err(err) = Target::open_url(&url) {
                app.workspace.error = Some(i18n::tr_key(&err));
            }
        }
        BoardAction::PostComment => app.review_board_post_comment(ui.ctx()),
        BoardAction::Merge => app.review_board_merge(ui.ctx()),
    }
}

#[cfg(test)]
mod tests;
