use super::super::{change_rows, ChangeRow};

#[test]
fn unchanged_file_context_menu_opens_case_change_for_that_file() {
    use crate::{app::SannyGitApp, models::Repository, theme::ThemeChoice};
    use eframe::egui::{self, Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect};

    crate::i18n::activate_english();
    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories.push(Repository {
        name: "test".into(),
        path: "unused-test-root".into(),
    });
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.settings.preferences.changes_group_directories = false;
    app.settings.preferences.show_unchanged_files = true;
    app.workspace
        .index_files
        .insert("File.txt".into(), Default::default());
    let mut frame = |events| {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(720.0, 480.0))),
                events,
                ..Default::default()
            },
            |ui| super::super::show(ui, &mut app),
        );
        output.textures_delta.clear();
        output
    };
    let position = |output: &egui::FullOutput, label| {
        output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == label => {
                    Some(text.pos + text.galley.size() / 2.0)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("Missing {label}"))
    };
    frame(vec![]);
    let path = position(&frame(vec![]), "File.txt");
    frame(vec![Event::PointerMoved(path)]);
    let click = |pos, button, pressed| Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(vec![click(path, PointerButton::Secondary, true)]);
    frame(vec![click(path, PointerButton::Secondary, false)]);
    let menu = position(&frame(vec![]), "Fix Case-Change…");
    frame(vec![Event::PointerMoved(menu)]);
    frame(vec![click(menu, PointerButton::Primary, true)]);
    frame(vec![click(menu, PointerButton::Primary, false)]);
    assert_eq!(app.dialogs.case_change.unwrap().paths, ["File.txt"]);
    assert!(app.workspace.changes.is_empty());
}

#[test]
fn optional_index_files_respect_scope_and_do_not_duplicate_changed_paths() {
    use crate::{git::index_files::IndexFlags, preferences::ChangesScope};

    let mut app = crate::app::SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    app.workspace.changes = crate::git::parse_status(b"M  indexed\0").unwrap();
    app.settings.preferences.changes_group_directories = false;
    app.workspace.index_files.extend([
        ("clean".into(), IndexFlags::default()),
        ("indexed".into(), IndexFlags::default()),
        (
            "dir/assumed".into(),
            IndexFlags {
                assume_unchanged: true,
                skip_worktree: false,
            },
        ),
        (
            "both".into(),
            IndexFlags {
                assume_unchanged: true,
                skip_worktree: true,
            },
        ),
    ]);
    let extras = |app: &crate::app::SannyGitApp| {
        change_rows(app, &[0], &[])
            .into_iter()
            .filter_map(|row| match row {
                ChangeRow::Tracked(path, _) => Some(path),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert!(extras(&app).is_empty());
    app.settings.preferences.show_unchanged_files = true;
    assert_eq!(extras(&app), ["clean"]);
    app.settings.preferences.show_assume_unchanged_files = true;
    app.settings.preferences.show_skip_worktree_files = true;
    assert_eq!(extras(&app), ["both", "clean", "dir/assumed"]);
    app.settings.preferences.show_subdirectory_files = false;
    assert_eq!(extras(&app), ["both", "clean"]);
    app.workspace.file_filter = "BO".into();
    assert_eq!(extras(&app), ["both"]);
    app.settings.preferences.changes_scope = ChangesScope::Staged;
    assert!(extras(&app).is_empty());

    app.settings.preferences.changes_scope = ChangesScope::All;
    app.workspace.file_filter.clear();
    let ctx = eframe::egui::Context::default();
    crate::theme::install_fonts(&ctx);
    let mut output = ctx.run_ui(eframe::egui::RawInput::default(), |ui| {
        super::super::show(ui, &mut app)
    });
    output.textures_delta.clear();
    for label in ["clean", "both", "AU", "SW"] {
        assert!(
            output.shapes.iter().any(|shape| matches!(
                &shape.shape,
                eframe::egui::Shape::Text(text) if text.galley.text() == label
            )),
            "{label}"
        );
    }
}
