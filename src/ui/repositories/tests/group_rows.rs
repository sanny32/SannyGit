use super::*;

#[test]
fn group_drag_reorders_groups_without_collapsing_and_escape_cancels() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        theme.apply(&ctx);
        let palette = theme.palette();
        let mut app = SannyGitApp::with_theme(theme);
        app.repository_list.repositories = vec![
            crate::models::Repository {
                name: "alpha".into(),
                path: "/alpha".into(),
            },
            crate::models::Repository {
                name: "beta".into(),
                path: "/beta".into(),
            },
        ];
        app.repository_list.selected_repository = 0;
        for name in ["Work", "Personal"] {
            app.manager.group_name = name.into();
            app.add_group();
        }
        app.assign_group("/alpha", Some("Work".into()));
        app.assign_group("/beta", Some("Personal".into()));

        let mut time = 0.0_f64;
        let mut render = |app: &mut SannyGitApp, events: Vec<Event>, dt: f64| {
            time += dt;
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 700.0))),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.set_width(260.0);
                    show(ui, app);
                },
            );
            output.textures_delta.clear();
            output
        };

        let text_pos = |output: &eframe::egui::FullOutput, needle: &str| {
            output.shapes.iter().find_map(|shape| match &shape.shape {
                eframe::egui::Shape::Text(text) if text.galley.job.text == needle => Some(text.pos),
                _ => None,
            })
        };

        let mut output = render(&mut app, vec![], 0.016);
        for _ in 0..2 {
            output = render(&mut app, vec![], 0.016);
        }
        let work_pos = text_pos(&output, "Work").expect("Work header rendered");
        let personal_pos = text_pos(&output, "Personal").expect("Personal header rendered");
        assert!(work_pos.y < personal_pos.y);

        // Dragging Personal above Work shows the accent drop line and reorders on release.
        let start = Pos2::new(personal_pos.x + 12.0, personal_pos.y + 6.0);
        let end = Pos2::new(work_pos.x + 12.0, work_pos.y + 1.0);
        render(
            &mut app,
            vec![
                Event::PointerMoved(start),
                Event::PointerButton {
                    pos: start,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
            0.016,
        );
        render(&mut app, vec![Event::PointerMoved(end)], 0.016);
        let drag_output = render(&mut app, vec![Event::PointerMoved(end)], 0.016);
        let has_drop_line = drag_output.shapes.iter().any(|shape| match &shape.shape {
            eframe::egui::Shape::LineSegment { stroke, .. } => {
                stroke.color == palette.accent && stroke.width == 2.0
            }
            _ => false,
        });
        assert!(
            has_drop_line,
            "expected accent drop line while dragging group in {theme:?}"
        );

        render(
            &mut app,
            vec![Event::PointerButton {
                pos: end,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }],
            0.016,
        );
        let after_drop = render(&mut app, vec![], 1.0);
        let group_names: Vec<_> = app
            .manager
            .preferences
            .groups
            .iter()
            .map(|g| g.name.as_str())
            .collect();
        assert_eq!(group_names, ["Personal", "Work"]);
        // Both groups stay open after drag-reordering.
        assert!(text_pos(&after_drop, "alpha").is_some());
        assert!(text_pos(&after_drop, "beta").is_some());
        let new_personal = text_pos(&after_drop, "Personal").unwrap();
        let new_work = text_pos(&after_drop, "Work").unwrap();
        assert!(new_personal.y < new_work.y);

        // Pressing Escape cancels a drag before release.
        let cancel_start = Pos2::new(new_work.x + 12.0, new_work.y + 6.0);
        let cancel_end = Pos2::new(new_personal.x + 12.0, new_personal.y + 1.0);
        render(
            &mut app,
            vec![
                Event::PointerMoved(cancel_start),
                Event::PointerButton {
                    pos: cancel_start,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
            0.016,
        );
        render(&mut app, vec![Event::PointerMoved(cancel_end)], 0.016);
        render(
            &mut app,
            vec![Event::Key {
                key: eframe::egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            0.016,
        );
        render(
            &mut app,
            vec![Event::PointerButton {
                pos: cancel_end,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }],
            0.016,
        );
        render(&mut app, vec![], 0.016);
        let after_cancel: Vec<_> = app
            .manager
            .preferences
            .groups
            .iter()
            .map(|g| g.name.as_str())
            .collect();
        assert_eq!(after_cancel, ["Personal", "Work"]);

        // A regular click on the group header still collapses it.
        let click_pos = Pos2::new(new_personal.x + 12.0, new_personal.y + 6.0);
        render(
            &mut app,
            vec![
                Event::PointerMoved(click_pos),
                Event::PointerButton {
                    pos: click_pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
            0.016,
        );
        render(
            &mut app,
            vec![Event::PointerButton {
                pos: click_pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }],
            0.016,
        );
        let collapsed = render(&mut app, vec![], 1.0);
        assert!(text_pos(&collapsed, "beta").is_none());
        assert!(text_pos(&collapsed, "alpha").is_some());
    }
}
#[test]
fn group_context_menu_moves_renames_and_deletes_groups_in_both_themes() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        for name in ["Work", "Personal"] {
            app.manager.group_name = name.into();
            app.add_group();
        }

        let render = |app: &mut SannyGitApp, events: Vec<Event>| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 700.0))),
                    focused: true,
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.set_width(260.0);
                    show(ui, app);
                },
            );
            output.textures_delta.clear();
            output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    eframe::egui::Shape::Text(text) => {
                        Some((text.galley.job.text.clone(), text.pos))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };

        let mut labels = Vec::new();
        for _ in 0..3 {
            labels = render(&mut app, vec![]);
        }
        let personal_pos = labels
            .iter()
            .find(|(text, _)| text == "Personal")
            .expect("Personal header rendered")
            .1;
        let header_click = Pos2::new(personal_pos.x + 12.0, personal_pos.y + 6.0);
        let right_click = |app: &mut SannyGitApp, pos: Pos2| {
            render(
                app,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Secondary,
                        pressed: true,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
            render(
                app,
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Secondary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                }],
            );
            render(app, vec![])
        };
        let click_menu_item =
            |app: &mut SannyGitApp, menu_labels: &[(String, Pos2)], name: &str| {
                let pos = menu_labels
                    .iter()
                    .find(|(text, _)| text == name)
                    .unwrap_or_else(|| panic!("menu item `{name}` not found in {menu_labels:?}"))
                    .1;
                let target = Pos2::new(pos.x + 8.0, pos.y + 6.0);
                render(
                    app,
                    vec![
                        Event::PointerMoved(target),
                        Event::PointerButton {
                            pos: target,
                            button: PointerButton::Primary,
                            pressed: true,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
                render(
                    app,
                    vec![Event::PointerButton {
                        pos: target,
                        button: PointerButton::Primary,
                        pressed: false,
                        modifiers: Modifiers::NONE,
                    }],
                );
                render(app, vec![])
            };

        // Move Personal up via its context menu.
        let menu = right_click(&mut app, header_click);
        let labels = click_menu_item(&mut app, &menu, "Move Up");
        let order: Vec<_> = app
            .manager
            .preferences
            .groups
            .iter()
            .map(|g| g.name.as_str())
            .collect();
        assert_eq!(order, ["Personal", "Work"]);
        let personal_y = labels
            .iter()
            .find(|(text, _)| text == "Personal")
            .unwrap()
            .1
            .y;
        let work_y = labels.iter().find(|(text, _)| text == "Work").unwrap().1.y;
        assert!(personal_y < work_y);

        // Move Personal back down via its context menu.
        let personal_pos = labels
            .iter()
            .find(|(text, _)| text == "Personal")
            .unwrap()
            .1;
        let menu = right_click(
            &mut app,
            Pos2::new(personal_pos.x + 12.0, personal_pos.y + 6.0),
        );
        let labels = click_menu_item(&mut app, &menu, "Move Down");
        let order: Vec<_> = app
            .manager
            .preferences
            .groups
            .iter()
            .map(|g| g.name.as_str())
            .collect();
        assert_eq!(order, ["Work", "Personal"]);

        // Open Rename dialog from group context menu.
        let work_pos = labels.iter().find(|(text, _)| text == "Work").unwrap().1;
        let menu = right_click(&mut app, Pos2::new(work_pos.x + 12.0, work_pos.y + 6.0));
        click_menu_item(&mut app, &menu, "Rename…");
        assert_eq!(
            app.manager.dialog,
            Some(crate::app::RepositoryDialog::RenameGroup)
        );
        assert_eq!(app.manager.group_rename_from.as_deref(), Some("Work"));
        app.manager.dialog = None;

        // Open Delete dialog from group context menu.
        let menu = right_click(&mut app, Pos2::new(work_pos.x + 12.0, work_pos.y + 6.0));
        click_menu_item(&mut app, &menu, "Delete…");
        assert_eq!(
            app.manager.dialog,
            Some(crate::app::RepositoryDialog::DeleteGroup)
        );
        assert_eq!(app.manager.group_rename_from.as_deref(), Some("Work"));
    }
}
