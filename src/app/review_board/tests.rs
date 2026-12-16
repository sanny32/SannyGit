use super::*;
use crate::{
    clone_source::Provider,
    review::{PullRequest, Target},
    test_support::TempRepo,
    theme::ThemeChoice,
};
use std::time::{Duration, Instant};

fn sample_pr(number: u64) -> PullRequest {
    PullRequest {
        number,
        title: format!("PR #{number}"),
        state: "open".into(),
        author: "alice".into(),
        head_branch: "feature".into(),
        base_branch: "main".into(),
        draft: false,
        body: "Description".into(),
        html_url: format!("https://github.com/org/repo/pull/{number}"),
        updated_at: "2026-12-16T10:00:00Z".into(),
    }
}

fn wait_until(app: &mut SannyGitApp, ctx: &Context, pred: impl Fn(&SannyGitApp) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        app.poll_review_board(ctx);
        if pred(app) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("timed out waiting for review board state");
}

#[test]
fn open_select_reload_and_close_review_board_state_transitions() {
    let ctx = Context::default();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);

    // Without an open repository, open_review_board is a no-op.
    app.open_review_board(&ctx);
    assert!(app.dialogs.review_board.is_none());

    // Early returns when board is closed.
    app.review_board_reload();
    app.review_board_select(0);
    app.review_board_post_comment(&ctx);
    app.review_board_merge(&ctx);
    app.poll_review_board(&ctx);

    // Open a real temp repository.
    let repo = TempRepo::new();
    app.repository_list.repositories = vec![crate::models::Repository {
        name: "test".into(),
        path: repo.0.to_string_lossy().into_owned(),
    }];
    app.repository_list.selected_repository = 0;
    app.open_review_board(&ctx);
    let board = app.dialogs.review_board.as_ref().expect("board opened");
    assert!(board.loading_list());
    assert!(!board.loading_comments());
    assert!(!board.running_action());

    // Reload resets pending_list and clears status.
    if let Some(board) = app.dialogs.review_board.as_mut() {
        board.pending_list = false;
        board.status_message = Some("old".into());
    }
    app.review_board_reload();
    let board = app.dialogs.review_board.as_ref().unwrap();
    assert!(board.pending_list);
    assert!(board.status_message.is_none());

    // Populate PRs and test selection switching.
    if let Some(board) = app.dialogs.review_board.as_mut() {
        board.pending_list = false;
        board.pulls = vec![sample_pr(1), sample_pr(2)];
        board.comments_for = Some(1);
    }
    app.review_board_select(0);
    assert_eq!(app.dialogs.review_board.as_ref().unwrap().selected, Some(0));
    assert_eq!(
        app.dialogs.review_board.as_ref().unwrap().pending_comments,
        None
    );

    app.review_board_select(1);
    let board = app.dialogs.review_board.as_ref().unwrap();
    assert_eq!(board.selected, Some(1));
    assert_eq!(board.pending_comments, Some(2));
    assert!(board.loading_comments());

    // Guard clauses on post_comment and merge when target/draft missing.
    app.review_board_post_comment(&ctx);
    assert!(!app.dialogs.review_board.as_ref().unwrap().running_action());

    if let Some(board) = app.dialogs.review_board.as_mut() {
        board.comment_draft = "hello".into();
        board.target = None;
    }
    app.review_board_post_comment(&ctx);
    app.review_board_merge(&ctx);
    assert!(!app.dialogs.review_board.as_ref().unwrap().running_action());

    if let Some(board) = app.dialogs.review_board.as_mut() {
        board.target = Some(Target {
            provider: Provider::GitHub,
            owner: "org".into(),
            repo: "repo".into(),
        });
        board.selected = None;
    }
    app.review_board_post_comment(&ctx);
    app.review_board_merge(&ctx);
    assert!(!app.dialogs.review_board.as_ref().unwrap().running_action());

    app.close_review_board();
    assert!(app.dialogs.review_board.is_none());
}

#[test]
fn poll_review_board_handles_unsupported_remote_and_browser_only_provider() {
    let ctx = Context::default();
    let repo = TempRepo::new();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = vec![crate::models::Repository {
        name: "test".into(),
        path: repo.0.to_string_lossy().into_owned(),
    }];
    app.repository_list.selected_repository = 0;

    // No remote -> unsupported error reported cleanly.
    app.open_review_board(&ctx);
    wait_until(&mut app, &ctx, |app| {
        app.dialogs
            .review_board
            .as_ref()
            .is_some_and(|b| !b.loading_list())
    });
    assert!(app.workspace.error.is_some());

    // Add a Bitbucket remote (browser-only, no network call).
    repo.git(&[
        "remote",
        "add",
        "origin",
        "https://bitbucket.org/team/project.git",
    ]);
    app.workspace.error = None;
    app.review_board_reload();
    wait_until(&mut app, &ctx, |app| {
        app.dialogs
            .review_board
            .as_ref()
            .is_some_and(|b| b.target.is_some())
    });
    let target = app
        .dialogs
        .review_board
        .as_ref()
        .unwrap()
        .target
        .as_ref()
        .unwrap();
    assert_eq!(target.provider, Provider::Bitbucket);
    assert!(!target.supports_integrated_api());
}
