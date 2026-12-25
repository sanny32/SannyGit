use super::*;

#[test]
fn external_tool_fields_share_column_origins() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [Vec2::new(740.0, 560.0), Vec2::new(680.0, 560.0)] {
            let context = egui::Context::default();
            crate::theme::install_fonts(&context);
            egui_extras::install_image_loaders(&context);
            theme.apply(&context);
            let mut app = SannyGitApp::with_theme(theme);
            app.settings.settings_window.page = SettingsPage::ExternalTools;
            let preferences = &mut app.settings.settings_window.preferences;
            preferences.external_diff_tool.command = "diff-command".into();
            preferences.external_diff_tool.arguments = "diff-arguments".into();
            preferences.external_merge_tool.command = "merge-command".into();
            preferences.external_merge_tool.arguments = "merge-arguments".into();
            preferences.external_edit_tool.command = "edit-command".into();
            preferences.external_edit_tool.arguments = "edit-arguments".into();
            // Let Grid remember column widths before checking the final layout.
            for _ in 0..2 {
                let mut output = context.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                        ..Default::default()
                    },
                    |ui| window_contents(ui, &mut app),
                );
                output.textures_delta.clear();
                for (command, arguments) in [
                    ("diff-command", "diff-arguments"),
                    ("merge-command", "merge-arguments"),
                    ("edit-command", "edit-arguments"),
                ] {
                    let command = text_rect(&output.shapes, command).unwrap();
                    let arguments = text_rect(&output.shapes, arguments).unwrap();
                    assert!(
                        (command.left() - arguments.left()).abs() < 0.5,
                        "Unaligned inputs at {size:?}, {theme:?}: {command:?}, {arguments:?}"
                    );
                    assert!(command.bottom() < arguments.top());
                }
            }
        }
    }
}

#[test]
fn logging_path_shares_a_row_with_its_label_and_open_button() {
    let Some(path) = logging::path() else {
        return;
    };
    let path = path.to_string_lossy();
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [Vec2::new(740.0, 420.0), Vec2::new(680.0, 380.0)] {
            let context = egui::Context::default();
            context.enable_accesskit();
            crate::theme::install_fonts(&context);
            egui_extras::install_image_loaders(&context);
            theme.apply(&context);
            let mut app = SannyGitApp::with_theme(theme);
            app.settings.settings_window.page = SettingsPage::Logging;
            let mut output = context.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                    ..Default::default()
                },
                |ui| window_contents(ui, &mut app),
            );
            output.textures_delta.clear();
            let bounds = |label: &str| {
                output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.job.text == label => Some(
                            text.galley
                                .rect
                                .translate(text.pos.to_vec2())
                                .intersect(shape.clip_rect),
                        ),
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("Missing {label} at {size:?} in {theme:?}"))
            };
            let open = output
                .platform_output
                .accesskit_update
                .as_ref()
                .and_then(|update| {
                    update.nodes.iter().find_map(|(_, node)| {
                        (node.label() == Some("Open log file")).then(|| {
                            let bounds = node.bounds().expect("Open log file button bounds");
                            Rect::from_min_max(
                                pos2(bounds.x0 as f32, bounds.y0 as f32),
                                pos2(bounds.x1 as f32, bounds.y1 as f32),
                            )
                        })
                    })
                })
                .unwrap_or_else(|| panic!("Missing Open log file button at {size:?} in {theme:?}"));
            let level = bounds("Log level:");
            let file = bounds("Log file:");
            let path = bounds(&path);
            let mut rects = Vec::new();
            for shape in &output.shapes {
                shape_rects(&shape.shape, &mut rects);
            }
            let field = rects
                .iter()
                .copied()
                .filter(|rect| {
                    rect.contains(path.center())
                        && (rect.height() - crate::theme::CONTROL_HEIGHT).abs() < 0.6
                        && rect.width() > path.width()
                })
                .min_by(|left, right| left.width().total_cmp(&right.width()))
                .expect("read-only log path field");
            assert_eq!(level.left(), file.left());
            let selection = bounds("Information");
            assert!(
                (path.left() - selection.left()).abs() < 10.0,
                "Path {path:?} and level {selection:?} should start in the same column"
            );
            assert!(field.contains_rect(path));
            assert!((file.center().y - field.center().y).abs() < 2.0);
            assert!((field.center().y - open.center().y).abs() < 2.0);
            assert!(file.right() < field.left() && field.right() < open.left());
            assert!(
                open.left() - field.right() < 16.0,
                "Open button {open:?} should sit right after field {field:?}"
            );
            assert!(open.right() < size.x);
        }
    }
}

