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

                for frame in 0..4 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| submodules_dialog(ui.ctx(), &mut app),
                    );
                    output.textures_delta.clear();
                    if frame == 3 {
                        for label in ["URL:", "Path:", "Branch:"] {
                            let text = output
                                .shapes
                                .iter()
                                .find_map(|shape| match &shape.shape {
                                    egui::Shape::Text(text) if text.galley.job.text == label => {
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
