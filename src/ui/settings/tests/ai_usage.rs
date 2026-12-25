use super::*;

fn has_table_frame(
    shapes: &[egui::epaint::ClippedShape],
    fill: egui::Color32,
    border: egui::Color32,
) -> bool {
    shapes.iter().any(|shape| {
        matches!(
            &shape.shape,
            egui::Shape::Rect(rect)
                if rect.fill == fill
                    && rect.stroke.width > 0.0
                    && rect.stroke.color == border
                    && rect.rect.left() > 205.0
                    && rect.rect.width() > 300.0
                    && rect.rect.height() >= 40.0
        )
    })
}

#[test]
fn token_usage_page_renders_summary_and_model_table_widgets_in_both_themes() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [Vec2::new(680.0, 380.0), PREFERENCES_SIZE] {
            let context = egui::Context::default();
            crate::theme::install_fonts(&context);
            egui_extras::install_image_loaders(&context);
            theme.apply(&context);
            context.all_styles_mut(|style| style.animation_time = 0.0);
            let mut app = SannyGitApp::with_theme(theme);
            let palette = app.palette();
            app.repository_list.repositories = vec![
                crate::models::Repository {
                    name: "Alpha".into(),
                    path: "/work/alpha".into(),
                },
                crate::models::Repository {
                    name: "Beta".into(),
                    path: "/work/beta".into(),
                },
            ];
            let openai = crate::llm::Config {
                model: "gpt-5.4-mini".into(),
                ..Default::default()
            };
            let chatgpt = crate::llm::Config {
                chatgpt_subscription: true,
                subscription_provider: crate::llm::SubscriptionProvider::ChatGpt,
                ..Default::default()
            };
            app.record_llm_token_usage(
                crate::llm::TokenUsage {
                    input: 2_000,
                    output: 50,
                    total: 2_050,
                },
                &openai,
                Some("gpt-5.4-mini"),
                Some("/work/alpha"),
            );
            app.record_llm_token_usage(
                crate::llm::TokenUsage {
                    input: 1_000,
                    output: 40,
                    total: 1_040,
                },
                &chatgpt,
                Some("gpt-5.4"),
                Some("/work/beta"),
            );
            app.open_settings();
            app.settings.settings_window.page = SettingsPage::AiUsage;

            let mut edit_bg = egui::Color32::TRANSPARENT;
            let mut output = context.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                    ..Default::default()
                },
                |ui| {
                    edit_bg = ui.visuals().text_edit_bg_color();
                    window_contents(ui, &mut app);
                },
            );
            output.textures_delta.clear();

            assert!(
                has_table_frame(&output.shapes, edit_bg, palette.border),
                "Token usage tables must render inside bordered table frames ({theme:?}, {size:?})"
            );
            let last_gen_rect =
                text_rect(&output.shapes, "Last generation").expect("Last generation row");
            let row_background = output
                .shapes
                .iter()
                .rev()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect)
                        if rect.fill != egui::Color32::TRANSPARENT
                            && rect.rect.contains(last_gen_rect.center()) =>
                    {
                        Some(rect.fill)
                    }
                    _ => None,
                });
            assert_eq!(
                row_background,
                Some(edit_bg),
                "Token usage table rows must use the theme table background ({theme:?}, {size:?})"
            );
            let title_rect = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text)
                        if text.galley.text() == "Token usage" && text.pos.x > 205.0 =>
                    {
                        Some(Rect::from_min_size(text.pos, text.galley.size()))
                    }
                    _ => None,
                })
                .expect("Token usage heading");
            let clear_rect =
                text_rect(&output.shapes, "Clear statistics").expect("Clear statistics button");
            let summary_rect = text_rect(&output.shapes, "Summary").expect("Summary heading");
            let has_summary_line = output.shapes.iter().any(|shape| {
                let egui::Shape::LineSegment { points, stroke } = &shape.shape else {
                    return false;
                };
                stroke.color == palette.border
                    && (points[0].y - points[1].y).abs() < 0.5
                    && points[0].y >= summary_rect.top()
                    && points[0].y <= summary_rect.bottom()
                    && points[0].x > summary_rect.right()
                    && (points[1].x - points[0].x).abs() > 100.0
            });
            assert!(
                has_summary_line,
                "Expected horizontal divider line next to Summary header ({theme:?}, {size:?})"
            );
            let clear_button_rect = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect)
                        if rect.stroke.width > 0.0
                            && rect.rect.contains(clear_rect.center())
                            && rect.rect.height() >= 24.0
                            && rect.rect.height() <= 34.0 =>
                    {
                        Some(rect.rect)
                    }
                    _ => None,
                })
                .expect("Clear statistics button rect");
            assert!(
                clear_button_rect.left() > title_rect.right()
                    && clear_button_rect.bottom() < summary_rect.top()
                    && (clear_button_rect.center().y - title_rect.center().y).abs() <= 4.0
                    && (clear_rect.center().y - clear_button_rect.center().y).abs() <= 1.5,
                "Clear statistics button should sit on the right of the Token usage heading row with centered contents ({theme:?}, {size:?}): button={clear_button_rect:?}, text={clear_rect:?}, title={title_rect:?}, summary={summary_rect:?}"
            );
            let period_rect = text_rect(&output.shapes, "Period").expect("Period header");
            let period_style = output.shapes.iter().find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == "Period" => {
                    let format = &text.galley.job.sections[0].format;
                    Some((format.color, format.font_id.family.clone()))
                }
                _ => None,
            });
            assert_eq!(
                period_style,
                Some((palette.text, egui::FontFamily::Proportional)),
                "Table headers should use regular font weight and normal text color ({theme:?}, {size:?})"
            );
            let header_dividers = output
                .shapes
                .iter()
                .filter(|shape| match &shape.shape {
                    egui::Shape::LineSegment { points, stroke } => {
                        (points[0].x - points[1].x).abs() < 0.5
                            && stroke.color == palette.border
                            && points[0].x > period_rect.left()
                            && points[0].y >= period_rect.top() - 8.0
                            && points[1].y <= period_rect.bottom() + 8.0
                            && shape.clip_rect.contains(points[0])
                            && shape.clip_rect.contains(points[1])
                    }
                    _ => false,
                })
                .count();
            assert_eq!(
                header_dividers, 4,
                "Expected 4 unclipped vertical column dividers in Summary header ({theme:?}, {size:?})"
            );
            for label in [
                "Summary",
                "Period",
                "Requests",
                "Input",
                "Output",
                "Total",
                "Last generation",
                "This session",
                "All time",
                "Clear statistics",
                "By model",
                "Model",
                "1k",
                "40",
                "3k",
                "90",
                "3.1k",
            ] {
                assert!(
                    visible_text(&output.shapes, label),
                    "Missing {label} on Token usage page ({theme:?}, {size:?})"
                );
            }
            assert!(
                !visible_text(&output.shapes, "By repository"),
                "Global Token usage page should not show By repository ({theme:?}, {size:?})"
            );
            if size == PREFERENCES_SIZE {
                for label in ["gpt-5.4-mini", "gpt-5.4"] {
                    assert!(
                        visible_text(&output.shapes, label),
                        "Missing model breakdown row {label} ({theme:?})"
                    );
                }
                let mut render_global = |events| {
                    let mut out = context.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                            events,
                            ..Default::default()
                        },
                        |ui| window_contents(ui, &mut app),
                    );
                    out.textures_delta.clear();
                    out
                };
                let summary = summary_rect.center();
                for expanded in [false, true] {
                    for pressed in [true, false] {
                        render_global(vec![
                            Event::PointerMoved(summary),
                            Event::PointerButton {
                                pos: summary,
                                button: PointerButton::Primary,
                                pressed,
                                modifiers: Modifiers::NONE,
                            },
                        ]);
                    }
                    let updated = render_global(vec![]);
                    assert_eq!(visible_text(&updated.shapes, "Last generation"), expanded);
                    assert!(visible_text(&updated.shapes, "Summary"));
                    assert!(visible_text(&updated.shapes, "gpt-5.4-mini"));
                }
                render_global(vec![
                    Event::PointerMoved(pos2(420.0, 180.0)),
                    Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: Vec2::new(0.0, -300.0),
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Wheel,
                        modifiers: Modifiers::NONE,
                    },
                ]);
                let mut scrolled = render_global(vec![]);
                for _ in 0..8 {
                    scrolled = render_global(vec![]);
                }
                for label in ["By provider", "Provider", "OpenAI", "OpenAI (ChatGPT)"] {
                    assert!(
                        visible_text(&scrolled.shapes, label),
                        "Missing global provider breakdown {label} ({theme:?})"
                    );
                }
                assert!(
                    !visible_text(&scrolled.shapes, "By repository"),
                    "Global Token usage page should not show By repository after scrolling ({theme:?})"
                );
            }
        }
    }
}