#[test]
fn log_path_text_edit_keeps_focus_and_ignores_typing() {
    let Some(path) = logging::path() else {
        return;
    };
    let path = path.to_string_lossy().into_owned();
    let context = egui::Context::default();
    crate::theme::install_fonts(&context);
    ThemeChoice::Dark.apply(&context);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Dark);
    app.settings.settings_window.page = SettingsPage::Logging;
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
            egui::Shape::Text(text) if text.galley.job.text == path => {
                Some(text.pos + text.galley.size() / 2.0)
            }
            _ => None,
        })
        .expect("log path text");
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
    let mut output = render(&mut app, vec![]);
    output.textures_delta.clear();
    assert!(context.text_edit_focused());
    let mut output = render(&mut app, vec![Event::Text("x".into())]);
    assert!(output.shapes.iter().any(|shape| {
        matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == path)
    }));
    assert!(!output.shapes.iter().any(|shape| {
        matches!(
            &shape.shape,
            egui::Shape::Text(text) if text.galley.job.text == format!("{path}x")
        )
    }));
    output.textures_delta.clear();
}

fn shape_rects(shape: &egui::Shape, rects: &mut Vec<Rect>) {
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

#[test]
fn copilot_sign_in_controls_fit_in_both_themes() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let context = egui::Context::default();
        crate::theme::install_fonts(&context);
        egui_extras::install_image_loaders(&context);
        theme.apply(&context);
        let mut app = SannyGitApp::with_theme(theme);
        app.settings.settings_window.page = SettingsPage::Llm;
        let config = &mut app.settings.settings_window.llm.config;
        config.chatgpt_subscription = true;
        config.subscription_provider = crate::llm::SubscriptionProvider::Copilot;
        for size in [PREFERENCES_MIN_SIZE, PREFERENCES_SIZE] {
            for (status, action, hidden_action, shows_banner) in [
                (AiConnectionStatus::SignedOut, "Sign in", "Sign out", true),
                (AiConnectionStatus::Connected, "Sign out", "Sign in", false),
                (
                    AiConnectionStatus::ChangingSession { sign_in: true },
                    "Signing in…",
                    "Sign in",
                    false,
                ),
                (
                    AiConnectionStatus::ChangingSession { sign_in: false },
                    "Signing out…",
                    "Sign out",
                    false,
                ),
            ] {
                app.settings.settings_window.copilot_status = status;
                let mut output = context.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                        ..Default::default()
                    },
                    |ui| window_contents(ui, &mut app),
                );
                output.textures_delta.clear();
                let provider = text_position(&output.shapes, "GitHub Copilot").unwrap();
                let button = text_position(&output.shapes, action).unwrap();
                assert!(button.x > provider.x && (button.y - provider.y).abs() < 7.0);
                assert!(!visible_text(&output.shapes, "Model:"));
                assert!(!visible_text(&output.shapes, "Provider default"));
                assert!(!visible_text(&output.shapes, hidden_action));
                assert!(visible_text(&output.shapes, "OK"));
                let banner_count =
                    filled_rect_count(&output.shapes, app.palette().selection.gamma_multiply(0.4));
                assert_eq!(banner_count > 0, shows_banner);
            }
            app.settings.settings_window.copilot_status =
                AiConnectionStatus::ChangingSession { sign_in: true };
            app.settings.settings_window.copilot_sign_in_canceling = false;
            app.settings.settings_window.copilot_device_prompt = None;
            let mut output = context.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                    ..Default::default()
                },
                |ui| window_contents(ui, &mut app),
            );
            output.textures_delta.clear();
            assert!(visible_text(&output.shapes, "Sign in to GitHub Copilot"));
            assert!(visible_text(
                &output.shapes,
                "Requesting a sign-in code from GitHub…"
            ));
            assert!(visible_text(&output.shapes, "Cancel"));

            app.settings.settings_window.copilot_device_prompt =
                Some(crate::llm::copilot::DevicePrompt {
                    user_code: "WDJB-MJHT".into(),
                    verification_uri: "https://github.com/login/device".into(),
                });
            let mut output = context.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                    ..Default::default()
                },
                |ui| window_contents(ui, &mut app),
            );
            output.textures_delta.clear();
            assert!(visible_text(&output.shapes, "Sign in to GitHub Copilot"));
            assert!(visible_text(&output.shapes, "WDJB-MJHT"));
            assert!(!visible_text(&output.shapes, "Copy"));
            assert!(visible_text(&output.shapes, "Copy code & Open GitHub"));
            assert!(visible_text(&output.shapes, "Waiting for GitHub…"));
            assert!(!visible_text(&output.shapes, "github.com/login/device"));

            // Escape cancels the Copilot modal instead of closing Preferences.
            let mut output = context.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                    events: vec![
                        Event::Key {
                            key: egui::Key::Escape,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: egui::Modifiers::NONE,
                        },
                        Event::Key {
                            key: egui::Key::Escape,
                            physical_key: None,
                            pressed: false,
                            repeat: false,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    ..Default::default()
                },
                |ui| {
                    assert!(!escape_pressed(ui.ctx(), &app));
                    window_contents(ui, &mut app);
                },
            );
            output.textures_delta.clear();
            assert!(app.settings.settings_window.copilot_sign_in_canceling);
            assert!(app.settings.settings_window.copilot_device_prompt.is_none());
            app.settings.settings_window.copilot_sign_in_canceling = false;
        }
    }
}
#[test]
fn restore_all_confirmations_clears_skips_on_ok_and_reopens_unchecked() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.settings.skip_push_confirmation = true;
    app.settings.preferences.skip_sync_confirmation = true;
    app.open_settings();
    assert!(!app.settings.settings_window.restore_all_confirmations);
    app.settings.settings_window.restore_all_confirmations = true;
    app.apply_settings().unwrap();
    assert!(!app.settings.skip_push_confirmation);
    assert!(!app.settings.preferences.skip_sync_confirmation);
    app.open_settings();
    assert!(!app.settings.settings_window.restore_all_confirmations);
}
#[test]
fn settings_pages_share_shell_geometry_and_background() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [PREFERENCES_MIN_SIZE, PREFERENCES_SIZE] {
            let context = egui::Context::default();
            crate::theme::install_fonts(&context);
            egui_extras::install_image_loaders(&context);
            theme.apply(&context);
            let mut app = SannyGitApp::with_theme(theme);
            app.repository_list.repositories = vec![crate::models::Repository {
                name: "Project".into(),
                path: "/project".into(),
            }];
            app.repository_list.selected_repository = 0;
            app.settings.settings_window.llm_repository = Some("/project".into());
            let mut reference = None;
            let mut language_left = None;
            let mut footer_position = None;
            for (repository, page, title) in [
                (false, SettingsPage::General, "User Interface"),
                (false, SettingsPage::Appearance, "Appearance"),
                (false, SettingsPage::DateTime, "Date & Time"),
                (false, SettingsPage::Logging, "Logging"),
                (false, SettingsPage::Git, "Git executable"),
                (false, SettingsPage::Remote, "Remote"),
                (false, SettingsPage::ExternalTools, "External Tools"),
                (false, SettingsPage::Llm, "AI"),
                (false, SettingsPage::Timeouts, "Timeouts"),
                (false, SettingsPage::CommitMessages, "Commit messages"),
                (false, SettingsPage::CommitContext, "Context"),
                (false, SettingsPage::AiUsage, "Token usage"),
                (false, SettingsPage::KeyboardShortcuts, "Keyboard Shortcuts"),
                (true, SettingsPage::Llm, "AI"),
                (true, SettingsPage::Timeouts, "Timeouts"),
                (true, SettingsPage::CommitMessages, "Commit messages"),
                (true, SettingsPage::CommitContext, "Context"),
                (true, SettingsPage::AiUsage, "Token usage"),
            ] {
                app.settings.settings_window.page = page;
                let mut output = context.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                        ..Default::default()
                    },
                    |ui| {
                        if repository {
                            repository_window_contents(ui, &mut app)
                        } else {
                            window_contents(ui, &mut app)
                        }
                    },
                );
                output.textures_delta.clear();
                let heading = output.shapes.iter().find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == title && text.pos.x > NAV_WIDTH => Some(text.pos),
                    _ => None,
                }).unwrap_or_else(|| panic!("missing page title {title} ({theme:?}, {size:?}, repository={repository})"));
                if let Some(expected) = reference {
                    assert_eq!(
                        heading, expected,
                        "misaligned title {title} ({theme:?}, repository={repository})"
                    );
                } else {
                    reference = Some(heading);
                }
                assert!(
                    output.shapes.iter().any(|shape| matches!(
                        &shape.shape, egui::Shape::Rect(rect)
                            if rect.fill == app.palette().header && rect.rect.left() >= NAV_WIDTH - 1.0
                                && rect.rect.width() > 300.0 && rect.rect.height() > 200.0
                    )),
                    "missing shared page background for {title}"
                );
                for label in ["OK", "Cancel"] {
                    assert!(
                        visible_text(&output.shapes, label),
                        "missing footer button {label} on {title}"
                    );
                }
                if matches!(page, SettingsPage::General | SettingsPage::CommitMessages) {
                    let left = output
                        .shapes
                        .iter()
                        .find_map(|shape| match &shape.shape {
                            egui::Shape::Text(text)
                                if text.galley.job.text == "Language:"
                                    && text.pos.x > NAV_WIDTH =>
                            {
                                Some(text.pos.x)
                            }
                            _ => None,
                        })
                        .expect("missing language label");
                    if let Some(expected) = language_left {
                        let expected_left = if page == SettingsPage::CommitMessages {
                            expected + 6.0
                        } else {
                            expected
                        };
                        assert_eq!(
                            left, expected_left,
                            "language fields should align with their page or group edge"
                        );
                    } else {
                        language_left = Some(left);
                    }
                }
                let ok = text_rect(&output.shapes, "OK").expect("missing OK button");
                if let Some(expected) = footer_position {
                    assert_eq!(
                        ok, expected,
                        "footer moved on {title} (repository={repository})"
                    );
                } else {
                    footer_position = Some(ok);
                }
            }
        }
    }
}
#[test]
fn appearance_combos_align_and_fit_the_system_theme_at_large_text_size() {
    use crate::theme::typography::UiFontFamily;

    for (theme, active_font, selected_font) in [
        (
            ThemeChoice::Light,
            UiFontFamily::SourceSans3,
            UiFontFamily::Default,
        ),
        (
            ThemeChoice::Dark,
            UiFontFamily::Inter,
            UiFontFamily::SourceSans3,
        ),
    ] {
        let context = egui::Context::default();
        context.enable_accesskit();
        crate::theme::install_fonts_for(&context, active_font);
        theme.apply(&context);
        crate::theme::typography::apply(&context, Some(20));
        let mut app = SannyGitApp::with_theme(theme);
        app.settings.settings_window.page = SettingsPage::Appearance;
        app.settings.settings_window.preferences.follow_system_theme = true;
        app.settings.settings_window.preferences.ui_font_family = selected_font;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), PREFERENCES_MIN_SIZE)),
            ..Default::default()
        };
        let mut output = context.run_ui(input, |ui| window_contents(ui, &mut app));
        output.textures_delta.clear();
        let mut combos: Vec<_> = output
            .platform_output
            .accesskit_update
            .unwrap()
            .nodes
            .into_iter()
            .filter(|(_, node)| node.role() == egui::accesskit::Role::ComboBox)
            .map(|(_, node)| node.bounds().unwrap())
            .collect();
        combos.sort_by(|a, b| a.y0.total_cmp(&b.y0).then_with(|| a.x0.total_cmp(&b.x0)));
        let [style, color_theme, font, size] = combos.as_slice() else {
            panic!("expected four appearance combo boxes, got {combos:?}");
        };
        assert_eq!(style.x0, color_theme.x0);
        assert_eq!(style.x1, color_theme.x1);
        assert_eq!(style.x0, font.x0);
        assert_eq!(style.x1, size.x1, "{theme:?}: {combos:?}");
        assert!(font.x1 < size.x0);
        assert_eq!((font.y0, font.y1), (size.y0, size.y1));
        assert_eq!(style.height(), font.height());
        let left = text_left(&output.shapes, "Interface style:").unwrap();
        for caption in ["Color theme:", "Font:"] {
            assert_eq!(text_left(&output.shapes, caption), Some(left));
        }
        for caption in ["Automatic (system)", selected_font.label(), "Size:", "Auto"] {
            let label = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == caption => Some(text),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {caption}"));
            assert_eq!(label.galley.rows.len(), 1);
            assert!(!label.galley.elided, "{caption} was truncated");
        }
    }
}

