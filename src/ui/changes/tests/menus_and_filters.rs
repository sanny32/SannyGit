use super::*;

#[test]
fn file_context_menu_exposes_external_diff_and_merge_tools() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = vec![crate::models::Repository {
        name: "Demo".into(),
        path: "/tmp/demo".into(),
    }];
    app.repository_list.selected_repository = 0;
    app.workspace.changes = vec![
        crate::models::ChangeFile {
            path: "src/lib.rs".into(),
            original_path: None,
            kind: ChangeKind::Modified,
            conflict_status: None,
            staged: false,
            unstaged: true,
            diff: String::new(),
        },
        crate::models::ChangeFile {
            path: "src/conflict.rs".into(),
            original_path: None,
            kind: ChangeKind::Conflicted,
            conflict_status: Some("both modified"),
            staged: false,
            unstaged: true,
            diff: String::new(),
        },
    ];

    let find_item = |entries: &[popup_menu::Entry<FileAction>], label: &str| {
        entries.iter().find_map(|entry| match entry {
            popup_menu::Entry::Item {
                label: item_label,
                enabled,
                ..
            } if item_label == label => Some(*enabled),
            _ => None,
        })
    };

    let modified_menu = file_context_menu(&app, 0);
    assert_eq!(
        find_item(&modified_menu, "Open in External Diff Tool"),
        Some(false)
    );
    assert_eq!(
        find_item(&modified_menu, "Open in External Merge Tool"),
        None
    );

    let conflict_menu = file_context_menu(&app, 1);
    assert_eq!(
        find_item(&conflict_menu, "Open in External Diff Tool"),
        Some(false)
    );
    assert_eq!(
        find_item(&conflict_menu, "Open in External Merge Tool"),
        Some(false)
    );

    app.settings.preferences.external_diff_tool.command = "/usr/bin/meld".into();
    app.settings.preferences.external_merge_tool.command = "/usr/bin/kdiff3".into();

    let modified_menu = file_context_menu(&app, 0);
    assert_eq!(
        find_item(&modified_menu, "Open in External Diff Tool"),
        Some(true)
    );
    assert_eq!(
        find_item(&modified_menu, "Open in External Merge Tool"),
        None
    );

    let conflict_menu = file_context_menu(&app, 1);
    assert_eq!(
        find_item(&conflict_menu, "Open in External Diff Tool"),
        Some(true)
    );
    assert_eq!(
        find_item(&conflict_menu, "Open in External Merge Tool"),
        Some(true)
    );
}

#[test]
fn edit_filter_files_opens_focuses_filters_and_closes_on_escape() {
    use crate::menu::MenuAction;
    use eframe::egui::{Event, Key, Modifiers};

    crate::i18n::activate_english();
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = Context::default();
        install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        app.repository_list.repositories = crate::mock_data::repositories();
        app.repository_list.selected_repository = 0;
        app.workspace.changes = crate::mock_data::changes();
        app.workspace.selection.active = 0;

        let render = |app: &mut SannyGitApp, events: Vec<Event>| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(720.0, 420.0))),
                    events,
                    ..Default::default()
                },
                |ui| show(ui, app),
            );
            output.textures_delta.clear();
            output
        };
        let has_text = |output: &eframe::egui::FullOutput, label: &str| {
            output.shapes.iter().any(|shape| {
                matches!(
                    &shape.shape,
                    eframe::egui::Shape::Text(text) if text.galley.job.text == label
                )
            })
        };

        let main_path = app.workspace.changes[0].path.clone();
        let diff_path = app.workspace.changes[2].path.clone();

        let before = render(&mut app, vec![]);
        assert!(!app.workspace.file_filter_open);
        assert!(has_text(&before, &main_path));
        assert!(has_text(&before, &diff_path));

        app.handle_menu_action(MenuAction::FilterFiles, &ctx);
        assert!(app.workspace.file_filter_open);
        let _ = render(&mut app, vec![]);
        let filter_id = crate::app::file_selection::changes_filter_id();
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(filter_id));
        let filter_rect = ctx
            .read_response(filter_id)
            .expect("filter input response must exist")
            .rect;
        assert!(
            filter_rect.top() >= 34.0,
            "filter input should have top padding below the 30px header, got top={}",
            filter_rect.top()
        );
        assert!(
            filter_rect.bottom() <= 62.0,
            "filter input should have bottom padding inside the 36px bar, got bottom={}",
            filter_rect.bottom()
        );

        let filtered = render(&mut app, vec![Event::Text("DIFF_VIEW".into())]);
        assert_eq!(app.workspace.file_filter, "DIFF_VIEW");
        assert!(has_text(&filtered, &diff_path));
        assert!(!has_text(&filtered, &main_path));
        assert_eq!(app.visible_change_indices().len(), 1);

        let closed = render(
            &mut app,
            vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        assert!(!app.workspace.file_filter_open);
        assert!(app.workspace.file_filter.is_empty());
        assert!(has_text(&closed, &main_path));
        assert!(has_text(&closed, &diff_path));
    }
}

