use super::*;
use crate::test_support::SYSTEM_GIT;
use crate::{test_support::TempRepo, theme::ThemeChoice};
use std::path::PathBuf;

#[test]
fn toggles_ranges_and_refresh_keep_selection_by_path() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Dark);
    app.workspace.changes = crate::mock_data::changes();
    let visible = (0..app.workspace.changes.len()).collect::<Vec<_>>();
    app.select_change(1, false, false, &visible);
    app.select_change(3, true, false, &visible);
    assert_eq!(app.selected_change_indices(), vec![1, 3]);
    app.select_change(1, true, false, &visible);
    assert_eq!(app.selected_change_indices(), vec![3]);
    app.select_change(3, true, false, &visible);
    assert!(app.selected_change_indices().is_empty());
    let visible = vec![0, 2, 4];
    app.select_change(0, false, false, &visible);
    app.select_change(4, false, true, &visible);
    assert_eq!(app.selected_change_indices(), visible);
    let paths = app.workspace.selection.paths.clone();
    app.workspace.changes.reverse();
    app.retain_change_selection();
    assert_eq!(app.workspace.selection.paths, paths);
    assert!(app.change_is_selected(app.workspace.selection.active));
    app.workspace.changes.clear();
    app.retain_change_selection();
    assert!(app.selected_change_indices().is_empty());
}

#[test]
fn confirmed_stage_updates_rows_before_full_refresh() {
    let repo = TempRepo::new();
    repo.write("reverted", "base\n");
    git::commit(&SYSTEM_GIT, &repo.0, "base", git::CommitContents::All).unwrap();
    repo.write("reverted", "staged\n");
    repo.git(&["add", "reverted"]);
    repo.write("reverted", "base\n");
    repo.write("new", "new\n");

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    let visible = (0..app.workspace.changes.len()).collect::<Vec<_>>();
    app.select_change(visible[0], false, false, &visible);
    app.select_change(visible[1], true, false, &visible);
    app.set_selected_staged(true);
    assert_eq!(app.workspace.status, "Staging?");
    assert!(app
        .workspace
        .changes
        .iter()
        .any(|row| row.path == "new" && !row.staged));

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while app.workspace.status == "Staging?" {
        app.poll_worker();
        assert!(
            std::time::Instant::now() < deadline,
            "Stage confirmation timed out"
        );
        std::thread::yield_now();
    }
    assert_eq!(app.workspace.status, "File staged");
    assert!(app.busy(), "Full refresh is still pending");
    assert!(!app.view_is_current());
    assert!(app
        .workspace
        .changes
        .iter()
        .any(|row| row.path == "new" && row.staged && !row.unstaged));
    assert!(app
        .workspace
        .changes
        .iter()
        .any(|row| row.path == "reverted" && !row.staged));
    while app.busy() {
        app.poll_worker();
        assert!(
            std::time::Instant::now() < deadline,
            "Stage refresh timed out"
        );
        std::thread::yield_now();
    }
    assert!(app.view_is_current());
    assert!(app.workspace.error.is_none());
    assert_eq!(app.workspace.changes.len(), 1);
    assert_eq!(app.workspace.changes[0].path, "new");
}

