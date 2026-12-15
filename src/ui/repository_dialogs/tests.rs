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
                for tab in [0usize, 0, 1, 2, 3, 0] {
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
    fn fetch_tab_fits_without_clipping_and_signing_fields_share_a_right_edge() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            let ctx = egui::Context::default();
            install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.manager.settings = Some(crate::repository::Settings::default());
            for (tab, label) in [(1usize, "Initialize new submodules"), (3, "Signing Key:")] {
                ctx.data_mut(|data| {
                    data.insert_temp(egui::Id::unique("repository.settings.tab"), tab);
                });
                let mut output = egui::FullOutput::default();
                for _ in 0..4 {
                    output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(1100.0, 700.0),
                            )),
                            ..Default::default()
                        },
                        |ui| settings_dialog(ui.ctx(), &mut app),
                    );
                    output.textures_delta.clear();
                }
                let text = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.job.text == label => Some((
                            shape.clip_rect,
                            text.galley.rect.translate(text.pos.to_vec2()),
                        )),
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("Missing {label}"));
                assert!(
                    text.0.contains_rect(text.1.shrink(0.5)),
                    "{label} is clipped: {theme:?} text {:?} clip {:?}",
                    text.1,
                    text.0
                );
                if tab != 3 {
                    continue;
                }
                let fields: Vec<_> = output
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        egui::Shape::Rect(rect)
                            if (rect.rect.height() - crate::theme::CONTROL_HEIGHT).abs() < 0.6
                                && rect.rect.width() > 200.0 =>
                        {
                            Some(rect.rect)
                        }
                        _ => None,
                    })
                    .collect();
                assert_eq!(fields.len(), 2, "{theme:?} {fields:?}");
                assert!(
                    (fields[0].right() - fields[1].right()).abs() < 1.0,
                    "{theme:?} {fields:?}"
                );
                let folder = output
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        egui::Shape::Rect(rect)
                            if (rect.rect.width() - crate::ui::controls::icons::BUTTON_SIZE)
                                .abs()
                                < 0.6
                                && (rect.rect.height()
                                    - crate::ui::controls::icons::BUTTON_SIZE)
                                    .abs()
                                    < 0.6 =>
                        {
                            Some(rect.rect)
                        }
                        _ => None,
                    })
                    .next()
                    .unwrap_or_else(|| panic!("Missing GPG folder button"));
                assert!(
                    folder.left() > fields[0].right() + 4.0,
                    "Folder button overlaps the program field: {folder:?} {:?}",
                    fields[0]
                );
                assert!(
                    (folder.left() - fields[0].right() - 12.0).abs() < 2.0,
                    "Folder button is not in its own column: {folder:?} {:?}",
                    fields[0]
                );
            }
        }
    }

    #[test]
    fn settings_labels_fit_one_line_in_both_themes_and_window_sizes() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                for (tab, labels) in [
                    (0usize, &["Name:", "Email:", "Text File Encoding:"][..]),
                    (3, &["GPG Program:", "Signing Key:"][..]),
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
                                            if text.galley.job.text == *label =>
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

    fn shape_text_rect(
        shapes: &[egui::epaint::ClippedShape],
        label: &str,
    ) -> Option<(egui::Rect, usize)> {
        shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.job.text == label => {
                let rect = text.galley.rect.translate(text.pos.to_vec2());
                assert!(
                    shape.clip_rect.contains_rect(rect),
                    "Clipped {label}: rect={rect:?} clip={:?}",
                    shape.clip_rect
                );
                Some((rect, text.galley.rows.len()))
            }
            _ => None,
        })
    }

    #[test]
    fn submodules_dialog_fits_in_both_themes_and_handles_reset_confirmation_and_escape() {
        use crate::submodules::{Submodule, SubmoduleStatus};

        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = egui::Context::default();
                install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                app.repository_list.repositories = crate::mock_data::repositories();
                app.repository_list.selected_repository = 0;
                app.manager.dialog = Some(Dialog::Submodules);

                let populated = vec![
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
                        url: None,
                        branch: None,
                        status: SubmoduleStatus::Uninitialized,
                    },
                ];
                let many: Vec<Submodule> = (0..18)
                    .map(|index| Submodule {
                        path: format!("libs/mod-{index:02}"),
                        commit: format!("{index:040x}"),
                        describe: Some(format!("v1.{index}.0")),
                        url: Some(format!("https://example.com/mod-{index:02}.git")),
                        branch: Some("main".into()),
                        status: SubmoduleStatus::Modified,
                    })
                    .collect();

                let mut expected_rect = None;
                for (loaded, entries, expected_message) in [
                    (false, Vec::new(), Some("Loading submodulesвЂ¦")),
                    (
                        true,
                        Vec::new(),
                        Some("No submodules registered in this repository."),
                    ),
                    (true, populated, None),
                    (true, many, None),
                ] {
                    app.manager.submodules_loaded = loaded;
                    app.manager.submodules = entries;
                    app.manager.selected_submodule = app
                        .manager
                        .submodules
                        .first()
                        .map(|entry| entry.path.clone());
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
                            |ui| submodules_dialog(ui.ctx(), &mut app),
                        );
                        output.textures_delta.clear();
                    }
                    let rect = ctx
                        .memory(|memory| {
                            memory.area_rect(egui::Id::unique("repository.submodules"))
                        })
                        .unwrap();
                    assert!(
                        egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect),
                        "{theme:?} {size:?}: {rect:?}"
                    );
                    assert!(rect.width() <= 700.0, "{rect:?}");
                    if let Some(expected) = expected_rect {
                        assert_eq!(
                            rect.size(),
                            expected,
                            "Dialog resized between states: {theme:?} {size:?}"
                        );
                    } else {
                        expected_rect = Some(rect.size());
                    }

                    // All 5 table headers sit on one row inside the dialog.
                    let mut header_y: Option<f32> = None;
                    let mut header_rects = Vec::with_capacity(5);
                    let mut prev_header_x = f32::NEG_INFINITY;
                    for title in ["Path", "Status", "Branch / State", "Commit", "URL"] {
                        let (label_rect, rows) = shape_text_rect(&output.shapes, title)
                            .unwrap_or_else(|| panic!("Missing column header {title}"));
                        assert_eq!(rows, 1, "Header wrapped: {title}");
                        assert!(rect.contains_rect(label_rect));
                        if let Some(y) = header_y {
                            assert!(
                                (label_rect.center().y - y).abs() <= 1.0,
                                "Header {title} misaligned vertically"
                            );
                        } else {
                            header_y = Some(label_rect.center().y);
                        }
                        assert!(
                            label_rect.left() > prev_header_x,
                            "Header {title} overlapped previous header"
                        );
                        prev_header_x = label_rect.right();
                        header_rects.push(label_rect);
                    }
                    let y = header_y.unwrap();
                    let mut divider_xs: Vec<f32> = output
                        .shapes
                        .iter()
                        .filter_map(|shape| match &shape.shape {
                            egui::Shape::LineSegment { points, stroke }
                                if stroke.width > 0.0
                                    && stroke.color.a() > 0
                                    && (points[0].x - points[1].x).abs() < 0.1
                                    && (points[1].y - points[0].y).abs() >= 12.0
                                    && points[0].y <= y
                                    && points[1].y >= y
                                    && shape.clip_rect.contains(points[0])
                                    && shape.clip_rect.contains(points[1]) =>
                            {
                                Some(points[0].x)
                            }
                            _ => None,
                        })
                        .collect();
                    divider_xs.sort_by(f32::total_cmp);
                    assert_eq!(
                        divider_xs.len(),
                        4,
                        "Expected 4 unclipped header column dividers, got {divider_xs:?}"
                    );
                    for (index, &x) in divider_xs.iter().enumerate() {
                        assert!(
                            x > header_rects[index].right() && x < header_rects[index + 1].left(),
                            "Divider {index} at x={x} not between columns {:?} and {:?}",
                            header_rects[index],
                            header_rects[index + 1]
                        );
                    }
                    let branch_state_width = divider_xs[2] - divider_xs[1];
                    assert!(
                        branch_state_width >= 150.0,
                        "Branch / State column too narrow: {branch_state_width}px (dividers={divider_xs:?})"
                    );

                    // Empty/loading states stay inside the table body below the header.
                    if let Some(message) = expected_message {
                        let (msg_rect, _) = shape_text_rect(&output.shapes, message)
                            .unwrap_or_else(|| panic!("Missing state message {message}"));
                        assert!(
                            msg_rect.top() > header_y.unwrap(),
                            "{message} must appear below the table header"
                        );
                        assert!(rect.contains_rect(msg_rect));
                    } else if app.manager.submodules.len() == 2 {
                        for cell in [
                            "libs/core",
                            "Clean",
                            "main В· v1.0.0",
                            "1234567",
                            "https://example.com/core.git",
                        ] {
                            assert!(
                                shape_text_rect(&output.shapes, cell).is_some(),
                                "Missing table cell {cell}"
                            );
                        }
                    }

                    // All operation controls stay on a single horizontal row without wrapping.
                    let mut action_y: Option<f32> = None;
                    let mut prev_action_x = f32::NEG_INFINITY;
                    for button in ["Open", "AddвЂ¦", "InitializeвЂ¦", "SynchronizeвЂ¦", "More"]
                    {
                        let (btn_rect, rows) = shape_text_rect(&output.shapes, button)
                            .unwrap_or_else(|| panic!("Missing action button {button}"));
                        assert_eq!(rows, 1, "Action button wrapped: {button}");
                        assert!(rect.contains_rect(btn_rect));
                        if let Some(y) = action_y {
                            assert!(
                                (btn_rect.center().y - y).abs() <= 1.0,
                                "Button {button} wrapped onto a second row: y={} vs {y}",
                                btn_rect.center().y
                            );
                        } else {
                            action_y = Some(btn_rect.center().y);
                        }
                        assert!(
                            btn_rect.left() > prev_action_x,
                            "Button {button} overlapped previous button"
                        );
                        prev_action_x = btn_rect.right();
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
                    |ui| submodules_dialog(ui.ctx(), &mut app),
                );
                output.textures_delta.clear();
                assert!(app.manager.dialog.is_none());
            }
        }
    }

    #[test]
    fn submodules_dialog_row_selection_more_menu_and_russian_row_fit() {
        use crate::{
            menu::MenuAction,
            submodules::{Submodule, SubmoduleStatus},
            ui::controls::popup_menu,
        };

        let ctx = egui::Context::default();
        install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        ThemeChoice::Light.apply(&ctx);
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.repository_list.repositories = crate::mock_data::repositories();
        app.repository_list.selected_repository = 0;
        app.manager.dialog = Some(Dialog::Submodules);
        app.manager.submodules_loaded = true;
        app.manager.submodules = vec![
            Submodule {
                path: "libs/core".into(),
                commit: "1234567890abcdef".into(),
                describe: Some("heads/main".into()),
                url: Some("https://example.com/core.git".into()),
                branch: Some("main".into()),
                status: SubmoduleStatus::Clean,
            },
            Submodule {
                path: "libs/extra".into(),
                commit: "abcdef1234567890".into(),
                describe: Some("Dirty".into()),
                url: None,
                branch: None,
                status: SubmoduleStatus::Modified,
            },
        ];

        assert_eq!(
            super::submodules::format_branch_state(&app.manager.submodules[0]).as_deref(),
            Some("main")
        );
        assert_eq!(
            super::submodules::format_branch_state(&app.manager.submodules[1]).as_deref(),
            Some("Dirty")
        );

        let more_items = |app: &SannyGitApp| {
            super::submodules::more_menu(app)
                .into_iter()
                .filter_map(|entry| match entry {
                    popup_menu::Entry::Item {
                        action, enabled, ..
                    } => Some((action, enabled)),
                    popup_menu::Entry::Separator | popup_menu::Entry::Submenu { .. } => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            more_items(&app),
            vec![
                (MenuAction::SubmoduleReset, false),
                (MenuAction::SubmoduleDeactivate, false),
                (MenuAction::SubmoduleDeinit, false),
                (MenuAction::SubmoduleUnregister, false),
            ]
        );

        let size = egui::vec2(1100.0, 700.0);
        let mut output = egui::FullOutput::default();
        for _ in 0..4 {
            output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                },
                |ui| submodules_dialog(ui.ctx(), &mut app),
            );
            output.textures_delta.clear();
        }
        let (extra_rect, _) =
            shape_text_rect(&output.shapes, "libs/extra").expect("second submodule row");
        let click_pos = extra_rect.center();
        for pressed in [true, false] {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    events: vec![
                        egui::Event::PointerMoved(click_pos),
                        egui::Event::PointerButton {
                            pos: click_pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    ..Default::default()
                },
                |ui| submodules_dialog(ui.ctx(), &mut app),
            );
            output.textures_delta.clear();
        }
        assert_eq!(
            app.manager.selected_submodule.as_deref(),
            Some("libs/extra")
        );
        assert_eq!(
            more_items(&app),
            vec![
                (MenuAction::SubmoduleReset, true),
                (MenuAction::SubmoduleDeactivate, true),
                (MenuAction::SubmoduleDeinit, true),
                (MenuAction::SubmoduleUnregister, true),
            ]
        );

        // Russian labels for all 5 row buttons and new headers exist and fit on one row.
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let font = egui::TextStyle::Button.resolve(ui.style());
            let mut row_width = 0.0;
            for (index, key) in ["Open", "AddвЂ¦", "InitializeвЂ¦", "SynchronizeвЂ¦", "More"]
                .iter()
                .enumerate()
            {
                let ru = crate::i18n::translate_for_test("ru", key);
                assert_ne!(ru, *key, "Missing Russian translation for {key}");
                let text_width = ui.fonts_mut(|fonts| {
                    fonts
                        .layout_no_wrap(ru, font.clone(), egui::Color32::BLACK)
                        .size()
                        .x
                });
                let extra = if *key == "More" { 16.0 } else { 0.0 };
                row_width += text_width + 20.0 + extra;
                if index > 0 {
                    row_width += 6.0;
                }
            }
            assert!(
                row_width <= 652.0,
                "Russian submodule action row ({row_width:.1}px) overflows dialog inner width"
            );
            for key in [
                "Branch / State",
                "Status: %{status}",
                "Branch / State: %{state}",
                "Commit: %{commit}",
            ] {
                let ru = crate::i18n::translate_for_test("ru", key);
                assert_ne!(ru, key, "Missing Russian translation for {key}");
            }
        });
        output.textures_delta.clear();
    }
}

mod submodule_form_tests;
