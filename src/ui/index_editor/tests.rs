use super::*;
use crate::{
    git::index_editor::{Version, Versions},
    models::{ChangeKind, Repository},
    theme::ThemeChoice,
};

#[test]
fn selected_file_opens_with_three_distinct_version_columns() {
    let theme = ThemeChoice::Light;
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    theme.apply(&ctx);
    let mut app = SannyGitApp::with_theme(theme);
    app.repository_list.repositories.push(Repository {
        name: "test".into(),
        path: "unused-test-root".into(),
    });
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.workspace.changes = crate::git::parse_status(b"MM file.txt\0").unwrap();
    app.workspace.selection.active = 0;
    assert_eq!(app.workspace.changes[0].kind, ChangeKind::Modified);
    app.open_index_editor(&ctx);
    let editor = app.dialogs.index_editor.as_mut().unwrap();
    assert_eq!(editor.path, "file.txt");
    editor.pending = false;
    let long_line = "a".repeat(160);
    let version = |start: &[&str]| {
        Version::Text(
            start
                .iter()
                .map(|line| (*line).to_owned())
                .chain((0..60).map(|row| format!("Common content on aligned row {row}")))
                .collect(),
        )
    };
    editor.versions = Some(Versions::new(
        version(&["head contents", "matching line", &long_line]),
        version(&["index contents", "matching line", &long_line]),
        version(&[
            "worktree contents",
            "added line",
            "matching line",
            &long_line,
        ]),
    ));
    let mut frame = |events| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(850.0, 400.0),
                )),
                events,
                ..Default::default()
            },
            |ui| contents(ui, &mut app),
        );
        output.textures_delta.clear();
        output
    };
    frame(vec![]);
    let output = frame(vec![]);
    let position = |output: &egui::FullOutput, label| {
        output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == label => Some(text.pos),
                _ => None,
            })
            .unwrap_or_else(|| panic!("Missing {label}"))
    };
    let head = position(&output, "head contents");
    let index = position(&output, "index contents");
    let worktree = position(&output, "worktree contents");
    assert!(head.x < index.x && index.x < worktree.x);
    assert!((head.y - index.y).abs() < 1.0 && (index.y - worktree.y).abs() < 1.0);
    assert!(position(&output, "HEAD").y < head.y);
    assert!(position(&output, "Index").y < index.y);
    assert!(position(&output, "Working Tree").y < worktree.y);
    assert!(output.shapes.iter().any(|shape| matches!(
        &shape.shape, egui::Shape::Text(text) if text.galley.text() == long_line
    )));
    let matching: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == "matching line" => Some(text.pos.y),
            _ => None,
        })
        .collect();
    assert_eq!(matching.len(), 3);
    assert!(matching.iter().all(|y| (y - matching[0]).abs() < 1.0));

    let pos = position(&output, "added line") + egui::vec2(5.0, 5.0);
    frame(vec![egui::Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        frame(vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }]);
    }
    let before_scroll = frame(vec![]);
    let head_before_scroll = position(&before_scroll, "head contents");
    frame(vec![
        egui::Event::PointerMoved(head_before_scroll + egui::vec2(15.0, 5.0)),
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(-90.0, 0.0),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
            source: egui::MouseWheelSource::Wheel,
        },
    ]);
    for _ in 0..8 {
        frame(vec![]);
    }
    let output = frame(vec![]);
    let scrolled = position(&output, "head contents").x;
    assert!(
        scrolled < head_before_scroll.x - 1.0,
        "{scrolled} >= {}",
        head_before_scroll.x
    );
    assert!((position(&output, "index contents").x - index.x).abs() < 1.0);
    frame(vec![egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -235.0),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
        source: egui::MouseWheelSource::Wheel,
    }]);
    for _ in 0..10 {
        frame(vec![]);
    }
    let output = frame(vec![]);
    let aligned: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == "Common content on aligned row 16" => {
                Some(text.pos.y)
            }
            _ => None,
        })
        .collect();
    assert_eq!(aligned.len(), 3);
    assert!(aligned.iter().all(|y| (y - aligned[0]).abs() < 1.0));
    let editor = app.dialogs.index_editor.as_ref().unwrap();
    let selected = editor
        .selected_block
        .expect("click selects the visible block");
    assert_eq!(
        editor.versions.as_ref().unwrap().comparison.blocks[selected].pair,
        1
    );
}

