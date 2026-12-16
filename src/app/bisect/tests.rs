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
    repo.git(&["reset", "--hard", "HEAD"]);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.branches.entries = crate::branches::load(&SYSTEM_GIT, &repo.0).unwrap().refs;
    app.branches.current = true;
    app.branches.branch_head_exists = true;
}

#[test]
fn bisect_start_mark_good_bad_and_reset_flow_on_temp_repo() {
    let repo = linear_repo(6);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);

    // Guards before repo is loaded.
    assert!(!app.can_bisect_start());
    assert!(!app.can_bisect_step());
    app.open_bisect_start();
    assert!(app.dialogs.bisect_start.is_none());
    app.submit_bisect_start();
    app.bisect_mark(true);
    app.bisect_reset();

    // Open real repository.
    load_repo_sync(&mut app, &repo);
    assert!(app.can_bisect_start());

    let oldest = repo.git(&["rev-parse", "HEAD~5"]).trim().to_owned();
    app.open_bisect_start();
    let dialog = app.dialogs.bisect_start.as_mut().expect("bisect dialog");
    assert_eq!(dialog.bad, "HEAD");
    dialog.good = oldest;

    app.submit_bisect_start();
    wait_for_idle(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert!(app.workspace.bisect.is_some());
    assert!(app.can_bisect_step());

    // Mark current bisect commit as good, then bad, then reset.
    app.bisect_mark(true);
    wait_for_idle(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);

    if app.can_bisect_step() {
        app.bisect_mark(false);
        wait_for_idle(&mut app);
        assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    }

    if app.can_bisect_step() {
        app.bisect_reset();
        wait_for_idle(&mut app);
        assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
        assert!(app.workspace.bisect.is_none());
        assert!(app.workspace.bisect_message.is_none());
    }
}
