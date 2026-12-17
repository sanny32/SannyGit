use super::*;
use crate::{
    app::review_board::ReviewBoardWindow,
    clone_source::Provider,
    review::{MergeMethod, PrStateFilter, PullRequest, ReviewComment, Target},
    theme::{InterfaceStyle, ThemeChoice},
};
use eframe::egui::{self, Context, Pos2, RawInput, Rect};

fn sample_pr(number: u64, draft: bool, state: &str, body: &str) -> PullRequest {
    PullRequest {
        number,
        title: format!("Pull request {number}"),
        state: state.into(),
        author: "alice".into(),
        head_branch: format!("feature/{number}"),
        base_branch: "main".into(),
        draft,
        body: body.into(),
        html_url: format!("https://github.com/sanny32/SannyGit/pull/{number}"),
        updated_at: "2026-12-16T10:00:00Z".into(),
    }
}

fn sample_target(provider: Provider) -> Target {
    Target {
        provider,
        owner: "sanny32".into(),
        repo: "SannyGit".into(),
    }
}

fn make_board() -> ReviewBoardWindow {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = vec![crate::models::Repository {
        name: "SannyGit".into(),
        path: ".".into(),
    }];
    app.repository_list.selected_repository = 0;
    app.open_review_board(&Context::default());
    app.dialogs
        .review_board
        .take()
        .expect("review board opened")
}

fn run_frame(ctx: &Context, app: &mut SannyGitApp) {
    let mut output = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1280.0, 820.0))),
            ..Default::default()
        },
        |ui| {
            show(ui.ctx(), app);
        },
    );
    output.textures_delta.clear();
}

#[test]
fn review_board_renders_all_states_and_styles() {
    for filter in [
        PrStateFilter::Open,
        PrStateFilter::Closed,
        PrStateFilter::All,
    ] {
        assert!(!filter_label(filter).is_empty());
    }
    for method in [MergeMethod::Merge, MergeMethod::Squash, MergeMethod::Rebase] {
        assert!(!merge_method_label(method).is_empty());
    }

    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);

    for (theme, style) in [
        (ThemeChoice::Light, InterfaceStyle::Modern),
        (ThemeChoice::Dark, InterfaceStyle::Classic),
    ] {
        theme.apply_style(&ctx, style);

        let mut app = SannyGitApp::with_theme(theme);
        app.settings.interface_style = style;

        // Closed state: early return.
        run_frame(&ctx, &mut app);

        // 1. Loading list state.
        let mut board = make_board();
        board.pending_list = true;
        board.status_message = Some("Loading...".into());
        app.dialogs.review_board = Some(board);
        run_frame(&ctx, &mut app);

        // 2. Browser-only provider (Bitbucket/Azure).
        let mut board = make_board();
        board.pending_list = false;
        board.target = Some(sample_target(Provider::Bitbucket));
        app.dialogs.review_board = Some(board);
        run_frame(&ctx, &mut app);

        // 3. Empty pull request list.
        let mut board = make_board();
        board.pending_list = false;
        board.target = Some(sample_target(Provider::GitHub));
        app.dialogs.review_board = Some(board);
        run_frame(&ctx, &mut app);

        // 4. Populated PRs with no selection.
        let mut board = make_board();
        board.pending_list = false;
        board.target = Some(sample_target(Provider::GitHub));
        board.pulls = vec![
            sample_pr(10, false, "open", "Summary of PR 10"),
            sample_pr(11, true, "closed", ""),
        ];
        board.selected = None;
        app.dialogs.review_board = Some(board);
        run_frame(&ctx, &mut app);

        // 5. Selected PR with loading comments and no token.
        if let Some(board) = app.dialogs.review_board.as_mut() {
            board.selected = Some(0);
            board.pending_comments = Some(10);
            board.has_token = false;
        }
        run_frame(&ctx, &mut app);

        // 6. Selected PR with no comments and token enabled.
        if let Some(board) = app.dialogs.review_board.as_mut() {
            board.pending_comments = None;
            board.has_token = true;
            board.comment_draft = "Looks good!".into();
            board.merge_method = MergeMethod::Squash;
        }
        run_frame(&ctx, &mut app);

        // 7. Selected PR with comments rendered.
        if let Some(board) = app.dialogs.review_board.as_mut() {
            board.comments = vec![
                ReviewComment {
                    author: "bob".into(),
                    body: "Ship it!".into(),
                    created_at: "2026-12-16T11:00:00Z".into(),
                },
                ReviewComment {
                    author: "carol".into(),
                    body: "One small nit.".into(),
                    created_at: "2026-12-16T11:05:00Z".into(),
                },
            ];
        }
        run_frame(&ctx, &mut app);

        // 8. Close helper clears state.
        close(&ctx, &mut app);
        assert!(app.dialogs.review_board.is_none());
    }

    // Exercise native viewport path (non-embedded).
    let native_ctx = Context::default();
    crate::theme::install_fonts(&native_ctx);
    egui_extras::install_image_loaders(&native_ctx);
    native_ctx.set_embed_viewports(false);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.dialogs.review_board = Some(make_board());
    run_frame(&native_ctx, &mut app);
    close(&native_ctx, &mut app);
}
