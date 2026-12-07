use super::*;
use crate::{menu::MenuAction, models::DiffPreview, preferences::ChangesScope};
use eframe::egui::{Event, Key, Modifiers, PointerButton, Shape};

#[test]
fn separate_sections_show_partial_changes_twice_and_follow_the_selected_row() {
    crate::i18n::activate_english();
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = Context::default();
        install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        app.workspace.changes =
            crate::git::parse_status(b" M z-unstaged\0?? new-file\0MM partial\0M  a-staged\0")
                .unwrap();

        let render = |app: &mut SannyGitApp, events| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(480.0, 360.0))),
                    events,
                    ..Default::default()
                },
                |ui| show(ui, app),
            );
            output.textures_delta.clear();
            output
        };
        let labels = |output: &eframe::egui::FullOutput, name: &str| {
            output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    Shape::Text(text) if text.galley.job.text == name => {
                        Some(text.pos + text.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(labels(&render(&mut app, vec![]), "partial").len(), 1);
        app.handle_menu_action(MenuAction::SeparateWorkingTreeAndIndex, &ctx);
        assert_eq!(
            app.menu_action_checked(MenuAction::SeparateWorkingTreeAndIndex, &ctx),
            Some(true),
        );
        let output = render(&mut app, vec![]);
        let staged = labels(&output, "Staged")[0].y;
        let unstaged = labels(&output, "Unstaged")[0].y;
        let partial = labels(&output, "partial");
        assert_eq!(partial.len(), 2);
        assert!(unstaged < partial[0].y && partial[0].y < staged && staged < partial[1].y);
        assert!(labels(&output, "a-staged")[0].y > staged);
        assert!(labels(&output, "new-file")[0].y < staged);

        let click = |app: &mut SannyGitApp, pos| {
            render(app, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                render(
                    app,
                    vec![Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    }],
                );
            }
        };
        click(&mut app, partial[0]);
        assert_eq!(app.workspace.selection.scope, ChangesScope::Unstaged);
        render(
            &mut app,
            vec![Event::Key {
                key: Key::ArrowDown,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        assert_eq!(app.workspace.selection.scope, ChangesScope::Staged);
        assert_eq!(app.selected_change_indices(), vec![2]);

        for (row, scope, shown, hidden) in [
            (partial[0], ChangesScope::Unstaged, "edited", "base"),
            (partial[1], ChangesScope::Staged, "indexed", "edited"),
        ] {
            click(&mut app, row);
            assert_eq!(app.workspace.selection.scope, scope);
            assert_eq!(app.selected_change_indices(), vec![2]);
            app.show_diff_preview_for_test(DiffPreview::new(concat!(
                "Staged changes (HEAD → index)\n",
                "diff --git a/partial b/partial\n--- a/partial\n+++ b/partial\n",
                "@@ -1 +1 @@\n-base\n+indexed\n",
                "Working tree changes (index → working tree)\n",
                "diff --git a/partial b/partial\n--- a/partial\n+++ b/partial\n",
                "@@ -1 +1 @@\n-indexed\n+edited\n",
            )));
            let diff = Context::default();
            install_fonts(&diff);
            theme.apply(&diff);
            let mut output = diff.run_ui(RawInput::default(), |ui| {
                crate::ui::diff_view::show(ui, &mut app)
            });
            output.textures_delta.clear();
            assert!(!labels(&output, shown).is_empty(), "Missing {shown}");
            assert!(labels(&output, hidden).is_empty());
        }

        app.handle_menu_action(MenuAction::ShowOnlyStagedFiles, &ctx);
        let output = render(&mut app, vec![]);
        assert_eq!(labels(&output, "partial").len(), 1);
        assert!(labels(&output, "Unstaged").is_empty());
        assert_eq!(app.workspace.selection.scope, ChangesScope::Staged);
    }
}

#[test]
fn split_sections_group_and_collapse_directories_independently() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.workspace.changes = crate::git::parse_status(b"MM src/partial\0UU src/conflict\0").unwrap();
    app.settings.preferences.separate_working_tree_and_index = true;
    app.settings.preferences.changes_group_directories = true;
    let staged = collapse_key(ChangesScope::Staged, "src");
    let rows = change_rows(&app, &[0, 1], &[staged]);
    assert!(matches!(
        rows.as_slice(),
        [
            ChangeRow::Section(ChangesScope::Unstaged),
            ChangeRow::Directory {
                scope: ChangesScope::Unstaged,
                ..
            },
            ChangeRow::File(0, ChangesScope::Unstaged),
            ChangeRow::File(1, ChangesScope::Unstaged),
            ChangeRow::Section(ChangesScope::Staged),
            ChangeRow::Directory {
                scope: ChangesScope::Staged,
                ..
            },
        ],
    ));
}

#[test]
fn the_two_tables_scroll_independently_and_keep_their_headers() {
    let ctx = Context::default();
    install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let mut status = String::new();
    for index in 0..30 {
        status.push_str(&format!(" M worktree-{index:02}\0M  index-{index:02}\0"));
    }
    app.workspace.changes = crate::git::parse_status(status.as_bytes()).unwrap();
    app.settings.preferences.separate_working_tree_and_index = true;
    let mut frame = |events| {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(480.0, 400.0))),
                events,
                ..Default::default()
            },
            |ui| show(ui, &mut app),
        );
        output.textures_delta.clear();
        output
    };
    let position = |output: &eframe::egui::FullOutput, label: &str| {
        output.shapes.iter().find_map(|shape| match &shape.shape {
            Shape::Text(text) if text.galley.text() == label => {
                let center = text.pos + text.galley.size() * 0.5;
                shape.clip_rect.contains(center).then_some(center)
            }
            _ => None,
        })
    };
    frame(vec![]);
    let before = frame(vec![]);
    let pointer = position(&before, "worktree-01").unwrap();
    let headers = |output| [position(output, "Unstaged"), position(output, "Staged")];
    let index = position(&before, "index-00").unwrap();
    frame(vec![Event::PointerMoved(pointer)]);
    frame(vec![Event::MouseWheel {
        unit: eframe::egui::MouseWheelUnit::Point,
        delta: Vec2::new(0.0, -250.0),
        modifiers: Modifiers::NONE,
        phase: eframe::egui::TouchPhase::Move,
        source: eframe::egui::MouseWheelSource::Wheel,
    }]);
    for _ in 0..8 {
        frame(vec![]);
    }
    let after = frame(vec![]);
    assert!(position(&after, "worktree-00").is_none());
    assert_eq!(position(&after, "index-00"), Some(index));
    assert_eq!(headers(&before), headers(&after));
}
