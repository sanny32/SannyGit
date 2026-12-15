mod external_index;

use super::*;
use crate::test_support::SYSTEM_GIT;
use crate::{
    models::{ChangeFile, ChangeKind},
    test_support::TempRepo,
    theme::ThemeChoice,
};

fn opened(repo: &TempRepo) -> SannyGitApp {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app
}

fn sample_change(path: &str) -> ChangeFile {
    ChangeFile {
        path: path.into(),
        original_path: None,
        kind: ChangeKind::Modified,
        conflict_status: None,
        staged: false,
        unstaged: true,
        diff: String::new(),
    }
}

#[test]
fn stabilized_order_keeps_selection_on_the_same_path() {
    let previous = vec!["README.md".into(), "src/main.rs".into()];
    let mut snapshot = vec![sample_change("src/main.rs"), sample_change("README.md")];
    snapshot[0].staged = true;
    let stabilized = stabilize_change_order(&previous, snapshot);
    let index = stabilized
        .iter()
        .position(|change| change.path == "src/main.rs")
        .unwrap();
    let snapshot_index = 0_usize;
    assert_ne!(index, snapshot_index);
    assert_eq!(stabilized[index].path, "src/main.rs");
}

#[test]
fn working_tree_refresh_preserves_change_order() {
    let previous = vec!["README.md".into(), "githooks/a".into(), "src/a.rs".into()];
    let mut reordered = vec![
        sample_change("src/a.rs"),
        sample_change("README.md"),
        sample_change("githooks/a"),
    ];
    reordered[0].staged = true;
    reordered[0].kind = ChangeKind::Added;
    let ordered = stabilize_change_order(&previous, reordered);
    assert_eq!(
        ordered
            .iter()
            .map(|change| change.path.as_str())
            .collect::<Vec<_>>(),
        &["README.md", "githooks/a", "src/a.rs"] as &[&str]
    );
}

