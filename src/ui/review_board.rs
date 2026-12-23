mod badges;
mod cards;
mod details;
pub(crate) mod markdown;
mod markdown_images;
mod panels;
mod toolbar;

use crate::{
    app::SannyGitApp,
    i18n,
    menu::MenuAction,
    review::{MergeMethod, PrStateFilter, Target},
    window_size::{self, WindowKind},
};
use eframe::egui::{self, Id, Key, Modifiers, Ui, ViewportCommand};

const ROW_HEIGHT: f32 = 26.0;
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
    let mut action = BoardAction::None;

    handle_keyboard(ui, app, &mut action);
    toolbar::show(ui, app, palette, &mut action);
    panels::pr_list(ui, app, palette, &mut action);
    details::pr_details(ui, app, palette, &mut action);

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

fn handle_keyboard(ui: &mut Ui, app: &SannyGitApp, action: &mut BoardAction) {
    let Some(board) = app.dialogs.review_board.as_ref() else {
        return;
    };
    if ui.ctx().egui_wants_keyboard_input() {
        return;
    }
    let reload = !board.loading_list()
        && ui.input_mut(|i| {
            i.consume_key(Modifiers::NONE, Key::F5) || i.consume_key(Modifiers::COMMAND, Key::R)
        });
    if reload {
        *action = BoardAction::Reload;
        return;
    }
    let visible = panels::filtered_indices(board);
    if visible.is_empty() {
        return;
    }
    let step = ui.input_mut(|i| {
        if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
            Some(1isize)
        } else if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
            Some(-1isize)
        } else {
            None
        }
    });
    if let Some(delta) = step {
        let current_pos = board
            .selected
            .and_then(|sel| visible.iter().position(|&idx| idx == sel));
        let next_pos = match current_pos {
            Some(pos) => (pos as isize + delta).clamp(0, visible.len() as isize - 1) as usize,
            None => 0,
        };
        let target = visible[next_pos];
        if board.selected != Some(target) {
            *action = BoardAction::Select(target);
        }
    }
}

#[cfg(test)]
mod tests;
