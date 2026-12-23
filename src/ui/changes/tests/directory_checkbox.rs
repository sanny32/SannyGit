use super::super::directory::checkbox_state;
use super::*;
use crate::{
    models::{ChangeFile, ChangeKind, Repository},
    preferences::ChangesScope,
    test_support::{TempRepo, SYSTEM_GIT},
};
use eframe::egui::{Event, Modifiers, PointerButton, Shape};
use std::time::{Duration, Instant};

fn change(path: &str, kind: ChangeKind, staged: bool, unstaged: bool) -> ChangeFile {
    ChangeFile {
        path: path.into(),
        original_path: None,
        kind,
        conflict_status: None,
        staged,
        unstaged,
        diff: String::new(),
    }
}

fn app_with_changes(changes: Vec<ChangeFile>) -> SannyGitApp {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories.push(Repository {
        name: "test".into(),
        path: "unused-test-root".into(),
    });
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.workspace.changes = changes;
    app
}

#[test]
fn directory_checkbox_state_handles_all_partial_conflicts_and_merge() {
    let mut app = app_with_changes(vec![
        change("src/a.rs", ChangeKind::Modified, false, true),
        change("src/b.rs", ChangeKind::Modified, false, true),
    ]);
    let state = checkbox_state(&app, &[0, 1], ChangesScope::All);
    assert!(!state.checked);
    assert!(!state.indeterminate);
    assert!(state.toggle_staged);
    assert_eq!(state.toggleable, vec![0, 1]);

    app.workspace.changes[0].staged = true;
    app.workspace.changes[0].unstaged = false;
    let state = checkbox_state(&app, &[0, 1], ChangesScope::All);
    assert!(!state.checked);
    assert!(state.indeterminate);
    assert!(state.toggle_staged);
    assert_eq!(state.toggleable, vec![1]);

    app.workspace.changes[1].staged = true;
    app.workspace.changes[1].unstaged = false;
    let state = checkbox_state(&app, &[0, 1], ChangesScope::All);
    assert!(state.checked);
    assert!(!state.indeterminate);
    assert!(!state.toggle_staged);
    assert_eq!(state.toggleable, vec![0, 1]);

    app.workspace.merging = true;
    let state = checkbox_state(&app, &[0, 1], ChangesScope::All);
    assert!(state.checked);
    assert!(!state.toggle_staged);
    assert!(state.toggleable.is_empty());
    app.workspace.merging = false;

    app.set_view_current(false);
    let state = checkbox_state(&app, &[0, 1], ChangesScope::All);
    assert!(state.toggleable.is_empty());
    app.set_view_current(true);

    app.workspace.changes = vec![
        change("src/conflict.rs", ChangeKind::Conflicted, false, true),
        change("src/ok.rs", ChangeKind::Modified, false, true),
    ];
    let state = checkbox_state(&app, &[0, 1], ChangesScope::All);
    assert!(!state.all_conflicted);
    assert!(!state.checked);
    assert!(!state.indeterminate);
    assert_eq!(state.toggleable, vec![1]);

    let state = checkbox_state(&app, &[0], ChangesScope::All);
    assert!(state.all_conflicted);
    assert!(state.toggleable.is_empty());
}