#[test]
fn confirmed_unstage_splits_a_rename_before_full_refresh() {
    let repo = TempRepo::new();
    repo.write("old", "base\n");
    git::commit(&SYSTEM_GIT, &repo.0, "base", git::CommitContents::All).unwrap();
    repo.git(&["mv", "old", "new"]);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    assert_eq!(app.workspace.changes[0].kind, ChangeKind::Renamed);

    app.set_staged(0, false);
    assert_eq!(app.workspace.status, "Unstaging?");
    assert!(app.workspace.changes[0].staged);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while app.workspace.status == "Unstaging?" {
        app.poll_worker();
        assert!(
            std::time::Instant::now() < deadline,
            "Unstage confirmation timed out"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(app.workspace.status, "Index updated");
    assert!(app.busy(), "Full refresh is still pending");
    assert!(app
        .workspace
        .changes
        .iter()
        .all(|row| !row.staged && row.unstaged));
    assert!(app
        .workspace
        .changes
        .iter()
        .any(|row| row.path == "old" && row.kind == ChangeKind::Deleted));
    assert!(app
        .workspace
        .changes
        .iter()
        .any(|row| row.path == "new" && row.kind == ChangeKind::Untracked));
    assert!(repo.git(&["diff", "--cached", "--name-only"]).is_empty());
    assert_eq!(
        std::fs::read_to_string(repo.0.join("new")).unwrap(),
        "base\n"
    );
}

#[test]
fn unstage_before_first_commit_keeps_the_worktree_file() {
    let repo = TempRepo::new();
    repo.write("new", "contents\n");
    repo.git(&["add", "--", "new"]);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    assert!(app.branches.head_commit.is_empty());
    app.set_staged(0, false);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while app.workspace.status == "Unstaging?" {
        app.poll_worker();
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(app.workspace.status, "Index updated");
    assert!(app.workspace.changes.iter().any(|row| {
        row.path == "new" && row.kind == ChangeKind::Untracked && !row.staged && row.unstaged
    }));
    assert_eq!(
        std::fs::read_to_string(repo.0.join("new")).unwrap(),
        "contents\n"
    );
    assert!(repo.git(&["diff", "--cached", "--name-only"]).is_empty());
}

#[test]
fn unstage_checkbox_does_not_wait_for_status() {
    let repo = TempRepo::new();
    repo.write("selected", "base\n");
    repo.write("other", "base\n");
    git::commit(&SYSTEM_GIT, &repo.0, "base", git::CommitContents::All).unwrap();
    repo.write("selected", "edited\n");
    repo.write("other", "edited\n");
    repo.git(&["add", "--", "selected", "other"]);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    let root = PathBuf::from(
        &app.repository_list.repositories[app.repository_list.selected_repository].path,
    );
    let counter = crate::test_support::GitCommandCount::new(&root);
    let selected = app
        .workspace
        .changes
        .iter()
        .position(|row| row.path == "selected")
        .unwrap();
    let other = app
        .workspace
        .changes
        .iter()
        .position(|row| row.path == "other")
        .unwrap();
    app.workspace.selection.active = selected;
    app.workspace.selection.paths.clear();
    app.workspace.selection.paths.insert("selected".into());
    app.set_staged(other, false);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while app.busy() {
        assert!(std::time::Instant::now() < deadline);
        app.poll_worker();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert!(app.view_is_current());
    assert!(app
        .workspace
        .changes
        .iter()
        .any(|row| row.path == "other" && !row.staged));
    assert_eq!(counter.get(), 1, "an unselected unstage is one Git command");

    let before = counter.get();
    app.set_staged(selected, false);
    while app.busy() {
        assert!(std::time::Instant::now() < deadline);
        app.poll_worker();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert_eq!(
        counter.get() - before,
        3,
        "a selected modified unstage is reset plus two diffs"
    );
    assert!(app
        .workspace
        .changes
        .iter()
        .any(|row| row.path == "selected" && !row.staged && row.unstaged));
}

#[test]
fn group_staging_preserves_other_files_and_working_tree() {
    let repo = TempRepo::new();
    for path in ["a", "b", "other"] {
        repo.write(path, "base\n");
    }
    git::commit(&SYSTEM_GIT, &repo.0, "base", git::CommitContents::All).unwrap();
    for path in ["a", "b", "other"] {
        repo.write(path, "edited\n");
    }
    git::set_staged_paths(&SYSTEM_GIT, &repo.0, &["a".into(), "b".into()], true).unwrap();
    assert_eq!(repo.git(&["diff", "--cached", "--name-only"]), "a\nb\n");
    git::set_staged_paths(&SYSTEM_GIT, &repo.0, &["a".into(), "b".into()], false).unwrap();
    assert!(repo.git(&["diff", "--cached"]).is_empty());
    for path in ["a", "b", "other"] {
        assert_eq!(
            std::fs::read_to_string(repo.0.join(path)).unwrap(),
            "edited\n"
        );
    }
    assert!(
        git::set_staged_paths(&SYSTEM_GIT, &repo.0, &["a".into(), "missing".into()], true).is_err()
    );
    assert!(repo.git(&["diff", "--cached"]).is_empty());
}
