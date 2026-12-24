use super::*;

#[test]
fn failed_worktree_probe_disables_actions_without_a_workspace_error() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    let path = app.repository_list.repositories[0].path.clone();
    app.manager.worktree_availability = Some((path.clone(), true, true));
    app.manager.availability_checked = Some(Instant::now());
    let (sender, receiver) = mpsc::channel();
    sender
        .send(super::super::WorktreeAvailability {
            path,
            result: Err("Git worktree list exit code: 129.".into()),
        })
        .unwrap();
    app.manager.availability_receiver = Some(receiver.into());

    app.update_worktree_availability(&eframe::egui::Context::default());

    assert!(app.workspace.error.is_none());
    assert!(!app.menu_action_enabled(crate::menu::MenuAction::RemoveWorktree));
    assert!(!app.menu_action_enabled(crate::menu::MenuAction::PruneWorktrees));
}

#[test]
fn worktree_menu_actions_require_current_repository_availability() {
    use crate::menu::MenuAction;
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    let path = app.repository_list.repositories[0].path.clone();
    for (cached, remove, prune) in [
        (None, false, false),
        (Some((path.clone(), false, false)), false, false),
        (Some((path.clone(), true, false)), true, false),
        (Some((path.clone(), false, true)), false, true),
        (Some(("other repository".into(), true, true)), false, false),
    ] {
        app.manager.worktree_availability = cached;
        assert_eq!(app.menu_action_enabled(MenuAction::RemoveWorktree), remove);
        assert_eq!(app.menu_action_enabled(MenuAction::PruneWorktrees), prune);
    }
    app.manager.worktree_availability = Some((path, true, true));
    let (_sender, receiver) = mpsc::channel();
    app.tasks.worker = Some(receiver.into());
    assert!(!app.menu_action_enabled(MenuAction::RemoveWorktree));
    assert!(!app.menu_action_enabled(MenuAction::PruneWorktrees));
}
#[test]
fn hosting_updates_inactive_repositories_and_retains_icons_on_errors() {
    let repo = crate::test_support::TempRepo::new();
    repo.git(&["remote", "add", "origin", "git@github.com:owner/repo.git"]);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let path = repo.0.to_string_lossy().into_owned();
    app.repository_list.repositories = vec![crate::models::Repository {
        name: "Test".into(),
        path: path.clone(),
    }];
    app.repository_list.selected_repository = usize::MAX;
    let context = eframe::egui::Context::default();
    app.update_repository_hosting(&context);
    assert!(!app.busy());
    let deadline = Instant::now() + Duration::from_secs(5);
    while app.manager.hosting_receiver.is_some() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(10));
        app.update_repository_hosting(&context);
    }
    assert_eq!(
        app.manager.hosting.get(&path),
        Some(&crate::clone_source::Provider::GitHub)
    );
    assert_eq!(
        app.manager.preferences.icons.get(&path).copied(),
        Some(repository::RepositoryIcon::GitHub)
    );
    for (provider, expected) in [
        (
            Err("Read failed".into()),
            Some(crate::clone_source::Provider::GitHub),
        ),
        (Ok(None), None),
        (
            Ok(Some(crate::clone_source::Provider::GitHubEnterprise)),
            Some(crate::clone_source::Provider::GitHubEnterprise),
        ),
    ] {
        let (sender, receiver) = mpsc::channel();
        sender
            .send(HostingUpdate {
                path: path.clone(),
                provider,
                probed_hosts: Vec::new(),
            })
            .unwrap();
        app.manager.hosting_receiver = Some(receiver.into());
        app.update_repository_hosting(&context);
        assert_eq!(app.manager.hosting.get(&path).copied(), expected);
        assert_eq!(
            app.manager.preferences.icons.get(&path).copied(),
            expected.and_then(repository::RepositoryIcon::from_provider)
        );
    }
    assert_eq!(app.repository_list.selected_repository, usize::MAX);
}
#[test]
fn repository_branches_refresh_in_the_background_without_clobbering_a_newer_checkout() {
    let repo = crate::test_support::TempRepo::new();
    repo.git(&["commit", "--allow-empty", "-m", "start"]);
    repo.git(&["checkout", "-b", "feature"]);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let path = repo.0.to_string_lossy().into_owned();
    app.repository_list.repositories = vec![crate::models::Repository {
        name: "Test".into(),
        path: path.clone(),
    }];
    app.repository_list.selected_repository = usize::MAX;
    let context = eframe::egui::Context::default();
    app.update_repository_branches(&context);
    assert!(app.manager.repository_branches_receiver.is_some());
    let deadline = Instant::now() + Duration::from_secs(5);
    while app.manager.repository_branches_receiver.is_some() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(10));
        app.update_repository_branches(&context);
    }
    assert_eq!(
        app.manager
            .repository_branches
            .get(&path)
            .map(String::as_str),
        Some("feature")
    );
    assert_eq!(
        app.manager
            .preferences
            .branches
            .get(&path)
            .map(String::as_str),
        Some("feature")
    );

    app.remember_repository_branch(&path, "release");
    app.repository_list.selected_repository = 0;
    app.branches.current_branch = "release".into();
    let (sender, receiver) = mpsc::channel();
    sender
        .send(vec![BranchRead {
            path: path.clone(),
            generation: 0,
            branch: Ok("feature".into()),
        }])
        .unwrap();
    app.manager.repository_branches_receiver = Some(receiver.into());
    app.update_repository_branches(&context);
    assert_eq!(
        app.manager
            .repository_branches
            .get(&path)
            .map(String::as_str),
        Some("release")
    );
    assert_eq!(
        app.manager
            .preferences
            .branches
            .get(&path)
            .map(String::as_str),
        Some("release")
    );

    let (sender, receiver) = mpsc::channel();
    sender
        .send(vec![BranchRead {
            path: path.clone(),
            generation: app.manager.repository_branch_generation[&path],
            branch: Ok("stale".into()),
        }])
        .unwrap();
    app.manager.repository_branches_receiver = Some(receiver.into());
    app.update_repository_branches(&context);
    assert_eq!(
        app.manager
            .repository_branches
            .get(&path)
            .map(String::as_str),
        Some("release")
    );
}
#[test]
fn saved_repository_icons_restore_before_hosting_is_read() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list
        .repositories
        .push(crate::models::Repository {
            name: "SannyGit".into(),
            path: "/repo".into(),
        });
    app.manager
        .preferences
        .icons
        .insert("/repo".into(), repository::RepositoryIcon::GitHub);
    app.manager
        .preferences
        .icons
        .insert("/missing".into(), repository::RepositoryIcon::GitLab);
    app.restore_repository_icons();
    assert_eq!(
        app.manager.hosting.get("/repo").copied(),
        Some(crate::clone_source::Provider::GitHub)
    );
    assert!(!app.manager.hosting.contains_key("/missing"));

    let mut storage = Storage::default();
    eframe::App::save(&mut app, &mut storage);
    let prefs: BookmarkPreferences =
        crate::persistence::get_value(&storage, "sannygit.repository_preferences").unwrap();
    assert_eq!(
        prefs.icons.get("/repo").copied(),
        Some(repository::RepositoryIcon::GitHub)
    );
    let legacy: BookmarkPreferences = serde_json::from_str(r#"{"groups":[]}"#).unwrap();
    assert!(legacy.icons.is_empty());

    app.request_remove_repository("/repo".into());
    app.confirm_remove_repository();
    assert!(!app.manager.preferences.icons.contains_key("/repo"));
    assert!(!app.manager.hosting.contains_key("/repo"));
    assert_eq!(
        app.manager.preferences.icons.get("/missing").copied(),
        Some(repository::RepositoryIcon::GitLab)
    );
}
#[test]
fn saved_repository_branches_restore_without_reading_git() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list
        .repositories
        .push(crate::models::Repository {
            name: "SannyGit".into(),
            path: "/repo".into(),
        });
    app.manager
        .preferences
        .branches
        .insert("/repo".into(), "main".into());
    app.manager
        .preferences
        .branches
        .insert("/missing".into(), "dev".into());
    app.restore_repository_branches();
    assert_eq!(
        app.manager
            .repository_branches
            .get("/repo")
            .map(String::as_str),
        Some("main")
    );
    assert!(!app.manager.repository_branches.contains_key("/missing"));
    let context = eframe::egui::Context::default();
    app.update_repository_branches(&context);
    assert!(app.manager.repository_branches_receiver.is_none());

    app.remember_repository_branch("/repo", "release");
    assert_eq!(
        app.manager
            .preferences
            .branches
            .get("/repo")
            .map(String::as_str),
        Some("release")
    );

    let mut storage = Storage::default();
    eframe::App::save(&mut app, &mut storage);
    let prefs: BookmarkPreferences =
        crate::persistence::get_value(&storage, "sannygit.repository_preferences").unwrap();
    assert_eq!(
        prefs.branches.get("/repo").map(String::as_str),
        Some("release")
    );
    let legacy: BookmarkPreferences = serde_json::from_str(r#"{"groups":[]}"#).unwrap();
    assert!(legacy.branches.is_empty());

    app.request_remove_repository("/repo".into());
    app.confirm_remove_repository();
    assert!(!app.manager.preferences.branches.contains_key("/repo"));
    assert!(!app.manager.repository_branches.contains_key("/repo"));
    assert_eq!(
        app.manager
            .preferences
            .branches
            .get("/missing")
            .map(String::as_str),
        Some("dev")
    );
}
#[test]
fn add_repository_uses_the_dialog_group_and_preserves_existing_bookmarks() {
    let repo = crate::test_support::TempRepo::new();
    let ungrouped = crate::test_support::TempRepo::new();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.manager.preferences.groups = ["Sidebar", "Chosen"]
        .map(|name| repository::RepositoryGroup {
            name: name.into(),
            paths: Vec::new(),
        })
        .into();
    app.manager.preferences.selected_group = Some("Sidebar".into());
    app.repository_list.add_group = Some("Chosen".into());
    app.open_add_repository_dialog();
    assert_eq!(app.repository_list.add_group, None);

    for (path, group) in [
        (&repo.0, Some("Chosen".to_owned())),
        (&ungrouped.0, None),
        (&repo.0, None),
    ] {
        app.run_repository_job(Job::AddOrCreate {
            path: path.to_string_lossy().into_owned(),
            group,
        });
        finish_restore(&mut app);
        assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    }

    assert!(app.manager.preferences.groups[0].paths.is_empty());
    let chosen_paths = &app.manager.preferences.groups[1].paths;
    assert_eq!(chosen_paths.len(), 1);
    assert_eq!(
        PathBuf::from(&chosen_paths[0]).canonicalize().unwrap(),
        repo.0.canonicalize().unwrap()
    );
    assert_eq!(app.repository_list.repositories.len(), 2);
}

