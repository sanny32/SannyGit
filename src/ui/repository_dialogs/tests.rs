use super::*;

#[cfg(test)]
mod removal_tests {
    use super::*;

    #[test]
    fn removal_dialog_fits_both_window_sizes_and_escape_cancels() {
        for theme in [
            crate::theme::ThemeChoice::Light,
            crate::theme::ThemeChoice::Dark,
        ] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = egui::Context::default();
                crate::theme::install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                app.repository_list.repositories = crate::mock_data::repositories();
                let path = app.repository_list.repositories[0].path.clone();
                app.request_remove_repository(path);
                for _ in 0..4 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| remove_repository_dialog(ui.ctx(), &mut app),
                    );
                    output.textures_delta.clear();
                }
                let rect = ctx
                    .memory(|m| m.area_rect(egui::Id::unique("repository.remove")))
                    .unwrap();
                assert!(egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect));
                assert!(rect.height() < 320.0);
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        events: vec![egui::Event::Key {
                            key: egui::Key::Escape,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: egui::Modifiers::NONE,
                        }],
                        ..Default::default()
                    },
                    |ui| remove_repository_dialog(ui.ctx(), &mut app),
                );
                output.textures_delta.clear();
                assert!(app.manager.dialog.is_none());
                assert!(app.manager.repository_to_remove.is_none());
                assert_eq!(app.repository_list.repositories.len(), 4);
            }
        }
    }
}

#[cfg(test)]
mod settings_tests {
    use super::*;
    use crate::theme::{install_fonts, ThemeChoice};

