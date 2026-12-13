use super::*;
use crate::test_support::SYSTEM_GIT;
use crate::{test_support::TempRepo, theme::ThemeChoice};
use std::time::{Duration, Instant};

fn wait(app: &mut SannyGitApp) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while app.busy() {
        assert!(Instant::now() < deadline);
        app.poll_worker();
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn opened() -> (TempRepo, SannyGitApp) {
    let repo = TempRepo::new();
    repo.write("file", "base\n");
    git::commit(&SYSTEM_GIT, &repo.0, "Base", git::CommitContents::All).unwrap();
    repo.write("file", "staged\n");
    repo.git(&["add", "file"]);
    repo.write("file", "unstaged\n");
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.workspace.commit.message = "Keep commit draft".into();
    (repo, app)
}

#[test]
fn group_discard_reviews_all_paths_and_requires_one_explicit_confirmation() {
    let (repo, mut app) = opened();
    repo.write("new", "remove\n");
    repo.write("other", "keep\n");
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.workspace.selection.paths = ["file".into(), "new".into()].into_iter().collect();
    let index = repo.git(&["ls-files", "--stage"]);
    app.open_discard();
    wait(&mut app);
    let dialog = app.dialogs.discard_dialog.as_ref().unwrap();
    assert_eq!(dialog.paths, vec!["file", "new"]);
    assert!(dialog.prepared.is_some());
    assert_eq!(dialog.additional.len(), 1);
    app.confirm_discard();
    assert!(!app.busy());
    assert!(repo.0.join("new").exists());
    app.dialogs.discard_dialog.as_mut().unwrap().confirmed = true;
    app.confirm_discard();
    wait(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert!(app.dialogs.discard_dialog.is_none());
    assert_eq!(
        std::fs::read_to_string(repo.0.join("file")).unwrap(),
        "staged\n"
    );
    assert!(!repo.0.join("new").exists());
    assert_eq!(
        std::fs::read_to_string(repo.0.join("other")).unwrap(),
        "keep\n"
    );
    assert_eq!(repo.git(&["ls-files", "--stage"]), index);
    assert_eq!(app.workspace.commit.message, "Keep commit draft");
}

#[test]
fn cancellation_and_unchecked_confirmation_cannot_modify_the_file_or_index() {
    let (repo, mut app) = opened();
    let index = repo.git(&["ls-files", "--stage"]);
    app.open_discard();
    app.dialogs.discard_dialog = None;
    wait(&mut app);
    assert!(app.dialogs.discard_dialog.is_none());
    assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"unstaged\n");
    app.open_discard();
    wait(&mut app);
    app.confirm_discard();
    assert!(!app.busy());
    assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"unstaged\n");
    assert_eq!(repo.git(&["ls-files", "--stage"]), index);
    app.dialogs.discard_dialog.as_mut().unwrap().confirmed = true;
    app.confirm_discard();
    wait(&mut app);
    assert!(app.workspace.error.is_none());
    assert!(app.dialogs.discard_dialog.is_none());
    assert_eq!(app.workspace.status, "File restored from index");
    assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"staged\n");
    assert_eq!(repo.git(&["ls-files", "--stage"]), index);
    assert_eq!(app.workspace.commit.message, "Keep commit draft");
}

#[test]
fn stale_review_keeps_new_work_and_resets_confirmation_until_reopening() {
    let (repo, mut app) = opened();
    app.open_discard();
    wait(&mut app);
    repo.write("file", "external new work\n");
    app.dialogs.discard_dialog.as_mut().unwrap().confirmed = true;
    app.confirm_discard();
    wait(&mut app);
    assert!(app
        .workspace
        .error
        .as_deref()
        .unwrap()
        .contains("changed after review"));
    let dialog = app.dialogs.discard_dialog.as_ref().unwrap();
    assert!(!dialog.confirmed && !dialog.running && dialog.prepared.is_none());
    assert_eq!(
        std::fs::read(repo.0.join("file")).unwrap(),
        b"external new work\n"
    );
    app.confirm_discard();
    assert!(!app.busy());
    app.dialogs.discard_dialog = None;
    app.open_discard();
    wait(&mut app);
    assert!(!app.dialogs.discard_dialog.as_ref().unwrap().confirmed);
    app.dialogs.discard_dialog.as_mut().unwrap().confirmed = true;
    app.confirm_discard();
    wait(&mut app);
    assert!(app.workspace.error.is_none());
    assert!(app.dialogs.discard_dialog.is_none());
    assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"staged\n");
}

