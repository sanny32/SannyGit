use super::*;
use crate::test_support::SYSTEM_GIT;
use crate::{test_support::TempRepo, theme::ThemeChoice};
use std::time::{Duration, Instant};

fn wait(app: &mut SannyGitApp) {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        app.poll_worker();
        app.load_pending_stashes();
        if !app.busy() {
            break;
        }
        assert!(Instant::now() < deadline, "Stash worker timed out");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn stash_workflow_preserves_commit_draft_saves_directly_and_confirms_drop() {
    let repo = TempRepo::new();
    repo.write("file", "base\n");
    git::commit(&SYSTEM_GIT, &repo.0, "Base", git::CommitContents::All).unwrap();
    repo.write("file", "staged\n");
    repo.git(&["add", "file"]);
    repo.write("file", "unstaged\n");
    repo.write("new", "new\n");
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.workspace.commit.message = "Commit draft remains".into();
    app.open_stashes();
    wait(&mut app);
    app.run_stash(Action::Save);
    assert!(!app.busy());
    assert!(backend::list(&SYSTEM_GIT, &repo.0).unwrap().is_empty());
    app.open_save_stash();
    app.dialogs.stash_dialog.as_mut().unwrap().include_untracked = true;
    app.run_stash(Action::Save);
    assert!(!app.modal_dialog_open());
    wait(&mut app);
    assert!(app.workspace.error.is_none());
    assert_eq!(app.workspace.status, "Stash saved");
    assert!(app.workspace.changes.is_empty());
    assert_eq!(app.workspace.commit.message, "Commit draft remains");
    assert!(app.dialogs.stash_dialog.is_none());
    app.open_stashes();
    wait(&mut app);
    assert_eq!(app.dialogs.stash_dialog.as_ref().unwrap().entries.len(), 1);
    app.dialogs.stash_dialog.as_mut().unwrap().selected = Some(0);
    app.run_stash(Action::Apply);
    assert!(!app.busy());
    assert!(app.workspace.changes.is_empty());
    app.load_selected_stash_files();
    wait(&mut app);
    let selected = app
        .dialogs
        .stash_dialog
        .as_ref()
        .unwrap()
        .selected_entry()
        .unwrap()
        .clone();
    app.reload_stashes();
    wait(&mut app);
    assert_eq!(
        app.dialogs.stash_dialog.as_ref().unwrap().selected_entry(),
        Some(&selected)
    );
    assert!(app
        .dialogs
        .stash_dialog
        .as_ref()
        .unwrap()
        .entry_files
        .is_some());
    app.run_stash(Action::Apply);
    wait(&mut app);
    assert!(app.workspace.error.is_none());
    assert_eq!(app.workspace.status, "Stash applied; entry retained");
    assert_eq!(app.workspace.commit.message, "Commit draft remains");
    assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"unstaged\n");
    assert_eq!(repo.git(&["show", ":file"]), "staged\n");
    assert!(app.dialogs.stash_dialog.is_none());
    app.open_stashes();
    wait(&mut app);
    app.dialogs.stash_dialog.as_mut().unwrap().selected = Some(0);
    app.load_selected_stash_files();
    wait(&mut app);
    app.run_stash(Action::Drop);
    assert!(!app.busy());
    assert_eq!(backend::list(&SYSTEM_GIT, &repo.0).unwrap().len(), 1);
    app.dialogs.stash_dialog.as_mut().unwrap().confirm_drop = true;
    app.run_stash(Action::Drop);
    wait(&mut app);
    assert!(backend::list(&SYSTEM_GIT, &repo.0).unwrap().is_empty());
    assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"unstaged\n");
    assert_eq!(app.workspace.commit.message, "Commit draft remains");
}

