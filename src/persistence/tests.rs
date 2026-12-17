use super::*;
use crate::{
    preferences::{FileDoubleClick, Preferences as AppPreferences},
    repository::{BookmarkPreferences as RepositoryPreferences, RepositoryGroup},
};

fn temporary_dir(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "sannygit-persistence-{label}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn missing_documents_use_defaults_without_losing_existing_documents() {
    let dir = temporary_dir("missing");
    assert!(read_json::<AppPreferences>(dir.join(PREFERENCES_FILE))
        .unwrap()
        .is_none());
    let document = RepositoriesDocument {
        paths: vec!["/kept".into()],
        ..Default::default()
    };
    write_json(dir.join(REPOSITORIES_FILE), &document).unwrap();
    let loaded = load_from_dirs(&dir, &dir).unwrap();
    assert_eq!(loaded.repository_paths, vec!["/kept"]);
    assert_eq!(loaded.preferences, AppPreferences::default());
    assert_eq!(loaded.saved_theme, Some(ThemeChoice::Light));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn malformed_and_unreadable_documents_are_errors_not_defaults() {
    let dir = temporary_dir("invalid");
    let path = dir.join(PREFERENCES_FILE);
    let contents = "{invalid private contents}";
    fs::write(&path, contents).unwrap();
    let error = match load_from_dirs(&dir, &dir) {
        Err(error) => error,
        Ok(_) => panic!("invalid document must not be silently replaced"),
    };
    assert!(error.contains(PREFERENCES_FILE));
    assert!(!error.contains("private contents"));
    assert_eq!(fs::read_to_string(&path).unwrap(), contents);
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    assert!(read_json::<AppPreferences>(path).is_err());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn concurrent_writers_publish_complete_json_and_clean_temporary_files() {
    let dir = temporary_dir("concurrent");
    let path = dir.join("settings.json");
    std::thread::scope(|scope| {
        let writers: Vec<_> = (0..8)
            .map(|writer| {
                let path = &path;
                scope.spawn(move || write_json(path.clone(), &vec![writer; 500]))
            })
            .collect();
        for writer in writers {
            writer.join().unwrap().unwrap();
        }
    });
    let values: Vec<u32> = read_json(path).unwrap().unwrap();
    assert_eq!(values.len(), 500);
    assert!(values.iter().all(|value| *value == values[0]));
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn failed_publication_preserves_destination_and_removes_temporary_file() {
    let dir = temporary_dir("publish-failure");
    let target = dir.join("settings.json");
    fs::create_dir(&target).unwrap();
    fs::write(target.join("keep"), "kept").unwrap();
    assert!(write_json(target.clone(), &true).is_err());
    assert_eq!(fs::read_to_string(target.join("keep")).unwrap(), "kept");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn json_round_trip_preferences() {
    let preferences = AppPreferences {
        file_double_click: FileDoubleClick::ToggleStage,
        git_executable: "git".into(),
        ui_font_family: crate::theme::typography::UiFontFamily::SourceSans3,
        ui_font_size: Some(16),
        ..Default::default()
    };
    let dir = std::env::temp_dir().join(format!(
        "sannygit-persist-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join(PREFERENCES_FILE);
    write_json(path.clone(), &preferences).unwrap();
    let restored: AppPreferences = read_json(path).unwrap().unwrap();
    assert_eq!(restored, preferences);
    let legacy: AppPreferences = serde_json::from_str("{}").unwrap();
    assert_eq!(
        legacy.ui_font_family,
        AppPreferences::default().ui_font_family
    );
    assert_eq!(legacy.ui_font_size, None);
    fs::remove_dir_all(dir).ok();
}

#[test]
fn window_sizes_round_trip_through_disk_documents() {
    use crate::window_size::{SavedWindowSize, WindowKind};

    let config = temporary_dir("window-sizes-config");
    let data = temporary_dir("window-sizes-data");
    let mut sizes = WindowSizes::new();
    sizes.insert(
        WindowKind::History.key().to_owned(),
        SavedWindowSize {
            width: 1420.0,
            height: 880.0,
            maximized: false,
        },
    );
    sizes.insert(
        WindowKind::Blame.key().to_owned(),
        SavedWindowSize {
            width: 1180.0,
            height: 740.0,
            maximized: true,
        },
    );
    write_json(data.join(WINDOW_SIZES_FILE), &sizes).unwrap();

    let loaded = load_from_dirs(&config, &data).unwrap();
    assert_eq!(loaded.window_sizes, sizes);

    fs::remove_dir_all(config).unwrap();
    fs::remove_dir_all(data).unwrap();
}

#[test]
fn test_storage_uses_json_encoding() {
    #[derive(Default)]
    struct MemoryStorage(std::collections::BTreeMap<String, String>);
    impl eframe::Storage for MemoryStorage {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.to_owned(), value);
        }
        fn remove_string(&mut self, _: &str) {}
        fn flush(&mut self) {}
    }

    let mut storage = MemoryStorage::default();
    set_value(&mut storage, "sannygit.auto_fetch", &false);
    let value: bool = get_value(&storage, "sannygit.auto_fetch").unwrap();
    assert!(!value);
    assert!(storage
        .0
        .get("sannygit.auto_fetch")
        .unwrap()
        .starts_with("false"));
}

#[test]
fn repositories_document_keeps_bookmarks() {
    let document = RepositoriesDocument {
        paths: vec!["/a".into(), "/b".into()],
        active: Some("/a".into()),
        bookmarks: RepositoryPreferences {
            groups: vec![RepositoryGroup {
                name: "Team".into(),
                paths: vec!["/a".into()],
            }],
            selected_group: Some("Team".into()),
            ..Default::default()
        },
    };
    let dir = std::env::temp_dir().join(format!("sannygit-repos-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join(REPOSITORIES_FILE);
    write_json(path.clone(), &document).unwrap();
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("\"Team\""));
    let restored: RepositoriesDocument = read_json(path).unwrap().unwrap();
    assert_eq!(restored.paths, document.paths);
    assert_eq!(restored.bookmarks.groups[0].name, "Team");
    fs::remove_dir_all(dir).ok();
}

#[test]
fn llm_document_round_trips_token_usage_and_defaults_when_absent() {
    let dir = temporary_dir("llm-usage");
    let path = dir.join(LLM_FILE);
    fs::write(&path, r#"{"global":{}}"#).unwrap();
    let legacy = load_from_dirs(&dir, &dir).unwrap();
    assert!(legacy.llm_usage.is_empty());

    let mut usage = TokenUsageStats::default();
    usage.record(
        crate::llm::TokenUsage {
            input: 2_400,
            output: 60,
            total: 2_460,
        },
        "OpenAI",
        "gpt-5.4-mini",
        Some("/work/demo"),
    );
    let document = LlmDocument {
        usage: usage.clone(),
        ..Default::default()
    };
    write_json(path, &document).unwrap();
    let loaded = load_from_dirs(&dir, &dir).unwrap();
    assert_eq!(loaded.llm_usage, usage);
    assert_eq!(loaded.llm_usage.by_model["gpt-5.4-mini"].total, 2_460);
    assert_eq!(
        loaded.llm_usage.repository_models("/work/demo")["gpt-5.4-mini"].total,
        2_460
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn strip_app_keys_dirs_workspace_default_and_encode_failure_are_handled() {
    use eframe::Storage;
    #[derive(Default)]
    struct MapStorage(BTreeMap<String, String>);
    impl eframe::Storage for MapStorage {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.to_owned(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
        fn flush(&mut self) {}
    }

    let mut storage = MapStorage::default();
    storage.set_string(THEME_STORAGE_KEY, "\"Dark\"".into());
    storage.set_string("sannygit.auto_fetch", "true".into());
    storage.set_string("egui_window", "keep".into());
    strip_app_keys_from_frame_storage(&mut storage);
    assert!(storage.get_string(THEME_STORAGE_KEY).is_none());
    assert!(storage.get_string("sannygit.auto_fetch").is_none());
    assert_eq!(storage.get_string("egui_window").as_deref(), Some("keep"));

    assert!(config_dir().is_some());
    assert!(data_dir().is_some());
    assert!(WorkspaceDocument::default().auto_fetch);
    assert!(load_from_storage(None).saved_theme.is_none());

    // Trigger set_value encode error branch via a failing Serialize impl.
    struct BadSerialize;
    impl Serialize for BadSerialize {
        fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
            Err(serde::ser::Error::custom("boom"))
        }
    }
    set_value(&mut storage, "bad.key", &BadSerialize);
    assert!(storage.get_string("bad.key").is_none());
}
