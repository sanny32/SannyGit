use super::*;
use crate::{
    models::{ChangeFile, ChangeKind, Repository},
    test_support::TempRepo,
    theme::ThemeChoice,
};
use std::time::{Duration, Instant};

fn wait_until(app: &mut SannyGitApp, ctx: &Context, pred: impl Fn(&SannyGitApp) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        app.poll_blame(ctx);
        if pred(app) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("timed out waiting for blame result");
}

#[test]
fn blame_navigation_history_and_real_repo_polling() {
    let ctx = Context::default();
    let repo = TempRepo::new();
    repo.write("sample.txt", "alpha\nbeta\n");
    repo.git(&["add", "sample.txt"]);
    repo.git(&["commit", "-m", "Add sample.txt"]);
    repo.write("sample.txt", "alpha\nbeta2\n");
    repo.git(&["add", "sample.txt"]);
    repo.git(&["commit", "-m", "Update sample.txt"]);

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let root = repo.0.to_string_lossy().into_owned();

    // Closed guards.
    assert!(!app.can_open_blame());
    app.open_blame(&ctx);
    app.blame_navigate(Some("HEAD".into()), "sample.txt".into());
    app.blame_back();
    app.blame_forward();
    app.blame_reload();
    app.poll_blame(&ctx);

    // Attach repository and tracked selection.
    app.repository_list.repositories = vec![Repository {
        name: "test".into(),
        path: root.clone(),
    }];
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.workspace.changes = vec![
        ChangeFile {
            path: "sample.txt".into(),
            original_path: None,
            kind: ChangeKind::Modified,
            conflict_status: None,
            staged: false,
            unstaged: true,
            diff: String::new(),
        },
        ChangeFile {
            path: "untracked.txt".into(),
            original_path: None,
            kind: ChangeKind::Untracked,
            conflict_status: None,
            staged: false,
            unstaged: true,
            diff: String::new(),
        },
    ];
    app.workspace.selection.paths = std::collections::BTreeSet::from(["untracked.txt".into()]);
    assert!(!app.can_open_blame());

    app.workspace.selection.paths = std::collections::BTreeSet::from(["sample.txt".into()]);
    assert!(app.can_open_blame());
    app.open_blame(&ctx);
    assert!(app.dialogs.blame.as_ref().unwrap().loading());

    wait_until(&mut app, &ctx, |app| {
        app.dialogs
            .blame
            .as_ref()
            .is_some_and(|w| !w.loading() && w.result.is_some())
    });
    assert_eq!(
        app.dialogs
            .blame
            .as_ref()
            .unwrap()
            .result
            .as_ref()
            .unwrap()
            .lines
            .len(),
        2
    );

    // Navigate to HEAD~1, then back, then forward, then reload.
    app.blame_navigate(Some("HEAD~1".into()), "sample.txt".into());
    assert_eq!(app.dialogs.blame.as_ref().unwrap().back_stack.len(), 1);
    assert_eq!(
        app.dialogs.blame.as_ref().unwrap().revision.as_deref(),
        Some("HEAD~1")
    );

    app.blame_back();
    assert!(app.dialogs.blame.as_ref().unwrap().revision.is_none());
    assert_eq!(app.dialogs.blame.as_ref().unwrap().forward_stack.len(), 1);

    // Back with empty stack is a no-op.
    app.blame_back();

    app.blame_forward();
    assert_eq!(
        app.dialogs.blame.as_ref().unwrap().revision.as_deref(),
        Some("HEAD~1")
    );
    // Forward with empty stack is a no-op.
    app.blame_forward();

    app.blame_reload();
    assert!(app.dialogs.blame.as_ref().unwrap().pending);

    app.close_blame();
    assert!(app.dialogs.blame.is_none());
}
