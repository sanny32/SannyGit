use super::*;

#[test]
fn global_ai_connection_mode_persists_and_applies_to_repositories() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.settings.repository_llm_configs.insert(
        "/project".into(),
        crate::llm::Config {
            endpoint: "http://localhost:11434/v1/chat/completions".into(),
            model: "local-model".into(),
            chatgpt_subscription: false,
            ..Default::default()
        },
    );
    app.open_settings();
    app.settings.settings_window.llm.config.chatgpt_subscription = true;
    app.settings
        .settings_window
        .llm
        .config
        .subscription_provider = crate::llm::SubscriptionProvider::Copilot;
    use crate::llm::chatgpt::PROVIDER_ID;
    app.settings
        .settings_window
        .llm
        .config
        .subscription_models
        .insert(
            PROVIDER_ID.into(),
            crate::llm::SubscriptionModelSettings {
                model: "gpt-test".into(),
                reasoning_effort: "low".into(),
            },
        );
    app.apply_settings().unwrap();
    assert!(app.settings.llm_config.chatgpt_subscription);
    assert_eq!(
        app.settings.llm_config.subscription_provider,
        crate::llm::SubscriptionProvider::Copilot
    );
    assert_eq!(
        app.settings.llm_config.subscription_models[&PROVIDER_ID.to_owned()].model,
        "gpt-test"
    );

    let restored: crate::llm::Config =
        serde_json::from_str(&serde_json::to_string(&app.settings.llm_config).unwrap()).unwrap();
    assert!(restored.chatgpt_subscription);
    assert_eq!(
        restored.subscription_provider,
        crate::llm::SubscriptionProvider::Copilot
    );
    assert_eq!(
        restored.subscription_models[&PROVIDER_ID.to_owned()].model,
        "gpt-test"
    );

    let generation = app.effective_generation_config("/project");
    assert!(generation.chatgpt_subscription);
    assert_eq!(
        generation.subscription_provider,
        crate::llm::SubscriptionProvider::Copilot
    );
    assert_eq!(
        generation.subscription_models[&PROVIDER_ID.to_owned()].model,
        "gpt-test"
    );
    assert_eq!(generation.model, "local-model");
}
#[test]
fn global_ai_provider_applies_without_ok_and_cancel_restores_it() {
    use crate::llm::SubscriptionProvider;
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.settings.llm_config.chatgpt_subscription = true;
    app.settings.llm_config.subscription_provider = SubscriptionProvider::ChatGpt;
    app.open_settings();
    app.settings
        .settings_window
        .llm
        .config
        .subscription_provider = SubscriptionProvider::Copilot;
    app.sync_global_ai_connection_from_draft();
    assert_eq!(
        app.settings.llm_config.subscription_provider,
        SubscriptionProvider::Copilot
    );
    assert_eq!(
        app.effective_generation_config("/any")
            .subscription_provider,
        SubscriptionProvider::Copilot
    );

    app.discard_unsaved_global_ai_connection();
    assert_eq!(
        app.settings.llm_config.subscription_provider,
        SubscriptionProvider::ChatGpt
    );

    let restored: crate::llm::Config =
        serde_json::from_str(&serde_json::to_string(&app.settings.llm_config).unwrap()).unwrap();
    assert_eq!(
        restored.subscription_provider,
        SubscriptionProvider::ChatGpt
    );
}
#[test]
fn global_preferences_leave_repository_overrides_unchanged() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.settings.llm_config.store_api_key = false;
    let custom = crate::llm::Config {
        instructions: "Project instructions".into(),
        store_api_key: false,
        ..Default::default()
    };
    app.settings
        .repository_llm_configs
        .insert("/project".into(), custom.clone());
    app.open_settings();
    assert!(app.settings.settings_window.llm_repository.is_none());
    app.settings.settings_window.llm.config.instructions = "New global instructions".into();
    // Even a modified repository draft cannot be applied from global preferences.
    app.settings.settings_window.llm_repositories.clear();
    app.apply_settings().unwrap();
    assert_eq!(
        app.settings.llm_config.instructions,
        "New global instructions"
    );
    assert_eq!(app.effective_llm_config("/project"), &custom);
}
#[test]
fn model_accepts_dropdown_selection_and_custom_text() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [Vec2::new(680.0, 380.0), Vec2::new(740.0, 420.0)] {
            let context = egui::Context::default();
            crate::theme::install_fonts(&context);
            egui_extras::install_image_loaders(&context);
            theme.apply(&context);
            let mut app = SannyGitApp::with_theme(theme);
            app.settings.settings_window.page = SettingsPage::Llm;
            app.settings.settings_window.llm.config.model = "custom-model".into();
            app.settings.settings_window.llm.config.api_key = "keep-key".into();
            let models = app
                .settings
                .llm_models
                .entry(&app.settings.settings_window.llm.config, None);
            models.options = vec![crate::llm::DEFAULT_MODEL.into()];
            models.attempted = true;
            let render = |app: &mut SannyGitApp, events| {
                context.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                        events,
                        ..Default::default()
                    },
                    |ui| window_contents(ui, app),
                )
            };
            let click = |app: &mut SannyGitApp, target| {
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
            let text_center = |shapes: &[ClippedShape], label: &str| {
                shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.job.text == label => {
                            Some(text.pos + text.galley.size() / 2.0)
                        }
                        _ => None,
                    })
                    .unwrap()
            };
            let mut output = render(&mut app, vec![]);
            output.textures_delta.clear();
            let mut output = render(&mut app, vec![]);
            let model_center = text_center(&output.shapes, "custom-model");
            let field = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect)
                        if rect.fill == app.palette().editor
                            && rect.rect.contains(model_center) =>
                    {
                        Some(rect.rect)
                    }
                    _ => None,
                })
                .unwrap();
            output.textures_delta.clear();
            click(&mut app, pos2(field.right() - 10.0, field.center().y));
            let mut output = render(&mut app, vec![]);
            let option = text_center(&output.shapes, crate::llm::DEFAULT_MODEL);
            output.textures_delta.clear();
            click(&mut app, option);
            assert_eq!(
                app.settings.settings_window.llm.config.model,
                crate::llm::DEFAULT_MODEL
            );
            let mut output = render(&mut app, vec![]);
            let editor = text_center(&output.shapes, crate::llm::DEFAULT_MODEL);
            output.textures_delta.clear();
            click(&mut app, editor);
            let mut output = render(&mut app, vec![Event::Text("-custom".into())]);
            output.textures_delta.clear();
            assert!(app
                .settings
                .settings_window
                .llm
                .config
                .model
                .contains("-custom"));
            assert_eq!(app.settings.settings_window.llm.config.api_key, "keep-key");
        }
    }
}
#[test]
fn endpoint_accepts_typed_text_and_clears_the_previous_providers_key() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let context = egui::Context::default();
        crate::theme::install_fonts(&context);
        theme.apply(&context);
        let mut app = SannyGitApp::with_theme(theme);
        app.settings.settings_window.page = SettingsPage::Llm;
        app.settings.settings_window.llm.config.api_key = "previous-key".into();
        let render = |app: &mut SannyGitApp, events| {
            context.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(740.0, 420.0))),
                    events,
                    ..Default::default()
                },
                |ui| window_contents(ui, app),
            )
        };
        let mut output = render(&mut app, vec![]);
        let target = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == crate::llm::DEFAULT_ENDPOINT => {
                    Some(text.pos + text.galley.size() / 2.0)
                }
                _ => None,
            })
            .unwrap();
        output.textures_delta.clear();
        for pressed in [true, false] {
            let mut output = render(
                &mut app,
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
        let mut output = render(&mut app, vec![Event::Text("custom".into())]);
        output.textures_delta.clear();
        assert!(app
            .settings
            .settings_window
            .llm
            .config
            .endpoint
            .contains("custom"));
        assert!(app.settings.settings_window.llm.config.api_key.is_empty());
    }
}
#[test]
fn clicking_tree_labels_and_row_backgrounds_selects_the_page() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let context = egui::Context::default();
        crate::theme::install_fonts(&context);
        egui_extras::install_image_loaders(&context);
        theme.apply(&context);
        let mut app = SannyGitApp::with_theme(theme);
        let render = |app: &mut SannyGitApp, events| {
            context.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(740.0, 420.0))),
                    events,
                    ..Default::default()
                },
                |ui| window_contents(ui, app),
            )
        };
        for background in [false, true] {
            for (page, label) in [
                (SettingsPage::General, "User Interface"),
                (SettingsPage::Appearance, "Appearance"),
                (SettingsPage::Git, "Git"),
                (SettingsPage::Proxy, "Proxy"),
                (SettingsPage::Remote, "Remote"),
                (SettingsPage::ExternalTools, "External Tools"),
                (SettingsPage::DateTime, "Date & Time"),
                (SettingsPage::Logging, "Logging"),
                (SettingsPage::KeyboardShortcuts, "Keyboard Shortcuts"),
                (SettingsPage::Llm, "AI"),
                (SettingsPage::Timeouts, "Timeouts"),
                (SettingsPage::CommitMessages, "Commit messages"),
                (SettingsPage::CommitContext, "Context"),
                (SettingsPage::AiUsage, "Token usage"),
            ] {
                let mut output = render(&mut app, Vec::new());
                let rect = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.job.text == label => {
                            Some(text.galley.rect.translate(text.pos.to_vec2()))
                        }
                        _ => None,
                    })
                    .expect("Tree label is missing");
                let mut position = rect.center();
                if background {
                    position.x = 190.0;
                }
                output.textures_delta.clear();
                for pressed in [true, false] {
                    let mut output = render(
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
                    output.textures_delta.clear();
                }
                assert_eq!(
                    app.settings.settings_window.page, page,
                    "Click on {label}, background={background}, theme={theme:?}"
                );
            }
        }
    }
}
#[test]
fn settings_navigation_indents_children_and_aligns_chevronless_rows() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let context = egui::Context::default();
        crate::theme::install_fonts(&context);
        egui_extras::install_image_loaders(&context);
        theme.apply(&context);
        let mut app = SannyGitApp::with_theme(theme);
        let render = |app: &mut SannyGitApp| {
            context.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(740.0, 420.0))),
                    ..Default::default()
                },
                |ui| window_contents(ui, app),
            )
        };
        let mut output = render(&mut app);
        output.textures_delta.clear();
        output = render(&mut app);
        output.textures_delta.clear();
        let left = |label: &str| {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == label => {
                        Some(text.galley.rect.translate(text.pos.to_vec2()).left())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {label}"))
        };
        let section = left("User Interface");
        let leaf = left("Keyboard Shortcuts");
        let child = left("Appearance");
        for label in ["User Interface", "Keyboard Shortcuts", "Git", "AI"] {
            let text = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == label => {
                        assert!(
                            !text.galley.elided,
                            "{theme:?}: category label {label} is clipped"
                        );
                        Some(text.galley.rect.translate(text.pos.to_vec2()))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {label}"));
            assert!(
                output.shapes.iter().any(|shape| match &shape.shape {
                    egui::Shape::Rect(rect) if rect.brush.is_some() => {
                        let icon = rect.rect;
                        (icon.width() - NAV_ICON_SIZE).abs() < 0.5
                            && (icon.height() - NAV_ICON_SIZE).abs() < 0.5
                            && (text.left() - icon.right() - NAV_ICON_GAP).abs() < 0.5
                            && (icon.center().y - text.center().y).abs() < 3.0
                    }
                    _ => false,
                }),
                "{theme:?}: missing aligned category icon for {label}"
            );
        }
        assert!(
            (leaf - section).abs() <= 0.5,
            "{theme:?}: chevronless row starts at {leaf}, expandable title at {section}"
        );
        assert!(
            child - section >= 7.0 && child - section <= 9.0,
            "{theme:?}: child starts at {child}, section title at {section}"
        );
    }
}
#[test]
fn interface_style_dropdown_updates_the_draft_in_both_themes() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let context = egui::Context::default();
        crate::theme::install_fonts(&context);
        theme.apply(&context);
        let mut app = SannyGitApp::with_theme(theme);
        app.open_settings();
        app.settings.settings_window.page = SettingsPage::Appearance;
        let render = |app: &mut SannyGitApp, events| {
            let mut output = context.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(680.0, 380.0))),
                    events,
                    ..Default::default()
                },
                |ui| window_contents(ui, app),
            );
            output.textures_delta.clear();
            output
        };
        let click = |app: &mut SannyGitApp, position| {
            for pressed in [true, false] {
                render(
                    app,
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
        };
        let text_center = |shapes: &[ClippedShape], label: &str| {
            shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == label => {
                        Some(text.pos + text.galley.size() / 2.0)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Missing {label}"))
        };
        let select_style = |app: &mut SannyGitApp, label: &str| {
            let output = render(app, vec![]);
            click(
                app,
                text_center(
                    &output.shapes,
                    app.settings.settings_window.interface_style.label(),
                ),
            );
            let output = render(app, vec![]);
            click(app, text_center(&output.shapes, label));
        };

        select_style(&mut app, "Classic");
        assert_eq!(
            app.settings.settings_window.interface_style,
            InterfaceStyle::Classic
        );
        select_style(&mut app, "Modern");
        assert_eq!(
            app.settings.settings_window.interface_style,
            InterfaceStyle::Modern
        );
        select_style(&mut app, "Classic");
        assert_eq!(
            app.settings.settings_window.interface_style,
            InterfaceStyle::Classic
        );
        assert_eq!(app.settings.interface_style, InterfaceStyle::Modern);

        let initial_family = app.settings.preferences.ui_font_family;
        let output = render(&mut app, vec![]);
        click(
            &mut app,
            text_center(&output.shapes, initial_family.label()),
        );
        let output = render(&mut app, vec![]);
        click(&mut app, text_center(&output.shapes, "Source Sans 3"));
        assert_eq!(
            app.settings.settings_window.preferences.ui_font_family,
            crate::theme::typography::UiFontFamily::SourceSans3
        );
        assert_eq!(app.settings.preferences.ui_font_family, initial_family);
        let output = render(&mut app, vec![]);
        click(&mut app, text_center(&output.shapes, "Auto"));
        let output = render(&mut app, vec![]);
        click(&mut app, text_center(&output.shapes, "14"));
        assert_eq!(
            app.settings.settings_window.preferences.ui_font_size,
            Some(14)
        );
        assert_eq!(app.settings.preferences.ui_font_size, None);
    }
}
#[test]
fn preferences_changes_apply_on_ok_and_cancel_discards_them() {
    for button in ["Cancel", "OK"] {
        let context = egui::Context::default();
        crate::theme::install_fonts(&context);
        egui_extras::install_image_loaders(&context);
        ThemeChoice::Light.apply(&context);
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.settings.interface_style = InterfaceStyle::Classic;
        app.settings.theme = ThemeChoice::Light;
        app.settings.preferences.ui_font_family = crate::theme::typography::UiFontFamily::Default;
        app.settings.preferences.ui_font_size = Some(16);
        app.open_settings();
        app.settings.settings_window.preferences.ui_font_family =
            crate::theme::typography::UiFontFamily::Inter;
        app.settings.settings_window.preferences.ui_font_size = Some(18);
        app.settings.settings_window.interface_style = InterfaceStyle::Modern;
        app.settings.settings_window.theme = ThemeChoice::Dark;
        app.settings.settings_window.preferences.git_executable = "/custom Git/git".into();
        app.settings.settings_window.preferences.show_welcome = false;
        app.settings
            .settings_window
            .preferences
            .show_repository_path = false;
        app.settings.settings_window.preferences.file_double_click =
            crate::preferences::FileDoubleClick::ToggleStage;
        app.settings.settings_window.preferences.date_format =
            crate::preferences::DateFormat::DayMonthYear;
        app.settings.settings_window.preferences.log_level = Level::Off;
        let render = |app: &mut SannyGitApp, events| {
            context.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(680.0, 380.0))),
                    events,
                    ..Default::default()
                },
                |ui| window_contents(ui, app),
            )
        };
        let mut output = render(&mut app, vec![]);
        assert!(visible_text(&output.shapes, "Modern"));
        assert!(visible_text(&output.shapes, "Show repository path"));
        let target = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == button => {
                    Some(text.pos + text.galley.size() / 2.0)
                }
                _ => None,
            })
            .unwrap();
        output.textures_delta.clear();
        for pressed in [true, false] {
            let mut output = render(
                &mut app,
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
        assert!(!app.settings.settings_window.open);
        let (style, theme) = if button == "OK" {
            (InterfaceStyle::Modern, ThemeChoice::Dark)
        } else {
            (InterfaceStyle::Classic, ThemeChoice::Light)
        };
        assert_eq!(app.settings.interface_style, style);
        assert_eq!(app.settings.theme, theme);
        let accepted = button == "OK";
        assert_eq!(
            app.settings.preferences.ui_font_size,
            Some(if accepted { 18 } else { 16 })
        );
        assert_eq!(
            app.settings.preferences.ui_font_family,
            if accepted {
                crate::theme::typography::UiFontFamily::Inter
            } else {
                crate::theme::typography::UiFontFamily::Default
            }
        );
        assert_eq!(
            app.settings.preferences.git_executable,
            if button == "OK" {
                "/custom Git/git"
            } else {
                ""
            }
        );
        assert_eq!(app.settings.preferences.show_welcome, button != "OK");
        assert_eq!(
            app.settings.preferences.show_repository_path,
            button != "OK"
        );
        let log_level = if button == "OK" {
            Level::Off
        } else {
            Level::Info
        };
        assert_eq!(app.settings.preferences.log_level, log_level);
        assert_eq!(
            app.settings.preferences.file_double_click,
            if button == "OK" {
                crate::preferences::FileDoubleClick::ToggleStage
            } else {
                crate::preferences::FileDoubleClick::ShowDiff
            }
        );
        assert_eq!(
            app.settings.preferences.date_format,
            if button == "OK" {
                crate::preferences::DateFormat::DayMonthYear
            } else {
                crate::preferences::DateFormat::Iso
            }
        );
        app.open_settings();
        assert_eq!(app.settings.settings_window.interface_style, style);
        assert_eq!(app.settings.settings_window.theme, theme);
        assert_eq!(
            app.settings.settings_window.preferences.ui_font_size,
            Some(if accepted { 18 } else { 16 })
        );
        assert_eq!(
            app.settings
                .settings_window
                .preferences
                .show_repository_path,
            button != "OK"
        );
        assert_eq!(
            app.settings.settings_window.preferences.log_level,
            log_level
        );
    }
}
#[test]
fn show_repository_path_checkbox_toggles_draft_in_both_themes() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let context = egui::Context::default();
        crate::theme::install_fonts(&context);
        theme.apply(&context);
        let mut app = SannyGitApp::with_theme(theme);
        app.open_settings();
        app.settings.settings_window.page = SettingsPage::Appearance;
        assert!(
            app.settings
                .settings_window
                .preferences
                .show_repository_path
        );
        let render = |app: &mut SannyGitApp, events| {
            let mut output = context.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(680.0, 380.0))),
                    events,
                    ..Default::default()
                },
                |ui| window_contents(ui, app),
            );
            output.textures_delta.clear();
            output
        };
        let output = render(&mut app, vec![]);
        let target = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == "Show repository path" => {
                    Some(text.pos + text.galley.size() / 2.0)
                }
                _ => None,
            })
            .expect("Show repository path checkbox");
        for pressed in [true, false] {
            render(
                &mut app,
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
        }
        assert!(
            !app.settings
                .settings_window
                .preferences
                .show_repository_path,
            "Clicking checkbox should toggle draft in {theme:?}"
        );
        assert!(
            app.settings.preferences.show_repository_path,
            "Live preference must wait for OK in {theme:?}"
        );
    }
}
