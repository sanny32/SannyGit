use super::*;

#[test]
fn favorites_section_renders_above_groups_with_renamed_bookmarks_and_hides_when_empty() {
    use crate::theme::{InterfaceStyle, ThemeChoice};
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for style in [InterfaceStyle::Classic, InterfaceStyle::Modern] {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            theme.apply_style(&ctx, style);
            let mut app = SannyGitApp::with_theme(theme);
            app.settings.interface_style = style;
            app.repository_list.repositories = vec![
                crate::models::Repository {
                    name: "alpha".into(),
                    path: "/repos/alpha".into(),
                },
                crate::models::Repository {
                    name: "beta".into(),
                    path: "/repos/beta".into(),
                },
                crate::models::Repository {
                    name: "gamma".into(),
                    path: "/repos/gamma".into(),
                },
            ];
            app.repository_list.selected_repository = 0;
            app.manager
                .preferences
                .groups
                .push(crate::repository::RepositoryGroup {
                    name: "Work".into(),
                    paths: vec!["/repos/alpha".into()],
                });
            app.manager
                .preferences
                .names
                .insert("/repos/alpha".into(), "Alpha Core".into());

            let mut time = 0.0_f64;
            let mut render = |app: &mut SannyGitApp, events: Vec<Event>, dt: f64| {
                time += dt;
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            Pos2::ZERO,
                            Vec2::new(1100.0, 700.0),
                        )),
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

            // Empty favorites: no Favorites header is rendered.
            let mut labels = Vec::new();
            for _ in 0..3 {
                labels = render(&mut app, vec![], 0.1);
            }
            assert!(
                !labels.iter().any(|(text, _)| text == "Favorites"),
                "empty Favorites section should be hidden ({theme:?}, {style:?})"
            );
            assert_eq!(
                labels
                    .iter()
                    .filter(|(text, _)| text == "Alpha Core")
                    .count(),
                1
            );

            // Mark alpha and beta as favorites: they appear once inside Favorites above Work without duplication.
            app.toggle_favorite("/repos/beta");
            app.toggle_favorite("/repos/alpha");
            for _ in 0..3 {
                labels = render(&mut app, vec![], 0.1);
            }
            let fav_pos = labels
                .iter()
                .find(|(text, _)| text == "Favorites")
                .expect("Favorites section header should appear")
                .1;
            let work_pos = labels
                .iter()
                .find(|(text, _)| text == "Work")
                .expect("Work group header should remain visible")
                .1;
            let gamma_pos = labels
                .iter()
                .find(|(text, _)| text == "gamma")
                .expect("non-favorite repo should remain visible")
                .1;
            assert!(
                fav_pos.y < work_pos.y && work_pos.y < gamma_pos.y,
                "Favorites ({fav_pos:?}) < Work ({work_pos:?}) < gamma ({gamma_pos:?})"
            );
            let alpha_ys: Vec<f32> = labels
                .iter()
                .filter(|(text, _)| text == "Alpha Core")
                .map(|(_, pos)| pos.y)
                .collect();
            let beta_ys: Vec<f32> = labels
                .iter()
                .filter(|(text, _)| text == "beta")
                .map(|(_, pos)| pos.y)
                .collect();
            assert_eq!(
                alpha_ys.len(),
                1,
                "favorites must not be duplicated: {alpha_ys:?}"
            );
            assert_eq!(
                beta_ys.len(),
                1,
                "favorites must not be duplicated: {beta_ys:?}"
            );
            // Inside Favorites, beta was starred first so it sits above Alpha Core.
            assert!(beta_ys[0] < alpha_ys[0] && alpha_ys[0] < work_pos.y);

            // Collapsing Favorites hides the favorite rows while keeping non-favorites visible.
            let click_pos = fav_pos + Vec2::new(10.0, 6.0);
            render(&mut app, vec![Event::PointerMoved(click_pos)], 0.05);
            render(
                &mut app,
                vec![Event::PointerButton {
                    pos: click_pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                }],
                0.05,
            );
            render(
                &mut app,
                vec![Event::PointerButton {
                    pos: click_pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                }],
                0.05,
            );
            for _ in 0..3 {
                labels = render(&mut app, vec![], 1.0);
            }
            assert_eq!(
                labels
                    .iter()
                    .filter(|(text, _)| text == "Alpha Core")
                    .count(),
                0
            );
            assert_eq!(labels.iter().filter(|(text, _)| text == "beta").count(), 0);
            assert_eq!(labels.iter().filter(|(text, _)| text == "gamma").count(), 1);

            // Unmarking Alpha Core returns it immediately to its Work group below Work header.
            app.toggle_favorite("/repos/alpha");
            for _ in 0..3 {
                labels = render(&mut app, vec![], 0.1);
            }
            let work_y = labels.iter().find(|(text, _)| text == "Work").unwrap().1.y;
            let alpha_y = labels
                .iter()
                .find(|(text, _)| text == "Alpha Core")
                .expect("unfavorited repo should reappear in its Work group")
                .1
                .y;
            let gamma_y = labels.iter().find(|(text, _)| text == "gamma").unwrap().1.y;
            assert!(
                work_y < alpha_y && alpha_y < gamma_y,
                "Alpha Core ({alpha_y}) should sit inside Work ({work_y}) above gamma ({gamma_y})"
            );
        }
    }
}
#[test]
fn favorites_reorder_updates_only_favorites_list_and_ignores_cross_section_drops() {
    let mut favorites = vec!["/a".to_owned(), "/b".to_owned(), "/c".to_owned()];
    assert!(reorder_favorite_repositories(
        &mut favorites,
        "/c",
        "/a",
        true
    ));
    assert_eq!(favorites, ["/c", "/a", "/b"]);
    assert!(reorder_favorite_repositories(
        &mut favorites,
        "/c",
        "/b",
        false
    ));
    assert_eq!(favorites, ["/a", "/b", "/c"]);
    assert!(!reorder_favorite_repositories(
        &mut favorites,
        "/a",
        "/b",
        true
    ));
    assert!(!reorder_favorite_repositories(
        &mut favorites,
        "/missing",
        "/b",
        true
    ));
    assert_eq!(favorites, ["/a", "/b", "/c"]);

    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    crate::theme::ThemeChoice::Light.apply(&ctx);
    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    app.repository_list.repositories = vec![
        crate::models::Repository {
            name: "first".into(),
            path: "/first".into(),
        },
        crate::models::Repository {
            name: "second".into(),
            path: "/second".into(),
        },
    ];
    app.repository_list.selected_repository = 0;
    app.toggle_favorite("/first");
    app.toggle_favorite("/second");

    // Dragging /second onto /first inside Favorites reorders favorites without changing app.repository_list.repositories.
    let render = |app: &mut SannyGitApp, events: Vec<Event>| {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 700.0))),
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
                eframe::egui::Shape::Text(text) => Some((text.galley.job.text.clone(), text.pos)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    let mut labels = Vec::new();
    for _ in 0..3 {
        labels = render(&mut app, vec![]);
    }
    let fav_first = labels.iter().find(|(text, _)| text == "first").unwrap().1;
    let fav_second = labels.iter().find(|(text, _)| text == "second").unwrap().1;
    let start = Pos2::new(80.0, fav_second.y + 6.0);
    let end = Pos2::new(80.0, fav_first.y + 2.0);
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
    );
    render(&mut app, vec![Event::PointerMoved(end)]);
    render(&mut app, vec![Event::PointerMoved(end)]);
    render(
        &mut app,
        vec![Event::PointerButton {
            pos: end,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }],
    );
    render(&mut app, vec![]);

    assert_eq!(app.manager.preferences.favorites, ["/second", "/first"]);
    assert_eq!(
        app.repository_list
            .repositories
            .iter()
            .map(|r| r.path.as_str())
            .collect::<Vec<_>>(),
        ["/first", "/second"]
    );
    assert_eq!(app.repository_list.selected_repository, 0);
}