    #[test]
    fn settings_dialog_stays_compact_and_stable_when_switching_tabs() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = egui::Context::default();
                install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                let mut expected_rect = None;
                // Include the initial loading state and the return to the User tab.
                for tab in [0usize, 0, 1, 2, 3, 4, 0] {
                    ctx.data_mut(|data| {
                        data.insert_temp(egui::Id::unique("repository.settings.tab"), tab);
                    });
                    for frame in 0..4 {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    size,
                                )),
                                ..Default::default()
                            },
                            |ui| settings_dialog(ui.ctx(), &mut app),
                        );
                        output.textures_delta.clear();
                        let rect = ctx
                            .memory(|m| m.area_rect(egui::Id::unique("repository.settings")))
                            .unwrap();
                        if let Some(expected) = expected_rect {
                            assert_eq!(rect, expected, "Tab {tab}: {theme:?} {size:?}");
                        } else if frame == 3 {
                            assert!(rect.height() < 390.0, "{rect:?}");
                            assert!(rect.width() <= 664.0, "{rect:?}");
                            assert!(egui::Rect::from_min_size(egui::Pos2::ZERO, size)
                                .contains_rect(rect));
                            expected_rect = Some(rect);
                        }
                    }
                    app.manager.settings = Some(crate::repository::Settings::default());
                }
            }
        }
    }

    #[test]
    fn settings_labels_fit_one_line_in_both_themes_and_window_sizes() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                for (tab, labels) in [
                    (0usize, ["Full Name:", "Git Email:"]),
                    (3, ["GPG Program:", "Signing Key:"]),
                ] {
                    let ctx = egui::Context::default();
                    install_fonts(&ctx);
                    egui_extras::install_image_loaders(&ctx);
                    theme.apply(&ctx);
                    ctx.data_mut(|data| {
                        data.insert_temp(egui::Id::unique("repository.settings.tab"), tab);
                    });
                    let mut app = SannyGitApp::with_theme(theme);
                    app.manager.settings = Some(crate::repository::Settings::default());
                    for frame in 0..4 {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    size,
                                )),
                                ..Default::default()
                            },
                            |ui| settings_dialog(ui.ctx(), &mut app),
                        );
                        output.textures_delta.clear();
                        if frame == 3 {
                            for label in labels {
                                let text = output
                                    .shapes
                                    .iter()
                                    .find_map(|shape| match &shape.shape {
                                        egui::Shape::Text(text)
                                            if text.galley.job.text == label =>
                                        {
                                            Some(text)
                                        }
                                        _ => None,
                                    })
                                    .unwrap_or_else(|| panic!("Missing {label}"));
                                assert_eq!(
                                    text.galley.rows.len(),
                                    1,
                                    "Wrapped {label}: {theme:?} {size:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod search_tests {
    use super::*;
    use crate::theme::{install_fonts, ThemeChoice};

    #[test]
    fn add_worktree_stays_compact_with_long_fields_and_errors_in_both_themes() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = egui::Context::default();
                install_fonts(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                app.manager.dialog = Some(Dialog::AddWorktree);
                app.manager.worktree_branches = vec!["main".into()];
                let mut expected_size = None;
                for long in [false, true, false] {
                    app.manager.worktree_branch = if long {
                        "feature/".repeat(50)
                    } else {
                        "main".into()
                    };
                    app.manager.destination = if long {
                        "C:/work/".repeat(100)
                    } else {
                        "C:/work/project-main".into()
                    };
                    app.workspace.error = long.then(|| "Creation failed ".repeat(100));
                    for _ in 0..4 {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    size,
                                )),
                                ..Default::default()
                            },
                            |ui| add_worktree_dialog(ui.ctx(), &mut app),
                        );
                        output.textures_delta.clear();
                    }
                    let rect = ctx
                        .memory(|memory| {
                            memory.area_rect(egui::Id::unique("repository.add_worktree"))
                        })
                        .unwrap();
                    assert!(egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect));
                    assert!(rect.height() < 260.0, "{rect:?}");
                    if let Some(expected) = expected_size {
                        assert_eq!(rect.size(), expected);
                    } else {
                        expected_size = Some(rect.size());
                    }
                }
            }
        }
    }

    #[test]
    fn search_dialog_fits_both_themes_and_keeps_results_geometry_stable() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = egui::Context::default();
                install_fonts(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                app.manager.dialog = Some(Dialog::Search);
                let mut empty_size = None;
                for count in [0, 100, 0] {
                    app.manager.found = (0..count)
                        .map(|i| {
                            (
                                format!("repository-{i}"),
                                format!(
                                    "C:/repositories/{}/repository-{i}",
                                    "long-path/".repeat(20)
                                ),
                                true,
                            )
                        })
                        .collect();
                    app.manager.search_summary = if count == 0 {
                        String::new()
                    } else {
                        "Search complete ".repeat(100)
                    };
                    for _ in 0..4 {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    size,
                                )),
                                ..Default::default()
                            },
                            |ui| search_dialog(ui.ctx(), &mut app),
                        );
                        output.textures_delta.clear();
                    }
                    let rect = ctx
                        .memory(|memory| memory.area_rect(egui::Id::unique("repository.search")))
                        .unwrap();
                    assert!(
                        egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect),
                        "{rect:?}"
                    );
                    if let Some(expected) = empty_size {
                        assert_eq!(rect.size(), expected);
                    } else {
                        empty_size = Some(rect.size());
                    }
                }
            }
        }
    }

    #[test]
    fn submodules_dialog_fits_in_both_themes_and_handles_reset_confirmation_and_escape() {
        use crate::submodules::{Submodule, SubmoduleStatus};

        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = egui::Context::default();
                install_fonts(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                app.manager.dialog = Some(Dialog::Submodules);
                app.manager.submodules_loaded = true;
                app.manager.submodules = vec![
                    Submodule {
                        path: "libs/core".into(),
                        commit: "1234567890abcdef1234567890abcdef12345678".into(),
                        describe: Some("v1.0.0".into()),
                        url: Some("https://example.com/core.git".into()),
                        branch: Some("main".into()),
                        status: SubmoduleStatus::Clean,
                    },
                    Submodule {
                        path: "libs/extra".into(),
                        commit: "abcdef1234567890abcdef1234567890abcdef12".into(),
                        describe: None,
                        url: Some("https://example.com/extra.git".into()),
                        branch: None,
                        status: SubmoduleStatus::Uninitialized,
                    },
                ];
                app.manager.selected_submodule = Some("libs/core".into());
                app.manager.confirm_reset_submodule = false;

                for _ in 0..4 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| submodules_dialog(ui.ctx(), &mut app),
                    );
                    output.textures_delta.clear();
                }
                app.manager.confirm_reset_submodule = true;
                for _ in 0..4 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| submodules_dialog(ui.ctx(), &mut app),
                    );
                    output.textures_delta.clear();
                }

                let rect = ctx
                    .memory(|memory| memory.area_rect(egui::Id::unique("repository.submodules")))
                    .unwrap();
                assert!(
                    egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect),
                    "{theme:?} {size:?}: {rect:?}"
                );
                assert!(rect.width() <= 600.0, "{rect:?}");

                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        events: vec![egui::Event::Key {
                            key: egui::Key::Escape,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: egui::Modifiers::NONE,
                        }],
                        ..Default::default()
                    },
                    |ui| submodules_dialog(ui.ctx(), &mut app),
                );
                output.textures_delta.clear();
                assert!(app.manager.dialog.is_none());
            }
        }
    }
}

