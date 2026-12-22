use super::*;

fn menu_item(entries: &[Entry<CommitAction>], label: &str) -> (bool, CommitAction) {
    entries
        .iter()
        .find_map(|entry| match entry {
            Entry::Item {
                label: item,
                enabled,
                action,
                ..
            } if item == label => Some((*enabled, action.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("Missing menu item {label}"))
}
fn sample_commit(hash: &str, message: &str) -> crate::models::Commit {
    crate::models::Commit::new(
        message,
        "Sam",
        "sam@example.invalid",
        "2026-01-01T00:00:00Z",
        hash,
        Vec::new(),
        0,
    )
}
#[test]
fn commit_menu_limits_head_operations_and_pushes_the_current_branch() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let head = "aa".repeat(20);
    let other = "bb".repeat(20);
    app.repository_list
        .repositories
        .push(crate::models::Repository {
            name: "Repo".into(),
            path: "/repo".into(),
        });
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.branches.current = true;
    app.branches.branch_head_exists = true;
    app.branches.head_commit.clone_from(&head);
    app.workspace.history.commits = vec![
        sample_commit(&head, "Head"),
        sample_commit(&other, "Other\n\nbody"),
    ];
    app.branches.entries = vec![
        crate::models::BranchRef {
            created_unix: 0,
            name: "topic".into(),
            full_name: "refs/heads/topic".into(),
            hash: other.clone(),
            upstream: None,
            upstream_remote: None,
            upstream_delta: None,
            upstream_gone: false,
            worktree_path: None,
            tag_subject: None,
            current: false,
            kind: RefKind::Local,
        },
        crate::models::BranchRef {
            created_unix: 0,
            name: "copy".into(),
            full_name: "refs/heads/copy".into(),
            hash: other.clone(),
            upstream: None,
            upstream_remote: None,
            upstream_delta: None,
            upstream_gone: false,
            worktree_path: None,
            tag_subject: None,
            current: false,
            kind: RefKind::Local,
        },
    ];
    let ambiguous = commit_menu(&app, 1, false);
    assert!(!menu_item(&ambiguous, "Push Up To…").0);
    assert!(!menu_item(&ambiguous, "Edit Message…").0);
    assert!(menu_item(&ambiguous, "Merge…").0);
    app.branches.entries[0].current = true;
    assert!(!menu_item(&commit_menu(&app, 1, false), "Push Up To…").0);
    app.branches.entries[0].hash.clone_from(&head);
    app.branches.entries[0].upstream = Some("origin/main".into());
    let menu = commit_menu(&app, 1, false);
    assert!(matches!(
        menu_item(&menu, "Edit Message…"),
        (true, CommitAction::EditMessage(hash)) if hash == other
    ));
    assert!(menu_item(&menu, "Log").0);
    assert!(menu_item(&menu, "Merge…").0);
    assert!(menu_item(&menu, "Rebase…").0);
    assert!(menu_item(&menu, "Reset…").0);
    assert!(menu_item(&menu, "Reset Advanced…").0);
    assert!(matches!(
        menu_item(&menu, "Push Up To…").1,
        CommitAction::PushUpTo(hash) if hash == other
    ));
    assert!(matches!(
        menu_item(&menu, "Copy Message").1,
        CommitAction::CopyMessage(message) if message == "Other\n\nbody"
    ));
    assert!(matches!(
        menu_item(&menu, "Copy ID").1,
        CommitAction::CopyId(hash) if hash == other
    ));
    assert!(matches!(
        menu_item(&menu, "Add Tag…"),
        (true, CommitAction::AddTag(hash)) if hash == other
    ));
    assert!(matches!(
        menu_item(&menu, "Add Branch…"),
        (true, CommitAction::AddBranch(hash)) if hash == other
    ));
    let head_menu = commit_menu(&app, 0, false);
    assert!(!menu_item(&head_menu, "Merge…").0);
    assert!(!menu_item(&head_menu, "Rebase…").0);
    assert!(!menu_item(&head_menu, "Cherry-Pick…").0);
    assert!(!menu_item(&head_menu, "Revert…").0);
    assert!(menu_item(&head_menu, "Push Up To…").0);
    assert!(menu_item(&head_menu, "Reset…").0);
    assert!(menu_item(&head_menu, "Copy ID").0);

    let repo = crate::test_support::TempRepo::new();
    app.repository_list.repositories[0].path = repo.0.to_string_lossy().into_owned();
    app.open_push_up_to(other);
    assert!(app.blocks_reads());
    let blocked = commit_menu(&app, 1, false);
    for label in ["Log", "Merge…", "Use Message for Commit", "Push Up To…"] {
        assert!(!menu_item(&blocked, label).0, "{label}");
    }
    assert!(menu_item(&blocked, "Copy ID").0);
}
#[test]
fn journal_menu_order_and_enablement_follow_commit_and_workspace_state() {
    use crate::app::commit_actions::CommitAction;

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list
        .repositories
        .push(crate::models::Repository {
            name: "Repo".into(),
            path: "/repo".into(),
        });
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.branches.current = true;
    app.branches.branch_head_exists = true;
    app.branches.head_commit = "aa".repeat(20);
    let mut merge = sample_commit(&"bb".repeat(20), "Merge");
    merge.parents = vec!["aa".repeat(20), "cc".repeat(20)];
    app.workspace.history.commits = vec![merge, sample_commit("abcdef12", "Short ID")];

    let merge_menu = commit_menu(&app, 0, false);
    let labels: Vec<_> = merge_menu
        .iter()
        .map(|entry| match entry {
            Entry::Item { label, .. } => label.as_str(),
            Entry::Separator => "",
            _ => panic!("Unexpected submenu"),
        })
        .collect();
    assert_eq!(
        labels,
        [
            "Log",
            "",
            "Merge…",
            "Cherry-Pick…",
            "Revert…",
            "Rebase…",
            "",
            "Modify…",
            "Split…",
            "Squash…",
            "Edit Message…",
            "AI Explain Commit…",
            "Edit Author…",
            "Git Note…",
            "Rebase Interactive From…",
            "",
            "Add Branch…",
            "Add Tag…",
            "",
            "Reset…",
            "Reset Advanced…",
            "",
            "Push Up To…",
            "",
            "Use Message for Commit",
            "Copy Message",
            "Copy ID",
        ]
    );
    assert!(!menu_item(&merge_menu, "Cherry-Pick…").0);
    assert!(menu_item(&merge_menu, "Revert…").0);
    assert!(!menu_item(&merge_menu, "Modify…").0);
    let short = commit_menu(&app, 1, false);
    for label in ["Merge…", "Add Tag…", "Add Branch…", "Reset…", "Push Up To…"] {
        assert!(!menu_item(&short, label).0, "{label}");
    }
    for label in ["Log", "Use Message for Commit", "Copy Message", "Copy ID"] {
        assert!(menu_item(&short, label).0, "{label}");
    }

    app.workspace.commit.generating_message = true;
    let generating = commit_menu(&app, 0, false);
    assert!(menu_item(&generating, "Log").0);
    assert!(!menu_item(&generating, "Merge…").0);
    assert!(!menu_item(&generating, "Use Message for Commit").0);
    assert!(menu_item(&generating, "Copy Message").0);
    assert!(matches!(
        menu_item(&generating, "Use Message for Commit").1,
        CommitAction::UseMessage(_)
    ));
}

#[test]
fn focused_journal_uses_the_configured_message_shortcut() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list
        .repositories
        .push(crate::models::Repository {
            name: "Repo".into(),
            path: "/repo".into(),
        });
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    let hash = "aa".repeat(20);
    app.workspace.history.commits = vec![sample_commit(&hash, "Subject\n\nBody")];
    app.workspace.history.selected_commit = Some(hash);
    let shortcut = egui::KeyboardShortcut::new(Modifiers::CTRL, egui::Key::F8);
    app.settings
        .preferences
        .shortcuts
        .assign("local.use_commit_message", Some(shortcut));
    let entries = commit_menu(&app, 0, false);
    assert!(entries.iter().any(|entry| matches!(entry,
        Entry::Item { action: CommitAction::UseMessage(_), shortcut: Some(key), .. } if *key == shortcut
    )));

    for focused in [false, true] {
        let ctx = Context::default();
        let mut output = ctx.run_ui(
            RawInput {
                events: vec![Event::Key {
                    key: shortcut.logical_key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: shortcut.modifiers,
                }],
                ..Default::default()
            },
            |ui| {
                if focused {
                    ui.memory_mut(|memory| {
                        memory.request_focus(super::super::menu::focus_id(false))
                    });
                }
                super::super::menu::handle_journal_shortcut(ui.ctx(), &mut app);
            },
        );
        output.textures_delta.clear();
        assert_eq!(
            app.workspace.commit.message,
            if focused { "Subject\n\nBody" } else { "" }
        );
    }
}
#[test]
fn journal_context_menu_lists_commit_commands_and_copies_the_id() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = Context::default();
        install_fonts(&ctx);
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        app.workspace.history.commits = crate::mock_data::commits();
        let hash = app.workspace.history.commits[0].hash.clone();
        let subject = app.workspace.history.commits[0].subject().to_owned();
        let render = |app: &mut SannyGitApp, events| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 700.0))),
                    events,
                    ..Default::default()
                },
                |ui| rows(ui, app, false),
            );
            output.textures_delta.clear();
            output
        };
        let position = |output: &egui::FullOutput, label: &str| {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == label => {
                        Some(text.pos + text.galley.size() / 2.0)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Missing {label} in {theme:?}"))
        };
        for _ in 0..3 {
            render(&mut app, vec![]);
        }
        let output = render(&mut app, vec![]);
        let pointer = position(&output, &subject);
        for pressed in [true, false] {
            render(
                &mut app,
                vec![
                    Event::PointerMoved(pointer),
                    Event::PointerButton {
                        pos: pointer,
                        button: PointerButton::Secondary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
        for _ in 0..3 {
            render(&mut app, vec![]);
        }
        let output = render(&mut app, vec![]);
        for item in [
            "Log",
            "Merge…",
            "Rebase…",
            "Cherry-Pick…",
            "Revert…",
            "Reset…",
            "Reset Advanced…",
            "Push Up To…",
            "Copy Message",
            "Copy ID",
        ] {
            position(&output, item);
        }
        let copy_at = position(&output, "Copy ID");
        render(&mut app, vec![Event::PointerMoved(copy_at)]);
        let mut copied = false;
        for pressed in [true, false] {
            let output = render(
                &mut app,
                vec![Event::PointerButton {
                    pos: copy_at,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
            );
            copied |= output.platform_output.commands.iter().any(
                |command| matches!(command, egui::OutputCommand::CopyText(text) if text == &hash),
            );
        }
        assert!(copied, "Copy ID did not copy {hash} in {theme:?}");
        assert_eq!(
            app.workspace.history.selected_commit.as_deref(),
            Some(hash.as_str())
        );
    }
}
#[test]
fn commit_columns_resize_and_keep_their_widths() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = Context::default();
        install_fonts(&ctx);
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        app.workspace.history.commits = crate::mock_data::commits();
        let render = |app: &mut SannyGitApp, events| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 420.0))),
                    events,
                    ..Default::default()
                },
                |ui| rows(ui, app, false),
            );
            output.textures_delta.clear();
            output
        };
        let header_x = |output: &egui::FullOutput, label: &str| {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == label => Some(text.pos.x),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Missing {label} header in {theme:?}"))
        };
        let separator = |output: &egui::FullOutput, left_of: f32| {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::LineSegment { points, .. }
                        if (points[0].x - points[1].x).abs() < 0.1
                            && points[0].x < left_of
                            && left_of - points[0].x < 24.0 =>
                    {
                        Some((points[0] + points[1].to_vec2()) * 0.5)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Missing separator left of {left_of} in {theme:?}"))
        };
        let drag = |app: &mut SannyGitApp, from: Pos2, delta: f32| {
            render(app, vec![Event::PointerMoved(from)]);
            render(
                app,
                vec![Event::PointerButton {
                    pos: from,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                }],
            );
            let moved = from + Vec2::new(delta, 0.0);
            for _ in 0..3 {
                render(app, vec![Event::PointerMoved(moved)]);
            }
            render(
                app,
                vec![Event::PointerButton {
                    pos: moved,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                }],
            );
        };
        for _ in 0..3 {
            render(&mut app, vec![]);
        }
        let output = render(&mut app, vec![]);
        let author = header_x(&output, "Author");
        let date = header_x(&output, "Date");
        let hash = header_x(&output, "Hash");
        let author_separator = separator(&output, date);

        // Dragging the Author/Date divider moves the boundary right:
        // Author keeps its label position, Date moves right, Hash stays.
        drag(&mut app, author_separator, 24.0);
        let output = render(&mut app, vec![]);
        assert!((header_x(&output, "Author") - author).abs() < 1.0);
        assert!(header_x(&output, "Date") > date + 12.0);
        assert!((header_x(&output, "Hash") - hash).abs() < 1.0);

        // Dragging the Date/Hash divider moves Hash right and keeps Date.
        let output = render(&mut app, vec![]);
        let date_before = header_x(&output, "Date");
        let hash_before = header_x(&output, "Hash");
        let date_separator = separator(&output, hash_before);
        drag(&mut app, date_separator, 24.0);
        let output = render(&mut app, vec![]);
        assert!((header_x(&output, "Date") - date_before).abs() < 1.0);
        assert!(header_x(&output, "Hash") > hash_before + 12.0);

        // Dragging the Message/Author divider resizes Author against the
        // flexible Message column.
        let output = render(&mut app, vec![]);
        let author_before = header_x(&output, "Author");
        let date_before = header_x(&output, "Date");
        let message_separator = separator(&output, author_before);
        drag(&mut app, message_separator, 20.0);
        let output = render(&mut app, vec![]);
        assert!(header_x(&output, "Author") > author_before + 8.0);
        assert!((header_x(&output, "Date") - date_before).abs() < 1.0);

        // Widths persist across renders and commit changes.
        let expected = (
            header_x(&output, "Author"),
            header_x(&output, "Date"),
            header_x(&output, "Hash"),
        );
        app.workspace.history.selected_commit = Some(app.workspace.history.commits[1].hash.clone());
        for _ in 0..3 {
            let output = render(&mut app, vec![]);
            assert_eq!(
                (
                    header_x(&output, "Author"),
                    header_x(&output, "Date"),
                    header_x(&output, "Hash"),
                ),
                expected
            );
        }
    }
}
