use super::*;

#[test]
fn repository_instructions_are_editable_with_global_model_settings() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        app.repository_list.repositories = vec![crate::models::Repository {
            name: "Project".into(),
            path: "/project".into(),
        }];
        app.repository_list.selected_repository = 0;
        app.settings.llm_config.instructions = "Global generation text".into();
        app.open_repository_llm_settings();
        let original = app.settings.llm_config.clone();
        let reads = crate::llm::CREDENTIAL_READS.with(|reads| reads.get());
        let render = |app: &mut SannyGitApp, events| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(790.0, 456.0))),
                    events,
                    ..Default::default()
                },
                |ui| repository_window_contents(ui, app),
            );
            output.textures_delta.clear();
            output
        };
        render(&mut app, vec![]);
        let click = |app: &mut SannyGitApp, label: &str| {
            let mut output = render(app, vec![]);
            let target = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == label => {
                        Some(text.pos + text.galley.size() / 2.0)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Missing {label}"));
            output.textures_delta.clear();
            for pressed in [true, false] {
                let mut output = render(
                    app,
                    vec![
                        Event::PointerMoved(target),
                        Event::PointerButton {
                            pos: target,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
                output.textures_delta.clear();
            }
        };
        click(&mut app, "Commit messages");
        let mut output = render(&mut app, vec![]);
        let position = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == "Global generation text" => {
                    Some(text.pos + text.galley.size() / 2.0)
                }
                _ => None,
            })
            .expect("Instructions editor is missing");
        output.textures_delta.clear();
        for pressed in [true, false] {
            render(
                &mut app,
                vec![
                    Event::PointerMoved(position),
                    Event::PointerButton {
                        pos: position,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
        render(&mut app, vec![Event::Text("custom".into())]);
        app.apply_settings().unwrap();
        assert!(app.settings.repository_llm_configs.is_empty());
        assert!(app
            .effective_generation_config("/project")
            .instructions
            .contains("custom"));
        assert_eq!(app.settings.llm_config, original);
        assert_eq!(
            crate::llm::CREDENTIAL_READS.with(|reads| reads.get()),
            reads
        );
        app.settings.llm_config.model = "updated-global-model".into();
        assert_eq!(
            app.effective_generation_config("/project").model,
            "updated-global-model"
        );
        assert!(app
            .effective_generation_config("/project")
            .instructions
            .contains("custom"));
        app.open_repository_llm_settings();
        app.settings.settings_window.llm_instructions.clear();
        app.apply_settings().unwrap();
        assert_eq!(
            app.effective_generation_config("/project").instructions,
            "Global generation text"
        );
    }
}
#[test]
fn repository_prompt_tab_restores_global_instructions_without_touching_model_settings() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let context = egui::Context::default();
        crate::theme::install_fonts(&context);
        theme.apply(&context);
        let mut app = SannyGitApp::with_theme(theme);
        app.repository_list.repositories = vec![crate::models::Repository {
            name: "Project".into(),
            path: "/project".into(),
        }];
        app.repository_list.selected_repository = 0;
        app.settings.llm_config.store_api_key = false;
        app.settings.llm_config.instructions = "Global instructions".into();
        // A repository config saved without a separate instructions override
        // still surfaces its custom prompt on the Prompt tab.
        app.settings.repository_llm_configs.insert(
            "/project".into(),
            crate::llm::Config {
                model: "project-model".into(),
                store_api_key: false,
                instructions: "Custom instructions".into(),
                ..Default::default()
            },
        );
        app.open_repository_llm_settings();
        assert!(
            app.settings
                .settings_window
                .llm_instructions
                .contains_key("/project"),
            "Custom repository instructions must mark a prompt override"
        );
        let render = |app: &mut SannyGitApp, events| {
            let mut output = context.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(790.0, 456.0))),
                    events,
                    ..Default::default()
                },
                |ui| repository_window_contents(ui, app),
            );
            output.textures_delta.clear();
            output
        };
        render(&mut app, vec![]);
        let click = |app: &mut SannyGitApp, label: &str| {
            let mut output = render(app, vec![]);
            let target = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == label => {
                        Some(text.pos + text.galley.size() / 2.0)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Missing {label}"));
            output.textures_delta.clear();
            for pressed in [true, false] {
                let mut output = render(
                    app,
                    vec![
                        Event::PointerMoved(target),
                        Event::PointerButton {
                            pos: target,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
                output.textures_delta.clear();
            }
        };
        click(&mut app, "Commit messages");
        let mut output = render(&mut app, vec![]);
        assert!(
            visible_text(&output.shapes, "Custom instructions"),
            "Missing custom instructions ({theme:?})"
        );
        output.textures_delta.clear();
        app.settings
            .settings_window
            .llm_instructions
            .remove("/project");
        app.apply_settings().unwrap();
        assert!(app.settings.repository_llm_instructions.is_empty());
        let config = app.effective_generation_config("/project");
        assert_eq!(config.instructions, "Global instructions");
        assert_eq!(config.model, "project-model");
        assert!(app.settings.repository_llm_configs.contains_key("/project"));
    }
}
#[test]
fn settings_position_centers_on_main_window() {
    let outer = Rect::from_min_size(pos2(-800.0, 100.0), Vec2::new(1200.0, 800.0));
    let inner = Rect::from_min_size(pos2(-792.0, 132.0), Vec2::new(1184.0, 760.0));
    let position = centered_position(outer, Some(inner), Vec2::new(740.0, 420.0));
    assert_eq!(position + Vec2::new(756.0, 460.0) / 2.0, outer.center());
    assert_eq!(
        centered_position(outer, None, Vec2::new(740.0, 420.0)),
        outer.center() - Vec2::new(740.0, 420.0) / 2.0
    );
}
#[test]
fn reset_repository_settings_draft_disables_when_matching_defaults() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = vec![crate::models::Repository {
        name: "Project".into(),
        path: "/projects/example".into(),
    }];
    app.repository_list.selected_repository = 0;
    let path = app.repository_list.repositories[0].path.clone();
    app.settings.repository_llm_configs.insert(
        path.clone(),
        crate::llm::Config {
            model: "project-model".into(),
            ..Default::default()
        },
    );
    app.settings
        .repository_llm_instructions
        .insert(path.clone(), "Project instructions".into());
    app.open_repository_llm_settings();
    assert!(repository_settings_differ_from_defaults(&app, &path));
    reset_repository_settings_draft(&mut app, &path);
    assert!(
        !repository_settings_differ_from_defaults(&app, &path),
        "Reset should disable while overrides remain on disk until OK"
    );
    assert!(app.settings.repository_llm_configs.contains_key(&path));
}
#[test]
fn repository_overrides_can_be_enabled_saved_cancelled_and_reset_in_both_themes() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [Vec2::new(790.0, 456.0), Vec2::new(680.0, 380.0)] {
            let context = egui::Context::default();
            crate::theme::install_fonts(&context);
            egui_extras::install_image_loaders(&context);
            theme.apply(&context);
            let mut app = SannyGitApp::with_theme(theme);
            app.repository_list.repositories = vec![crate::models::Repository {
                name: "Project".into(),
                path: "/projects/example".into(),
            }];
            app.repository_list.selected_repository = 0;
            app.settings.llm_config.store_api_key = false;
            app.settings.llm_config.instructions = "Global instructions".into();
            let path = app.repository_list.repositories[0].path.clone();
            let render = |app: &mut SannyGitApp, events| {
                context.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                        events,
                        ..Default::default()
                    },
                    |ui| repository_window_contents(ui, app),
                )
            };
            let click = |app: &mut SannyGitApp, label: &str| {
                let mut output = render(app, vec![]);
                let target = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.job.text == label => {
                            Some(text.pos + text.galley.size() / 2.0)
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("Missing {label}"));
                output.textures_delta.clear();
                for pressed in [true, false] {
                    let mut output = render(
                        app,
                        vec![
                            Event::PointerMoved(target),
                            Event::PointerButton {
                                pos: target,
                                button: PointerButton::Primary,
                                pressed,
                                modifiers: Modifiers::NONE,
                            },
                        ],
                    );
                    output.textures_delta.clear();
                }
            };
            app.open_repository_llm_settings();
            assert_eq!(
                app.settings.settings_window.llm_repository.as_deref(),
                Some(path.as_str())
            );
            let mut output = render(&mut app, vec![]);
            output.textures_delta.clear();
            for label in [
                "AI",
                "Timeouts",
                "Commit messages",
                "Endpoint:",
                "OK",
                "Cancel",
            ] {
                assert!(
                    visible_text(&output.shapes, label),
                    "Missing {label} at {size:?} {theme:?}"
                );
            }
            click(&mut app, "Commit messages");
            output = render(&mut app, vec![]);
            for label in ["Generation instructions", "OK"] {
                assert!(
                    visible_text(&output.shapes, label),
                    "Missing {label} on commit messages page at {size:?} {theme:?}"
                );
            }
            for label in [
                "Main Window",
                "Settings for:",
                "Appearance",
                "Global (all repositories)",
            ] {
                assert!(
                    !visible_text(&output.shapes, label),
                    "Unexpected {label} in repository form"
                );
            }
            output.textures_delta.clear();
            render(&mut app, vec![]);
            let draft = app
                .settings
                .settings_window
                .llm_repositories
                .get_mut(&path)
                .unwrap();
            draft.config.model = "project-model".into();
            app.settings
                .settings_window
                .llm_instructions
                .insert(path.clone(), "Project instructions".into());
            assert_eq!(
                app.settings.settings_window.llm.config.instructions,
                "Global instructions"
            );
            // Saving the repository form must not apply unrelated preferences.
            app.settings.settings_window.theme = if theme == ThemeChoice::Light {
                ThemeChoice::Dark
            } else {
                ThemeChoice::Light
            };
            app.apply_settings().unwrap();
            assert_eq!(
                app.effective_generation_config(&path).instructions,
                "Project instructions"
            );
            assert_eq!(
                app.effective_generation_config(&path).model,
                "project-model"
            );
            assert_eq!(
                app.effective_llm_config("/another").instructions,
                "Global instructions"
            );
            assert_eq!(app.settings.theme, theme);

            app.open_repository_llm_settings();
            app.settings
                .settings_window
                .llm_repositories
                .get_mut(&path)
                .unwrap()
                .config
                .instructions = "Discard me".into();
            click(&mut app, "Cancel");
            assert_eq!(
                app.effective_generation_config(&path).instructions,
                "Project instructions"
            );

            app.open_repository_llm_settings();
            let global = app.settings.llm_config.clone();
            let draft = app
                .settings
                .settings_window
                .llm_repositories
                .get_mut(&path)
                .unwrap();
            draft.config.endpoint = global.endpoint;
            draft.config.model = global.model;
            draft.config.store_api_key = global.store_api_key;
            draft.config.response_timeout_seconds = 240;
            app.apply_settings().unwrap();
            assert_eq!(
                app.effective_generation_config(&path)
                    .response_timeout_seconds,
                240
            );
            assert_eq!(
                app.effective_generation_config("/another")
                    .response_timeout_seconds,
                60
            );

            app.open_repository_llm_settings();
            app.settings
                .settings_window
                .llm_repositories
                .get_mut(&path)
                .unwrap()
                .config
                .response_timeout_seconds = global.response_timeout_seconds;
            app.apply_settings().unwrap();
            assert!(!app.settings.repository_llm_configs.contains_key(&path));
            assert_eq!(app.effective_llm_config(&path), &app.settings.llm_config);
        }
    }
}
