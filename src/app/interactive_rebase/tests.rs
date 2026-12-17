use super::*;
use crate::{
    rebase::interactive::{InteractivePlan, TodoAction, TodoEntry},
    test_support::{TempRepo, SYSTEM_GIT},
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

fn load_repo_sync(app: &mut SannyGitApp, repo: &TempRepo) {
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    let loaded = crate::branches::load(&SYSTEM_GIT, &repo.0).unwrap();
    app.branches.entries = loaded.refs;
    app.branches.branch_head_exists = loaded.has_head;
    app.branches.current = true;
    app.set_view_current(true);
    app.workspace.history.commits = crate::history::load(&SYSTEM_GIT, &repo.0, false)
        .unwrap()
        .commits;
}

#[test]
fn apply_interactive_plan_and_modify_split_cover_stale_error_and_valid_paths() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let viewport = egui::ViewportId::ROOT;
    app.repository_list.repositories = vec![crate::models::Repository {
        name: "demo".into(),
        path: "/repo".into(),
    }];
    app.repository_list.selected_repository = 0;
    app.branches.current_branch = "main".into();
    app.branches.head_commit = "head123".into();

    let one_entry = InteractivePlan {
        base: Some("base000".into()),
        entries: vec![TodoEntry {
            hash: "head123".into(),
            short_hash: "head123".into(),
            subject: "Only commit".into(),
            full_message: "Only commit".into(),
            action: TodoAction::Pick,
            edited_message: "Only commit".into(),
        }],
    };
    let two_entries = InteractivePlan {
        base: Some("base000".into()),
        entries: vec![
            TodoEntry {
                hash: "c1".into(),
                short_hash: "c1".into(),
                subject: "First".into(),
                full_message: "First msg".into(),
                action: TodoAction::Pick,
                edited_message: "First msg".into(),
            },
            TodoEntry {
                hash: "head123".into(),
                short_hash: "head123".into(),
                subject: "Second".into(),
                full_message: "Second msg".into(),
                action: TodoAction::Pick,
                edited_message: "Second msg".into(),
            },
        ],
    };

    // Stale result is ignored.
    app.apply_interactive_plan_loaded(
        "/other".into(),
        "main".into(),
        "head123".into(),
        viewport,
        false,
        Ok(two_entries.clone()),
    );
    assert!(app.dialogs.interactive_rebase.is_none());

    // Error sets workspace.error.
    app.apply_interactive_plan_loaded(
        "/repo".into(),
        "main".into(),
        "head123".into(),
        viewport,
        false,
        Err("boom".into()),
    );
    assert_eq!(app.workspace.error.as_deref(), Some("boom"));

    // Squash with <2 commits reports error.
    app.workspace.error = None;
    app.apply_interactive_plan_loaded(
        "/repo".into(),
        "main".into(),
        "head123".into(),
        viewport,
        true,
        Ok(one_entry),
    );
    assert!(app.dialogs.squash.is_none());
    assert!(app.workspace.error.is_some());

    // Squash with 2 commits opens SquashDialog with combined message.
    app.apply_interactive_plan_loaded(
        "/repo".into(),
        "main".into(),
        "head123".into(),
        viewport,
        true,
        Ok(two_entries.clone()),
    );
    let squash = app.dialogs.squash.as_ref().expect("squash dialog opened");
    assert_eq!(squash.message, "First msg\n\nSecond msg");
    assert_eq!(squash.commits.len(), 2);

    // Non-squash opens InteractiveRebaseDialog.
    app.apply_interactive_plan_loaded(
        "/repo".into(),
        "main".into(),
        "head123".into(),
        viewport,
        false,
        Ok(two_entries),
    );
    assert!(app.dialogs.interactive_rebase.is_some());

    // ModifySplit checked: stale ignored, error sets workspace.error, Ok opens dialog.
    let make_ms = |root: &str| ModifySplitDialog {
        kind: ModifyKind::Modify,
        root: root.into(),
        branch: "main".into(),
        head: "head123".into(),
        commit: "c1".into(),
        subject: "First".into(),
        viewport,
    };
    app.apply_modify_split_checked(make_ms("/other"), Ok(()));
    assert!(app.dialogs.modify_split.is_none());

    app.workspace.error = None;
    app.apply_modify_split_checked(make_ms("/repo"), Err("cannot split".into()));
    assert_eq!(app.workspace.error.as_deref(), Some("cannot split"));

    app.apply_modify_split_checked(make_ms("/repo"), Ok(()));
    assert!(app.dialogs.modify_split.is_some());

    let ctx = egui::Context::default();
    let repo = TempRepo::new();
    for i in 1..=3 {
        repo.write(&format!("file{i}.txt"), &format!("content {i}\n"));
        repo.git(&["add", "."]);
        repo.git(&["commit", "-m", &format!("Commit {i}")]);
    }
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    load_repo_sync(&mut app, &repo);

    // Oldest of the top 2 commits (HEAD~1).
    let head = app.branches.head_commit.clone();
    let parent = repo.git(&["rev-parse", "HEAD~1"]).trim().to_owned();
    assert!(app.can_rewrite_commit(&parent));
    assert!(app.can_squash_from(&head));
    assert!(app.can_squash_from(&parent));

    // 1. Open interactive rebase, reword top commit, submit.
    app.open_interactive_rebase(&ctx, &parent);
    wait_for_idle(&mut app);
    let dialog = app
        .dialogs
        .interactive_rebase
        .as_mut()
        .expect("interactive rebase dialog");
    assert_eq!(dialog.plan.entries.len(), 2);
    dialog.plan.entries[1].action = TodoAction::Reword;
    dialog.plan.entries[1].edited_message = "Reworded commit 3".into();
    app.submit_interactive_rebase();
    wait_for_idle(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert!(repo
        .git(&["log", "-1", "--format=%s"])
        .contains("Reworded commit 3"));

    // 2. Open squash from HEAD, submit.
    load_repo_sync(&mut app, &repo);
    let new_head = app.branches.head_commit.clone();
    app.open_squash(&ctx, &new_head);
    wait_for_idle(&mut app);
    let squash = app.dialogs.squash.as_mut().expect("squash dialog");
    squash.message = "Squashed 2 and 3".into();
    app.submit_squash();
    wait_for_idle(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert!(repo
        .git(&["log", "-1", "--format=%s"])
        .contains("Squashed 2 and 3"));

    // 3. Open modify on HEAD, submit (pauses for edit), then abort cleanly.
    load_repo_sync(&mut app, &repo);
    let head_after_squash = app.branches.head_commit.clone();
    app.open_modify_or_split(&ctx, ModifyKind::Modify, &head_after_squash);
    wait_for_idle(&mut app);
    assert!(app.dialogs.modify_split.is_some());
    app.submit_modify_or_split();
    wait_for_idle(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);

    // 4. Abort paused rebase, create a side branch, and run open_rebase_to_head + submit_rebase_to_head.
    repo.git(&["rebase", "--abort"]);
    repo.git(&["branch", "side", "HEAD~1"]);
    load_repo_sync(&mut app, &repo);
    assert!(app.can_rebase_to_head());
    app.open_rebase_to_head(Some("refs/heads/side"));
    let dialog = app
        .dialogs
        .rebase_to_head
        .as_ref()
        .expect("rebase_to_head dialog");
    assert_eq!(dialog.selected, "side");
    app.submit_rebase_to_head();
    wait_for_idle(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
}
