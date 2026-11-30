use super::*;
use crate::test_support::SYSTEM_GIT;
use crate::theme::ThemeChoice;
#[cfg(test)]
use std::sync::mpsc;
use std::{collections::HashMap, path::Path};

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

#[derive(Default)]
struct Storage(HashMap<String, String>);
impl eframe::Storage for Storage {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.into(), value);
    }
    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }
    fn flush(&mut self) {}
}

fn finish_restore(app: &mut SannyGitApp) {
    // Parallel integration tests can delay Git process startup on Windows CI.
    // Return as soon as the worker finishes, but allow for a loaded runner.
    let deadline = Instant::now() + Duration::from_secs(30);
    while app.busy() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
        app.poll_worker();
    }
    assert!(!app.busy(), "Repository restore did not finish");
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
    app.manager.dialog = Some(Dialog::Clone);
    *app.manager.clone_form.input() = repo.0.to_string_lossy().into_owned();
    app.manager.clone_source = app.manager.clone_form.resolve().unwrap();
    app.run_repository_job(Job::InspectClone(app.manager.clone_source.clone()));
    finish_restore(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert_eq!(app.manager.clone_step, 1);
    assert_eq!(app.manager.clone_branches, vec!["main"]);
    let destination = repo.0.join("finished-clone");
    app.run_repository_job(Job::Clone {
        source: app.manager.clone_source.clone(),
        destination: destination.to_string_lossy().into_owned(),
        options: app.manager.clone_options.clone(),
    });
    finish_restore(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert_eq!(app.manager.dialog, None);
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
fn restore_missing_repository_reports_error_without_removing_bookmark() {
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
    assert!(app.workspace.error.is_some());
    assert_eq!(app.repository_list.selected_repository, usize::MAX);
    assert_eq!(app.repository_list.repositories[0].path, path);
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
    app.dialogs.push_up_to = Some(super::super::push_up_to::Dialog {
        root: "old".into(),
        commit: "abc".into(),
        subject: "Subject".into(),
        branch_name: "main".into(),
        upstream: "origin/main".into(),
        force_with_lease: false,
        preview: None,
        error: None,
    });
    app.dialogs.ignore_dialog = Some(super::super::file_selection::IgnoreDialog {
        root: "old".into(),
        paths: vec!["new.txt".into()],
        parent: None,
        use_parent: false,
        use_pattern: false,
        pattern: String::new(),
    });
    app.dialogs.merge_dialog = Some(super::super::merge::Dialog {
        operation: super::super::merge::Operation::Merge,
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
    app.dialogs.revert_merge_dialog = Some(super::super::commit_ops::RevertMergeDialog {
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
