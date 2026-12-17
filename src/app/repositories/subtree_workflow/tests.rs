use super::*;
use crate::{
    models::{BranchRef, ChangeFile, ChangeKind, RefKind, Repository},
    test_support::{TempRepo, SYSTEM_GIT},
    theme::ThemeChoice,
};
use std::{collections::BTreeSet, sync::atomic::AtomicBool};

#[test]
fn subtree_dialog_kinds_openers_and_execute_validation() {
    for kind in [
        SubtreeDialogKind::Add,
        SubtreeDialogKind::Merge,
        SubtreeDialogKind::Push,
        SubtreeDialogKind::Reset,
        SubtreeDialogKind::Split,
    ] {
        assert!(!kind.title().is_empty());
        assert!(!kind.description().is_empty());
        assert!(!kind.action_label().is_empty());
    }

    let repo = TempRepo::new();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = vec![Repository {
        name: "demo".into(),
        path: repo.0.to_string_lossy().into_owned(),
    }];
    app.repository_list.selected_repository = 0;
    app.manager.subtree_context.remotes = vec!["origin".into()];
    app.branches.entries = vec![BranchRef {
        name: "feature/sub".into(),
        full_name: "refs/heads/feature/sub".into(),
        hash: "a".repeat(40),
        upstream: None,
        upstream_remote: None,
        upstream_delta: None,
        upstream_gone: false,
        worktree_path: None,
        tag_subject: None,
        created_unix: 0,
        current: false,
        kind: RefKind::Local,
    }];
    app.branches.selected_branch = "refs/heads/feature/sub".into();
    app.workspace.changes = vec![ChangeFile {
        path: "vendor/lib/mod.rs".into(),
        original_path: None,
        kind: ChangeKind::Modified,
        conflict_status: None,
        staged: false,
        unstaged: true,
        diff: String::new(),
    }];
    app.workspace.selection.paths = BTreeSet::from(["vendor/lib/mod.rs".into()]);

    assert!(app.selected_non_current_branch().is_some());
    for kind in [
        SubtreeDialogKind::Add,
        SubtreeDialogKind::Merge,
        SubtreeDialogKind::Push,
        SubtreeDialogKind::Reset,
        SubtreeDialogKind::Split,
    ] {
        app.tasks.worker = None;
        app.open_subtree_dialog(kind);
        assert_eq!(app.manager.subtree_form.kind, kind);
        if kind == SubtreeDialogKind::Add {
            assert!(app.manager.subtree_form.prefix.is_empty());
        } else {
            assert_eq!(app.manager.subtree_form.prefix, "vendor/lib");
        }
    }

    // execute() dispatches all 5 variants (empty options fail validation fast without mutating).
    let cancel = AtomicBool::new(false);
    for kind in [
        SubtreeDialogKind::Add,
        SubtreeDialogKind::Merge,
        SubtreeDialogKind::Push,
        SubtreeDialogKind::Reset,
        SubtreeDialogKind::Split,
    ] {
        let form = SubtreeForm {
            kind,
            ..Default::default()
        };
        assert!(execute(&SYSTEM_GIT, &repo.0, &form, &cancel).is_err());
    }
}
