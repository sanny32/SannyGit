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
    let ambiguous = commit_menu(&app, 1);
    assert!(!menu_item(&ambiguous, "Push").0);
    assert!(menu_item(&ambiguous, "Merge…").0);
    app.branches.entries[0].current = true;
    assert!(!menu_item(&commit_menu(&app, 1), "Push").0);
    app.branches.entries[0].hash.clone_from(&head);
    app.branches.entries[0].upstream = Some("origin/main".into());
    let menu = commit_menu(&app, 1);
    assert!(menu_item(&menu, "Log").0);
    assert!(menu_item(&menu, "Merge…").0);
    assert!(menu_item(&menu, "Rebase…").0);
    assert!(menu_item(&menu, "Reset…").0);
    assert!(menu_item(&menu, "Reset Advanced…").0);
    assert!(matches!(
        menu_item(&menu, "Push").1,
        CommitAction::Push(hash) if hash == other
    ));
    assert!(matches!(
        menu_item(&menu, "Copy Message").1,
        CommitAction::CopyMessage(message) if message == "Other\n\nbody"
    ));
    assert!(matches!(
        menu_item(&menu, "Copy ID").1,
        CommitAction::CopyId(hash) if hash == other
    ));
    let head_menu = commit_menu(&app, 0);
    assert!(!menu_item(&head_menu, "Merge…").0);
    assert!(!menu_item(&head_menu, "Rebase…").0);
    assert!(!menu_item(&head_menu, "Cherry-Pick").0);
    assert!(!menu_item(&head_menu, "Revert").0);
    assert!(menu_item(&head_menu, "Push").0);
    assert!(menu_item(&head_menu, "Reset…").0);
    assert!(menu_item(&head_menu, "Copy ID").0);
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
            "Cherry-Pick",
            "Revert",
            "Reset…",
            "Reset Advanced…",
            "Push",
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