#[test]
fn clear_token_usage_applies_on_ok_preserves_on_cancel_and_keeps_credentials_untouched() {
    let context = egui::Context::default();
    crate::theme::install_fonts(&context);
    egui_extras::install_image_loaders(&context);
    ThemeChoice::Light.apply(&context);

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.settings.llm_config.model = "gpt-keep".into();
    app.settings.llm_config.api_key = "session-key-keep".into();
    app.record_llm_token_usage(
        crate::llm::TokenUsage {
            input: 2_400,
            output: 60,
            total: 2_460,
        },
        &app.settings.llm_config.clone(),
        Some("gpt-keep"),
        Some("/work/alpha"),
    );

    let reads_before = crate::llm::CREDENTIAL_READS.with(|reads| reads.get());
    app.open_settings();
    app.settings.settings_window.page = SettingsPage::AiUsage;

    let render = |app: &mut SannyGitApp, events| {
        let mut output = context.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), PREFERENCES_SIZE)),
                events,
                ..Default::default()
            },
            |ui| window_contents(ui, app),
        );
        output.textures_delta.clear();
        output
    };
    let output = render(&mut app, vec![]);
    let button = text_rect(&output.shapes, "Clear statistics").expect("Clear statistics button");
    for pressed in [true, false] {
        render(
            &mut app,
            vec![
                Event::PointerMoved(button.center()),
                Event::PointerButton {
                    pos: button.center(),
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
    assert!(app.settings.settings_window.clear_token_usage);
    let preview = render(&mut app, vec![]);
    assert!(visible_text(
        &preview.shapes,
        "Statistics will be cleared when you click OK."
    ));
    assert!(visible_text(&preview.shapes, "Summary"));
    assert!(!visible_text(&preview.shapes, "By model"));
    assert!(!visible_text(&preview.shapes, "By provider"));

    // Cancelling preserves all usage statistics.
    close_without_saving(&context, &mut app);
    assert_eq!(app.session_generation_tokens(), 2_460);
    assert_eq!(app.settings.llm_usage.total.total, 2_460);
    assert_eq!(app.settings.llm_usage.by_model["gpt-keep"].total, 2_460);
    assert!(app.workspace.commit.last_generation_tokens.is_some());

    // Reopening resets the staged flag; confirming on OK clears statistics without touching API config.
    app.open_settings();
    assert!(!app.settings.settings_window.clear_token_usage);
    app.settings.settings_window.clear_token_usage = true;
    app.apply_settings().unwrap();
    assert!(app.settings.llm_usage.is_empty());
    assert!(app.settings.llm_session_usage.is_empty());
    assert_eq!(app.session_generation_tokens(), 0);
    assert_eq!(app.workspace.commit.last_generation_tokens, None);
    assert_eq!(app.settings.llm_config.model, "gpt-keep");
    assert_eq!(app.settings.llm_config.api_key, "session-key-keep");
    assert_eq!(
        crate::llm::CREDENTIAL_READS.with(|reads| reads.get()),
        reads_before
    );
}

#[test]
fn repository_token_usage_page_shows_model_table_and_clears_only_selected_repository() {
    let context = egui::Context::default();
    crate::theme::install_fonts(&context);
    egui_extras::install_image_loaders(&context);
    ThemeChoice::Dark.apply(&context);

    let mut app = SannyGitApp::with_theme(ThemeChoice::Dark);
    let palette = app.palette();
    app.repository_list.repositories = vec![
        crate::models::Repository {
            name: "Alpha".into(),
            path: "/work/alpha".into(),
        },
        crate::models::Repository {
            name: "Beta".into(),
            path: "/work/beta".into(),
        },
    ];
    app.repository_list.selected_repository = 0;
    app.settings.repository_llm_configs.insert(
        "/work/alpha".into(),
        crate::llm::Config {
            model: "alpha-model".into(),
            ..Default::default()
        },
    );
    let openai = app.settings.llm_config.clone();
    let chatgpt = crate::llm::Config {
        chatgpt_subscription: true,
        subscription_provider: crate::llm::SubscriptionProvider::ChatGpt,
        ..Default::default()
    };
    app.record_llm_token_usage(
        crate::llm::TokenUsage {
            input: 1_200,
            output: 30,
            total: 1_230,
        },
        &openai,
        Some("alpha-model"),
        Some("/work/alpha"),
    );
    app.record_llm_token_usage(
        crate::llm::TokenUsage {
            input: 3_000,
            output: 90,
            total: 3_090,
        },
        &chatgpt,
        Some("beta-model"),
        Some("/work/beta"),
    );

    let reads_before = crate::llm::CREDENTIAL_READS.with(|reads| reads.get());
    app.open_repository_llm_settings();
    app.settings.settings_window.page = SettingsPage::AiUsage;

    let mut edit_bg = egui::Color32::TRANSPARENT;
    let mut output = context.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), PREFERENCES_SIZE)),
            ..Default::default()
        },
        |ui| {
            edit_bg = ui.visuals().text_edit_bg_color();
            repository_window_contents(ui, &mut app);
        },
    );
    output.textures_delta.clear();
    assert!(has_table_frame(&output.shapes, edit_bg, palette.border));
    assert!(visible_text(
        &output.shapes,
        "Tokens reported by AI providers during commit message generation."
    ));
    assert!(visible_text(&output.shapes, "This session"));
    assert!(visible_text(&output.shapes, "All time"));
    assert!(visible_text(&output.shapes, "1.2k"));
    assert!(visible_text(&output.shapes, "By model"));
    assert!(visible_text(&output.shapes, "alpha-model"));
    assert!(!visible_text(&output.shapes, "beta-model"));
    assert!(visible_text(&output.shapes, "By provider"));
    assert!(visible_text(&output.shapes, "Provider"));
    assert!(visible_text(&output.shapes, "OpenAI"));
    assert!(!visible_text(&output.shapes, "OpenAI (ChatGPT)"));
    assert!(visible_text(&output.shapes, "Clear statistics"));

    // Verify scrolled tables stay painted (not clipped blank) when scrolling inside a shorter window.
    let short_size = Vec2::new(680.0, 320.0);
    let mut render_short = |events| {
        let mut out = context.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), short_size)),
                events,
                ..Default::default()
            },
            |ui| repository_window_contents(ui, &mut app),
        );
        out.textures_delta.clear();
        out
    };
    render_short(vec![]);
    render_short(vec![
        Event::PointerMoved(pos2(420.0, 160.0)),
        Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: Vec2::new(0.0, -300.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        },
    ]);
    let mut after_scroll = render_short(vec![]);
    for _ in 0..8 {
        after_scroll = render_short(vec![]);
    }
    assert!(
        visible_text(&after_scroll.shapes, "Provider")
            && visible_text(&after_scroll.shapes, "OpenAI"),
        "Scrolled By provider table must render its header and rows without clipping them blank"
    );

    // If per-repository provider usage is empty (e.g. legacy saved stats), omit By provider.
    let saved_repo_providers = std::mem::take(&mut app.settings.llm_usage.by_repository_provider);
    let render_pref = |app: &mut SannyGitApp| {
        let mut out = context.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), PREFERENCES_SIZE)),
                ..Default::default()
            },
            |ui| repository_window_contents(ui, app),
        );
        out.textures_delta.clear();
        out
    };
    render_pref(&mut app);
    let without_provider = render_pref(&mut app);
    assert!(visible_text(&without_provider.shapes, "Summary"));
    assert!(visible_text(&without_provider.shapes, "By model"));
    assert!(!visible_text(&without_provider.shapes, "By provider"));
    app.settings.llm_usage.by_repository_provider = saved_repo_providers;

    app.settings.settings_window.clear_token_usage = true;
    app.apply_settings().unwrap();
    assert!(app.settings.llm_usage.repository("/work/alpha").is_empty());
    assert!(app
        .settings
        .llm_usage
        .repository_models("/work/alpha")
        .is_empty());
    assert!(app
        .settings
        .llm_usage
        .repository_providers("/work/alpha")
        .is_empty());
    assert!(app
        .settings
        .llm_session_usage
        .repository("/work/alpha")
        .is_empty());
    assert_eq!(app.settings.llm_usage.repository("/work/beta").total, 3_090);
    assert_eq!(
        app.settings.llm_usage.repository_models("/work/beta")["beta-model"].total,
        3_090
    );
    let chatgpt_key = crate::llm::provider_usage_key(&chatgpt);
    assert_eq!(
        app.settings.llm_usage.repository_providers("/work/beta")[chatgpt_key.as_str()].total,
        3_090
    );
    assert_eq!(app.settings.llm_usage.total.total, 4_320);
    assert_eq!(app.effective_llm_config("/work/alpha").model, "alpha-model");
    assert_eq!(
        crate::llm::CREDENTIAL_READS.with(|reads| reads.get()),
        reads_before
    );
}
