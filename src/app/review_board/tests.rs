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
        author_avatar_url: None,
        author_association: None,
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
            base_url: None,
            server_id: None,
            username: None,
        });
        board.selected = None;
    }
    app.review_board_post_comment(&ctx);
    app.review_board_merge(&ctx);
    assert!(!app.dialogs.review_board.as_ref().unwrap().running_action());

    app.close_review_board();
    assert!(app.dialogs.review_board.is_none());

    // Poll unsupported remote, then browser-only Bitbucket remote on the same repo.
    app.open_review_board(&ctx);
    wait_until(&mut app, &ctx, |app| {
        app.dialogs
            .review_board
            .as_ref()
            .is_some_and(|b| !b.loading_list())
    });
    assert!(app.workspace.error.is_some());

    repo.git(&[
        "remote",
        "add",
        "origin",
        "https://dev.azure.com/org/team/_git/project.git",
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
    assert_eq!(target.provider, Provider::Azure);
    assert!(!target.supports_integrated_api());

    // Poll action_worker (comment_posted, pr_merged, review.* error, plain error),
    // list_reader (Ok with PRs, Err), and comments_reader (Ok, Err).
    let gh_target = Target {
        provider: Provider::GitHub,
        owner: "org".into(),
        repo: "repo".into(),
        base_url: None,
        server_id: None,
        username: None,
    };
    let wait_poll = |app: &mut SannyGitApp| {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            app.poll_review_board(&ctx);
            let b = app.dialogs.review_board.as_ref().unwrap();
            if b.action_worker.is_none() && b.list_reader.is_none() && b.comments_reader.is_none() {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("timed out polling review board task");
    };

    // 1. list_reader Ok with 1 PR
    if let Some(board) = app.dialogs.review_board.as_mut() {
        let t = gh_target.clone();
        board.list_reader = Some(
            TaskHandle::spawn("test-list", None, None, move |_| {
                Ok((t, vec![sample_pr(7)], true))
            })
            .unwrap(),
        );
    }
    wait_poll(&mut app);
    assert_eq!(app.dialogs.review_board.as_ref().unwrap().selected, Some(0));

    // 2. comments_reader Ok + Err
    if let Some(board) = app.dialogs.review_board.as_mut() {
        board.pending_comments = None;
        board.comments_reader = Some(
            TaskHandle::spawn("test-comments-ok", None, None, |_| {
                Ok((
                    7,
                    vec![ReviewComment {
                        author: "bob".into(),
                        author_avatar_url: None,
                        author_association: None,
                        review_state: None,
                        file_context: None,
                        body: "LGTM".into(),
                        created_at: "2026-12-16".into(),
                    }],
                ))
            })
            .unwrap(),
        );
    }
    wait_poll(&mut app);
    assert_eq!(app.dialogs.review_board.as_ref().unwrap().comments.len(), 1);

    if let Some(board) = app.dialogs.review_board.as_mut() {
        board.comments_reader = Some(
            TaskHandle::spawn("test-comments-err", None, None, |_| {
                Err("review.network_error".into())
            })
            .unwrap(),
        );
    }
    wait_poll(&mut app);

    // 3. action_worker: comment_posted, pr_merged, Err("review.*"), Err("plain")
    for res in [
        Ok("review.comment_posted"),
        Ok("review.pr_merged"),
        Err("review.network_error".into()),
        Err("plain failure".into()),
    ] {
        if let Some(board) = app.dialogs.review_board.as_mut() {
            board.comment_draft = "hi".into();
            board.pending_list = false;
            board.pending_comments = None;
            board.action_worker =
                Some(TaskHandle::spawn("test-action", None, None, move |_| res).unwrap());
        }
        wait_poll(&mut app);
    }
}
