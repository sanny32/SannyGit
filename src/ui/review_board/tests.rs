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
        author_avatar_url: None,
        author_association: Some("CONTRIBUTOR".into()),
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
        base_url: None,
        server_id: None,
        username: None,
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

        // 4. Populated PRs with no selection (including open, draft, merged, closed).
        let mut board = make_board();
        board.pending_list = false;
        board.target = Some(sample_target(Provider::GitHub));
        board.pulls = vec![
            sample_pr(
                10,
                false,
                "open",
                "## Summary\n\nFixes `i=0` export with **strict** checks.\n\n- Case A\n- Case B\n\n```\nctest -R exporter\n```\n\n> Note: regression covered.",
            ),
            sample_pr(11, true, "open", ""),
            sample_pr(12, false, "merged", "Already merged."),
            sample_pr(13, false, "closed", "Closed without merge."),
        ];
        board.selected = None;
        app.dialogs.review_board = Some(board);
        run_frame(&ctx, &mut app);

        // 4b. Non-matching search filter renders empty-filter hint.
        if let Some(board) = app.dialogs.review_board.as_mut() {
            board.filter_query = "no-such-pr-xyz".into();
        }
        run_frame(&ctx, &mut app);
        if let Some(board) = app.dialogs.review_board.as_mut() {
            board.filter_query.clear();
        }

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
                    author_avatar_url: None,
                    author_association: Some("OWNER".into()),
                    review_state: Some("CHANGES_REQUESTED".into()),
                    file_context: None,
                    body: "Ship it!".into(),
                    created_at: "2026-12-16T11:00:00Z".into(),
                },
                ReviewComment {
                    author: "alice".into(),
                    author_avatar_url: None,
                    author_association: Some("CONTRIBUTOR".into()),
                    review_state: None,
                    file_context: Some("src/main.rs:42".into()),
                    body: "One small nit.\n<img width=\"779\" height=\"483\" alt=\"shot\" src=\"not-a-url\" />".into(),
                    created_at: "2026-12-16T11:05:00Z".into(),
                },
                ReviewComment {
                    author: "bob".into(),
                    author_avatar_url: None,
                    author_association: Some("OWNER".into()),
                    review_state: Some("APPROVED".into()),
                    file_context: None,
                    body: String::new(),
                    created_at: "2026-12-16T11:10:00Z".into(),
                },
                ReviewComment {
                    author: "alice".into(),
                    author_avatar_url: None,
                    author_association: None,
                    review_state: Some("FORCE_PUSHED".into()),
                    file_context: None,
                    body: String::new(),
                    created_at: "2026-12-16T11:12:00Z".into(),
                },
                ReviewComment {
                    author: "bob".into(),
                    author_avatar_url: None,
                    author_association: None,
                    review_state: Some("MERGED".into()),
                    file_context: None,
                    body: "060b95e".into(),
                    created_at: "2026-12-16T11:15:00Z".into(),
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

#[test]
fn review_board_keeps_columns_header_and_composer_free_of_overlap_or_clipping() {
    let long_author = "very_long_repository_contributor_username";
    let long_head = "feature/extremely-long-branch-name-that-must-truncate";
    let long_title = "Implement a very long pull request title that must truncate cleanly instead of overlapping controls";
    let branch_pair = format!("{long_head} → main");

    for language in [
        crate::preferences::Language::English,
        crate::preferences::Language::Russian,
    ] {
        crate::i18n::activate(language);
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        ThemeChoice::Light.apply_style(&ctx, InterfaceStyle::Modern);

        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.settings.interface_style = InterfaceStyle::Modern;
        let mut board = make_board();
        board.pending_list = false;
        board.has_token = true;
        board.target = Some(sample_target(Provider::GitHub));
        board.pulls = vec![PullRequest {
            number: 4242,
            title: long_title.into(),
            state: "open".into(),
            author: long_author.into(),
            author_avatar_url: None,
            author_association: None,
            head_branch: long_head.into(),
            base_branch: "main".into(),
            draft: false,
            body: "Detailed pull request description.".into(),
            html_url: "https://github.com/sanny32/SannyGit/pull/4242".into(),
            updated_at: "2026-12-21T10:00:00Z".into(),
        }];
        board.selected = Some(0);
        board.comments = vec![ReviewComment {
            author: "reviewer".into(),
            author_avatar_url: None,
            author_association: None,
            review_state: Some("APPROVED".into()),
            file_context: None,
            body: "Looks clean and well structured.".into(),
            created_at: "2026-12-21T11:00:00Z".into(),
        }];
        app.dialogs.review_board = Some(board);

        let size = egui::vec2(1100.0, 700.0);
        let mut output = egui::FullOutput::default();
        for _ in 0..2 {
            output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                },
                |ui| contents(ui, &mut app),
            );
            output.textures_delta.clear();
        }

        let texts: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text) => Some(text),
                _ => None,
            })
            .collect();
        let find_all = |needle: &str| -> Vec<_> {
            texts
                .iter()
                .copied()
                .filter(|t| t.galley.job.text == needle)
                .collect()
        };

        // 1. PR list row cells stay single-line and strictly ordered left-to-right without overlap.
        let number_list = find_all("#4242")
            .into_iter()
            .min_by(|a, b| a.pos.y.total_cmp(&b.pos.y))
            .expect("list PR number");
        let author = find_all(long_author)
            .into_iter()
            .next()
            .expect("list author");
        let branch = find_all(&branch_pair)
            .into_iter()
            .next()
            .expect("list branch pair");
        let list_title = find_all(long_title)
            .into_iter()
            .min_by(|a, b| a.pos.y.total_cmp(&b.pos.y))
            .expect("list title");

        for cell in [number_list, author, branch, list_title] {
            assert_eq!(
                cell.galley.rows.len(),
                1,
                "PR list cell {:?} must stay single-line",
                cell.galley.job.text
            );
        }
        assert!(number_list.pos.x + number_list.galley.size().x <= author.pos.x + 0.5);
        assert!(author.pos.x + author.galley.size().x <= branch.pos.x + 0.5);
        assert!(branch.pos.x + branch.galley.size().x <= list_title.pos.x + 0.5);

        // 1b. Toolbar repo link stays right-aligned near the right edge.
        let repo_link = find_all("sanny32/SannyGit")
            .into_iter()
            .next()
            .expect("toolbar repo link");
        assert!(
            repo_link.pos.x > size.x - 220.0,
            "Toolbar repo link drifted left: x={} (width={})",
            repo_link.pos.x,
            size.x
        );

        // 1c. Updated column header stays right-aligned near the right edge.
        let updated_header_label = i18n::tr_key("review.col_updated");
        let updated_header = find_all(&updated_header_label)
            .into_iter()
            .next()
            .expect("Updated column header");
        assert!(
            updated_header.pos.x > size.x - 140.0,
            "Updated header drifted left: x={} (width={})",
            updated_header.pos.x,
            size.x
        );

        // 2. Detail header title stays single-line to the left of the action controls.
        let detail_title = find_all(long_title)
            .into_iter()
            .max_by(|a, b| a.pos.y.total_cmp(&b.pos.y))
            .expect("detail header title");
        assert_eq!(detail_title.galley.rows.len(), 1);
        let open_browser_label = i18n::tr_key("review.open_browser");
        let open_browser = find_all(&open_browser_label)
            .into_iter()
            .next()
            .expect("Open in Browser button");
        assert!(
            detail_title.pos.x + detail_title.galley.size().x < open_browser.pos.x,
            "Detail title overlapped action buttons ({language:?})"
        );
        assert!(open_browser.pos.x + open_browser.galley.size().x <= size.x);

        // 3. Post Comment button stays fully inside the viewport at the bottom and compact.
        let post_label = i18n::tr_key("review.post_comment");
        let post_button = find_all(&post_label)
            .into_iter()
            .next()
            .expect("Post Comment button");
        assert!(
            post_button.pos.x + post_button.galley.size().x <= size.x,
            "Post Comment button clipped at right edge ({language:?})"
        );
        assert!(
            size.y - post_button.pos.y <= 36.0,
            "Post Comment button must stay pinned to the bottom edge: post_button.y={} (height={})",
            post_button.pos.y,
            size.y
        );

        // 4. PR body sits strictly between detail header and comment composer.
        let body = find_all("Detailed pull request description.")
            .into_iter()
            .next()
            .expect("PR body");
        assert!(body.pos.y > detail_title.pos.y + detail_title.galley.size().y);
        assert!(body.pos.y + body.galley.size().y < post_button.pos.y);
    }
    crate::i18n::activate_english();
}