#[test]
fn preferences_pages_fit_at_the_minimum_size_in_both_themes() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let context = egui::Context::default();
        crate::theme::install_fonts(&context);
        egui_extras::install_image_loaders(&context);
        theme.apply(&context);
        let mut app = SannyGitApp::with_theme(theme);
        for (page, title) in [
            (SettingsPage::General, "Confirmations"),
            (SettingsPage::Appearance, "Color theme:"),
            (SettingsPage::DateTime, "Time format:"),
            (SettingsPage::Logging, "Log level:"),
            (SettingsPage::Git, "Path to Git executable:"),
            (SettingsPage::Remote, "Automatic fetch"),
            (SettingsPage::Proxy, "Network Proxy"),
            (SettingsPage::Hosting, "Configured Servers"),
            (SettingsPage::ExternalTools, "External diff tool"),
            (SettingsPage::Llm, "Endpoint:"),
            (SettingsPage::Timeouts, "Connection timeout (seconds):"),
            (SettingsPage::CommitMessages, "Generation instructions"),
            (SettingsPage::CommitContext, "Patch size:"),
            (SettingsPage::AiUsage, "Clear statistics"),
            (SettingsPage::KeyboardShortcuts, "Assign"),
        ] {
            app.settings.settings_window.page = page;
            let mut output = context.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), PREFERENCES_MIN_SIZE)),
                    ..Default::default()
                },
                |ui| window_contents(ui, &mut app),
            );
            output.textures_delta.clear();
            assert!(visible_text(&output.shapes, title));
            assert!(visible_text(&output.shapes, "Cancel"));
            assert!(visible_text(&output.shapes, "OK"));
            if page == SettingsPage::General {
                for label in [
                    "Configure language, working tree behavior, confirmations, and updates.",
                    "Language:",
                    "English",
                    "Use Staged only when opening or staging files",
                    "Restore all confirmation dialogs",
                ] {
                    assert!(
                        visible_text(&output.shapes, label),
                        "Missing {label} at minimum size"
                    );
                }
            }
            if page == SettingsPage::Appearance {
                assert!(visible_text(
                    &output.shapes,
                    "Customize the interface style, color theme, typography, and repository list.",
                ));
                for label in ["Interface style:", "Color theme:", "Font:"] {
                    assert_eq!(text_rows(&output.shapes, label), Some(1));
                }
            }
            if page == SettingsPage::DateTime {
                assert!(visible_text(
                    &output.shapes,
                    "Choose how commit dates and times are formatted across the interface.",
                ));
                for label in ["Date format:", "Time format:"] {
                    assert_eq!(text_rows(&output.shapes, label), Some(1));
                }
            }
            if page == SettingsPage::Logging {
                assert!(visible_text(
                    &output.shapes,
                    "Control diagnostic log verbosity and locate the application log file.",
                ));
            }
            if page == SettingsPage::Proxy {
                assert!(visible_text(
                    &output.shapes,
                    "Configure HTTP and HTTPS proxy settings for Git network operations.",
                ));
            }
            if page == SettingsPage::Git {
                for label in [
                    "Select the Git executable used to run repository commands.",
                    "Timeouts",
                    "Command timeout (seconds):",
                    "Applies to local and status Git commands. Cancellable network transfers wait until they finish or are cancelled.",
                ] {
                    assert!(
                        visible_text(&output.shapes, label),
                        "Missing {label} on Git page in {theme:?}"
                    );
                }
                assert_eq!(
                    text_rows(&output.shapes, "Command timeout (seconds):"),
                    Some(1)
                );
            }
            if page == SettingsPage::Remote {
                assert!(visible_text(
                    &output.shapes,
                    "Configure automatic background fetching and rules for modifying published commits.",
                ));
            }
            if page == SettingsPage::ExternalTools {
                for label in [
                    "Configure external applications for viewing diffs, resolving merges, and editing files.",
                    "External diff tool",
                    "External merge tool",
                    "Command:",
                    "Arguments:",
                ] {
                    assert!(
                        visible_text(&output.shapes, label),
                        "Missing {label} on External Tools page"
                    );
                }
                for label in ["Command:", "Arguments:"] {
                    assert_eq!(text_rows(&output.shapes, label), Some(1));
                }
                let mut default_size = context.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), PREFERENCES_SIZE)),
                        ..Default::default()
                    },
                    |ui| window_contents(ui, &mut app),
                );
                default_size.textures_delta.clear();
                assert!(
                    !visible_text(
                        &default_size.shapes,
                        "Placeholders: ${leftFile}, ${rightFile}"
                    ),
                    "Placeholders should be a tooltip rather than inline text in {theme:?}"
                );
                let visible_arguments = |shapes: &[ClippedShape]| {
                    shapes
                        .iter()
                        .filter(|shape| {
                            let egui::Shape::Text(text) = &shape.shape else {
                                return false;
                            };
                            if text.galley.job.text != "Arguments:" {
                                return false;
                            }
                            let rect = text.galley.rect.translate(text.pos.to_vec2());
                            rect.top() >= shape.clip_rect.top()
                                && rect.bottom() <= shape.clip_rect.bottom()
                        })
                        .count()
                };
                assert_eq!(
                    visible_arguments(&default_size.shapes),
                    3,
                    "All three external tool sections should fit unclipped at default size in {theme:?}"
                );
                let header_center = text_rect(&default_size.shapes, "External diff tool")
                    .unwrap()
                    .center();
                let mut collapsed = context.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), PREFERENCES_SIZE)),
                        events: vec![
                            Event::PointerMoved(header_center),
                            Event::PointerButton {
                                pos: header_center,
                                button: PointerButton::Primary,
                                pressed: true,
                                modifiers: Modifiers::NONE,
                            },
                            Event::PointerButton {
                                pos: header_center,
                                button: PointerButton::Primary,
                                pressed: false,
                                modifiers: Modifiers::NONE,
                            },
                        ],
                        ..Default::default()
                    },
                    |ui| window_contents(ui, &mut app),
                );
                collapsed.textures_delta.clear();
                // Step one more frame for the collapsing animation/state update.
                let mut settled = context.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), PREFERENCES_SIZE)),
                        ..Default::default()
                    },
                    |ui| window_contents(ui, &mut app),
                );
                settled.textures_delta.clear();
                assert_eq!(
                    visible_arguments(&settled.shapes),
                    2,
                    "External diff tool should collapse while other tools remain expanded in {theme:?}"
                );
            }
            if page == SettingsPage::Llm {
                assert!(!visible_text(&output.shapes, "Generation instructions"));
                assert!(!visible_text(&output.shapes, "Sign in"));
                assert!(!visible_text(&output.shapes, "Test connection"));
                assert!(!visible_text(&output.shapes, "Manage usage"));
                assert!(visible_text(&output.shapes, crate::llm::DEFAULT_ENDPOINT));
                assert!(filled_rect_count(&output.shapes, app.palette().editor) >= 3);
                for label in ["Endpoint:", "Model:", "API key:"] {
                    assert_eq!(text_rows(&output.shapes, label), Some(1));
                }
                let left = text_left(&output.shapes, "Endpoint:").unwrap();
                for label in ["Model:", "API key:"] {
                    assert!((text_left(&output.shapes, label).unwrap() - left).abs() < 0.5);
                }
                for label in [
                    "Connection timeout (seconds):",
                    "Response timeout (seconds):",
                    "How long to wait when connecting to the AI service and for its response.",
                ] {
                    assert!(
                        !visible_text(&output.shapes, label),
                        "Unexpected {label} on the AI page"
                    );
                }
                app.settings.settings_window.llm.config.chatgpt_subscription = true;
                app.settings.settings_window.chatgpt_models = vec![crate::llm::chatgpt::Model {
                    slug: "model-fixture".into(),
                    display_name: "Fixture Model".into(),
                    reasoning_efforts: vec!["low".into(), "high".into()],
                    input_cost_rank: u32::MAX,
                }];
                app.settings.settings_window.chatgpt_models_attempted = true;
                for (status, action, hidden_action) in [
                    (AiConnectionStatus::SignedOut, "Sign in", "Sign out"),
                    (AiConnectionStatus::Connected, "Sign out", "Sign in"),
                ] {
                    app.settings.settings_window.chatgpt_status = status;
                    let mut provider = context.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(
                                pos2(0.0, 0.0),
                                PREFERENCES_MIN_SIZE,
                            )),
                            ..Default::default()
                        },
                        |ui| window_contents(ui, &mut app),
                    );
                    provider.textures_delta.clear();
                    assert!(visible_text(&provider.shapes, action));
                    assert!(visible_text(&provider.shapes, "Model:"));
                    assert!(visible_text(&provider.shapes, "Effort: Low"));
                    for label in [
                        hidden_action,
                        "Status:",
                        "Endpoint:",
                        "Test connection",
                        "Manage usage",
                    ] {
                        assert!(
                            !visible_text(&provider.shapes, label),
                            "Unexpected {label} in {theme:?}"
                        );
                    }
                }
            }
            if page == SettingsPage::Timeouts {
                for label in [
                    "Connection timeout (seconds):",
                    "Response timeout (seconds):",
                    "How long to wait when connecting to the AI service and for its response.",
                ] {
                    assert!(visible_text(&output.shapes, label), "Missing {label}");
                }
                for label in [
                    "Connection timeout (seconds):",
                    "Response timeout (seconds):",
                ] {
                    assert_eq!(text_rows(&output.shapes, label), Some(1), "{label}");
                }
                let left = text_left(&output.shapes, "Connection timeout (seconds):").unwrap();
                assert!(
                    (text_left(&output.shapes, "Response timeout (seconds):").unwrap() - left)
                        .abs()
                        < 0.5
                );
                let description_rect = text_rect(
                    &output.shapes,
                    "How long to wait when connecting to the AI service and for its response.",
                )
                .unwrap();
                let group_rect = text_rect(&output.shapes, "Request timeouts").unwrap();
                let timeout_rect =
                    text_rect(&output.shapes, "Connection timeout (seconds):").unwrap();
                assert!(group_rect.top() > description_rect.bottom());
                assert!(group_rect.bottom() < timeout_rect.top());
                let has_group_line = output.shapes.iter().any(|shape| {
                    let egui::Shape::LineSegment { points, stroke } = &shape.shape else {
                        return false;
                    };
                    stroke.color == app.palette().border
                        && (points[0].y - points[1].y).abs() < 0.5
                        && points[0].y >= group_rect.top()
                        && points[0].y <= group_rect.bottom()
                        && points[0].x > group_rect.right()
                        && (points[1].x - points[0].x).abs() > 100.0
                });
                assert!(
                    has_group_line,
                    "Missing group divider line on Timeouts page in {theme:?}"
                );
                assert!(!visible_text(&output.shapes, "Endpoint:"));
            }
            if page == SettingsPage::CommitMessages {
                assert!(!visible_text(&output.shapes, "Endpoint:"));
                assert!(!visible_text(&output.shapes, "Patch size:"));
                assert!(visible_text(&output.shapes, "Language:"));
                assert!(visible_text(&output.shapes, "English"));
                assert!(visible_text(
                    &output.shapes,
                    "Show token counts after generation"
                ));
                assert!(visible_text(
                    &output.shapes,
                    &app.settings.settings_window.llm.config.instructions
                ));
            }
            if page == SettingsPage::CommitContext {
                assert!(!visible_text(&output.shapes, "Endpoint:"));
                assert!(!visible_text(&output.shapes, "Generation instructions"));
                for label in [
                    "Changes:",
                    "Same as commit panel",
                    "256 KiB",
                    "Include the current branch name",
                    "Excluded paths",
                ] {
                    assert!(visible_text(&output.shapes, label), "Missing {label}");
                }
                for label in [
                    "New file content:",
                    "Total patch size:",
                    "When the patch is too large:",
                    "Diff context:",
                    "Ignore whitespace when building the diff",
                    "Changes to describe:",
                ] {
                    assert!(!visible_text(&output.shapes, label), "Unexpected {label}");
                }
                let left = text_left(&output.shapes, "Changes:").unwrap();
                assert!((text_left(&output.shapes, "Patch size:").unwrap() - left).abs() < 0.5);
                for label in ["Changes:", "Patch size:"] {
                    assert_eq!(text_rows(&output.shapes, label), Some(1));
                }
            }
        }
    }
}
#[test]
fn llm_error_shows_once_in_a_modal_in_both_themes() {
    let error = "Touch ID key storage requires a signed SannyGit application with Keychain entitlements. This build cannot access the data protection keychain. Use a properly signed build, or turn off secure storage and enter the API key for this session.";
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [Vec2::new(740.0, 420.0), Vec2::new(680.0, 380.0)] {
            let context = egui::Context::default();
            crate::theme::install_fonts(&context);
            theme.apply(&context);
            let mut app = SannyGitApp::with_theme(theme);
            app.settings.settings_window.page = SettingsPage::Llm;
            app.settings.settings_window.llm.secret_error = Some(error.into());
            let render = |app: &mut SannyGitApp, time, events| {
                let mut output = context.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                        time: Some(time),
                        events,
                        ..Default::default()
                    },
                    |ui| window_contents(ui, app),
                );
                output.textures_delta.clear();
                output
            };
            for time in [0.0, 0.1, 0.2] {
                render(&mut app, time, vec![]);
            }
            let output = render(&mut app, 0.3, vec![]);
            assert!(output.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Text(text)
                    if text.galley.job.text == "Attention required")
            }));
            let full_text_count = output
                .shapes
                .iter()
                .filter(|shape| {
                    matches!(&shape.shape, egui::Shape::Text(text)
                    if text.galley.job.text == error && !text.galley.elided)
                })
                .count();
            assert_eq!(
                full_text_count, 1,
                "Expected one complete modal error message ({theme:?}, {size:?})"
            );
        }
    }
}
#[test]
fn opening_and_applying_llm_settings_never_reads_saved_credentials() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for repository in [false, true] {
            let context = egui::Context::default();
            crate::theme::install_fonts(&context);
            theme.apply(&context);
            let mut app = SannyGitApp::with_theme(theme);
            let path = "/projects/example".to_owned();
            app.repository_list.repositories = vec![crate::models::Repository {
                name: "Project".into(),
                path: path.clone(),
            }];
            app.repository_list.selected_repository = 0;
            app.settings
                .repository_llm_configs
                .insert(path.clone(), app.settings.llm_config.clone());
            let reads_before = crate::llm::CREDENTIAL_READS.with(|reads| reads.get());
            if repository {
                app.open_repository_llm_settings();
            } else {
                app.open_settings();
                app.settings.settings_window.page = SettingsPage::Llm;
            }
            for _ in 0..2 {
                let mut output = context.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            pos2(0.0, 0.0),
                            Vec2::new(740.0, 500.0),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        if repository {
                            repository_window_contents(ui, &mut app);
                        } else {
                            window_contents(ui, &mut app);
                        }
                    },
                );
                output.textures_delta.clear();
            }
            let draft = if repository {
                app.settings
                    .settings_window
                    .llm_repositories
                    .get_mut(&path)
                    .unwrap()
            } else {
                &mut app.settings.settings_window.llm
            };
            assert!(draft.config.api_key.is_empty());
            assert!(draft.secret_error.is_none());
            draft.config.model = "new-model".into();
            app.apply_settings().unwrap();
            let config = if repository {
                app.effective_llm_config(&path)
            } else {
                &app.settings.llm_config
            };
            assert_eq!(config.model, "new-model");
            assert_eq!(
                crate::llm::CREDENTIAL_READS.with(|reads| reads.get()),
                reads_before
            );
        }
    }
}

