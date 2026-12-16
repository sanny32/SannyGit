use super::*;

#[test]
fn repository_llm_settings_persist_without_secrets_and_inherit_global_defaults() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.settings.llm_config.instructions = "Global instructions".into();
    let custom = crate::llm::Config {
        endpoint: "http://localhost:1234/v1".into(),
        model: "local-model".into(),
        instructions: "Repository instructions".into(),
        api_key: "private-key".into(),
        ..Default::default()
    };
    app.settings
        .repository_llm_configs
        .insert("/first".into(), custom.clone());
    assert_eq!(app.effective_llm_config("/first"), &custom);
    assert_eq!(
        app.effective_llm_config("/second"),
        &app.settings.llm_config
    );
    app.settings.llm_config.instructions = "Updated global instructions".into();
    assert_eq!(
        app.effective_llm_config("/first").instructions,
        "Repository instructions"
    );
    assert_eq!(
        app.effective_llm_config("/second").instructions,
        "Updated global instructions"
    );

    let mut storage = Storage::default();
    app.settings
        .repository_llm_instructions
        .insert("/second".into(), "Independent prompt".into());
    eframe::App::save(&mut app, &mut storage);
    let saved_instructions: std::collections::BTreeMap<String, String> =
        crate::persistence::get_value(&storage, "sannygit.repository_llm_instructions").unwrap();
    assert_eq!(saved_instructions["/second"], "Independent prompt");
    let mut restored = SannyGitApp::with_theme(ThemeChoice::Light);
    restored.settings.repository_llm_instructions = saved_instructions;
    assert_eq!(
        restored.effective_generation_config("/second").instructions,
        "Independent prompt"
    );
    restored.settings.llm_config = crate::persistence::get_value(&storage, "sannygit.llm").unwrap();
    restored.settings.repository_llm_configs =
        crate::persistence::get_value(&storage, "sannygit.repository_llm").unwrap();
    let config = restored.effective_llm_config("/first");
    assert_eq!(config.endpoint, custom.endpoint);
    assert_eq!(config.model, custom.model);
    assert_eq!(config.instructions, custom.instructions);
    assert!(config.api_key.is_empty());
    assert!(!storage
        .0
        .values()
        .any(|value| value.contains("private-key")));
    restored.settings.repository_llm_configs.remove("/first");
    assert_eq!(
        restored.effective_llm_config("/first"),
        &restored.settings.llm_config
    );
}
#[test]
fn active_repository_restores_by_path_and_explicit_close_clears_it() {
    let repo = crate::test_support::TempRepo::new();
    let path = repo.0.canonicalize().unwrap().to_str().unwrap().to_owned();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = vec![
        crate::models::Repository {
            name: "Other".into(),
            path: "/other".into(),
        },
        crate::models::Repository {
            name: "Selected".into(),
            path: path.clone(),
        },
    ];
    app.repository_list.selected_repository = 1;
    // Highlighting an inactive row must not change the restored repository.
    app.manager.highlighted_repository = Some("/other".into());
    let mut storage = Storage::default();
    eframe::App::save(&mut app, &mut storage);
    let saved: Option<String> =
        crate::persistence::get_value(&storage, "sannygit.active_repository").unwrap();
    assert_eq!(saved.as_deref(), Some(path.as_str()));
    let mut restored = SannyGitApp::with_theme(ThemeChoice::Light);
    restored.repository_list.repositories = app.repository_list.repositories;
    restored.repository_list.repositories.reverse();
    if let Some(Some(path)) =
        crate::persistence::get_value::<Option<String>>(&storage, "sannygit.active_repository")
    {
        restored.restore_active_repository(path);
    }
    assert!(restored.busy());
    finish_restore(&mut restored);
    assert!(restored.workspace.error.is_none());
    assert_eq!(
        Path::new(
            &restored.repository_list.repositories[restored.repository_list.selected_repository]
                .path
        )
        .canonicalize()
        .unwrap(),
        Path::new(&path).canonicalize().unwrap()
    );
    assert_eq!(restored.repository_list.selected_repository, 0);
    assert_eq!(restored.repository_list.repositories.len(), 2);
    restored.close_repository(true);
    eframe::App::save(&mut restored, &mut storage);
    let saved: Option<String> =
        crate::persistence::get_value(&storage, "sannygit.active_repository").unwrap();
    assert_eq!(saved, None);
    assert!(!restored.busy());
    assert_eq!(restored.repository_list.selected_repository, usize::MAX);
}
#[test]
fn opening_an_equivalent_path_reuses_the_bookmark_and_its_settings() {
    let repo = crate::test_support::TempRepo::new();
    let stored_path = repo
        .0
        .canonicalize()
        .unwrap()
        .join(".")
        .to_str()
        .unwrap()
        .to_owned();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list
        .repositories
        .push(crate::models::Repository {
            name: "Saved name".into(),
            path: stored_path.clone(),
        });
    app.settings
        .repository_llm_configs
        .insert(stored_path.clone(), crate::llm::Config::default());
    app.manager
        .preferences
        .groups
        .push(repository::RepositoryGroup {
            name: "Saved group".into(),
            paths: vec![stored_path.clone()],
        });
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    assert_eq!(app.repository_list.repositories.len(), 1);
    assert_eq!(app.repository_list.selected_repository, 0);
    assert_eq!(app.repository_list.repositories[0].name, "Saved name");
    assert_eq!(app.repository_list.repositories[0].path, stored_path);
    assert!(app
        .settings
        .repository_llm_configs
        .contains_key(&stored_path));
    assert_eq!(app.manager.preferences.groups[0].paths, [stored_path]);
}
#[test]
fn restore_missing_repository_is_quiet_but_explicit_open_reports_error() {
    let repo = crate::test_support::TempRepo::new();
    let path = repo.0.join("missing").to_str().unwrap().to_owned();
    let mut storage = Storage::default();
    crate::persistence::set_value(&mut storage, "sannygit.active_repository", &Some(&path));
    let mut app = SannyGitApp::with_theme(ThemeChoice::Dark);
    app.repository_list
        .repositories
        .push(crate::models::Repository {
            name: "Missing".into(),
            path: path.clone(),
        });
    app.restore_active_repository(path.clone());
    finish_restore(&mut app);
    app.collect_errors();
    assert!(app.workspace.error_dialogs.pending.is_empty());
    assert!(app
        .workspace
        .status
        .starts_with("Could not load repository"));
    assert_eq!(app.repository_list.selected_repository, usize::MAX);
    assert_eq!(app.repository_list.repositories[0].path, path);

    app.open_repository(path);
    finish_restore(&mut app);
    app.collect_errors();
    assert_eq!(app.workspace.error_dialogs.pending.len(), 1);
    crate::persistence::set_value(
        &mut storage,
        "sannygit.active_repository",
        &Some("/not-bookmarked"),
    );
    assert!(!app.busy());
}
#[test]
fn bookmarks_remember_favorites_names_and_group_edits() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list
        .repositories
        .push(crate::models::Repository {
            name: "folder".into(),
            path: "/repo".into(),
        });
    app.toggle_favorite("/missing");
    assert!(app.manager.preferences.favorites.is_empty());
    app.toggle_favorite("/repo");
    app.toggle_favorite("/repo");
    assert!(app.manager.preferences.favorites.is_empty());
    app.toggle_favorite("/repo");
    assert_eq!(app.manager.preferences.favorites, ["/repo"]);

    app.open_rename_repository("/repo".into());
    app.manager.bookmark_name = " \n".into();
    app.confirm_rename_repository();
    assert!(app.workspace.error.is_some());
    assert_eq!(app.repository_list.repositories[0].name, "folder");
    app.manager.bookmark_name = "  My Repo  ".into();
    app.confirm_rename_repository();
    assert_eq!(app.repository_list.repositories[0].name, "My Repo");
    assert_eq!(
        app.manager
            .preferences
            .names
            .get("/repo")
            .map(String::as_str),
        Some("My Repo")
    );
    assert!(app.manager.dialog.is_none());

    app.manager.group_name = "Work".into();
    app.add_group();
    app.assign_group("/repo", Some("Work".into()));
    app.open_rename_group("Work".into());
    app.manager.group_name = "Office".into();
    app.confirm_rename_group();
    assert_eq!(app.manager.preferences.groups[0].name, "Office");
    assert_eq!(app.manager.preferences.groups[0].paths, ["/repo"]);
    assert_eq!(
        app.manager.preferences.selected_group.as_deref(),
        Some("Office")
    );
    app.manager.group_name = "Office".into();
    app.open_rename_group("Office".into());
    app.confirm_rename_group();
    assert!(app.workspace.error.is_none());

    app.open_delete_group("Office".into());
    app.confirm_delete_group();
    assert!(app.manager.preferences.groups.is_empty());
    assert!(app.manager.preferences.selected_group.is_none());
    assert_eq!(app.repository_list.repositories[0].path, "/repo");

    app.repository_list.repositories[0].name = "folder".into();
    app.apply_bookmark_names();
    assert_eq!(app.repository_list.repositories[0].name, "My Repo");

    let mut storage = Storage::default();
    eframe::App::save(&mut app, &mut storage);
    let prefs: BookmarkPreferences =
        crate::persistence::get_value(&storage, "sannygit.repository_preferences").unwrap();
    assert_eq!(prefs.favorites, ["/repo"]);
    assert_eq!(
        prefs.names.get("/repo").map(String::as_str),
        Some("My Repo")
    );

    app.request_remove_repository("/repo".into());
    app.confirm_remove_repository();
    assert!(app.manager.preferences.favorites.is_empty());
    assert!(app.manager.preferences.names.is_empty());
}
#[test]
fn groups_move_repositories_without_duplicates_and_persist() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    for name in ["Work", "Personal"] {
        app.manager.group_name = name.into();
        app.add_group();
    }
    app.assign_group("/repo", Some("Work".into()));
    app.assign_group("/repo", Some("Work".into()));
    assert_eq!(app.manager.preferences.groups[0].paths, vec!["/repo"]);
    app.assign_group("/repo", Some("Personal".into()));
    assert!(app.manager.preferences.groups[0].paths.is_empty());
    assert_eq!(app.manager.preferences.groups[1].paths, vec!["/repo"]);
    app.manager.group_name = "Work".into();
    app.add_group();
    assert!(app.workspace.error.is_some());
    assert_eq!(app.manager.preferences.groups.len(), 2);
    let mut storage = Storage::default();
    eframe::App::save(&mut app, &mut storage);
    let prefs: BookmarkPreferences =
        crate::persistence::get_value(&storage, "sannygit.repository_preferences").unwrap();
    assert_eq!(prefs.groups[1].paths, vec!["/repo"]);
    assert_eq!(prefs.selected_group.as_deref(), Some("Personal"));
    app.assign_group("/repo", None);
    assert!(app
        .manager
        .preferences
        .groups
        .iter()
        .all(|g| g.paths.is_empty()));
}
#[test]
fn groups_reorder_preserves_members_selection_and_persists() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    for name in ["Work", "Personal", "Archive"] {
        app.manager.group_name = name.into();
        app.add_group();
    }
    app.assign_group("/work", Some("Work".into()));
    app.assign_group("/personal", Some("Personal".into()));
    app.assign_group("/archive", Some("Archive".into()));
    app.manager.preferences.selected_group = Some("Personal".into());

    fn names(app: &SannyGitApp) -> Vec<&str> {
        app.manager
            .preferences
            .groups
            .iter()
            .map(|group| group.name.as_str())
            .collect()
    }

    assert!(!app.move_group("Work", -1));
    assert!(!app.move_group("Archive", 1));
    assert!(!app.move_group("Missing", 1));
    assert!(app.move_group("Work", 1));
    assert_eq!(names(&app), ["Personal", "Work", "Archive"]);
    assert_eq!(app.workspace.status, "Group order updated");

    assert!(app.move_group("Archive", -1));
    assert_eq!(names(&app), ["Personal", "Archive", "Work"]);

    assert!(!app.reorder_group("Personal", "Personal", true));
    assert!(!app.reorder_group("Personal", "Archive", true));
    assert!(app.reorder_group("Work", "Personal", true));
    assert_eq!(names(&app), ["Work", "Personal", "Archive"]);
    assert!(app.reorder_group("Work", "Archive", false));
    assert_eq!(names(&app), ["Personal", "Archive", "Work"]);

    assert_eq!(app.manager.preferences.groups[0].paths, ["/personal"]);
    assert_eq!(app.manager.preferences.groups[1].paths, ["/archive"]);
    assert_eq!(app.manager.preferences.groups[2].paths, ["/work"]);
    assert_eq!(
        app.manager.preferences.selected_group.as_deref(),
        Some("Personal")
    );

    let mut storage = Storage::default();
    eframe::App::save(&mut app, &mut storage);
    let prefs: BookmarkPreferences =
        crate::persistence::get_value(&storage, "sannygit.repository_preferences").unwrap();
    let saved_names: Vec<_> = prefs
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    assert_eq!(saved_names, ["Personal", "Archive", "Work"]);
    assert_eq!(prefs.groups[2].paths, ["/work"]);
}
#[test]
fn drafts_survive_repository_switch_restart_amend_and_failed_open() {
    let first = crate::test_support::TempRepo::new();
    first.write("file", "base\n");
    git::commit(&SYSTEM_GIT, &first.0, "Base", git::CommitContents::All).unwrap();
    let second = crate::test_support::TempRepo::new();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &first.0).unwrap());
    app.workspace.commit.message = "Normal draft\n\nBody".into();
    app.apply_snapshot(git::load(&SYSTEM_GIT, &second.0).unwrap());
    assert!(app.workspace.commit.message.is_empty());
    app.workspace.commit.message = "Other repository".into();
    app.apply_snapshot(git::load(&SYSTEM_GIT, &first.0).unwrap());
    assert_eq!(app.workspace.commit.message, "Normal draft\n\nBody");
    let (head, _) = git::amend_message(&SYSTEM_GIT, &first.0).unwrap();
    app.workspace.commit.amend = true;
    app.workspace.commit.amend_head = Some(head.clone());
    app.workspace.commit.amend_draft = Some(std::mem::replace(
        &mut app.workspace.commit.message,
        "Edited amend".into(),
    ));
    app.apply_snapshot(git::load(&SYSTEM_GIT, &second.0).unwrap());
    app.apply_snapshot(git::load(&SYSTEM_GIT, &first.0).unwrap());
    assert!(app.workspace.commit.amend);
    assert_eq!(app.workspace.commit.message, "Edited amend");
    let mut storage = Storage::default();
    eframe::App::save(&mut app, &mut storage);
    let mut restored = SannyGitApp::with_theme(ThemeChoice::Dark);
    restored.repository_list.repositories = app.repository_list.repositories;
    let saved = crate::persistence::load(Some(&storage)).unwrap();
    restored.workspace.commit.commit_drafts = saved.commit_drafts;
    if let Some(path) = saved.active_repository {
        restored.restore_active_repository(path);
    }
    finish_restore(&mut restored);
    assert!(restored.workspace.commit.amend);
    assert_eq!(
        restored.workspace.commit.amend_head.as_deref(),
        Some(head.as_str())
    );
    assert_eq!(restored.workspace.commit.message, "Edited amend");
    restored.open_repository(first.0.join("missing").to_string_lossy().into_owned());
    finish_restore(&mut restored);
    assert!(restored.workspace.error.is_some());
    assert_eq!(restored.workspace.commit.message, "Edited amend");
    restored.set_amend(false);
    assert_eq!(restored.workspace.commit.message, "Normal draft\n\nBody");
    restored.apply_snapshot(git::load(&SYSTEM_GIT, &second.0).unwrap());
    assert_eq!(restored.workspace.commit.message, "Other repository");
    restored.close_repository(true);
    restored.apply_snapshot(git::load(&SYSTEM_GIT, &second.0).unwrap());
    assert!(restored.workspace.commit.message.is_empty());
    assert!(!restored.workspace.commit.amend);
    restored.apply_snapshot(git::load(&SYSTEM_GIT, &first.0).unwrap());
    assert_eq!(restored.workspace.commit.message, "Normal draft\n\nBody");
}
#[test]
fn restored_amend_rejects_changed_head_and_keeps_drafts_until_success() {
    let repo = crate::test_support::TempRepo::new();
    repo.write("file", "base\n");
    git::commit(&SYSTEM_GIT, &repo.0, "Base", git::CommitContents::All).unwrap();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.workspace.commit.message = "Amend draft".into();
    app.workspace.commit.amend = true;
    app.workspace.commit.amend_head = Some(git::amend_message(&SYSTEM_GIT, &repo.0).unwrap().0);
    app.workspace.commit.amend_draft = Some("Normal draft".into());
    let mut storage = Storage::default();
    eframe::App::save(&mut app, &mut storage);
    repo.write("file", "external commit\n");
    git::commit(&SYSTEM_GIT, &repo.0, "External", git::CommitContents::All).unwrap();
    repo.write("file", "keep unstaged\n");
    let mut restored = SannyGitApp::with_theme(ThemeChoice::Dark);
    restored.repository_list.repositories = app.repository_list.repositories;
    let saved = crate::persistence::load(Some(&storage)).unwrap();
    restored.workspace.commit.commit_drafts = saved.commit_drafts;
    if let Some(path) = saved.active_repository {
        restored.restore_active_repository(path);
    }
    finish_restore(&mut restored);
    restored.create_commit();
    finish_restore(&mut restored);
    assert!(restored
        .workspace
        .error
        .as_deref()
        .unwrap()
        .contains("HEAD has changed"));
    assert_eq!(restored.workspace.commit.message, "Amend draft");
    assert!(restored.workspace.commit.amend);
    assert!(repo.git(&["diff", "--cached", "--name-only"]).is_empty());
    assert_eq!(repo.git(&["log", "-1", "--format=%s"]).trim(), "External");
    restored.set_amend(false);
    assert_eq!(restored.workspace.commit.message, "Normal draft");
    restored.create_commit();
    finish_restore(&mut restored);
    assert!(restored.workspace.error.is_none());
    assert!(restored.workspace.commit.message.is_empty());
    eframe::App::save(&mut restored, &mut storage);
    let saved = crate::persistence::load(Some(&storage)).unwrap();
    restored.workspace.commit.commit_drafts = saved.commit_drafts;
    restored.load_commit_draft();
    assert!(restored.workspace.commit.message.is_empty());
    assert!(restored.workspace.commit.commit_drafts.is_empty());
    assert_eq!(
        repo.git(&["log", "-1", "--format=%s"]).trim(),
        "Normal draft"
    );
}