#[test]
fn review_board_filters_and_formats_timestamps() {
    let mut board = make_board();
    board.pulls = vec![
        sample_pr(18, false, "merged", "## Summary\nBody"),
        sample_pr(15, true, "open", ""),
        sample_pr(14, false, "closed", ""),
    ];
    assert_eq!(panels::filtered_indices(&board), vec![0, 1, 2]);

    board.filter_query = "#18".into();
    assert_eq!(panels::filtered_indices(&board), vec![0]);

    board.filter_query = "feature/15".into();
    assert_eq!(panels::filtered_indices(&board), vec![1]);

    board.filter_query = "nonexistent".into();
    assert!(panels::filtered_indices(&board).is_empty());

    let (short, full) = markdown::format_timestamp("2026-12-16T10:00:00Z");
    assert!(!short.is_empty());
    assert!(full.is_some());

    let (fallback, none_full) = markdown::format_timestamp("not-a-timestamp");
    assert_eq!(fallback, "not-a-timestamp");
    assert!(none_full.is_none());
}

#[test]
fn markdown_parses_html_and_markdown_images_and_validates_urls() {
    use crate::app::review_board::images::{decode_image_bytes, is_allowed_image_url};
    use markdown_images::{fit_image_size, split_segments, MarkdownImage, Segment};

    let github_html = r#"Here is an explanatory image: <img width="779" height="483" alt="omodsim_2026-03-14_20-15-31" src="https://github.com/user-attachments/assets/c76f20f9-91d7-4088-83c7-269a88777cf7" /> trailing text"#;
    let segments = split_segments(github_html);
    assert_eq!(
        segments,
        vec![
            Segment::Text("Here is an explanatory image: ".into()),
            Segment::Image(MarkdownImage {
                url: "https://github.com/user-attachments/assets/c76f20f9-91d7-4088-83c7-269a88777cf7".into(),
                alt: "omodsim_2026-03-14_20-15-31".into(),
                width: Some(779.0),
                height: Some(483.0),
            }),
            Segment::Text(" trailing text".into()),
        ]
    );

    let md = r#"See ![diagram](https://example.com/pic.png "Diagram title") now."#;
    let md_segments = split_segments(md);
    assert_eq!(
        md_segments,
        vec![
            Segment::Text("See ".into()),
            Segment::Image(MarkdownImage {
                url: "https://example.com/pic.png".into(),
                alt: "diagram".into(),
                width: None,
                height: None,
            }),
            Segment::Text(" now.".into()),
        ]
    );

    let fitted = fit_image_size(egui::vec2(1000.0, 500.0), 500.0, 420.0);
    assert_eq!(fitted, egui::vec2(500.0, 250.0));

    assert!(is_allowed_image_url(
        "https://github.com/user-attachments/assets/123"
    ));
    assert!(!is_allowed_image_url("http://github.com/a.png"));
    assert!(!is_allowed_image_url("http://localhost:8080/a.png"));
    assert!(!is_allowed_image_url("https://localhost:8080/a.png"));
    assert!(!is_allowed_image_url("https://127.0.0.1/a.png"));
    assert!(!is_allowed_image_url("https://[::1]/a.png"));
    assert!(!is_allowed_image_url(
        "https://169.254.169.254/latest/meta-data"
    ));
    assert!(!is_allowed_image_url("https://10.0.0.1/internal.png"));
    assert!(!is_allowed_image_url("https://192.168.1.5/internal.png"));
    assert!(!is_allowed_image_url("file:///etc/passwd"));
    assert!(!is_allowed_image_url("javascript:alert(1)"));
    assert!(!is_allowed_image_url("not-a-url"));

    // 1x1 transparent PNG bytes
    let tiny_png: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    let decoded = decode_image_bytes(tiny_png).expect("decode 1x1 png");
    assert_eq!(decoded.resolution(), [1, 1]);
    assert!(decode_image_bytes(b"not an image").is_none());
}

