use super::*;
use crate::{
    app::RemoteDialog,
    remotes::{Operation, State},
    theme::{InterfaceStyle, ThemeChoice},
};

fn make_dialog(operation: Operation) -> RemoteDialog {
    RemoteDialog {
        operation,
        state: None,
        remote: String::new(),
        branch: String::new(),
        set_upstream: false,
        force_with_lease: false,
        dont_show_again: false,
        sync_order: Default::default(),
        pull: Default::default(),
        depth: Default::default(),
    }
}
use eframe::egui::{self, Context, Pos2, RawInput, Rect};
use std::cell::Cell;

fn render_depth(
    ctx: &Context,
    view: &RemoteUi<'_>,
    dialog: &mut RemoteDialog,
    busy: bool,
) -> (bool, bool) {
    let mut submit = false;
    let mut keep = true;
    let mut output = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(720.0, 520.0))),
            ..Default::default()
        },
        |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                depth_confirmation(ui, view, dialog, busy, &mut submit, &mut keep);
            });
        },
    );
    output.textures_delta.clear();
    (submit, keep)
}

#[test]
fn depth_confirmation_renders_fetch_more_and_set_depth_across_states() {
    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    let theme = ThemeChoice::Light;
    theme.apply_style(&ctx, InterfaceStyle::Modern);
    let palette = theme.palette();

    let make_view = |has_error: bool| RemoteUi {
        palette,
        current: true,
        has_error,
        status: "Fetching...",
        branch: "main",
        cancellable: true,
        cancel: Cell::new(false),
    };

    // 1. Loading state (state = None) for FetchMore and SetDepth.
    for op in [Operation::FetchMore, Operation::SetDepth] {
        let mut dialog = make_dialog(op);
        let view = make_view(false);
        render_depth(&ctx, &view, &mut dialog, false);
    }

    // 2. Error state and busy state.
    let mut dialog = make_dialog(Operation::SetDepth);
    dialog.state = Some(State {
        remotes: vec!["origin".into()],
        is_shallow: true,
        head_commit_count: Some(5),
        ..Default::default()
    });
    dialog.remote = "origin".into();
    dialog.depth.commits = "3".into();
    render_depth(&ctx, &make_view(true), &mut dialog, false);
    render_depth(&ctx, &make_view(false), &mut dialog, true);

    // 3. No remotes.
    dialog.state = Some(State::default());
    render_depth(&ctx, &make_view(false), &mut dialog, false);

    // 4. Full history (not shallow) with FetchMore and SetDepth + unshallow.
    let full_state = State {
        remotes: vec!["origin".into(), "upstream".into()],
        is_shallow: false,
        head_commit_count: None,
        ..Default::default()
    };
    let mut fetch_more = make_dialog(Operation::FetchMore);
    fetch_more.remote = "origin".into();
    fetch_more.state = Some(full_state.clone());
    render_depth(&ctx, &make_view(false), &mut fetch_more, false);

    let mut set_depth = make_dialog(Operation::SetDepth);
    set_depth.remote = "origin".into();
    set_depth.state = Some(full_state);
    set_depth.depth.unshallow = true;
    render_depth(&ctx, &make_view(false), &mut set_depth, false);

    // 5. SetDepth shortening vs invalid depth vs non-shortening.
    set_depth.depth.unshallow = false;
    set_depth.depth.commits = "0".into();
    render_depth(&ctx, &make_view(false), &mut set_depth, false);

    set_depth.depth.commits = "10".into();
    set_depth.state = Some(State {
        remotes: vec!["origin".into()],
        is_shallow: true,
        head_commit_count: Some(20),
        ..Default::default()
    });
    render_depth(&ctx, &make_view(false), &mut set_depth, false);

    set_depth.depth.commits = "50".into();
    render_depth(&ctx, &make_view(false), &mut set_depth, false);

    // 6. Shallow without head_commit_count + FetchMore unshallow.
    fetch_more.state = Some(State {
        remotes: vec!["origin".into()],
        is_shallow: true,
        head_commit_count: None,
        ..Default::default()
    });
    fetch_more.depth.commits = "10".into();
    render_depth(&ctx, &make_view(false), &mut fetch_more, false);

    fetch_more.depth.unshallow = true;
    render_depth(&ctx, &make_view(false), &mut fetch_more, false);
}
