use super::*;

#[test]
fn context_menu_targets_the_clicked_repository_without_activating_it() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        for active in [false, true] {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx);
            theme.apply(&ctx);
            let repository = crate::models::Repository {
                name: "Repository".into(),
                path: "/clicked/repository".into(),
            };
            let mut highlighted = None;
            let mut requested = None;
            let mut move_to = None;
            let mut render = |events| {
                let mut action = None;
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            Pos2::ZERO,
                            Vec2::new(1100.0, 700.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        ui.set_width(260.0);
                        action = repository_row(
                            ui,
                            0,
                            &repository,
                            None,
                            Icon::Repository,
                            if active { 0 } else { usize::MAX },
                            false,
                            false,
                            None,
                            &mut highlighted,
                            theme.palette(),
                            &[],
                            &crate::repository::BookmarkPreferences::default(),
                            &mut requested,
                            &mut move_to,
                            24.0,
                            &[MenuAction::NewWindow, MenuAction::Push],
                            false,
                            false,
                            None,
                        );
                    },
                );
                output.textures_delta.clear();
                let labels = output
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        eframe::egui::Shape::Text(text) => {
                            Some((text.galley.job.text.clone(), text.pos + Vec2::splat(3.0)))
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                (action, labels)
            };
            for _ in 0..3 {
                render(vec![]);
            }
            let pointer = Pos2::new(70.0, 12.0);
            for pressed in [true, false] {
                render(vec![
                    Event::PointerMoved(pointer),
                    Event::PointerButton {
                        pos: pointer,
                        button: PointerButton::Secondary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ]);
            }
            let (_, mut labels) = render(vec![]);
            for _ in 0..3 {
                labels = render(vec![]).1;
            }
            for expected in [
                "Open Repository",
                "Close Repository",
                "Commit…",
                "Pull…",
                "Push",
                "Synchronize…",
                "Refresh",
                "Copy Path",
                "Settings…",
            ] {
                assert!(
                    labels.iter().any(|(label, _)| label == expected),
                    "Missing {expected}"
                );
            }
            let label = "Push";
            let pointer = labels.iter().find(|(text, _)| text == label).unwrap().1;
            render(vec![Event::PointerMoved(pointer)]);
            render(vec![Event::PointerButton {
                pos: pointer,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            }]);
            let (action, _) = render(vec![Event::PointerButton {
                pos: pointer,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }]);
            assert!(if active {
                matches!(action, Some(RepositoryAction::Menu(MenuAction::Push)))
            } else {
                action.is_none()
            });
            assert_eq!(highlighted.as_deref(), Some(repository.path.as_str()));
            assert!(requested.is_none());
        }
    }
}
#[test]
fn context_menu_open_in_terminal_targets_clicked_repository_in_both_themes() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        for (active, idle) in [(false, true), (true, true), (true, false)] {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx);
            theme.apply(&ctx);
            let repository = crate::models::Repository {
                name: "Repository".into(),
                path: "/clicked/repository".into(),
            };
            let enabled = if idle {
                vec![MenuAction::NewWindow]
            } else {
                Vec::new()
            };
            let mut highlighted = None;
            let mut requested = None;
            let mut move_to = None;
            let mut render = |events| {
                let mut action = None;
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            Pos2::ZERO,
                            Vec2::new(1100.0, 700.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        ui.set_width(260.0);
                        action = repository_row(
                            ui,
                            0,
                            &repository,
                            None,
                            Icon::Repository,
                            if active { 0 } else { usize::MAX },
                            false,
                            false,
                            None,
                            &mut highlighted,
                            theme.palette(),
                            &[],
                            &crate::repository::BookmarkPreferences::default(),
                            &mut requested,
                            &mut move_to,
                            24.0,
                            &enabled,
                            false,
                            false,
                            None,
                        );
                    },
                );
                output.textures_delta.clear();
                let labels = output
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        eframe::egui::Shape::Text(text) => {
                            Some((text.galley.job.text.clone(), text.pos + Vec2::splat(3.0)))
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                (action, labels)
            };
            for _ in 0..3 {
                render(vec![]);
            }
            let pointer = Pos2::new(70.0, 12.0);
            for pressed in [true, false] {
                render(vec![
                    Event::PointerMoved(pointer),
                    Event::PointerButton {
                        pos: pointer,
                        button: PointerButton::Secondary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ]);
            }
            let mut labels = render(vec![]).1;
            for _ in 0..3 {
                labels = render(vec![]).1;
            }
            let open_pos = labels
                .iter()
                .find(|(text, _)| text == "Open")
                .expect("Open submenu should be visible")
                .1;
            for _ in 0..3 {
                labels = render(vec![Event::PointerMoved(open_pos)]).1;
            }
            let terminal_pos = labels
                .iter()
                .find(|(text, _)| text == "Open in Terminal")
                .expect("Open in Terminal item should be visible in Open submenu")
                .1;
            render(vec![Event::PointerMoved(terminal_pos)]);
            render(vec![Event::PointerButton {
                pos: terminal_pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            }]);
            let (action, _) = render(vec![Event::PointerButton {
                pos: terminal_pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }]);
            assert!(
                if idle {
                    matches!(action, Some(RepositoryAction::OpenInTerminal))
                } else {
                    action.is_none()
                },
                "theme={theme:?} active={active} idle={idle}"
            );
            assert!(requested.is_none());
        }
    }
}