#[test]
fn review_board_remembers_list_splitter_height() {
    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    ThemeChoice::Light.apply_style(&ctx, InterfaceStyle::Modern);

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.settings.preferences.review_board_list_height = Some(310);
    let mut board = make_board();
    board.pending_list = false;
    board.target = Some(sample_target(Provider::GitHub));
    app.dialogs.review_board = Some(board);

    let size = egui::vec2(1100.0, 700.0);
    for _ in 0..2 {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                ..Default::default()
            },
            |ui| contents(ui, &mut app),
        );
        output.textures_delta.clear();
    }
    assert_eq!(app.settings.preferences.review_board_list_height, Some(310));

    // Locate the exact bottom edge of the top PR list panel and drag it down by 60 px.
    let list_bottom = ctx
        .data(|data| {
            data.iter_temp_by_type::<egui::PanelState>()
                .map(|state| state.outer_rect)
                .find(|rect| (rect.height() - 310.0).abs() < 4.0)
        })
        .expect("review_board.list panel state")
        .bottom();
    let start = Pos2::new(550.0, list_bottom);
    let end = Pos2::new(550.0, list_bottom + 60.0);
    let drag_steps = [
        vec![egui::Event::PointerMoved(start)],
        vec![egui::Event::PointerButton {
            pos: start,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        vec![egui::Event::PointerMoved(end)],
        vec![egui::Event::PointerButton {
            pos: end,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
        vec![],
    ];
    for events in drag_steps {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ui| contents(ui, &mut app),
        );
        output.textures_delta.clear();
    }
    let saved = app
        .settings
        .preferences
        .review_board_list_height
        .expect("saved list height");
    assert!(
        saved > 330,
        "expected saved splitter height > 330 after drag, got {saved}"
    );

    // Switching PR filter states (loading -> empty -> populated) must preserve the splitter height.
    if let Some(board) = app.dialogs.review_board.as_mut() {
        board.filter = PrStateFilter::Closed;
        board.pending_list = true;
        board.pulls.clear();
    }
    for _ in 0..2 {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                ..Default::default()
            },
            |ui| contents(ui, &mut app),
        );
        output.textures_delta.clear();
    }
    assert_eq!(
        app.settings.preferences.review_board_list_height,
        Some(saved),
        "splitter height must not reset while loading"
    );

    if let Some(board) = app.dialogs.review_board.as_mut() {
        board.pending_list = false;
        board.pulls = vec![sample_pr(1, false, "closed", "Body")];
        board.selected = Some(0);
    }
    for _ in 0..2 {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                ..Default::default()
            },
            |ui| contents(ui, &mut app),
        );
        output.textures_delta.clear();
    }
    assert_eq!(
        app.settings.preferences.review_board_list_height,
        Some(saved),
        "splitter height must not reset after PR list loads"
    );

    // Dragging the splitter back UP must still shrink and persist the smaller height.
    let new_bottom = ctx
        .data(|data| {
            data.iter_temp_by_type::<egui::PanelState>()
                .map(|state| state.outer_rect)
                .find(|rect| (rect.height() - f32::from(saved)).abs() < 4.0)
        })
        .expect("updated review_board.list panel state")
        .bottom();
    let up_start = Pos2::new(550.0, new_bottom);
    let up_end = Pos2::new(550.0, new_bottom - 80.0);
    for events in [
        vec![egui::Event::PointerMoved(up_start)],
        vec![egui::Event::PointerButton {
            pos: up_start,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        vec![egui::Event::PointerMoved(up_end)],
        vec![egui::Event::PointerButton {
            pos: up_end,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
        vec![],
    ] {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ui| contents(ui, &mut app),
        );
        output.textures_delta.clear();
    }
    let shrunk = app
        .settings
        .preferences
        .review_board_list_height
        .expect("shrunk list height");
    assert!(
        shrunk + 40 < saved,
        "expected splitter to shrink after dragging up (was {saved}, got {shrunk})"
    );
}
