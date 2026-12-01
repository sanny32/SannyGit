use super::*;

#[test]
fn settings_preserve_unloaded_keys_and_only_write_explicit_secret_changes() {
    let previous = crate::llm::Config::default();
    let mut draft = LlmSettings {
        config: previous.clone(),
        ..Default::default()
    };
    assert!(!draft.secret_changed(&previous));
    draft.config.model = "new-model".into();
    draft.config.instructions = "New instructions".into();
    draft.config.endpoint = "https://other.example/v1".into();
    assert!(!draft.secret_changed(&previous));
    draft.save_secret(&previous, None).unwrap();

    draft.config.store_api_key = false;
    assert!(draft.secret_changed(&previous));
    let without_storage = draft.config.clone();
    draft.config.store_api_key = true;
    assert!(!draft.secret_changed(&without_storage));

    draft.config.api_key = "replacement".into();
    draft.api_key_dirty = true;
    assert!(draft.secret_changed(&previous));
    draft.config.api_key.clear();
    assert!(draft.secret_changed(&previous));
}
#[test]
fn commit_file_selection_retains_list_after_errors_and_rejects_stale_results() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.workspace.history.commits = crate::mock_data::commits();
    let hash = app.workspace.history.commits[0].hash.clone();
    app.select_commit(hash.clone());
    let path = app.repository_list.repositories[0].path.clone();
    let generation = app.workspace.history.commit_preview_generation;
    let list = vec![
        crate::history::CommitFile {
            status: "A".into(),
            path: "large".into(),
            original_path: None,
        },
        crate::history::CommitFile {
            status: "M".into(),
            path: "small".into(),
            original_path: None,
        },
    ];
    deliver(
        &mut app,
        WorkerResult::CommitFiles {
            path: path.clone(),
            hash: hash.clone(),
            generation,
            result: Ok(list.clone()),
        },
    );
    assert_eq!(
        app.workspace.history.selected_commit_file.as_deref(),
        Some("large")
    );
    deliver(
        &mut app,
        WorkerResult::CommitPatch {
            path: path.clone(),
            hash: hash.clone(),
            generation,
            file: "large".into(),
            result: Err("Diff exceeds limit".into()),
        },
    );
    app.collect_errors();
    assert_eq!(
        app.workspace.error_dialogs.pending.back().unwrap(),
        "Diff exceeds limit"
    );
    app.select_commit_file("small".into());
    assert_eq!(app.workspace.history.commit_files.as_ref().unwrap(), &list);
    assert!(app.workspace.history.commit_preview_error.is_none());
    let current = app.workspace.history.commit_preview_generation;
    for (worker_path, worker_generation, file) in [
        (path.clone(), generation, "large"),
        ("other repository".into(), current, "small"),
        (path.clone(), current, "large"),
    ] {
        deliver(
            &mut app,
            WorkerResult::CommitPatch {
                path: worker_path,
                hash: hash.clone(),
                generation: worker_generation,
                file: file.into(),
                result: Err("Stale diff".into()),
            },
        );
        assert!(app.workspace.history.commit_preview_error.is_none());
    }
    deliver(
        &mut app,
        WorkerResult::CommitPatch {
            path: path.clone(),
            hash: hash.clone(),
            generation: current,
            file: "small".into(),
            result: Ok(crate::models::DiffPreview::new("@@ -0,0 +1 @@\n+small")),
        },
    );
    assert_eq!(
        app.workspace.history.commit_preview.as_ref().unwrap().added,
        1
    );
    app.retry_commit_preview();
    assert_eq!(app.workspace.history.commit_files.as_ref().unwrap(), &list);
    assert!(app.workspace.history.commit_preview.is_some());
    app.select_commit(app.workspace.history.commits[1].hash.clone());
    deliver(
        &mut app,
        WorkerResult::CommitFiles {
            path,
            hash,
            generation: current,
            result: Ok(list),
        },
    );
    assert!(app.workspace.history.commit_files.is_none());
    assert!(app.workspace.history.commit_preview.is_none());
}
#[test]
fn unlocked_generation_key_is_reused_after_success_and_network_failure_without_persisting_it() {
    for result in [
        Ok("Generated message".into()),
        Err("Provider unavailable".into()),
    ] {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        let config = crate::llm::Config {
            api_key: "unlocked-dummy-key".into(),
            ..app.settings.llm_config.clone()
        };
        deliver(
            &mut app,
            WorkerResult::CommitMessage {
                result: result.map(|message| crate::llm::GenerationResult {
                    message,
                    usage: None,
                    model: None,
                }),
                config,
                repository: None,
                repository_path: None,
            },
        );
        let mut next = app.effective_llm_config("/repo").clone();
        assert_eq!(next.api_key, "unlocked-dummy-key");
        crate::llm::CREDENTIAL_READS.with(|reads| reads.set(0));
        crate::llm::load_api_key_if_needed(&mut next, None).unwrap();
        crate::llm::load_api_key_if_needed(&mut next, None).unwrap();
        crate::llm::CREDENTIAL_READS.with(|reads| assert_eq!(reads.get(), 0));
        let saved = serde_json::to_string(&app.settings.llm_config).unwrap();
        assert!(!saved.contains("unlocked-dummy-key"));
        let restored: crate::llm::Config = serde_json::from_str(&saved).unwrap();
        assert!(restored.api_key.is_empty());
    }
}
#[test]
fn unlocked_repository_key_stays_in_its_original_scope_after_selection_changes() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.settings
        .repository_llm_configs
        .insert("/first".into(), app.settings.llm_config.clone());
    app.settings
        .repository_llm_configs
        .insert("/second".into(), app.settings.llm_config.clone());
    let config = crate::llm::Config {
        api_key: "first-repository-dummy-key".into(),
        ..app.settings.llm_config.clone()
    };
    deliver(
        &mut app,
        WorkerResult::CommitMessage {
            result: Err("Provider unavailable".into()),
            config,
            repository: Some("/first".into()),
            repository_path: Some("/first".into()),
        },
    );
    assert_eq!(
        app.effective_llm_config("/first").api_key,
        "first-repository-dummy-key"
    );
    assert!(app.effective_llm_config("/second").api_key.is_empty());
    assert!(app.settings.llm_config.api_key.is_empty());
}
#[test]
fn late_unlock_does_not_restore_removed_or_changed_credentials() {
    for change in 0..4 {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        let config = crate::llm::Config {
            api_key: "old-unlocked-dummy-key".into(),
            ..app.settings.llm_config.clone()
        };
        app.settings
            .repository_llm_configs
            .insert("/repo".into(), app.settings.llm_config.clone());
        match change {
            0 => {
                app.settings.repository_llm_configs.remove("/repo");
            }
            1 => {
                app.settings
                    .repository_llm_configs
                    .get_mut("/repo")
                    .unwrap()
                    .endpoint = "https://other.invalid/v1".into()
            }
            2 => {
                app.settings
                    .repository_llm_configs
                    .get_mut("/repo")
                    .unwrap()
                    .store_api_key = false
            }
            _ => {
                app.settings
                    .repository_llm_configs
                    .get_mut("/repo")
                    .unwrap()
                    .api_key = "new-dummy-key".into()
            }
        }
        let expected = app.settings.repository_llm_configs.clone();
        deliver(
            &mut app,
            WorkerResult::CommitMessage {
                result: Ok(crate::llm::GenerationResult {
                    message: "Generated message".into(),
                    usage: None,
                    model: None,
                }),
                config,
                repository: Some("/repo".into()),
                repository_path: Some("/repo".into()),
            },
        );
        assert_eq!(app.settings.repository_llm_configs, expected);
        assert!(app.settings.llm_config.api_key.is_empty());
    }
}