#[test]
fn edit_menu_selection_and_copy_actions_match_changes_and_journal_state() {
    use crate::menu::MenuAction;
    use eframe::egui::OutputCommand;

    let ctx = Context::default();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    for action in [
        MenuAction::FilterFiles,
        MenuAction::SelectCommittableFiles,
        MenuAction::SelectDirectory,
        MenuAction::SelectRepositoryRoot,
        MenuAction::CopyName,
        MenuAction::CopyPath,
        MenuAction::CopyRelativePath,
        MenuAction::CopyMessage,
        MenuAction::CopyId,
    ] {
        assert!(
            !app.menu_action_enabled(action),
            "{action:?} should be disabled with no repository or selection"
        );
    }

    let make_change = |path: &str, kind: ChangeKind| crate::models::ChangeFile {
        path: path.into(),
        original_path: None,
        kind,
        conflict_status: None,
        staged: false,
        unstaged: true,
        diff: String::new(),
    };
    app.workspace.changes = vec![
        make_change("README.md", ChangeKind::Modified),
        make_change("src/main.rs", ChangeKind::Modified),
        make_change("src/ui/menu.rs", ChangeKind::Added),
        make_change("src/conflict.rs", ChangeKind::Conflicted),
        make_change("target/ignored.tmp", ChangeKind::Ignored),
    ];
    app.workspace.selection.active = 0;

    assert!(app.menu_action_enabled(MenuAction::FilterFiles));
    assert!(app.menu_action_enabled(MenuAction::SelectCommittableFiles));
    assert!(!app.menu_action_enabled(MenuAction::SelectDirectory));
    assert!(app.menu_action_enabled(MenuAction::SelectRepositoryRoot));
    assert!(app.menu_action_enabled(MenuAction::CopyName));
    assert!(!app.menu_action_enabled(MenuAction::CopyPath));
    assert!(app.menu_action_enabled(MenuAction::CopyRelativePath));

    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    assert!(app.menu_action_enabled(MenuAction::CopyPath));

    app.handle_menu_action(MenuAction::SelectCommittableFiles, &ctx);
    assert_eq!(app.selected_change_indices(), vec![0, 1, 2]);

    app.workspace.selection.paths.clear();
    app.workspace.selection.active = 1;
    assert!(app.menu_action_enabled(MenuAction::SelectDirectory));
    app.handle_menu_action(MenuAction::SelectDirectory, &ctx);
    assert_eq!(app.selected_change_indices(), vec![1, 2, 3]);

    app.handle_menu_action(MenuAction::SelectRepositoryRoot, &ctx);
    assert_eq!(app.selected_change_indices(), vec![0, 1, 2, 3, 4]);

    let run_copy = |app: &mut SannyGitApp, action: MenuAction| {
        let mut copied = None;
        let mut output = ctx.run_ui(RawInput::default(), |ui| {
            app.handle_menu_action(action, ui.ctx());
        });
        output.textures_delta.clear();
        for command in output.platform_output.commands {
            if let OutputCommand::CopyText(text) = command {
                copied = Some(text);
            }
        }
        copied
    };

    app.workspace.selection.paths.clear();
    app.workspace.selection.active = 2;
    assert_eq!(
        run_copy(&mut app, MenuAction::CopyName).as_deref(),
        Some("menu.rs")
    );
    assert_eq!(
        run_copy(&mut app, MenuAction::CopyRelativePath).as_deref(),
        Some("src/ui/menu.rs")
    );
    let expected_full = crate::repository::join_native_path(
        &app.repository_list.repositories[0].path,
        "src/ui/menu.rs",
    );
    assert_eq!(
        run_copy(&mut app, MenuAction::CopyPath).as_deref(),
        Some(expected_full.as_str())
    );
    #[cfg(windows)]
    assert!(
        !expected_full.contains('/'),
        "Windows Copy Path should not contain '/': {expected_full}"
    );

    assert!(!app.menu_action_enabled(MenuAction::CopyMessage));
    assert!(!app.menu_action_enabled(MenuAction::CopyId));

    let commit = crate::models::Commit::new(
        "Implement Edit menu",
        "Alice",
        "alice@example.com",
        "2026-12-02",
        "0123456789abcdef0123456789abcdef01234567",
        vec![],
        0,
    );
    app.workspace.history.commits.push(commit);
    app.workspace.history.selected_commit = Some("0123456789abcdef0123456789abcdef01234567".into());
    assert!(app.menu_action_enabled(MenuAction::CopyMessage));
    assert!(app.menu_action_enabled(MenuAction::CopyId));
    assert_eq!(
        run_copy(&mut app, MenuAction::CopyMessage).as_deref(),
        Some("Implement Edit menu")
    );
    assert_eq!(
        run_copy(&mut app, MenuAction::CopyId).as_deref(),
        Some("0123456789abcdef0123456789abcdef01234567")
    );
}