#[test]
fn directory_checkbox_stages_and_unstages_folder_without_changing_selection() {
    crate::i18n::activate_english();
    let repo = TempRepo::new();
    std::fs::create_dir_all(repo.0.join("src")).unwrap();
    std::fs::create_dir_all(repo.0.join("docs")).unwrap();
    repo.write("src/a.rs", "v1\n");
    repo.write("src/b.rs", "v1\n");
    repo.write("docs/readme.md", "v1\n");
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-m", "initial"]);
    repo.write("src/a.rs", "v2\n");
    repo.write("src/b.rs", "v2\n");
    repo.write("docs/readme.md", "v2\n");

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories.push(Repository {
        name: "dir-checkbox".into(),
        path: repo.0.to_string_lossy().into_owned(),
    });
    app.repository_list.selected_repository = 0;
    app.settings.preferences.changes_group_directories = true;
    app.workspace.changes = crate::git::load(&SYSTEM_GIT, &repo.0).unwrap().changes;
    app.set_view_current(true);

    let docs_index = app
        .workspace
        .changes
        .iter()
        .position(|c| c.path == "docs/readme.md")
        .unwrap();
    app.select_change(docs_index, false, false, &[0, 1, 2]);

    let ctx = Context::default();
    install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    ThemeChoice::Light.apply(&ctx);

    let render = |app: &mut SannyGitApp, events| {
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
    let click = |app: &mut SannyGitApp, pos| {
        for pressed in [true, false] {
            render(
                app,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
        render(app, vec![])
    };
    let wait_idle = |app: &mut SannyGitApp| {
        let deadline = Instant::now() + Duration::from_secs(10);
        while app.busy() && Instant::now() < deadline {
            app.poll_worker_for_test();
            std::thread::sleep(Duration::from_millis(10));
        }
        app.poll_worker_for_test();
        assert!(!app.busy(), "Index worker timed out");
    };
    let folder_checkbox_pos = |output: &eframe::egui::FullOutput, label: &str| {
        let y = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Text(text) if text.galley.job.text == label => {
                    Some(text.pos.y + text.galley.size().y * 0.5)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("Missing folder label {label}"));
        Pos2::new(25.0, y)
    };

    for _ in 0..2 {
        render(&mut app, vec![]);
    }
    let output = render(&mut app, vec![]);
    let src_checkbox = folder_checkbox_pos(&output, "src");

    // Verify file checkboxes are indented to the right of directory checkboxes and unclipped.
    let mut checkboxes: Vec<(f32, f32)> = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            Shape::Rect(rect)
                if rect.rect.right() < 54.0 && rect.rect.size() == Vec2::splat(14.0) =>
            {
                assert!(
                    shape.clip_rect.contains_rect(rect.rect),
                    "Checkbox {:?} clipped by {:?}",
                    rect.rect,
                    shape.clip_rect
                );
                assert!(
                    rect.rect.right() <= 50.0,
                    "Checkbox {:?} too close to Index column edge",
                    rect.rect
                );
                Some((rect.rect.center().y, rect.rect.center().x))
            }
            _ => None,
        })
        .collect();
    checkboxes.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(checkboxes.len(), 5, "2 folders + 3 files");
    // Row 0 is folder "docs", row 1 is file "readme.md", row 2 is folder "src", rows 3-4 are files.
    assert!(
        checkboxes[1].1 > checkboxes[0].1 + 8.0,
        "File checkbox should be indented right of folder checkbox: {checkboxes:?}"
    );
    assert!((checkboxes[0].1 - checkboxes[2].1).abs() < 0.5);
    assert!((checkboxes[1].1 - checkboxes[3].1).abs() < 0.5);

    // 0. Clicking the chevron collapses the folder without triggering the checkbox.
    let src_chevron = Pos2::new(9.0, src_checkbox.y);
    let collapsed_output = click(&mut app, src_chevron);
    assert!(
        !app.busy(),
        "Clicking the folder chevron must not start staging"
    );
    assert!(
        collapsed_output.shapes.iter().all(|shape| !matches!(
            &shape.shape,
            Shape::Text(text) if text.galley.job.text == "a.rs"
        )),
        "Clicking the folder chevron should collapse the folder"
    );
    // Expand it back.
    click(&mut app, src_chevron);
    assert!(
        !app.busy(),
        "Re-expanding the folder chevron must not start staging"
    );

    // 1. Click checkbox on "src" -> stages both src/a.rs and src/b.rs, leaves docs/readme.md unstaged & selected.
    click(&mut app, src_checkbox);
    wait_idle(&mut app);
    for path in ["src/a.rs", "src/b.rs"] {
        let change = app
            .workspace
            .changes
            .iter()
            .find(|c| c.path == path)
            .unwrap();
        assert!(change.staged, "{path} should be staged");
        assert!(!change.unstaged, "{path} should have no unstaged changes");
    }
    let docs = app
        .workspace
        .changes
        .iter()
        .find(|c| c.path == "docs/readme.md")
        .unwrap();
    assert!(!docs.staged, "docs/readme.md should stay unstaged");
    assert_eq!(
        app.selected_change_indices()
            .into_iter()
            .map(|i| app.workspace.changes[i].path.as_str())
            .collect::<Vec<_>>(),
        vec!["docs/readme.md"]
    );

    // 2. Click checkbox on "src" again -> unstages both files in src/.
    let output = render(&mut app, vec![]);
    click(&mut app, folder_checkbox_pos(&output, "src"));
    wait_idle(&mut app);
    for path in ["src/a.rs", "src/b.rs"] {
        let change = app
            .workspace
            .changes
            .iter()
            .find(|c| c.path == path)
            .unwrap();
        assert!(!change.staged, "{path} should be unstaged");
        assert!(change.unstaged, "{path} should be unstaged in working tree");
    }

    // 3. Stage one file in src -> indeterminate -> clicking folder checkbox stages the rest.
    let src_a = app
        .workspace
        .changes
        .iter()
        .position(|c| c.path == "src/a.rs")
        .unwrap();
    app.set_staged(src_a, true);
    wait_idle(&mut app);
    let src_indices: Vec<usize> = app
        .workspace
        .changes
        .iter()
        .enumerate()
        .filter(|(_, c)| c.path.starts_with("src/"))
        .map(|(i, _)| i)
        .collect();
    assert!(checkbox_state(&app, &src_indices, ChangesScope::All).indeterminate);
    let output = render(&mut app, vec![]);
    click(&mut app, folder_checkbox_pos(&output, "src"));
    wait_idle(&mut app);
    for path in ["src/a.rs", "src/b.rs"] {
        let change = app
            .workspace
            .changes
            .iter()
            .find(|c| c.path == path)
            .unwrap();
        assert!(change.staged, "{path} should be staged from indeterminate");
    }
}
