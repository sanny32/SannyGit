use super::*;
use crate::{
    preferences::ChangesScope,
    submodules::changes::{Entry, Key},
};
use eframe::egui::{Event, Modifiers, PointerButton, Shape};

#[test]
fn submodule_context_menu_selects_the_child_without_selecting_parent_files() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = Context::default();
        install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        app.workspace.changes = crate::mock_data::changes();
        let mut change = crate::mock_data::changes().remove(0);
        change.staged = true;
        change.unstaged = true;
        let display_path = format!("vendor/library/{}", change.path);
        app.workspace.submodule_changes.entries.push(Entry {
            key: Key {
                module: "vendor/library".into(),
                path: change.path.clone(),
            },
            change,
            display_path: display_path.clone(),
        });
        let render = |app: &mut SannyGitApp, events| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(720.0, 650.0))),
                    events,
                    ..Default::default()
                },
                |ui| show(ui, app),
            );
            output.textures_delta.clear();
            output
        };
        let row_positions = |output: &eframe::egui::FullOutput| {
            output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    Shape::Text(text) if text.galley.text() == display_path => {
                        let center = text.pos + text.galley.size() * 0.5;
                        shape.clip_rect.contains(center).then_some(center)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert!(row_positions(&render(&mut app, vec![])).is_empty());
        app.settings.preferences.show_submodule_files = true;
        app.settings.preferences.separate_working_tree_and_index = true;
        app.select_change(0, false, false, &[0]);
        render(&mut app, vec![]);
        let output = render(&mut app, vec![]);
        let positions = row_positions(&output);
        assert_eq!(positions.len(), 2);
        let fill = app.palette().modified_background;
        for position in &positions {
            assert!(output.shapes.iter().any(|shape| matches!(
                &shape.shape,
                Shape::Rect(badge) if badge.fill == fill
                    && badge.rect.x_range().min > position.x
                    && badge.rect.y_range().contains(position.y)
                    && shape.clip_rect.contains(badge.rect.center())
            )));
        }
        let pos = positions[1];
        render(&mut app, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            render(
                &mut app,
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Secondary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
        let menu = render(&mut app, vec![]);
        for label in [
            "Show Changes",
            "Stage",
            "Unstage",
            "Discard…",
            "Copy Relative Path",
        ] {
            assert!(
                menu.shapes.iter().any(|shape| matches!(
                    &shape.shape, Shape::Text(text) if text.galley.text() == label
                )),
                "Missing context menu item {label}"
            );
        }
        let (key, scope) = app.workspace.submodule_changes.selected.as_ref().unwrap();
        assert_eq!(key.module, "vendor/library");
        assert_eq!(*scope, ChangesScope::Staged);
        assert!(app.selected_change_indices().is_empty());
        assert_eq!(app.workspace.selection.active, usize::MAX);
        app.settings.preferences.show_submodule_files = false;
        assert!(row_positions(&render(&mut app, vec![])).is_empty());
        assert!(app.workspace.submodule_changes.selected.is_none());
    }
}
