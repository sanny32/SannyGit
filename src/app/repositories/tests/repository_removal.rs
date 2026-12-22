use super::super::super::*;
use super::*;

#[test]
fn removing_active_repository_keeps_files_and_persists_the_removal() {
    let repo = crate::test_support::TempRepo::new();
    repo.write("keep.txt", "local changes");
    let path = repo.0.to_string_lossy().into_owned();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = vec![crate::models::Repository {
        name: "Test".into(),
        path: path.clone(),
    }];
    app.repository_list.selected_repository = 0;
    app.workspace.changes = crate::mock_data::changes();
    app.workspace.history.commits = crate::mock_data::commits();
    app.branches.entries = crate::mock_data::refs();
    app.workspace.commit.message = "Draft".into();
    app.manager.group_name = "Work".into();
    app.add_group();
    app.assign_group(&path, Some("Work".into()));
    app.manager.highlighted_repository = Some(path.clone());
    app.request_remove_repository(path.clone());
    assert_eq!(app.manager.dialog, Some(Dialog::RemoveRepository));
    assert_eq!(app.repository_list.repositories.len(), 1);
    assert_eq!(app.workspace.commit.message, "Draft");
    app.confirm_remove_repository();
    assert!(app.repository_list.repositories.is_empty());
    assert_eq!(app.repository_list.selected_repository, usize::MAX);
    assert!(
        app.workspace.changes.is_empty()
            && app.workspace.history.commits.is_empty()
            && app.branches.entries.is_empty()
    );
    assert!(app.workspace.commit.message.is_empty());
    assert!(app.manager.preferences.groups[0].paths.is_empty());
    assert!(app.manager.highlighted_repository.is_none());
    assert!(repo.0.join(".git").is_dir());
    assert_eq!(
        std::fs::read_to_string(repo.0.join("keep.txt")).unwrap(),
        "local changes"
    );
    let mut storage = Storage::default();
    eframe::App::save(&mut app, &mut storage);
    assert!(
        crate::persistence::get_value::<Vec<String>>(&storage, "sannygit.repositories")
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        crate::persistence::get_value::<Option<String>>(&storage, "sannygit.active_repository"),
        Some(None)
    );
}
#[test]
fn removing_inactive_repository_preserves_active_selection_and_draft() {
    for selected in [0, 2, usize::MAX] {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Dark);
        app.repository_list.repositories = crate::mock_data::repositories();
        app.repository_list.selected_repository = selected;
        let active_path = app
            .repository_list
            .repositories
            .get(selected)
            .map(|r| r.path.clone());
        app.workspace.commit.message = "Keep this draft".into();
        let path = app.repository_list.repositories[1].path.clone();
        app.workspace.commit.commit_drafts.insert(
            path.clone(),
            crate::app::PersistedCommitDraft {
                message: "Inactive draft".into(),
                ..Default::default()
            },
        );
        app.request_remove_repository(path.clone());
        app.confirm_remove_repository();
        assert_eq!(
            app.repository_list
                .repositories
                .get(app.repository_list.selected_repository)
                .map(|r| r.path.clone()),
            active_path
        );
        assert_eq!(app.workspace.commit.message, "Keep this draft");
        assert!(!app.workspace.commit.commit_drafts.contains_key(&path));
        assert!(!app
            .repository_list
            .repositories
            .iter()
            .any(|r| repository::same_path(&r.path, &path)));
    }
}
#[test]
fn removal_requires_a_pending_confirmation_and_an_idle_worker() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Dark);
    app.repository_list.repositories = crate::mock_data::repositories();
    let path = app.repository_list.repositories[0].path.clone();
    app.request_remove_repository(path.clone());
    app.manager.dialog = None; // Cancelled confirmation.
    app.confirm_remove_repository();
    assert_eq!(app.repository_list.repositories.len(), 4);
    app.request_remove_repository(path);
    let (_sender, receiver) = mpsc::channel();
    app.tasks.worker = Some(receiver.into());
    app.confirm_remove_repository();
    assert_eq!(app.repository_list.repositories.len(), 4);
    assert_eq!(app.manager.dialog, Some(Dialog::RemoveRepository));
}
#[test]
fn repository_change_drops_scoped_dialogs_and_keeps_them_on_refresh() {
    let first = crate::test_support::TempRepo::new();
    let second = crate::test_support::TempRepo::new();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &first.0).unwrap());
    app.workspace.commit.message = "Keep".into();
    open_scoped_dialogs(&mut app);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &first.0).unwrap());
    assert!(app.dialogs.push_up_to.is_some());
    assert!(app.dialogs.ignore_dialog.is_some());
    assert!(app.dialogs.merge_dialog.is_some());
    assert!(app.dialogs.revert_merge_dialog.is_some());
    assert_eq!(app.branches.new_branch_name, "feature");
    assert_eq!(app.workspace.commit.message, "Keep");
    app.apply_snapshot(git::load(&SYSTEM_GIT, &second.0).unwrap());
    assert_scoped_dialogs_closed(&app);
    assert!(app.workspace.commit.message.is_empty());
    app.apply_snapshot(git::load(&SYSTEM_GIT, &first.0).unwrap());
    assert_eq!(app.workspace.commit.message, "Keep");
    open_scoped_dialogs(&mut app);
    app.close_repository(true);
    assert_scoped_dialogs_closed(&app);
    assert_eq!(app.repository_list.selected_repository, usize::MAX);
    assert!(app.workspace.commit.message.is_empty());
}
fn open_scoped_dialogs(app: &mut SannyGitApp) {
    app.dialogs.push_up_to = Some(super::super::super::push_up_to::Dialog {
        root: "old".into(),
        commit: "abc".into(),
        subject: "Subject".into(),
        branch_name: "main".into(),
        upstream: "origin/main".into(),
        force_with_lease: false,
        preview: None,
        error: None,
    });
    app.dialogs.ignore_dialog = Some(super::super::super::file_selection::IgnoreDialog {
        root: "old".into(),
        paths: vec!["new.txt".into()],
        parent: None,
        use_parent: false,
        use_pattern: false,
        pattern: String::new(),
    });
    app.dialogs.merge_dialog = Some(super::super::super::merge::Dialog {
        operation: super::super::super::merge::Operation::Merge,
        root: "old".into(),
        snapshot: None,
        tag: None,
        fast_forward_only: false,
        selected: None,
        shown: Default::default(),
        filter: String::new(),
        branches_open: false,
        include_tracked: true,
        include_head: true,
    });
    app.dialogs.revert_merge_dialog = Some(super::super::super::commit_ops::RevertMergeDialog {
        root: "old".into(),
        commit: "abc".into(),
        parents: vec!["one".into(), "two".into()],
        expected_head: "abc".into(),
        expected_branch: "main".into(),
    });
    app.branches.new_branch_name = "feature".into();
}
fn assert_scoped_dialogs_closed(app: &SannyGitApp) {
    assert!(app.dialogs.push_up_to.is_none());
    assert!(app.dialogs.ignore_dialog.is_none());
    assert!(app.dialogs.merge_dialog.is_none());
    assert!(app.dialogs.revert_merge_dialog.is_none());
    assert!(app.branches.new_branch_name.is_empty());
}
#[test]
fn closing_keeps_bookmarks_and_groups_and_requires_draft_confirmation() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Dark);
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.workspace.changes = crate::mock_data::changes();
    app.workspace.history.commits = crate::mock_data::commits();
    app.branches.entries = crate::mock_data::refs();
    app.branches.current_branch = "main".into();
    app.manager.group_name = "Work".into();
    app.add_group();
    let path = app.repository_list.repositories[0].path.clone();
    app.assign_group(&path, Some("Work".into()));
    app.workspace.commit.message = "Unsaved message".into();
    let (sender, receiver) = mpsc::channel();
    app.branches.worker = Some(receiver.into());
    app.close_repository(false);
    assert_eq!(app.manager.dialog, Some(Dialog::CloseRepository));
    assert_eq!(app.repository_list.selected_repository, 0);
    assert!(!app.workspace.changes.is_empty());
    assert!(app.branches.worker.is_some());
    app.close_repository(true);
    assert!(app.branches.worker.is_none());
    assert!(sender
        .send(WorkerResult::Refs {
            path: path.clone(),
            result: Err("Late read".into()),
        })
        .is_err());
    assert_eq!(app.repository_list.selected_repository, usize::MAX);
    assert!(
        app.workspace.changes.is_empty()
            && app.branches.entries.is_empty()
            && app.workspace.history.commits.is_empty()
    );
    assert!(!app.workspace.history.history_pending && !app.branches.pending);
    assert!(!app.view_is_current());
    assert!(app.workspace.commit.message.is_empty());
    assert_eq!(app.repository_list.repositories.len(), 4);
    assert_eq!(app.manager.preferences.groups[0].paths, vec![path]);
}
#[test]
fn open_in_terminal_runs_during_generation_and_reports_missing_folder_errors() {
    let repo = crate::test_support::TempRepo::new();
    let missing = repo.0.join("removed-worktree");
    let missing_text = missing.to_string_lossy().into_owned();

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.workspace.commit.generating_message = true;
    assert!(app.view_job_during_generation(&Job::OpenInTerminal(missing_text.clone())));
    app.run_repository_job(Job::OpenInTerminal(missing_text));
    assert_eq!(app.workspace.status, "Opening terminal…");
    assert!(app.tasks.worker.is_none());
    let receiver = app
        .tasks
        .external_reader
        .take()
        .expect("OpenInTerminal during generation should use the external reader");
    let WorkerResult::RepositoryTask(message) =
        receiver.recv_timeout(Duration::from_secs(5)).unwrap()
    else {
        panic!("expected repository task result");
    };
    app.apply_repository_result(*message);
    let error = app
        .workspace
        .error
        .as_deref()
        .expect("missing repository folder should surface a modal error");
    assert!(error.contains("Cannot open terminal"), "{error}");
    assert!(app.modal_dialog_open());
    assert_eq!(app.workspace.status, "Generating commit message…");
}
#[test]
fn external_diff_runs_during_generation_and_reports_unconfigured_error() {
    let repo = crate::test_support::TempRepo::new();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = vec![crate::models::Repository {
        name: "Temp".into(),
        path: repo.0.to_string_lossy().into_owned(),
    }];
    app.repository_list.selected_repository = 0;
    app.workspace.commit.generating_message = true;

    let target = DiffTarget {
        path: "file.txt".into(),
        original_path: None,
        kind: crate::models::ChangeKind::Modified,
    };
    assert!(app.view_job_during_generation(&Job::ExternalDiff(target.clone())));
    app.run_repository_job(Job::ExternalDiff(target));
    assert_eq!(app.workspace.status, "Opening external diff tool…");
    assert!(app.tasks.worker.is_none());

    let receiver = app
        .tasks
        .external_reader
        .take()
        .expect("ExternalDiff during generation should use the external reader");
    let WorkerResult::RepositoryTask(message) =
        receiver.recv_timeout(Duration::from_secs(5)).unwrap()
    else {
        panic!("expected repository task result");
    };
    app.apply_repository_result(*message);
    let error = app
        .workspace
        .error
        .as_deref()
        .expect("unconfigured external diff tool should surface a modal error");
    assert!(
        error.contains("External diff tool is not configured"),
        "{error}"
    );
    assert!(app.modal_dialog_open());
    assert_eq!(app.workspace.status, "Generating commit message…");
}
#[test]
fn lfs_menu_actions_follow_smartgit_enablement_rules() {
    use crate::{
        menu::MenuAction,
        models::{ChangeFile, ChangeKind, Repository},
    };
    use std::collections::HashSet;

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = vec![Repository {
        name: "Demo".into(),
        path: "/tmp/demo-lfs".into(),
    }];
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.workspace.changes = vec![ChangeFile {
        path: "assets/hero.psd".into(),
        original_path: None,
        kind: ChangeKind::Modified,
        conflict_status: None,
        staged: false,
        unstaged: true,
        diff: String::new(),
    }];
    app.workspace.selection.active = 0;
    app.workspace
        .selection
        .paths
        .insert("assets/hero.psd".into());

    // Plain repository without LFS configured: only Install… is enabled.
    app.manager.lfs_availability = Some((
        "/tmp/demo-lfs".into(),
        LfsAvailability {
            cli_installed: true,
            repo_configured: false,
            locked_paths: HashSet::new(),
            tracked_patterns: Vec::new(),
        },
    ));
    assert!(app.menu_action_enabled(MenuAction::LfsInstall));
    assert!(!app.menu_action_enabled(MenuAction::LfsTrack));
    assert!(!app.menu_action_enabled(MenuAction::LfsLock));
    assert!(!app.menu_action_enabled(MenuAction::LfsUnlock));
    assert!(!app.menu_action_enabled(MenuAction::LfsPrune));

    // After LFS is configured with an unlocked modified file selected: all 5 are enabled.
    app.manager.lfs_availability = Some((
        "/tmp/demo-lfs".into(),
        LfsAvailability {
            cli_installed: true,
            repo_configured: true,
            locked_paths: HashSet::new(),
            tracked_patterns: Vec::new(),
        },
    ));
    assert!(app.menu_action_enabled(MenuAction::LfsInstall));
    assert!(app.menu_action_enabled(MenuAction::LfsTrack));
    assert!(app.menu_action_enabled(MenuAction::LfsLock));
    assert!(app.menu_action_enabled(MenuAction::LfsUnlock));
    assert!(app.menu_action_enabled(MenuAction::LfsPrune));

    // When all selected files are already locked: Lock disables while Unlock stays enabled.
    app.manager.lfs_availability = Some((
        "/tmp/demo-lfs".into(),
        LfsAvailability {
            cli_installed: true,
            repo_configured: true,
            locked_paths: HashSet::from(["assets/hero.psd".into()]),
            tracked_patterns: Vec::new(),
        },
    ));
    assert!(!app.menu_action_enabled(MenuAction::LfsLock));
    assert!(app.menu_action_enabled(MenuAction::LfsUnlock));

    // With no selected files: Track… and Prune… remain enabled, Lock and Unlock disable.
    app.workspace.changes.clear();
    app.workspace.selection.paths.clear();
    assert!(app.menu_action_enabled(MenuAction::LfsTrack));
    assert!(app.menu_action_enabled(MenuAction::LfsPrune));
    assert!(!app.menu_action_enabled(MenuAction::LfsLock));
    assert!(!app.menu_action_enabled(MenuAction::LfsUnlock));
}
