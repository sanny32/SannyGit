use super::*;
use crate::{
    test_support::{linear_repo, SYSTEM_GIT},
    theme::ThemeChoice,
};
use std::time::{Duration, Instant};

fn wait_for_idle(app: &mut SannyGitApp) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while app.busy() {
        app.poll_worker();
        assert!(Instant::now() < deadline, "timed out waiting for worker");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn load_repo_sync(app: &mut SannyGitApp, repo: &crate::test_support::TempRepo) {
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.branches.entries = crate::branches::load(&SYSTEM_GIT, &repo.0).unwrap().refs;
    app.branches.current = true;
}

#[test]
fn edit_commit_author_prepare_validate_and_submit_on_temp_repo() {
    let ctx = egui::Context::default();
    let repo = linear_repo(2);
    repo.git(&["reset", "--hard", "HEAD"]);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);

    // Guards before repo loaded.
    assert!(!app.can_edit_commit_author("abcdef1"));
    assert!(!app.edit_author_dialog_open());
    app.open_edit_commit_author(&ctx, "abcdef1");
    app.submit_edit_commit_author();

    load_repo_sync(&mut app, &repo);

    let head = app.branches.head_commit.clone();
    assert!(app.can_edit_commit_author(&head));

    app.open_edit_commit_author(&ctx, &head);
    wait_for_idle(&mut app);
    assert!(app.edit_author_dialog_open());

    // Unchanged author does not start an operation.
    app.submit_edit_commit_author();
    assert!(!app.busy());

    // Invalid email does not start an operation.
    if let Some(dialog) = app.dialogs.edit_author.as_mut() {
        dialog.name = "New Author".into();
        dialog.email = "bad<email>".into();
    }
    app.submit_edit_commit_author();
    assert!(!app.busy());

    // Valid author change executes and updates commit author.
    if let Some(dialog) = app.dialogs.edit_author.as_mut() {
        dialog.name = "Updated Author".into();
        dialog.email = "updated@example.com".into();
    }
    app.submit_edit_commit_author();
    wait_for_idle(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    let author = repo.git(&["log", "-1", "--format=%an <%ae>"]);
    assert_eq!(author.trim(), "Updated Author <updated@example.com>");

    // Error branch of apply_edit_author_prepared.
    load_repo_sync(&mut app, &repo);
    let stale_dialog = Dialog {
        root: app.current_repo_path().unwrap().to_owned(),
        branch: app.branches.current_branch.clone(),
        head: app.branches.head_commit.clone(),
        commit: app.branches.head_commit.clone(),
        original_name: String::new(),
        original_email: String::new(),
        name: String::new(),
        email: String::new(),
        viewport: egui::ViewportId::ROOT,
        visible: true,
        focus: true,
    };
    app.apply_edit_author_prepared(stale_dialog, Err("author read failed".into()));
    assert_eq!(app.workspace.error.as_deref(), Some("author read failed"));
}
