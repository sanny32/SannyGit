use crate::{
    app::{
        repositories::{Dialog, ResultMessage},
        SannyGitApp,
    },
    git::index_files::IndexFlags,
    models::{ChangeFile, ChangeKind, Repository},
    test_support::TempRepo,
    theme::ThemeChoice,
};

fn change_file(path: &str) -> ChangeFile {
    ChangeFile {
        path: path.into(),
        original_path: None,
        kind: ChangeKind::Modified,
        conflict_status: None,
        staged: false,
        unstaged: true,
        diff: String::new(),
    }
}

#[test]
fn starting_pending_clone_clears_previous_repository_files_and_keeps_draft() {
    let repo = TempRepo::new();
    let source_path = repo.0.to_string_lossy().into_owned();
    let destination_path = repo.0.join("clone").to_string_lossy().into_owned();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = vec![Repository {
        name: "source".into(),
        path: source_path.clone(),
    }];
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.branches.current_branch = "main".into();
    app.workspace.changes = vec![change_file("old-file.txt")];
    app.workspace
        .index_files
        .insert("tracked-old.txt".into(), IndexFlags::default());
    app.workspace.selection.active = 0;
    app.workspace.commit.message = "work in progress".into();
    app.manager.dialog = Some(Dialog::Clone);

    app.add_pending_clone(destination_path.clone());

    assert_eq!(app.repository_list.selected_repository, 1);
    assert_eq!(
        app.manager.pending_clone_path.as_deref(),
        Some(destination_path.as_str())
    );
    assert!(app.workspace.changes.is_empty());
    assert!(app.workspace.index_files.is_empty());
    assert_eq!(app.workspace.selection.active, usize::MAX);
    assert!(app.branches.current_branch.is_empty());
    assert!(app.workspace.commit.message.is_empty());
    assert!(!app.view_is_current());
    assert_eq!(app.manager.dialog, Some(Dialog::Clone));
    assert_eq!(
        app.workspace
            .commit
            .commit_drafts
            .get(&source_path)
            .map(|draft| draft.message.as_str()),
        Some("work in progress")
    );
}

#[test]
fn failed_pending_clone_removes_temporary_repository_and_restores_selection() {
    let repo = TempRepo::new();
    repo.write("source.txt", "content\n");
    let source_path = repo.0.to_string_lossy().into_owned();
    let destination_path = repo.0.join("clone").to_string_lossy().into_owned();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = vec![Repository {
        name: "source".into(),
        path: source_path.clone(),
    }];
    app.set_view_current(true);
    app.repository_list.selected_repository = 0;
    app.workspace.commit.message = "keep draft".into();
    app.add_pending_clone(destination_path);

    app.apply_repository_result(ResultMessage::Cloned {
        parent: source_path.clone(),
        group: None,
        result: Err("clone failed".into()),
    });

    assert_eq!(app.repository_list.repositories.len(), 1);
    assert_eq!(app.repository_list.repositories[0].path, source_path);
    assert_eq!(app.repository_list.selected_repository, 0);
    assert!(app.manager.pending_clone_path.is_none());
    assert_eq!(app.workspace.commit.message, "keep draft");

    let ctx = eframe::egui::Context::default();
    app.check_working_tree(&ctx);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !app.view_is_current() && std::time::Instant::now() < deadline {
        app.poll_working_tree();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(
        app.view_is_current(),
        "working tree was not restored: {:?}",
        app.workspace.error
    );
    assert_eq!(app.workspace.changes.len(), 1);
    assert_eq!(app.workspace.changes[0].path, "source.txt");
}