#[test]
fn index_updates_preserve_views_and_in_flight_history_and_ref_reads() {
    let repo = TempRepo::new();
    for path in ["a", "b"] {
        repo.write(path, "base\n");
    }
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "base"]);
    for path in ["a", "b"] {
        repo.write(path, "edited\n");
    }
    let mut app = opened(&repo);
    refresh(&mut app);
    app.workspace.commit.message = "Keep draft".into();
    app.workspace.change_filter = super::super::ChangeFilter::Modified;
    app.branches.current = true;
    app.branches.pending = false;
    app.branches.loading = false;
    app.workspace.history.history_pending = false;
    app.workspace.history.history_loading = false;
    app.workspace.history.loaded_commit = Some("commit-to-keep".into());
    let generation = app.workspace.history.history_session.generation;
    let (history_sender, history_receiver) = mpsc::channel();
    app.workspace.history.history_worker = Some(history_receiver.into());
    let (refs_sender, refs_receiver) = mpsc::channel();
    app.branches.worker = Some(refs_receiver.into());
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    app.workspace.history.history_session.cancel = Some(cancel.clone());

    // Editing an unselected file must retain the parsed selected preview.
    // Group edits must refresh its staged/unstaged sections without clearing it.
    for (group, staged) in [(false, true), (false, false), (true, true), (true, false)] {
        let preview = app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr();
        let patch = app.workspace.changes[app.workspace.selection.active]
            .diff
            .clone();
        if group {
            app.workspace.selection.paths = ["a".into(), "b".into()].into_iter().collect();
            app.set_selected_staged(staged);
        } else {
            app.set_staged(1, staged);
        }
        assert!(app.busy());
        assert_eq!(
            app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr(),
            preview
        );
        assert_eq!(
            app.workspace.changes[app.workspace.selection.active].diff,
            patch
        );
        let deadline = Instant::now() + Duration::from_secs(10);
        if group {
            while app.busy() && app.workspace.changes[app.workspace.selection.active].diff == patch
            {
                assert!(Instant::now() < deadline);
                app.poll_worker();
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(
                app.busy(),
                "Selected diff should arrive before the full status"
            );
            assert!(!app.view_is_current());
            assert_eq!(
                app.workspace.changes[app.workspace.selection.active]
                    .diff
                    .contains("Staged changes"),
                staged
            );
        }
        while app.busy() {
            assert!(Instant::now() < deadline);
            app.poll_worker();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
        assert_eq!(
            app.workspace.changes[app.workspace.selection.active].path,
            "a"
        );
        assert_eq!(
            app.workspace.changes[app.workspace.selection.active].staged,
            group && staged
        );
        assert_eq!(
            app.workspace.loaded_diff,
            Some(app.workspace.selection.active)
        );
        if !group {
            assert_eq!(
                app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr(),
                preview
            );
        } else {
            assert_eq!(app.workspace.selection.paths.len(), 2);
            assert_eq!(
                app.workspace.changes[app.workspace.selection.active]
                    .diff
                    .contains("Staged changes"),
                staged
            );
        }
        assert_eq!(app.workspace.commit.message, "Keep draft");
        assert_eq!(
            app.workspace.change_filter,
            super::super::ChangeFilter::Modified
        );
        assert!(app.branches.current);
        assert!(!app.branches.pending && !app.branches.loading);
        assert!(!app.workspace.history.history_pending && !app.workspace.history.history_loading);
        assert_eq!(app.workspace.history.history_session.generation, generation);
        assert_eq!(
            app.workspace.history.loaded_commit.as_deref(),
            Some("commit-to-keep")
        );
        assert!(app.workspace.history.history_worker.is_some() && app.branches.worker.is_some());
        assert!(!cancel.load(std::sync::atomic::Ordering::Relaxed));
    }
    drop((history_sender, refs_sender));
}

#[test]
fn index_refresh_errors_preserve_preview_draft_and_retry_state() {
    let repo = TempRepo::new();
    repo.write("file", "contents\n");
    let mut app = opened(&repo);
    refresh(&mut app);
    app.workspace.commit.message = "Keep draft".into();
    let preview = app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr();
    let path = app.repository_list.repositories[app.repository_list.selected_repository]
        .path
        .clone();
    app.apply_index_update(
        Update {
            path: path.clone(),
            snapshot: Err("Status failed".into()),
            diff: None,
            ignored: Vec::new(),
            index_files: None,
            refs: None,
        },
        true,
        Err("Index locked".into()),
    );
    assert!(!app.view_is_current());
    assert_eq!(app.workspace.changes.len(), 1);
    assert!(app
        .workspace
        .error
        .as_ref()
        .unwrap()
        .contains("Index locked"));
    assert!(app
        .workspace
        .error
        .as_ref()
        .unwrap()
        .contains("Status failed"));
    assert_eq!(
        app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr(),
        preview
    );
    app.apply_index_update(
        Update {
            path,
            snapshot: git::load(&SYSTEM_GIT, &repo.0),
            diff: Some(FileDiff {
                path: "file".into(),
                result: Err("Diff failed".into()),
            }),
            ignored: Vec::new(),
            index_files: None,
            refs: None,
        },
        true,
        Ok(()),
    );
    assert!(app.view_is_current());
    assert!(app
        .workspace
        .error
        .as_ref()
        .unwrap()
        .contains("Diff failed"));
    assert_eq!(
        app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr(),
        preview
    );
    assert_eq!(app.workspace.commit.message, "Keep draft");
}

#[test]
fn index_update_falls_back_to_full_refresh_after_external_branch_change() {
    let repo = TempRepo::new();
    let mut app = opened(&repo);
    app.branches.pending = false;
    app.workspace.history.history_pending = false;
    repo.git(&["symbolic-ref", "HEAD", "refs/heads/other"]);
    app.apply_index_update(
        Update::read(
            &SYSTEM_GIT,
            app.repository_list.repositories[0].path.clone(),
            None,
            false,
            false,
            false,
        ),
        true,
        Ok(()),
    );
    assert_eq!(app.branches.current_branch, "other");
    assert!(app.branches.pending && app.workspace.history.history_pending);
}

fn refresh(app: &mut SannyGitApp) {
    app.workspace.working_tree.next_read = Instant::now();
    app.check_working_tree(&eframe::egui::Context::default());
    assert!(!app.busy(), "Automatic reads must not disable controls");
    let deadline = Instant::now() + Duration::from_secs(10);
    while app.workspace.working_tree.receiver.is_some() {
        assert!(Instant::now() < deadline, "Automatic refresh timed out");
        app.poll_working_tree();
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn selected_index_only_files_can_set_and_clear_skip_worktree_in_a_batch() {
    use crate::git::index_files::IndexFlag;

    let repo = TempRepo::new();
    for path in ["first", "second"] {
        repo.write(path, "base\n");
    }
    repo.git(&["add", "--all"]);
    repo.git(&["commit", "-m", "base"]);
    let mut app = opened(&repo);
    app.settings.preferences.show_unchanged_files = true;
    app.settings.preferences.show_skip_worktree_files = true;
    refresh(&mut app);
    app.select_index_file("first", false);
    app.select_index_file("second", true);
    assert!(app.selected_change_indices().is_empty());
    for enabled in [true, false] {
        assert!(app.can_set_selected_index_flag());
        app.set_selected_index_flag(IndexFlag::SkipWorktree, enabled);
        assert!(app.busy());
        let deadline = Instant::now() + Duration::from_secs(10);
        while app.busy() {
            assert!(Instant::now() < deadline);
            app.poll_worker();
            std::thread::sleep(Duration::from_millis(10));
        }
        refresh(&mut app);
        assert_eq!(app.workspace.selection.paths.len(), 2);
        for path in ["first", "second"] {
            assert_eq!(app.workspace.index_files[path].skip_worktree, enabled);
        }
        assert!(app.workspace.changes.is_empty());
    }
}

#[test]
fn index_files_visibility_reloads_flags_without_creating_changes() {
    use crate::menu::MenuAction;

    let repo = TempRepo::new();
    repo.write("file", "base\n");
    repo.git(&["add", "file"]);
    repo.git(&["commit", "-m", "base"]);
    let mut app = opened(&repo);
    refresh(&mut app);
    assert!(app.workspace.index_files.is_empty());

    app.toggle_index_file_visibility(MenuAction::ShowSkipWorktreeFiles);
    repo.git(&["update-index", "--skip-worktree", "file"]);
    refresh(&mut app);
    assert!(app.workspace.index_files["file"].skip_worktree);
    assert!(app.workspace.changes.is_empty());
    assert_eq!(app.workspace.status, "Working tree clean");

    repo.git(&["update-index", "--no-skip-worktree", "file"]);
    refresh(&mut app);
    assert!(!app.workspace.index_files["file"].skip_worktree);
    app.toggle_index_file_visibility(MenuAction::ShowSkipWorktreeFiles);
    assert!(app.workspace.index_files.is_empty());
}

#[test]
fn empty_index_restores_all_changes_after_external_commit_when_enabled() {
    for enabled in [false, true] {
        let repo = TempRepo::new();
        repo.write("file", "staged contents\n");
        repo.git(&["add", "--", "file"]);
        let mut app = opened(&repo);
        app.settings.preferences.staged_only_after_staging = enabled;
        app.workspace.commit.contents = git::CommitContents::Staged;
        app.workspace.commit.message = "Keep draft".into();
        repo.git(&["commit", "-m", "external commit"]);
        refresh(&mut app);
        assert!(app.workspace.changes.is_empty());
        assert_eq!(
            app.workspace.commit.contents,
            if enabled {
                git::CommitContents::All
            } else {
                git::CommitContents::Staged
            }
        );
        assert_eq!(app.workspace.commit.message, "Keep draft");
    }
}
#[test]
fn explicit_refresh_preserves_preview_and_draft_and_reloads_other_views() {
    let repo = TempRepo::new();
    repo.write("file", "contents");
    let mut app = opened(&repo);
    refresh(&mut app);
    app.workspace.commit.message = "Keep draft".into();
    let preview = app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr();
    app.branches.pending = false;
    app.workspace.history.history_pending = false;
    app.refresh();
    assert!(!app.busy());
    assert_eq!(
        app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr(),
        preview
    );
    refresh(&mut app);
    assert_eq!(
        app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr(),
        preview
    );
    assert_eq!(app.workspace.commit.message, "Keep draft");
    assert!(app.branches.pending && app.workspace.history.history_pending);

    app.set_view_current(false);
    app.workspace.status =
        "Cancellation requested; verify local and remote state before retrying; refresh required before further operations"
            .into();
    app.refresh();
    refresh(&mut app);
    assert!(
        app.view_is_current(),
        "Explicit refresh must recover stale repository state"
    );
    assert_eq!(
        app.workspace.status, "Ready",
        "Explicit refresh must clear stale cancellation/refresh-required status"
    );

    // Background polling without an explicit refresh still preserves operation statuses.
    app.workspace.status = "Pull complete".into();
    refresh(&mut app);
    assert_eq!(app.workspace.status, "Pull complete");
}

#[test]
fn disk_changes_update_rows_index_and_selected_diff_without_resetting_ui() {
    let repo = TempRepo::new();
    repo.write("tracked", "base\n");
    repo.git(&["add", "tracked"]);
    repo.git(&["commit", "-m", "base"]);
    repo.write("tracked", "first\n");
    let mut app = opened(&repo);
    app.workspace.commit.message = "Draft to preserve".into();
    app.workspace.change_filter = super::super::ChangeFilter::Modified;
    refresh(&mut app);
    assert!(app.workspace.changes[app.workspace.selection.active]
        .diff
        .contains("+first"));
    let preview = app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr();
    refresh(&mut app);
    assert_eq!(
        app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr(),
        preview
    );

    // Same porcelain status, different contents: the preview must still refresh.
    repo.write("tracked", "second\n");
    repo.write("aaa", "new file\n");
    refresh(&mut app);
    assert_eq!(app.workspace.changes.len(), 2);
    assert_eq!(
        app.workspace.changes[app.workspace.selection.active].path,
        "tracked"
    );
    assert!(app.workspace.changes[app.workspace.selection.active]
        .diff
        .contains("+second"));
    assert_eq!(app.workspace.commit.message, "Draft to preserve");
    assert_eq!(
        app.workspace.change_filter,
        super::super::ChangeFilter::Modified
    );

    repo.git(&["add", "tracked"]);
    refresh(&mut app);
    assert!(app.workspace.changes[app.workspace.selection.active].staged);
    assert!(!app.workspace.changes[app.workspace.selection.active].unstaged);
    std::fs::remove_file(repo.0.join("tracked")).unwrap();
    refresh(&mut app);
    assert_eq!(
        app.workspace.changes[app.workspace.selection.active].kind,
        ChangeKind::Deleted
    );
    repo.git(&["restore", "--staged", "tracked"]);
    repo.git(&["restore", "tracked"]);
    std::fs::remove_file(repo.0.join("aaa")).unwrap();
    refresh(&mut app);
    assert!(app.workspace.changes.is_empty());
    assert_eq!(app.workspace.selection.active, usize::MAX);
    assert!(app.selected_diff().is_none());
    assert_eq!(app.workspace.status, "Working tree clean");
    // The next frame must not start another Git check immediately.
    app.check_working_tree(&eframe::egui::Context::default());
    assert!(app.workspace.working_tree.receiver.is_none());
}

fn deliver(app: &mut SannyGitApp, update: Update) {
    let (sender, receiver) = mpsc::channel();
    sender.send(update).unwrap();
    app.workspace.working_tree.receiver = Some(receiver.into());
    app.poll_working_tree();
}

#[test]
fn automatic_errors_keep_rows_and_recover_without_clearing_other_errors() {
    let repo = TempRepo::new();
    repo.write("file", "contents");
    let mut app = opened(&repo);
    let path = app.repository_list.repositories[0].path.clone();
    deliver(
        &mut app,
        Update {
            path: path.clone(),
            snapshot: Err("Cannot read repository".into()),
            diff: None,
            ignored: Vec::new(),
            index_files: None,
            refs: None,
        },
    );
    assert_eq!(app.workspace.changes.len(), 1);
    assert!(app.workspace.error.is_none());
    assert!(app
        .workspace
        .working_tree
        .error
        .as_deref()
        .unwrap()
        .contains("Automatic refresh failed"));
    assert!(app
        .workspace
        .working_tree
        .error
        .as_deref()
        .unwrap()
        .contains("Cannot read repository"));
    assert_eq!(app.workspace.status, "Automatic refresh failed");
    assert!(app.status_degraded_summary(&path).is_some());
    // The red icon does not stop the next automatic read.
    app.workspace.working_tree.next_read = Instant::now();
    app.check_working_tree(&eframe::egui::Context::default());
    assert!(app.workspace.working_tree.receiver.is_some());
    app.refresh_working_tree();
    refresh(&mut app);
    assert!(app.workspace.error.is_none());
    assert!(app.status_degraded_summary(&path).is_none());
    assert_ne!(app.workspace.status, "Automatic refresh failed");
    app.workspace.error = Some("Explicit operation failed".into());
    deliver(
        &mut app,
        Update {
            path: path.clone(),
            snapshot: Err("Read failed".into()),
            diff: None,
            ignored: Vec::new(),
            index_files: None,
            refs: None,
        },
    );
    assert_eq!(
        app.workspace.error.as_deref(),
        Some("Explicit operation failed")
    );
    deliver(
        &mut app,
        Update::read(&SYSTEM_GIT, path.clone(), None, false, false, false),
    );
    assert_eq!(
        app.workspace.error.as_deref(),
        Some("Explicit operation failed")
    );
    assert!(app.status_degraded_summary(&path).is_none());
}

#[test]
fn automatic_failure_stays_off_the_dialog_until_an_explicit_refresh_fails() {
    let repo = TempRepo::new();
    repo.write("file", "contents");
    let mut app = opened(&repo);
    let path = app.repository_list.repositories[0].path.clone();
    app.branches.pending = false;
    app.workspace.history.history_pending = false;
    deliver(
        &mut app,
        Update {
            path: path.clone(),
            snapshot: Err("Cannot read repository".into()),
            diff: None,
            ignored: Vec::new(),
            index_files: None,
            refs: None,
        },
    );
    app.collect_errors();
    assert!(app.workspace.error_dialogs.pending.is_empty());
    assert!(app.workspace.error.is_none());
    assert!(!app.branches.pending && !app.workspace.history.history_pending);
    deliver(
        &mut app,
        Update {
            path: path.clone(),
            snapshot: Err("Cannot read repository: permission denied".into()),
            diff: None,
            ignored: Vec::new(),
            index_files: None,
            refs: None,
        },
    );
    app.collect_errors();
    assert!(app.workspace.error_dialogs.pending.is_empty());
    assert!(app.workspace.error.is_none());
    assert!(app
        .workspace
        .working_tree
        .error
        .as_deref()
        .unwrap()
        .contains("permission denied"));
    assert!(app
        .status_degraded_summary(&path)
        .unwrap()
        .contains("permission denied"));
    app.workspace.working_tree.refresh_requested = true;
    deliver(
        &mut app,
        Update {
            path: path.clone(),
            snapshot: Err("Cannot read repository: permission denied".into()),
            diff: None,
            ignored: Vec::new(),
            index_files: None,
            refs: None,
        },
    );
    app.collect_errors();
    assert_eq!(app.workspace.error_dialogs.pending.len(), 1);
    assert!(app
        .workspace
        .error
        .as_deref()
        .unwrap()
        .starts_with("Refresh failed"));
    assert!(app.automatic_status_paused());
    app.dismiss_error();
    app.collect_errors();
    assert!(app.workspace.error_dialogs.pending.is_empty());
    app.clear_status_degraded(&path);
    assert!(app.workspace.working_tree.error.is_some());
    deliver(
        &mut app,
        Update {
            path: path.clone(),
            snapshot: Err("Cannot read repository: still failing".into()),
            diff: None,
            ignored: Vec::new(),
            index_files: None,
            refs: None,
        },
    );
    app.collect_errors();
    assert!(
        app.workspace.error_dialogs.pending.is_empty(),
        "another automatic failure must not reopen the dialog"
    );
    assert!(app.workspace.error.is_none());
    assert!(app
        .workspace
        .working_tree
        .error
        .as_deref()
        .unwrap()
        .contains("still failing"));
    assert!(app.status_degraded_summary(&path).is_some());
}

#[test]
fn git_executable_change_clears_degraded_status() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = vec![crate::models::Repository {
        name: "repo".into(),
        path: "/repo".into(),
    }];
    app.repository_list.selected_repository = 0;
    app.mark_status_degraded(
        "/repo",
        "Automatic refresh failed; previous view retained: missing",
    );
    app.workspace.working_tree.error = Some("Automatic refresh failed".into());
    app.workspace.error = app.workspace.working_tree.error.clone();
    app.tracking.error = Some("fetch failed".into());
    app.settings.settings_window.preferences = app.settings.preferences.clone();
    app.settings.settings_window.preferences.git_executable = "other-git".into();
    app.apply_settings().expect("settings apply");
    assert!(app.status_degraded_summary("/repo").is_none());
    assert!(app.workspace.working_tree.error.is_none());
    assert!(app.workspace.error.is_none());
    assert!(app.tracking.error.is_none());
    assert!(!app.automatic_status_paused());
}

#[test]
fn operations_and_repository_switches_discard_stale_background_results() {
    let repo = TempRepo::new();
    repo.write("file", "contents");
    let mut app = opened(&repo);
    let path = app.repository_list.repositories[0].path.clone();
    let (sender, receiver) = mpsc::channel();
    app.workspace.working_tree.receiver = Some(receiver.into());
    app.open_repository(path.clone());
    assert!(sender
        .send(Update::read(
            &SYSTEM_GIT,
            path.clone(),
            None,
            false,
            false,
            false,
        ))
        .is_err());
    let deadline = Instant::now() + Duration::from_secs(10);
    while app.busy() {
        assert!(Instant::now() < deadline);
        app.poll_worker();
        std::thread::sleep(Duration::from_millis(10));
    }
    app.repository_list.selected_repository = usize::MAX;
    deliver(
        &mut app,
        Update::read(&SYSTEM_GIT, path, None, false, false, false),
    );
    assert_eq!(app.repository_list.selected_repository, usize::MAX);
    assert_eq!(app.workspace.changes.len(), 1);
}

fn idle_history_and_refs(app: &mut SannyGitApp) {
    app.workspace.history.history_pending = false;
    app.workspace.history.history_loading = false;
    app.branches.pending = false;
    app.branches.loading = false;
}

#[test]
fn external_commit_on_the_same_branch_reveals_head_after_reload() {
    let repo = TempRepo::new();
    repo.write("file", "base\n");
    repo.git(&["add", "file"]);
    repo.git(&["commit", "-m", "base"]);
    let mut app = opened(&repo);
    let finish_history_load = |app: &mut SannyGitApp| {
        app.load_history();
        let result = app
            .workspace
            .history
            .history_worker
            .take()
            .unwrap()
            .recv_timeout(Duration::from_secs(15))
            .unwrap();
        app.apply_worker_result(result);
    };
    finish_history_load(&mut app);
    app.workspace.commit.message = "Keep draft".into();
    let head = app.branches.head_commit.clone();
    assert_eq!(app.take_history_scroll(), Some((head.clone(), 0.0)));
    app.remember_history_scroll(head.clone(), 7.0);
    idle_history_and_refs(&mut app);
    repo.git(&["commit", "--allow-empty", "-m", "external"]);
    refresh(&mut app);
    assert_ne!(app.branches.head_commit, head);
    assert_eq!(app.branches.current_branch, "main");
    assert!(app.workspace.changes.is_empty());
    assert_eq!(app.workspace.commit.message, "Keep draft");
    assert!(app.workspace.history.history_pending && app.workspace.history.history_loading);
    assert!(app.branches.pending && app.branches.loading);
    assert!(app.take_history_scroll().is_none());
    finish_history_load(&mut app);
    assert_eq!(
        app.take_history_scroll(),
        Some((app.branches.head_commit.clone(), 0.0))
    );
}

#[test]
fn external_file_edits_do_not_reload_history() {
    let repo = TempRepo::new();
    repo.write("file", "base\n");
    repo.git(&["add", "file"]);
    repo.git(&["commit", "-m", "base"]);
    let mut app = opened(&repo);
    idle_history_and_refs(&mut app);
    let generation = app.workspace.history.history_session.generation;
    repo.write("file", "edited\n");
    refresh(&mut app);
    assert_eq!(app.workspace.changes.len(), 1);
    assert!(!app.workspace.history.history_pending && !app.workspace.history.history_loading);
    assert!(!app.branches.pending && !app.branches.loading);
    assert_eq!(app.workspace.history.history_session.generation, generation);
}

#[test]
fn external_commit_on_another_branch_reloads_all_branch_history() {
    let repo = TempRepo::new();
    repo.write("file", "base\n");
    repo.git(&["add", "file"]);
    repo.git(&["commit", "-m", "base"]);
    let mut app = opened(&repo);
    idle_history_and_refs(&mut app);
    refresh(&mut app);
    assert!(!app.workspace.history.history_pending && !app.branches.pending);
    let head = app.branches.head_commit.clone();
    let tree = repo.git(&["rev-parse", "HEAD^{tree}"]);
    let parent = repo.git(&["rev-parse", "HEAD"]);
    let side = repo.git(&[
        "commit-tree",
        tree.trim(),
        "-p",
        parent.trim(),
        "-m",
        "side",
    ]);
    repo.git(&["update-ref", "refs/heads/side", side.trim()]);
    refresh(&mut app);
    assert_eq!(app.branches.head_commit, head);
    assert_eq!(app.branches.current_branch, "main");
    assert!(!app.workspace.history.history_pending && !app.workspace.history.history_loading);
    assert!(app.branches.pending && app.branches.loading);

    idle_history_and_refs(&mut app);
    app.workspace.history.history_all_branches = true;
    let again = repo.git(&[
        "commit-tree",
        tree.trim(),
        "-p",
        side.trim(),
        "-m",
        "side again",
    ]);
    repo.git(&["update-ref", "refs/heads/side", again.trim()]);
    refresh(&mut app);
    assert_eq!(app.branches.head_commit, head);
    assert!(app.workspace.history.history_pending && app.workspace.history.history_loading);
    assert!(app.branches.pending && app.branches.loading);
}
