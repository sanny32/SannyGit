use super::*;
use crate::{
    git::blame::{BlameCommit, BlameLine, BlameResult},
    theme::{InterfaceStyle, ThemeChoice},
};
use eframe::egui::{self, Context, Pos2, RawInput, Rect};
use std::collections::BTreeMap;

fn run_frame(ctx: &Context, app: &mut SannyGitApp) {
    let mut output = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1200.0, 760.0))),
            ..Default::default()
        },
        |ui| {
            show(ui.ctx(), app);
        },
    );
    output.textures_delta.clear();
}

fn sample_blame_result() -> BlameResult {
    let mut commits = BTreeMap::new();
    commits.insert(
        "abcdef1234567890".into(),
        BlameCommit {
            oid: "abcdef1234567890".into(),
            author: "Alice".into(),
            author_mail: "alice@example.com".into(),
            author_time: 1_700_000_000,
            summary: "Initial implementation".into(),
            previous_oid: Some("1111111222222222".into()),
            previous_filename: Some("src/old_lib.rs".into()),
            filename: "src/lib.rs".into(),
            is_uncommitted: false,
            is_boundary: false,
        },
    );
    commits.insert(
        "0000000000000000000000000000000000000000".into(),
        BlameCommit {
            oid: "0000000000000000000000000000000000000000".into(),
            author: "Not Committed Yet".into(),
            author_mail: String::new(),
            author_time: 0,
            summary: "Uncommitted changes".into(),
            previous_oid: None,
            previous_filename: None,
            filename: "src/lib.rs".into(),
            is_uncommitted: true,
            is_boundary: false,
        },
    );
    commits.insert(
        "9876543210fedcba".into(),
        BlameCommit {
            oid: "9876543210fedcba".into(),
            author: "Bob".into(),
            author_mail: String::new(),
            author_time: 1_710_000_000,
            summary: "Refactor helper".into(),
            previous_oid: None,
            previous_filename: None,
            filename: "src/lib.rs".into(),
            is_uncommitted: false,
            is_boundary: true,
        },
    );
    BlameResult {
        path: "src/lib.rs".into(),
        revision: Some("abcdef1234567890".into()),
        lines: vec![
            BlameLine {
                line_no: 1,
                orig_line_no: 1,
                oid: "abcdef1234567890".into(),
                content: "pub fn hello() {".into(),
            },
            BlameLine {
                line_no: 2,
                orig_line_no: 2,
                oid: "abcdef1234567890".into(),
                content: "    println!(\"hi\");".into(),
            },
            BlameLine {
                line_no: 3,
                orig_line_no: 3,
                oid: "0000000000000000000000000000000000000000".into(),
                content: "    // wip".into(),
            },
            BlameLine {
                line_no: 4,
                orig_line_no: 4,
                oid: "9876543210fedcba".into(),
                content: "}".into(),
            },
        ],
        commits,
        min_time: 1_700_000_000,
        max_time: 1_710_000_000,
        truncated: true,
    }
}

#[test]
fn blame_helpers_cover_dates_and_age_colors() {
    let palette = ThemeChoice::Dark.palette();
    assert_eq!(format_date(0, "%Y-%m-%d"), "");
    assert!(!format_date(1_700_000_000, "%Y-%m-%d").is_empty());

    assert_eq!(age_color(0, 100, 200, palette), palette.muted);
    assert_eq!(age_color(150, 200, 200, palette), palette.muted);
    assert_eq!(age_color(100, 100, 200, palette), palette.muted);
    assert_eq!(age_color(200, 100, 200, palette), palette.accent);
    let _mid = age_color(150, 100, 200, palette);

    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);

    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        theme.apply_style(&ctx, InterfaceStyle::Modern);

        let mut app = SannyGitApp::with_theme(theme);

        // Closed state.
        run_frame(&ctx, &mut app);

        // 1. Loading state.
        app.open_blame_for(
            &ctx,
            ".".into(),
            "src/lib.rs".into(),
            Some("abcdef1234567890".into()),
        );
        run_frame(&ctx, &mut app);

        // 2. Empty (not loading, result = None).
        app.dialogs.blame.as_mut().unwrap().pending = false;
        run_frame(&ctx, &mut app);

        // 3. Populated result with no selection, then committed selection (same commit highlight),
        //    then uncommitted selection, then no-email author selection, then filtered view.
        if let Some(win) = app.dialogs.blame.as_mut() {
            win.result = Some(sample_blame_result());
            win.back_stack.push((None, "src/lib.rs".into()));
            win.forward_stack
                .push((Some("1111111".into()), "src/lib.rs".into()));
            win.selected_line = None;
        }
        run_frame(&ctx, &mut app);

        for line_idx in [0usize, 2, 3] {
            app.dialogs.blame.as_mut().unwrap().selected_line = Some(line_idx);
            run_frame(&ctx, &mut app);
        }

        // Filter by author/content/oid/summary.
        for filter in ["Alice", "hello", "abcdef", "Refactor"] {
            app.dialogs.blame.as_mut().unwrap().filter = filter.into();
            run_frame(&ctx, &mut app);
        }

        close(&ctx, &mut app);
        assert!(app.dialogs.blame.is_none());
    }

    // Exercise native viewport path (non-embedded).
    let native_ctx = Context::default();
    crate::theme::install_fonts(&native_ctx);
    egui_extras::install_image_loaders(&native_ctx);
    native_ctx.set_embed_viewports(false);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.open_blame_for(&native_ctx, ".".into(), "src/lib.rs".into(), None);
    run_frame(&native_ctx, &mut app);
    close(&native_ctx, &mut app);
}
