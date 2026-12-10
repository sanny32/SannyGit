use super::*;
use crate::test_support::{TempRepo, SYSTEM_GIT};
use std::time::{Duration, Instant};

fn wait(app: &mut SannyGitApp) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while app.busy() {
        app.poll_worker();
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn published_commit_is_blocked_on_open_and_save_unless_allowed() {
    let remote = TempRepo::new();
    remote.git(&["init", "--bare", "--initial-branch=main"]);
    let repo = TempRepo::new();
    repo.git(&["remote", "add", "origin", remote.0.to_str().unwrap()]);
    repo.git(&["commit", "--allow-empty", "-m", "Base"]);
    let commit = git::head_oid(&SYSTEM_GIT, &repo.0).unwrap();
    repo.git(&["commit", "--allow-empty", "-m", "Tip"]);
    let tip = git::head_oid(&SYSTEM_GIT, &repo.0).unwrap();

    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.branches.entries = crate::branches::load(&SYSTEM_GIT, &repo.0).unwrap().refs;
    app.branches.current = true;
    app.workspace.history.commits = vec![crate::models::Commit::new(
        "Base",
        "",
        "",
        "",
        &commit,
        Vec::new(),
        0,
    )];
    let ctx = egui::Context::default();

    app.open_edit_commit_message(&ctx, &commit);
    wait(&mut app);
    app.dialogs.edit_message.as_mut().unwrap().message = "Edited".into();

    // Publish through a different branch with no upstream on the local branch.
    // The selected commit is an ancestor of the remote tip.
    repo.git(&["push", "origin", "HEAD:refs/heads/shared"]);
    app.submit_edit_commit_message();
    wait(&mut app);
    assert_eq!(
        app.workspace.error.as_deref(),
        Some(git::edit_message::PUSHED_COMMIT)
    );
    assert!(!app.edit_message_dialog_open());
    assert_eq!(git::head_oid(&SYSTEM_GIT, &repo.0).unwrap(), tip);

    app.branches.current = true;
    app.open_edit_commit_message(&ctx, &commit);
    wait(&mut app);
    assert!(!app.edit_message_dialog_open());
    assert_eq!(
        app.workspace.error.as_deref(),
        Some(git::edit_message::PUSHED_COMMIT)
    );

    app.settings.preferences.allow_modifying_pushed_commits = true;
    app.open_edit_commit_message(&ctx, &commit);
    assert!(app.edit_message_dialog_open());
    assert_eq!(app.dialogs.edit_message.as_ref().unwrap().message, "Edited");
    app.submit_edit_commit_message();
    wait(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert_eq!(
        repo.git(&["show", "-s", "--format=%s", "HEAD^"]).trim(),
        "Edited"
    );
    assert_eq!(
        repo.git(&["rev-parse", "refs/remotes/origin/shared"])
            .trim(),
        tip
    );
}
