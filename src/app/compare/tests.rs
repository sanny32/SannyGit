use super::*;
use crate::{
    models::{BranchRef, ChangeFile, ChangeKind, Commit, RefKind, Repository},
    test_support::TempRepo,
    theme::ThemeChoice,
};
use std::collections::BTreeSet;

#[test]
fn compare_file_log_and_tool_path_helpers_cover_all_branches() {
    let ctx = eframe::egui::Context::default();
    let repo = TempRepo::new();
    std::fs::create_dir_all(repo.0.join("sub")).unwrap();
    repo.write("sub/a.txt", "v1\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "c1"]);
    let c1 = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.write("sub/a.txt", "v2\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "c2"]);
    let c2 = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();

    let root = repo.0.to_string_lossy().into_owned();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);

    // Guards without a repository.
    app.open_file_log("sub/a.txt".into());
    assert!(app.workspace.tag_log.is_none());
    assert!(!app.can_query_open());
    assert!(!app.can_show_changes());
    assert!(!app.can_open_in_file_manager());
    assert!(!app.can_reveal_in_file_manager());
    assert!(!app.can_open_in_terminal());
    assert!(!app.can_tools_edit());

    // Attach repository and populate commits/branches/changes.
    app.repository_list.repositories = vec![Repository {
        name: "demo".into(),
        path: root.clone(),
    }];
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.branches.head_commit = c2.clone();
    app.branches.entries = vec![BranchRef {
        name: "main".into(),
        full_name: "refs/heads/main".into(),
        hash: c2.clone(),
        upstream: None,
        upstream_remote: None,
        upstream_delta: None,
        upstream_gone: false,
        worktree_path: None,
        tag_subject: None,
        created_unix: 0,
        current: true,
        kind: RefKind::Local,
    }];
    app.branches.selected_branch = "refs/heads/main".into();
    app.workspace.history.commits = vec![
        Commit::new(
            "c2",
            "A",
            "a@b",
            "2026-12-16",
            c2.clone(),
            vec![c1.clone()],
            0,
        ),
        Commit::new("c1", "A", "a@b", "2026-12-16", c1.clone(), vec![], 0),
    ];

    // Comparison commit marker, compare with HEAD, compare with marker, apply result, clear.
    app.set_comparison_commit("not-an-oid".into());
    assert!(app.workspace.history.comparison_commit.is_none());
    app.set_comparison_commit(c1.clone());
    assert_eq!(
        app.workspace.history.comparison_commit.as_deref(),
        Some(c1.as_str())
    );

    app.workspace.history.selected_commit = Some(c1.clone());
    app.compare_selected_with_head();
    assert_eq!(
        app.workspace.history.comparing_with.as_deref(),
        Some(c2.as_str())
    );
    let gen = app.workspace.history.commit_preview_generation;

    // Stale generation is ignored; matching generation applies Ok and Err.
    app.apply_commit_compare(
        root.clone(),
        c2.clone(),
        c1.clone(),
        gen + 1,
        Ok(DiffPreview::new("ignored")),
    );
    assert!(app.workspace.history.commit_preview.is_none());
    app.apply_commit_compare(
        root.clone(),
        c2.clone(),
        c1.clone(),
        gen,
        Ok(DiffPreview::new("+line")),
    );
    assert!(app.workspace.history.commit_preview.is_some());
    app.apply_commit_compare(
        root.clone(),
        c2.clone(),
        c1.clone(),
        gen,
        Err("compare err".into()),
    );
    assert_eq!(
        app.workspace.history.commit_preview_error.as_deref(),
        Some("compare err")
    );

    // Compare selected with marker (same commit is no-op, different starts compare).
    app.compare_selected_with_marker();
    app.workspace.history.selected_commit = Some(c2.clone());
    app.compare_selected_with_marker();
    assert_eq!(
        app.workspace.history.comparing_with.as_deref(),
        Some(c1.as_str())
    );

    app.clear_commit_comparison();
    assert!(app.workspace.history.comparison_commit.is_none());
    assert!(app.workspace.history.comparing_with.is_none());

    // open_file_log: empty no-op, open fresh, reopen same file.
    app.open_file_log(String::new());
    app.open_file_log("sub/a.txt".into());
    assert_eq!(
        app.workspace
            .tag_log
            .as_ref()
            .and_then(|v| v.tag.as_deref()),
        Some("file:sub/a.txt")
    );
    app.open_file_log("sub/a.txt".into());

    // Query/tools path helpers with Modified vs Deleted change.
    app.workspace.changes = vec![
        ChangeFile {
            path: "sub/a.txt".into(),
            original_path: None,
            kind: ChangeKind::Modified,
            conflict_status: None,
            staged: false,
            unstaged: true,
            diff: String::new(),
        },
        ChangeFile {
            path: "sub/deleted.txt".into(),
            original_path: None,
            kind: ChangeKind::Deleted,
            conflict_status: None,
            staged: false,
            unstaged: true,
            diff: String::new(),
        },
    ];
    app.workspace.selection.paths = BTreeSet::from(["sub/a.txt".into()]);
    app.workspace.selection.active = 0;
    assert!(app.can_query_open());
    assert!(app.can_show_changes());
    assert!(app.can_open_in_file_manager());
    assert!(app.can_reveal_in_file_manager());
    assert!(app.can_open_in_terminal());
    assert!(app.can_tools_edit());
    assert!(app.tools_terminal_directory().unwrap().ends_with("sub"));

    app.show_selected_changes(&ctx);
    app.open_query_log(&ctx);

    // Deleted file disables query_open and tools_edit but allows reveal.
    app.workspace.selection.paths = BTreeSet::from(["sub/deleted.txt".into()]);
    app.workspace.selection.active = 1;
    assert!(!app.can_query_open());
    assert!(!app.can_tools_edit());
    assert!(app.can_reveal_in_file_manager());

    // No change selected -> open_query_log opens branch log, then commit log, then repo log.
    app.close_tag_log();
    app.workspace.changes.clear();
    app.workspace.selection.paths.clear();
    assert!(app.can_show_changes());
    app.show_selected_changes(&ctx);
    app.open_query_log(&ctx);

    app.branches.selected_branch.clear();
    app.open_query_log(&ctx);

    app.workspace.history.selected_commit = None;
    app.open_repository_log(&ctx);

    app.workspace.history.commits.clear();
    app.branches.entries.clear();
    app.open_repository_log(&ctx);
}

#[test]
fn file_log_stays_open_after_loading_commits_or_empty_history() {
    let repo = TempRepo::new();
    repo.write("tracked.txt", "v1\n");
    repo.git(&["add", "tracked.txt"]);
    repo.git(&["commit", "-m", "add tracked"]);
    let head = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.write("untracked.txt", "new\n");

    let mut app = SannyGitApp::with_theme(ThemeChoice::Dark);
    app.repository_list.repositories = vec![Repository {
        name: "demo".into(),
        path: repo.0.to_string_lossy().into_owned(),
    }];
    app.repository_list.selected_repository = 0;

    let load_and_wait = |app: &mut SannyGitApp, file: &str| {
        app.open_file_log(file.into());
        app.with_history_window(|app| app.load_history());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app.history_window().history_loading {
            assert!(std::time::Instant::now() < deadline, "file log timed out");
            app.poll_view_reads();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    };

    load_and_wait(&mut app, "tracked.txt");
    assert!(app.history_window().commit_details_open);
    assert_eq!(
        app.history_window().selected_commit.as_deref(),
        Some(head.as_str())
    );

    load_and_wait(&mut app, "untracked.txt");
    assert!(app.history_window().commit_details_open);
    assert!(app.history_window().commits.is_empty());
    app.close_tag_log();
}
