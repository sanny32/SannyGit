use super::*;
use crate::{
    git,
    models::{ChangeFile, ChangeKind},
    test_support::{TempRepo, SYSTEM_GIT},
    theme::ThemeChoice,
};
use std::time::{Duration, Instant};

fn wait(app: &mut SannyGitApp) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while app.busy() {
        app.poll_worker();
        assert!(Instant::now() < deadline, "timed out waiting for worker");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn sequencer_guards_and_cherry_pick_rebase_revert_operations() {
    let repo = TempRepo::new();
    repo.write("f.txt", "line1\n");
    repo.git(&["add", "f.txt"]);
    repo.git(&["commit", "-m", "base"]);
    repo.git(&["checkout", "-b", "side"]);
    repo.write("f.txt", "side change\n");
    repo.git(&["add", "f.txt"]);
    repo.git(&["commit", "-m", "side commit"]);
    let side_oid = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&["checkout", "main"]);
    repo.write("f.txt", "main change\n");
    repo.git(&["add", "f.txt"]);
    repo.git(&["commit", "-m", "main commit"]);

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());

    // Guards when no sequence is in progress.
    assert!(!app.sequencer_continue_allowed());
    assert!(!app.sequencer_skip_allowed());
    app.continue_sequence();
    app.step_rebase();
    app.skip_sequence();
    assert!(!app.busy());

    // Conflicted change blocks continue & skip.
    app.workspace.merging = true;
    app.workspace.sequencing = Sequencing::CherryPick;
    app.workspace.changes.push(ChangeFile {
        path: "f.txt".into(),
        original_path: None,
        kind: ChangeKind::Conflicted,
        conflict_status: Some("UU"),
        staged: false,
        unstaged: true,
        diff: String::new(),
    });
    assert!(!app.sequencer_continue_allowed());
    assert!(!app.sequencer_skip_allowed());

    // Start a real conflicting cherry-pick, then skip it through skip_sequence.
    let _ = crate::test_support::git_command()
        .current_dir(&repo.0)
        .args(["cherry-pick", &side_oid])
        .output()
        .unwrap();
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    assert_eq!(app.workspace.sequencing, Sequencing::CherryPick);
    // Clear conflict marker in app state to test skip_sequence execution path.
    app.workspace.changes.clear();
    assert!(app.sequencer_skip_allowed());
    app.skip_sequence();
    wait(&mut app);

    // Start a real conflicting cherry-pick, resolve conflict, and continue_sequence.
    let _ = crate::test_support::git_command()
        .current_dir(&repo.0)
        .args(["cherry-pick", &side_oid])
        .output()
        .unwrap();
    repo.write("f.txt", "resolved\n");
    repo.git(&["add", "f.txt"]);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    assert!(app.sequencer_continue_allowed());
    app.continue_sequence();
    wait(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);

    // Exercise Rebase & Revert error paths when no actual sequence exists.
    for seq in [Sequencing::Rebase, Sequencing::Revert] {
        app.workspace.merging = true;
        app.workspace.sequencing = seq;
        app.workspace.changes.clear();
        app.continue_sequence();
        wait(&mut app);

        app.workspace.merging = true;
        app.workspace.sequencing = seq;
        app.workspace.changes.clear();
        app.skip_sequence();
        wait(&mut app);
    }

    // Exercise step_rebase error path.
    app.workspace.merging = true;
    app.workspace.sequencing = Sequencing::Rebase;
    app.workspace.changes.clear();
    app.step_rebase();
    wait(&mut app);
}