#[test]
fn staged_only_changes_require_a_separate_unstage_action() {
    let (repo, mut app) = opened();
    repo.git(&["add", "file"]);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    assert!(app.discard_blocker().unwrap().contains("Unstage"));
    app.open_discard();
    assert!(app.dialogs.discard_dialog.is_none());
    app.set_staged(0, false);
    wait(&mut app);
    assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"unstaged\n");
    assert!(app.discard_blocker().is_none());
    app.open_discard();
    wait(&mut app);
    app.dialogs.discard_dialog.as_mut().unwrap().confirmed = true;
    app.confirm_discard();
    wait(&mut app);
    assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"base\n");
    assert!(repo.git(&["diff", "--cached", "--name-only"]).is_empty());
    assert_eq!(app.workspace.commit.message, "Keep commit draft");
}

#[test]
fn an_untracked_file_staged_after_review_is_not_deleted() {
    let repo = TempRepo::new();
    repo.write("new", "keep new\n");
    let mut app = SannyGitApp::with_theme(ThemeChoice::Dark);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.open_discard();
    wait(&mut app);
    assert_eq!(
        app.dialogs.discard_dialog.as_ref().unwrap().action,
        backend::Action::DeleteUntracked
    );
    repo.git(&["add", "new"]);
    app.dialogs.discard_dialog.as_mut().unwrap().confirmed = true;
    app.confirm_discard();
    wait(&mut app);
    assert!(app.workspace.error.is_some());
    assert_eq!(std::fs::read(repo.0.join("new")).unwrap(), b"keep new\n");
    assert_eq!(repo.git(&["show", ":new"]), "keep new\n");
    assert!(!app.dialogs.discard_dialog.as_ref().unwrap().confirmed);
}

#[test]
fn repository_changes_and_late_reviews_cannot_target_another_file() {
    let (repo, mut app) = opened();
    app.open_discard();
    wait(&mut app);
    let prepared = app
        .dialogs
        .discard_dialog
        .as_ref()
        .unwrap()
        .prepared
        .clone()
        .unwrap();
    app.apply_discard_prepared(
        "/another-repository".into(),
        "file".into(),
        Err("Late error".into()),
    );
    assert!(app.dialogs.discard_dialog.as_ref().unwrap().error.is_none());
    app.dialogs.discard_dialog.as_mut().unwrap().confirmed = true;
    app.repository_list.selected_repository = usize::MAX;
    app.confirm_discard();
    assert!(!app.busy());
    assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"unstaged\n");
    let root = app.dialogs.discard_dialog.as_ref().unwrap().root.clone();
    app.dialogs.discard_dialog = None;
    app.apply_discard_prepared(root, "file".into(), Ok(prepared));
    assert!(app.dialogs.discard_dialog.is_none());
}
#[test]
fn disconnected_worker_resets_the_dialog_without_changing_files() {
    let (repo, mut app) = opened();
    app.open_discard();
    wait(&mut app);
    let dialog = app.dialogs.discard_dialog.as_mut().unwrap();
    dialog.confirmed = true;
    dialog.running = true;
    app.set_view_current(false);
    let (sender, receiver) = std::sync::mpsc::channel();
    app.tasks.worker = Some(receiver.into());
    drop(sender);
    app.poll_worker();
    assert!(!app.busy());
    let dialog = app.dialogs.discard_dialog.as_ref().unwrap();
    assert!(!dialog.running && !dialog.confirmed && dialog.prepared.is_none());
    assert!(dialog
        .error
        .as_deref()
        .unwrap()
        .contains("stopped unexpectedly"));
    assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"unstaged\n");
    assert_eq!(repo.git(&["show", ":file"]), "staged\n");
}