#[test]
fn selected_worktree_block_maps_to_only_its_git_diff_lines() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.workspace.selection.active = 0;
    app.show_diff_preview_for_test(crate::models::DiffPreview::new(
        "Working tree changes\n@@ -1,3 +1,5 @@\n before\n+one\n context\n+two\n after\n",
    ));
    let versions = Versions::new(
        Version::Text(["before", "context", "after"].map(str::to_owned).to_vec()),
        Version::Text(["before", "context", "after"].map(str::to_owned).to_vec()),
        Version::Text(
            ["before", "one", "context", "two", "after"]
                .map(str::to_owned)
                .to_vec(),
        ),
    );
    assert_eq!(versions.comparison.blocks.len(), 2);
    let chosen = versions::patch_selection(&app, &versions, &versions.comparison.blocks[1]);
    assert_eq!(chosen, [5].into_iter().collect());
    app.show_diff_preview_for_test(crate::models::DiffPreview::new(
        "Working tree changes\n@@ -1,3 +1,5 @@\n before\n+one\n context\n+new text\n after\n",
    ));
    assert!(versions::patch_selection(&app, &versions, &versions.comparison.blocks[1]).is_empty());
}

fn setup_editor_app(theme: ThemeChoice) -> (egui::Context, SannyGitApp) {
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    theme.apply(&ctx);
    let mut app = SannyGitApp::with_theme(theme);
    app.repository_list.repositories.push(Repository {
        name: "test".into(),
        path: "unused-test-root".into(),
    });
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.workspace.changes = crate::git::parse_status(b"MM file.txt\0").unwrap();
    app.workspace.selection.active = 0;
    app.open_index_editor(&ctx);
    let editor = app.dialogs.index_editor.as_mut().unwrap();
    editor.pending = false;
    editor.versions = Some(Versions::new(
        Version::Text(vec!["head line".into(), "shared".into()]),
        Version::Text(vec!["index line".into(), "shared".into()]),
        Version::Text(vec!["index line".into(), "shared".into(), "wt line".into()]),
    ));
    (ctx, app)
}

fn run_frame(
    ctx: &egui::Context,
    app: &mut SannyGitApp,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        },
        |ui| contents(ui, app),
    );
    output.textures_delta.clear();
    output
}

fn text_pos(output: &egui::FullOutput, label: &str) -> Option<egui::Pos2> {
    output.shapes.iter().find_map(|shape| match &shape.shape {
        egui::Shape::Text(text) if text.galley.text() == label => Some(text.pos),
        _ => None,
    })
}

#[test]
fn toolbar_stays_a_single_row_across_themes_and_sizes() {
    crate::i18n::activate_english();
    let sizes = [egui::vec2(850.0, 500.0), egui::vec2(1100.0, 700.0)];
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in sizes {
            let (ctx, mut app) = setup_editor_app(theme);
            run_frame(&ctx, &mut app, size, vec![]);
            let output = run_frame(&ctx, &mut app, size, vec![]);
            let captions: Vec<&str> = [
                ("File versions", "Versions"),
                ("Changes", "Changes"),
                ("Refresh", "Refresh"),
                ("Prev. Change", "Prev."),
                ("Next Change", "Next"),
                ("Stage", "Stage"),
                ("Unstage", "Unstage"),
                ("Discard", "Discard"),
                ("HEAD + Index", "H + Index"),
                ("All", "All"),
                ("Index + Tree", "I + Tree"),
            ]
            .into_iter()
            .map(|(full, compact)| {
                if text_pos(&output, full).is_some() {
                    full
                } else {
                    compact
                }
            })
            .collect();
            let positions: Vec<egui::Pos2> = captions
                .iter()
                .map(|caption| {
                    text_pos(&output, caption).unwrap_or_else(|| {
                        panic!("Missing toolbar caption {caption:?} for {theme:?} {size:?}")
                    })
                })
                .collect();
            let first_y = positions[0].y;
            for (caption, pos) in captions.iter().zip(&positions) {
                assert!(
                    (pos.y - first_y).abs() < 1.5,
                    "Toolbar button {caption:?} wrapped to a second row: y={} vs {first_y}",
                    pos.y
                );
            }
            for pair in positions.windows(2) {
                assert!(
                    pair[0].x < pair[1].x,
                    "Toolbar buttons should be strictly left-to-right on one row: {} >= {}",
                    pair[0].x,
                    pair[1].x
                );
            }
            let head_header_y = text_pos(&output, "HEAD").unwrap().y;
            assert!(
                head_header_y < 80.0,
                "Single-row toolbar should keep pane headers near the top, got y={head_header_y}"
            );
        }
    }
    for key in [
        "File versions",
        "Versions",
        "Prev. Change",
        "Next Change",
        "HEAD + Index",
        "Index + Tree",
        "Stage this block",
        "Unstage this block",
        "%{file} - Index Editor",
        "No changes",
    ] {
        let ru = crate::i18n::translate_for_test("ru", key);
        assert_ne!(ru, key, "Missing Russian translation for {key:?}");
    }
}