#[test]
fn conflict_results_keep_entry_and_actual_conflicts_and_refresh_selected_files() {
    let repo = TempRepo::new();
    repo.write("file", "base\n");
    git::commit(&SYSTEM_GIT, &repo.0, "Base", git::CommitContents::All).unwrap();
    repo.write("file", "stashed\n");
    backend::save(
        &SYSTEM_GIT,
        &repo.0,
        "Conflict",
        &backend::preview_save(&SYSTEM_GIT, &repo.0, false).unwrap(),
    )
    .unwrap();
    repo.write("file", "diverged\n");
    git::commit(&SYSTEM_GIT, &repo.0, "Diverged", git::CommitContents::All).unwrap();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Dark);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.workspace.commit.message = "Keep draft".into();
    app.open_stashes();
    wait(&mut app);
    let dialog = app.dialogs.stash_dialog.as_mut().unwrap();
    dialog.selected = Some(0);
    dialog.restore_index = false;
    app.load_selected_stash_files();
    wait(&mut app);
    app.run_stash(Action::Pop);
    wait(&mut app);
    assert!(app.workspace.error.as_deref().unwrap().contains("retained"));
    assert!(!app.workspace.status.contains("applied and removed"));
    let dialog = app.dialogs.stash_dialog.as_ref().unwrap();
    assert_eq!(dialog.entries.len(), 1);
    assert_eq!(dialog.entry_files.as_deref().unwrap(), ["file"]);
    assert!(app
        .workspace
        .changes
        .iter()
        .any(|change| change.kind == crate::models::ChangeKind::Conflicted));
    assert_eq!(app.workspace.commit.message, "Keep draft");
}

#[test]
fn late_stash_file_results_cannot_replace_another_selection_or_repository() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let repo = TempRepo::new();
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.open_stashes();
    wait(&mut app);
    let path = app.dialogs.stash_dialog.as_ref().unwrap().path.clone();
    app.apply_stash_result(
        path.clone(),
        ResultMessage::EntryFiles {
            entry: backend::Entry {
                oid: "a".repeat(40),
                date: "2026-12-01T19:49:00Z".into(),
                message: "No longer selected".into(),
            },
            result: Ok(vec!["no-longer-selected.txt".into()]),
        },
    );
    assert!(app
        .dialogs
        .stash_dialog
        .as_ref()
        .unwrap()
        .entry_files
        .is_none());
    app.apply_stash_result(
        "/another-repository".into(),
        ResultMessage::List(Ok(Vec::new())),
    );
    assert_eq!(app.dialogs.stash_dialog.as_ref().unwrap().path, path);
    app.dialogs.stash_dialog = None;
    app.apply_stash_result(path, ResultMessage::List(Err("Late error".into())));
    assert!(app.dialogs.stash_dialog.is_none());
}

fn wait_with_refs(app: &mut SannyGitApp) {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        app.poll_worker();
        app.poll_refs();
        app.load_pending_stashes();
        app.workspace.history.history_pending = false;
        app.load_refs();
        if !app.busy() && !app.branches.pending && app.branches.worker.is_none() {
            break;
        }
        assert!(Instant::now() < deadline, "Stash/ref worker timed out");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn branches_stashes_reload_after_save_load_entry_files_and_clear_after_drop() {
    let repo = TempRepo::new();
    repo.write("file", "base\n");
    git::commit(&SYSTEM_GIT, &repo.0, "Base", git::CommitContents::All).unwrap();
    repo.write("file", "wip change\n");

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.workspace.history.history_pending = false;
    wait_with_refs(&mut app);
    assert!(app.branches.current);
    assert!(app.branches.stashes.is_empty());

    // Save a stash through the standard dialog flow; ref reload refreshes branches.stashes.
    app.open_save_stash();
    app.dialogs.stash_dialog.as_mut().unwrap().message = "wip: experiment".into();
    app.run_stash(Action::Save);
    app.workspace.history.history_pending = false;
    wait_with_refs(&mut app);
    assert_eq!(app.branches.stashes.len(), 1);
    assert!(app.branches.stashes[0].message.contains("wip: experiment"));
    assert!(chrono::DateTime::parse_from_rfc3339(&app.branches.stashes[0].date).is_ok());

    // Opening a stash from the Branches panel selects it and loads its files.
    app.open_stash_entry(0, true);
    let dialog = app.dialogs.stash_dialog.as_ref().unwrap();
    assert!(dialog.managing);
    assert!(dialog.focus_rename);
    assert_eq!(dialog.selected, Some(0));
    assert_eq!(dialog.rename_message, app.branches.stashes[0].message);
    wait(&mut app);
    let dialog = app.dialogs.stash_dialog.as_mut().unwrap();
    assert_eq!(dialog.entry_files.as_deref().unwrap(), ["file"]);

    // Dropping the stash clears branches.stashes on the post-operation ref reload.
    dialog.confirm_drop = true;
    app.run_stash(Action::Drop);
    app.workspace.history.history_pending = false;
    wait_with_refs(&mut app);
    assert!(app.branches.stashes.is_empty());
    assert_eq!(app.branches.selected_stash, None);
}