#[test]
fn settings_pages_render_all_variants_without_panicking() {
    let context = egui::Context::default();
    crate::theme::install_fonts(&context);
    egui_extras::install_image_loaders(&context);
    ThemeChoice::Light.apply(&context);

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let pages = [
        SettingsPage::General,
        SettingsPage::Appearance,
        SettingsPage::DateTime,
        SettingsPage::Remote,
        SettingsPage::ExternalTools,
        SettingsPage::CommitMessages,
        SettingsPage::Timeouts,
        SettingsPage::CommitContext,
        SettingsPage::AiUsage,
        SettingsPage::Logging,
    ];
    for page in pages {
        app.settings.settings_window.page = page;
        app.settings.settings_window.preferences.follow_system_theme =
            page == SettingsPage::Appearance;
        let mut output = context.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(760.0, 520.0))),
                ..Default::default()
            },
            |ui| window_contents(ui, &mut app),
        );
        output.textures_delta.clear();
    }
}

#[test]
fn preferences_navigation_and_page_options_fit_on_one_line_in_all_languages() {
    use crate::preferences::Language;

    let nav_keys = [
        "User Interface",
        "Appearance",
        "Date & Time",
        "Logging",
        "Keyboard Shortcuts",
        "Git",
        "Remote",
        "Hosting Providers",
        "Proxy",
        "External Tools",
        "AI",
        "Timeouts",
        "Context",
        "Commit messages",
        "Token usage",
    ];
    let general_keys = [
        "Show welcome dialog if no repository is reopened",
        "Use Staged only when opening or staging files",
        "Show changes in the diff panel",
        "Stage or unstage changes",
        "Confirm Cherry-Pick and Revert",
        "Restore all confirmation dialogs",
        "updates.settings_auto_check",
        "updates.settings_include_prerelease",
    ];
    let remote_keys = [
        "Fetch the upstream repository every 60 seconds",
        "Fetch inactive repositories in the background every 120 seconds",
        "Allow modifying pushed commits",
    ];

    for language in Language::ALL {
        crate::i18n::activate(language);
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            let context = egui::Context::default();
            crate::theme::install_fonts(&context);
            egui_extras::install_image_loaders(&context);
            theme.apply(&context);
            let mut app = SannyGitApp::with_theme(theme);

            app.settings.settings_window.page = SettingsPage::General;
            let mut output = context.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), PREFERENCES_SIZE)),
                    ..Default::default()
                },
                |ui| window_contents(ui, &mut app),
            );
            output.textures_delta.clear();
            for key in nav_keys.iter().chain(general_keys.iter()) {
                let text = crate::i18n::tr_key(key);
                assert_eq!(
                    text_rows(&output.shapes, &text),
                    Some(1),
                    "Wrapped or missing {key:?} ({text:?}) in {language:?} ({theme:?})"
                );
            }

            app.settings.settings_window.page = SettingsPage::Remote;
            let mut output = context.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), PREFERENCES_SIZE)),
                    ..Default::default()
                },
                |ui| window_contents(ui, &mut app),
            );
            output.textures_delta.clear();
            for key in remote_keys {
                let text = crate::i18n::tr_key(key);
                assert_eq!(
                    text_rows(&output.shapes, &text),
                    Some(1),
                    "Wrapped or missing {key:?} ({text:?}) in {language:?} ({theme:?})"
                );
            }
        }
    }
    crate::i18n::activate_english();
}