#[test]
fn selecting_blocks_and_switching_layouts_keeps_toolbar_stable() {
    use crate::app::index_editor::Layout;

    crate::i18n::activate_english();
    let (ctx, mut app) = setup_editor_app(ThemeChoice::Light);
    let size = egui::vec2(1100.0, 700.0);
    run_frame(&ctx, &mut app, size, vec![]);
    let initial = run_frame(&ctx, &mut app, size, vec![]);
    let stage_before = text_pos(&initial, "Stage").expect("Stage button visible");
    assert!(text_pos(&initial, "2 changes").is_some());

    // Click "Next Change" to select the first block.
    let next_pos =
        text_pos(&initial, "Next Change").expect("Next Change button") + egui::vec2(5.0, -5.0);
    run_frame(
        &ctx,
        &mut app,
        size,
        vec![egui::Event::PointerMoved(next_pos)],
    );
    for pressed in [true, false] {
        run_frame(
            &ctx,
            &mut app,
            size,
            vec![egui::Event::PointerButton {
                pos: next_pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    }
    let after_select = run_frame(&ctx, &mut app, size, vec![]);
    assert_eq!(
        app.dialogs.index_editor.as_ref().unwrap().selected_block,
        Some(0)
    );
    assert!(text_pos(&after_select, "1 / 2").is_some());
    let stage_after = text_pos(&after_select, "Stage").expect("Stage button stays visible");
    assert!((stage_after.x - stage_before.x).abs() < 0.5);
    assert!((stage_after.y - stage_before.y).abs() < 0.5);

    // Switch layout to HEAD + Index and confirm only HEAD & Index headers render.
    let head_index_pos = text_pos(&after_select, "HEAD + Index").expect("HEAD + Index button")
        + egui::vec2(5.0, -5.0);
    run_frame(
        &ctx,
        &mut app,
        size,
        vec![egui::Event::PointerMoved(head_index_pos)],
    );
    for pressed in [true, false] {
        run_frame(
            &ctx,
            &mut app,
            size,
            vec![egui::Event::PointerButton {
                pos: head_index_pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    }
    let head_index = run_frame(&ctx, &mut app, size, vec![]);
    assert_eq!(
        app.dialogs.index_editor.as_ref().unwrap().layout,
        Layout::HeadIndex
    );
    assert!(text_pos(&head_index, "HEAD").is_some());
    assert!(text_pos(&head_index, "Index").is_some());
    assert!(text_pos(&head_index, "Working Tree").is_none());
    assert!(text_pos(&head_index, "1 / 1").is_some());
}

#[test]
fn clicking_ribbon_button_triggers_block_stage_action() {
    use crate::test_support::{TempRepo, SYSTEM_GIT};

    crate::i18n::activate_english();
    let repo = TempRepo::new();
    repo.write("file.txt", "before\n");
    repo.git(&["add", "file.txt"]);
    repo.git(&["commit", "-m", "init"]);
    repo.write("file.txt", "after\n");

    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    ThemeChoice::Light.apply(&ctx);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories.push(Repository {
        name: "test".into(),
        path: repo.0.to_string_lossy().into_owned(),
    });
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.workspace.changes = crate::git::parse_status(b" M file.txt\0").unwrap();
    app.workspace.selection.active = 0;
    let diff = crate::git::file_diff(
        &SYSTEM_GIT,
        &repo.0,
        "file.txt",
        ChangeKind::Modified,
        None,
        false,
    )
    .unwrap();
    let preview = crate::models::DiffPreview::new(&diff);
    app.workspace.changes[0].diff = diff;
    app.show_diff_preview_for_test(preview);
    app.open_index_editor(&ctx);
    let editor = app.dialogs.index_editor.as_mut().unwrap();
    editor.pending = false;
    editor.versions = Some(Versions::new(
        Version::Text(vec!["before".into()]),
        Version::Text(vec!["before".into()]),
        Version::Text(vec!["after".into()]),
    ));

    let size = egui::vec2(1100.0, 700.0);
    run_frame(&ctx, &mut app, size, vec![]);
    let output = run_frame(&ctx, &mut app, size, vec![]);
    let index_pos = text_pos(&output, "Index").expect("Index header");
    let wt_pos = text_pos(&output, "Working Tree").expect("Working Tree header");
    let after_pos = text_pos(&output, "after").expect("after line");
    // The 30px ribbon gap sits just to the left of the Working Tree column header.
    let ribbon_x = wt_pos.x - 22.0;
    assert!(ribbon_x > index_pos.x && ribbon_x < wt_pos.x);
    let click_pos = egui::pos2(ribbon_x, after_pos.y + 6.0);
    run_frame(
        &ctx,
        &mut app,
        size,
        vec![egui::Event::PointerMoved(click_pos)],
    );
    for pressed in [true, false] {
        run_frame(
            &ctx,
            &mut app,
            size,
            vec![egui::Event::PointerButton {
                pos: click_pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    }
    assert!(
        app.busy(),
        "Clicking the ribbon stage button should start staging the block"
    );
    assert_eq!(
        app.dialogs.index_editor.as_ref().unwrap().selected_block,
        Some(0)
    );
}

#[test]
fn index_editor_window_changes_tab_and_status_indicators_cover_all_states() {
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    ThemeChoice::Dark.apply(&ctx);

    let mut app = SannyGitApp::with_theme(ThemeChoice::Dark);
    app.repository_list.repositories.push(Repository {
        name: "test".into(),
        path: "unused-test-root".into(),
    });
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);

    // Closed editor: early return.
    let render = |app: &mut SannyGitApp| {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1024.0, 680.0),
                )),
                ..Default::default()
            },
            |ui| show(ui.ctx(), app),
        );
        out.textures_delta.clear();
    };
    render(&mut app);

    // Open embedded window in loading state, then identical versions ("No changes"), then 1 change.
    app.workspace.changes = crate::git::parse_status(b"MM file.txt\0").unwrap();
    app.workspace.selection.active = 0;
    app.open_index_editor(&ctx);
    render(&mut app);

    if let Some(editor) = app.dialogs.index_editor.as_mut() {
        editor.pending = false;
        editor.versions = Some(Versions::new(
            Version::Text(vec!["same".into()]),
            Version::Text(vec!["same".into()]),
            Version::Text(vec!["same".into()]),
        ));
    }
    render(&mut app);

    if let Some(editor) = app.dialogs.index_editor.as_mut() {
        editor.versions = Some(Versions::new(
            Version::Text(vec!["a".into()]),
            Version::Text(vec!["a".into()]),
            Version::Text(vec!["b".into()]),
        ));
    }
    render(&mut app);

    // Switch to Changes tab: missing change, unselected change, loading diff, loaded diff.
    app.dialogs.index_editor.as_mut().unwrap().changes = true;
    app.workspace.changes.clear();
    render(&mut app);

    app.workspace.changes = crate::git::parse_status(b"MM other.txt\0MM file.txt\0").unwrap();
    app.workspace.selection.active = 0;
    render(&mut app);

    app.workspace.selection.active = 1;
    render(&mut app);

    app.workspace.changes[1].diff = "@@ -1 +1 @@\n-old\n+new\n".into();
    app.workspace.diff_preview = Some(crate::models::DiffPreview::new(
        &app.workspace.changes[1].diff,
    ));
    render(&mut app);

    // Exercise the non-embedded native viewport branch as well.
    let native_ctx = egui::Context::default();
    crate::theme::install_fonts(&native_ctx);
    egui_extras::install_image_loaders(&native_ctx);
    ThemeChoice::Dark.apply(&native_ctx);
    native_ctx.set_embed_viewports(false);
    let mut out = native_ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1024.0, 680.0),
            )),
            ..Default::default()
        },
        |ui| show(ui.ctx(), &mut app),
    );
    out.textures_delta.clear();
    close(&native_ctx, &mut app);
    assert!(app.dialogs.index_editor.is_none());
}