#[cfg(test)]
mod submodule_form_tests {
    use super::submodule_forms;
    use super::*;
    use crate::{
        menu::MenuAction,
        theme::{install_fonts, InterfaceStyle, ThemeChoice},
        ui::controls::icons,
    };

    fn shape_rects(shape: &egui::Shape, rects: &mut Vec<egui::Rect>) {
        match shape {
            egui::Shape::Rect(rect) => rects.push(rect.rect),
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    shape_rects(shape, rects);
                }
            }
            _ => {}
        }
    }

    fn text_pos(shapes: &[egui::epaint::ClippedShape], label: &str) -> egui::Pos2 {
        shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == label => {
                    let rect = text.galley.rect.translate(text.pos.to_vec2());
                    assert!(
                        shape.clip_rect.contains_rect(rect),
                        "Clipped {label}: {rect:?}"
                    );
                    assert_eq!(text.galley.rows.len(), 1, "Wrapped {label}");
                    Some(text.pos)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("Missing {label}"))
    }

    fn assert_steps_panel_reaches_dialog_bottom(
        shapes: &[egui::epaint::ClippedShape],
        anchor: &str,
    ) {
        let mut rects = Vec::new();
        for shape in shapes {
            shape_rects(&shape.shape, &mut rects);
        }
        let steps = text_pos(shapes, anchor);
        let panel = rects
            .iter()
            .copied()
            .filter(|rect| rect.contains(steps) && rect.width() < 200.0 && rect.height() > 100.0)
            .min_by(|left, right| left.width().total_cmp(&right.width()))
            .expect("steps panel");
        let header = rects
            .iter()
            .copied()
            .filter(|rect| rect.width() > 600.0 && rect.bottom() <= panel.top() + 1.0)
            .max_by(|left, right| left.bottom().total_cmp(&right.bottom()))
            .expect("full-width header above steps panel");
        assert!(
            (panel.top() - header.bottom()).abs() < 1.0,
            "steps panel should start directly below header: header {header:?}, panel {panel:?}"
        );
        let page_bottom = rects
            .iter()
            .filter(|rect| {
                rect.left() >= panel.right() - 1.0
                    && rect.top() >= panel.top() - 1.0
                    && rect.width() > 350.0
            })
            .map(|rect| rect.bottom())
            .fold(panel.top(), f32::max);
        assert!(
            (panel.bottom() - page_bottom).abs() < 1.0,
            "steps panel should reach dialog bottom: panel {panel:?}, page bottom {page_bottom}"
        );
    }

    #[test]
    fn forms_fit_both_themes_and_keep_size_between_add_steps() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                for action in [
                    MenuAction::SubmoduleInitialize,
                    MenuAction::SubmoduleSynchronize,
                    MenuAction::SubmoduleAdd,
                    MenuAction::SubmoduleDeactivate,
                ] {
                    let ctx = egui::Context::default();
                    install_fonts(&ctx);
                    egui_extras::install_image_loaders(&ctx);
                    theme.apply_style(&ctx, InterfaceStyle::Modern);
                    let mut app = SannyGitApp::with_theme(theme);
                    app.manager.dialog = Some(Dialog::Submodules);
                    app.manager.submodule_form.action = Some(action);
                    let mut previous = None;
                    for step in 0..2 {
                        app.manager.submodule_form.step = step;
                        let mut output = egui::FullOutput::default();
                        for _ in 0..4 {
                            output = ctx.run_ui(
                                egui::RawInput {
                                    screen_rect: Some(egui::Rect::from_min_size(
                                        egui::Pos2::ZERO,
                                        size,
                                    )),
                                    ..Default::default()
                                },
                                |ui| submodule_forms::show(ui.ctx(), &mut app),
                            );
                            output.textures_delta.clear();
                        }
                        let rect = ctx
                            .memory(|m| m.area_rect(egui::Id::unique("submodule.form")))
                            .unwrap();
                        assert!(
                            egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect)
                        );
                        if let Some(expected) = previous {
                            assert_eq!(rect.size(), expected);
                        }
                        previous = Some(rect.size());
                        if action == MenuAction::SubmoduleAdd {
                            let expected_steps = if step == 0 {
                                ["› Repository", "Path"]
                            } else {
                                ["Repository", "› Path"]
                            };
                            assert_steps_panel_reaches_dialog_bottom(
                                &output.shapes,
                                expected_steps[0],
                            );
                            let mut previous_pos: Option<egui::Pos2> = None;
                            for label in expected_steps {
                                let pos = text_pos(&output.shapes, label);
                                if let Some(earlier) = previous_pos {
                                    assert!(
                                        (pos.x - earlier.x).abs() < 1.0 && pos.y > earlier.y + 8.0,
                                        "step labels should stack: {label} at {pos:?}, prev {earlier:?}"
                                    );
                                }
                                previous_pos = Some(pos);
                            }
                            if step == 0 {
                                let label =
                                    text_pos(&output.shapes, "Repository URL or local path:");
                                let mut rects = Vec::new();
                                for shape in &output.shapes {
                                    shape_rects(&shape.shape, &mut rects);
                                }
                                let field = rects
                                    .iter()
                                    .copied()
                                    .filter(|rect| {
                                        rect.top() >= label.y
                                            && rect.top() < label.y + 40.0
                                            && (rect.height() - crate::theme::CONTROL_HEIGHT).abs()
                                                < 0.6
                                            && rect.width() > 300.0
                                    })
                                    .max_by(|a, b| a.width().total_cmp(&b.width()))
                                    .expect("repository source field");
                                assert!(
                                    (field.left() - label.x).abs() < 1.0,
                                    "field should align under label: label {label:?} field {field:?}"
                                );
                                assert!(
                                    field.right() + icons::BUTTON_SIZE <= rect.right(),
                                    "folder button should fit beside source field: field {field:?} dialog {rect:?}"
                                );
                            } else {
                                text_pos(&output.shapes, "Local Path:");
                                text_pos(&output.shapes, "URL for .gitmodules:");
                            }
                        }
                    }
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            events: vec![egui::Event::Key {
                                key: egui::Key::Escape,
                                physical_key: None,
                                pressed: true,
                                repeat: false,
                                modifiers: egui::Modifiers::NONE,
                            }],
                            ..Default::default()
                        },
                        |ui| submodule_forms::show(ui.ctx(), &mut app),
                    );
                    output.textures_delta.clear();
                    assert!(app.manager.dialog.is_none());
                }
            }
        }
    }

    #[test]
    fn add_wizard_russian_strings_exist_and_fit_label_columns() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        ThemeChoice::Light.apply_style(&ctx, InterfaceStyle::Modern);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let font = egui::TextStyle::Body.resolve(ui.style());
            for (key, max_width) in [
                ("Repository", 114.0),
                ("Path", 114.0),
                ("Repository URL or local path:", 474.0),
                ("Local Path:", 132.0),
                ("URL for .gitmodules:", 132.0),
                ("Specify the repository to clone as submodule.", 410.0),
                ("Specify the local path for the new submodule.", 410.0),
            ] {
                let ru = crate::i18n::translate_for_test("ru", key);
                assert_ne!(ru, key, "Missing Russian translation for {key}");
                let width = ui.fonts_mut(|fonts| {
                    fonts
                        .layout_no_wrap(ru.clone(), font.clone(), egui::Color32::BLACK)
                        .size()
                        .x
                });
                assert!(
                    width <= max_width,
                    "Russian label {ru:?} ({width:.1}px) exceeds {max_width}px"
                );
            }
        });
        output.textures_delta.clear();
    }
}