#[test]
fn view_menu_navigation_and_visibility_toggles_update_changes_list() {
    use crate::menu::MenuAction;

    crate::i18n::activate_english();
    let ctx = Context::default();
    install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    ThemeChoice::Light.apply(&ctx);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);

    assert!(!app.menu_action_enabled(MenuAction::PreviousChange));
    assert!(!app.menu_action_enabled(MenuAction::NextChange));
    assert!(!app.menu_action_enabled(MenuAction::ShowIgnoredFiles));
    assert!(!app.menu_action_enabled(MenuAction::ShowSubdirectoryFiles));
    assert!(!app.menu_action_enabled(MenuAction::ShowUnversionedFiles));
    assert!(!app.menu_action_enabled(MenuAction::ShowOnlyStagedFiles));
    assert!(!app.menu_action_enabled(MenuAction::ShowRenameSource));
    assert!(app.menu_action_enabled(MenuAction::ShowToolbar));
    assert_eq!(
        app.menu_action_checked(MenuAction::ShowToolbar, &ctx),
        Some(true)
    );
    assert_eq!(
        app.menu_action_checked(MenuAction::ShowSubdirectoryFiles, &ctx),
        Some(true)
    );
    assert_eq!(
        app.menu_action_checked(MenuAction::ShowUnversionedFiles, &ctx),
        Some(true)
    );
    assert_eq!(
        app.menu_action_checked(MenuAction::ShowIgnoredFiles, &ctx),
        Some(false)
    );
    assert_eq!(
        app.menu_action_checked(MenuAction::ShowOnlyStagedFiles, &ctx),
        Some(false)
    );
    assert_eq!(
        app.menu_action_checked(MenuAction::ShowRenameSource, &ctx),
        Some(false)
    );

    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    assert!(app.menu_action_enabled(MenuAction::ShowIgnoredFiles));
    assert!(app.menu_action_enabled(MenuAction::ShowSubdirectoryFiles));
    assert!(app.menu_action_enabled(MenuAction::ShowUnversionedFiles));
    assert!(app.menu_action_enabled(MenuAction::ShowOnlyStagedFiles));
    assert!(app.menu_action_enabled(MenuAction::ShowRenameSource));

    app.workspace.changes = vec![
        crate::models::ChangeFile {
            path: "README.md".into(),
            original_path: None,
            kind: ChangeKind::Modified,
            conflict_status: None,
            staged: true,
            unstaged: false,
            diff: String::new(),
        },
        crate::models::ChangeFile {
            path: "src/new_name.rs".into(),
            original_path: Some("src/old_name.rs".into()),
            kind: ChangeKind::Renamed,
            conflict_status: None,
            staged: true,
            unstaged: false,
            diff: String::new(),
        },
        crate::models::ChangeFile {
            path: "notes.txt".into(),
            original_path: None,
            kind: ChangeKind::Untracked,
            conflict_status: None,
            staged: false,
            unstaged: true,
            diff: String::new(),
        },
    ];
    app.workspace.selection.active = 0;

    // Navigation boundary checks and stepping.
    assert!(!app.menu_action_enabled(MenuAction::PreviousChange));
    assert!(app.menu_action_enabled(MenuAction::NextChange));
    app.handle_menu_action(MenuAction::NextChange, &ctx);
    assert_eq!(app.workspace.selection.active, 1);
    assert!(app.menu_action_enabled(MenuAction::PreviousChange));
    assert!(app.menu_action_enabled(MenuAction::NextChange));
    app.handle_menu_action(MenuAction::NextChange, &ctx);
    assert_eq!(app.workspace.selection.active, 2);
    assert!(app.menu_action_enabled(MenuAction::PreviousChange));
    assert!(!app.menu_action_enabled(MenuAction::NextChange));
    app.handle_menu_action(MenuAction::PreviousChange, &ctx);
    assert_eq!(app.workspace.selection.active, 1);

    // Show Rename Source toggles inline "old -> new" rendering in the Files column.
    let render_texts = |app: &mut SannyGitApp| {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(720.0, 420.0))),
                ..Default::default()
            },
            |ui| show(ui, app),
        );
        output.textures_delta.clear();
        output
            .shapes
            .into_iter()
            .filter_map(|shape| match shape.shape {
                eframe::egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    let without_rename_source = render_texts(&mut app);
    assert!(without_rename_source.iter().any(|t| t == "src/new_name.rs"));
    assert!(without_rename_source
        .iter()
        .all(|t| !t.contains("src/old_name.rs")));

    app.handle_menu_action(MenuAction::ShowRenameSource, &ctx);
    assert_eq!(
        app.menu_action_checked(MenuAction::ShowRenameSource, &ctx),
        Some(true)
    );
    let with_rename_source = render_texts(&mut app);
    assert!(with_rename_source
        .iter()
        .any(|t| t == "src/old_name.rs → src/new_name.rs"));

    // Show Only Staged Files filters to staged rows and checks the menu item.
    app.handle_menu_action(MenuAction::ShowOnlyStagedFiles, &ctx);
    assert_eq!(
        app.menu_action_checked(MenuAction::ShowOnlyStagedFiles, &ctx),
        Some(true)
    );
    assert_eq!(app.visible_change_indices(), vec![0, 1]);
    app.handle_menu_action(MenuAction::ShowOnlyStagedFiles, &ctx);
    assert_eq!(
        app.menu_action_checked(MenuAction::ShowOnlyStagedFiles, &ctx),
        Some(false)
    );
    assert_eq!(app.visible_change_indices(), vec![0, 1, 2]);

    // Show Unversioned Files hides untracked rows.
    app.handle_menu_action(MenuAction::ShowUnversionedFiles, &ctx);
    assert_eq!(
        app.menu_action_checked(MenuAction::ShowUnversionedFiles, &ctx),
        Some(false)
    );
    assert_eq!(app.visible_change_indices(), vec![0, 1]);

    // Files from Subdirectories hides nested paths and re-syncs selection to a visible row.
    app.workspace.selection.active = 1;
    app.handle_menu_action(MenuAction::ShowSubdirectoryFiles, &ctx);
    assert_eq!(
        app.menu_action_checked(MenuAction::ShowSubdirectoryFiles, &ctx),
        Some(false)
    );
    assert_eq!(app.visible_change_indices(), vec![0]);
    assert_eq!(app.workspace.selection.active, 0);
}

#[test]
fn show_changes_context_menu_matches_query_show_changes_and_opens_comparison_editor() {
    let ctx = Context::default();
    install_fonts(&ctx);
    ThemeChoice::Light.apply(&ctx);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list
        .repositories
        .push(crate::models::Repository {
            name: "Repo".into(),
            path: "/repo".into(),
        });
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.workspace.changes = crate::mock_data::changes();
    let visible: Vec<usize> = (0..app.workspace.changes.len()).collect();
    let expected_path = app.workspace.changes[0].path.clone();

    // Select row 0 first (as right-clicking a row does) and clear pending diff flags.
    app.select_change(0, false, false, &visible);
    app.clear_diff_reload_flags();
    assert!(app.dialogs.index_editor.is_none());

    // Context menu Show Changes opens the comparison editor window in Changes mode.
    super::super::menu::apply_file_action(&ctx, &mut app, 0, FileAction::ShowChanges, &visible);
    assert_eq!(app.workspace.selection.active, 0);
    assert_eq!(app.diff_reload_flags(), (true, true));
    let editor = app
        .dialogs
        .index_editor
        .as_ref()
        .expect("Show Changes should open the comparison editor window");
    assert_eq!(editor.path, expected_path);
    assert!(editor.changes);

    // Query -> Show Changes (F4) opens the same comparison editor window.
    app.close_index_editor();
    app.clear_diff_reload_flags();
    app.handle_menu_action(crate::menu::MenuAction::ShowChanges, &ctx);
    assert_eq!(app.workspace.selection.active, 0);
    assert_eq!(app.diff_reload_flags(), (true, true));
    let editor = app
        .dialogs
        .index_editor
        .as_ref()
        .expect("Query -> Show Changes should open the comparison editor window");
    assert_eq!(editor.path, expected_path);
    assert!(editor.changes);

    // Double-clicking a file row with default FileDoubleClick::ShowDiff opens the same editor.
    app.close_index_editor();
    app.settings.preferences.changes_group_directories = false;
    app.settings.preferences.file_double_click = crate::preferences::FileDoubleClick::ShowDiff;
    let mut time = 0.0;
    let mut render = |app: &mut SannyGitApp, events, dt| {
        time += dt;
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(720.0, 420.0))),
                time: Some(time),
                events,
                ..Default::default()
            },
            |ui| show(ui, app),
        );
        output.textures_delta.clear();
        output
    };
    let initial = render(&mut app, vec![], 0.1);
    let pos = initial
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            eframe::egui::Shape::Text(text) if text.galley.job.text == expected_path => {
                Some(text.pos + text.galley.size() * 0.5)
            }
            _ => None,
        })
        .expect("expected file row");
    for _ in 0..2 {
        render(
            &mut app,
            vec![
                eframe::egui::Event::PointerMoved(pos),
                eframe::egui::Event::PointerButton {
                    pos,
                    button: eframe::egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: eframe::egui::Modifiers::NONE,
                },
            ],
            0.05,
        );
        render(
            &mut app,
            vec![eframe::egui::Event::PointerButton {
                pos,
                button: eframe::egui::PointerButton::Primary,
                pressed: false,
                modifiers: eframe::egui::Modifiers::NONE,
            }],
            0.05,
        );
    }
    let editor = app
        .dialogs
        .index_editor
        .as_ref()
        .expect("Double-clicking a file row should open the comparison editor window");
    assert_eq!(editor.path, expected_path);
    assert!(editor.changes);
}
