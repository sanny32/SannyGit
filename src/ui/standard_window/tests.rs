use super::*;
use crate::{
    models::{BranchRef, ChangeFile, ChangeKind, Commit, RefKind},
    test_support::TempRepo,
    theme::{InterfaceStyle, ThemeChoice},
};
use eframe::egui::{self, Context, Pos2, RawInput, Rect};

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

fn sample_commit(hash: &str, author: &str, email: &str, message: &str) -> Commit {
    Commit::new(message, author, email, "2026-12-16 10:00", hash, vec![], 0)
}

fn sample_branch(name: &str, current: bool) -> BranchRef {
    BranchRef {
        name: name.into(),
        full_name: format!("refs/heads/{name}"),
        hash: "abcdef1".into(),
        upstream: None,
        upstream_remote: None,
        upstream_delta: None,
        upstream_gone: false,
        worktree_path: None,
        tag_subject: None,
        created_unix: 0,
        current,
        kind: RefKind::Local,
    }
}

#[test]
fn standard_window_renders_empty_and_populated_states_in_both_themes() {
    let repo = TempRepo::new();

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

        // Open on a real repository with empty favorites, clean tree, empty history.
        app.repository_list.repositories = vec![crate::models::Repository {
            name: "test".into(),
            path: repo.0.to_string_lossy().into_owned(),
        }];
        app.repository_list.selected_repository = 0;
        app.branches.entries.clear();
        app.workspace.changes.clear();
        app.workspace.history.commits.clear();
        app.open_standard_window(&ctx);
        if let Some(win) = app.dialogs.standard_window.as_mut() {
            win.favorite_branches.clear();
        }
        run_frame(&ctx, &mut app);

        // Populated branches, favorites, changes, and history with selection.
        app.branches.current_branch = "feature/demo".into();
        app.branches.entries = vec![
            sample_branch("main", false),
            sample_branch("feature/demo", true),
            sample_branch("bugfix/123", false),
        ];
        app.workspace.changes = vec![
            ChangeFile {
                path: "src/lib.rs".into(),
                original_path: None,
                kind: ChangeKind::Modified,
                conflict_status: None,
                staged: true,
                unstaged: false,
                diff: String::new(),
            },
            ChangeFile {
                path: "README.md".into(),
                original_path: None,
                kind: ChangeKind::Untracked,
                conflict_status: None,
                staged: false,
                unstaged: true,
                diff: String::new(),
            },
        ];
        app.workspace.history.commits = vec![
            sample_commit(
                "abcdef1234567890",
                "Alice",
                "alice@example.com",
                "Initial commit",
            ),
            sample_commit(
                "1234567890abcdef",
                "Bob",
                "bob@example.com",
                "Add standard window",
            ),
        ];
        if let Some(win) = app.dialogs.standard_window.as_mut() {
            win.favorite_branches.insert("main".into());
            win.favorite_branches.insert("feature/demo".into());
            win.user_name = "Alice".into();
            win.user_email = "alice@example.com".into();
            win.my_history_only = false;
            win.selected_commit = Some("abcdef1234567890".into());
        }
        run_frame(&ctx, &mut app);

        // Filtered my-history-only view.
        if let Some(win) = app.dialogs.standard_window.as_mut() {
            win.my_history_only = true;
            win.filter = "Initial".into();
        }
        run_frame(&ctx, &mut app);

        close(&ctx, &mut app);
        assert!(app.dialogs.standard_window.is_none());
    }

    // Exercise native viewport path (non-embedded).
    let native_ctx = Context::default();
    crate::theme::install_fonts(&native_ctx);
    egui_extras::install_image_loaders(&native_ctx);
    native_ctx.set_embed_viewports(false);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = vec![crate::models::Repository {
        name: "test".into(),
        path: repo.0.to_string_lossy().into_owned(),
    }];
    app.repository_list.selected_repository = 0;
    app.open_standard_window(&native_ctx);
    run_frame(&native_ctx, &mut app);
    close(&native_ctx, &mut app);
}