#[test]
fn clone_form_inspects_branches_and_opens_the_finished_clone() {
    let repo = crate::test_support::TempRepo::new();
    repo.write("file", "clone fixture\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "fixture"]);
    // Keep the source compatible with Git for Windows clone protection.
    repo.git(&["config", "--local", "--unset", "core.hooksPath"]);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = vec![crate::models::Repository {
        name: "source".into(),
        path: repo.0.to_string_lossy().into_owned(),
    }];
    app.repository_list.selected_repository = 0;
    app.workspace.changes = vec![crate::models::ChangeFile {
        path: "old-change.txt".into(),
        original_path: None,
        kind: crate::models::ChangeKind::Modified,
        conflict_status: None,
        staged: false,
        unstaged: true,
        diff: String::new(),
    }];
    app.workspace.commit.message = "source draft".into();
    app.manager.preferences.groups = ["Sidebar", "Chosen"]
        .map(|name| repository::RepositoryGroup {
            name: name.into(),
            paths: Vec::new(),
        })
        .into();
    app.manager.preferences.selected_group = Some("Sidebar".into());
    app.open_clone_wizard(&eframe::egui::Context::default());
    assert_eq!(app.manager.clone_group, None);
    *app.manager.clone_form.input() = repo.0.to_string_lossy().into_owned();
    app.manager.clone_source = app.manager.clone_form.resolve().unwrap();
    app.run_repository_job(Job::InspectClone {
        source: app.manager.clone_source.clone(),
        disable_ssl_verify: false,
        trusted_ssl_ca: None,
    });
    finish_restore(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert_eq!(app.manager.clone_step, 1);
    assert_eq!(app.manager.clone_branches, vec!["main"]);
    let parent = repo.0.to_string_lossy().into_owned();
    let destination = repo.0.join("finished-clone");
    app.manager.clone_step = 2;
    app.manager.clone_parent = parent.clone();
    app.manager.clone_name = "finished-clone".into();
    app.manager.clone_group = Some("Chosen".into());
    app.apply_clone_wizard_action(crate::app::clone_wizard::CloneWizardAction::Continue);
    let destination_path = destination.to_string_lossy().into_owned();
    assert_eq!(
        app.manager.pending_clone_path.as_deref(),
        Some(destination_path.as_str())
    );
    assert_eq!(app.repository_list.selected_repository, 1);
    assert_eq!(app.repository_list.repositories.len(), 2);
    assert_eq!(app.repository_list.repositories[0].path, parent);
    assert_eq!(app.repository_list.repositories[1].path, destination_path);
    assert!(app.workspace.changes.is_empty());
    finish_restore(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert_eq!(app.manager.dialog, None);
    assert_eq!(app.settings.preferences.clone_parent_directory, parent);
    assert_eq!(app.manager.clone_parent, parent);
    assert!(app.manager.clone_progress.is_none());
    assert!(app.manager.pending_clone_path.is_none());
    assert_eq!(app.repository_list.selected_repository, 1);
    assert_eq!(app.repository_list.repositories.len(), 2);
    assert!(app.workspace.changes.is_empty());
    assert_eq!(
        app.workspace
            .commit
            .commit_drafts
            .get(&parent)
            .map(|draft| draft.message.as_str()),
        Some("source draft")
    );
    assert!(app.manager.preferences.groups[0].paths.is_empty());
    assert_eq!(
        app.manager.preferences.groups[1].paths,
        [
            app.repository_list.repositories[app.repository_list.selected_repository]
                .path
                .clone()
        ]
    );
    assert_eq!(
        std::fs::read_to_string(destination.join("file"))
            .unwrap()
            .replace("\r\n", "\n"),
        "clone fixture\n"
    );
    assert_eq!(
        PathBuf::from(
            &app.repository_list.repositories[app.repository_list.selected_repository].path
        )
        .canonicalize()
        .unwrap(),
        destination.canonicalize().unwrap()
    );
}
