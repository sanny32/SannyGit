use super::*;
use crate::app::AiConnectionStatus;
use crate::llm::{Config, SubscriptionProvider};
use crate::models::Repository;
use crate::theme::ThemeChoice;
use eframe::egui::{
    self, epaint::ClippedShape, Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect,
    Vec2,
};

fn repository(path: &str) -> Repository {
    Repository {
        name: "Project".into(),
        path: path.into(),
    }
}

fn open_repository(app: &mut SannyGitApp, path: &str) {
    app.repository_list.repositories = vec![repository(path)];
    app.repository_list.selected_repository = 0;
    app.branches.current_branch = "main".into();
}

#[test]
fn rendering_status_bar_does_not_check_saved_provider_sessions() {
    for provider in [SubscriptionProvider::ChatGpt, SubscriptionProvider::Copilot] {
        let context = Context::default();
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        open_repository(&mut app, "/project");
        app.settings.llm_config.chatgpt_subscription = true;
        app.settings.llm_config.subscription_provider = provider;

        let reads = crate::llm::CREDENTIAL_READS.with(|reads| reads.get());
        context
            .run_ui(RawInput::default(), |ui| show(ui, &mut app))
            .textures_delta
            .clear();
        assert_eq!(
            crate::llm::CREDENTIAL_READS.with(|reads| reads.get()),
            reads
        );

        assert!(matches!(
            app.settings.settings_window.chatgpt_status,
            AiConnectionStatus::Unknown
        ));
        assert!(matches!(
            app.settings.settings_window.copilot_status,
            AiConnectionStatus::Unknown
        ));
        assert!(connection_indicator(&app).is_none());
    }
}

#[test]
fn signed_out_provider_is_absent_from_the_status_bar() {
    let context = Context::default();
    crate::theme::install_fonts(&context);
    egui_extras::install_image_loaders(&context);
    ThemeChoice::Light.apply(&context);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    open_repository(&mut app, r"D:\repositories\example");
    app.settings.llm_config.chatgpt_subscription = true;
    app.settings.llm_config.subscription_provider = SubscriptionProvider::Copilot;
    app.settings.settings_window.copilot_status = AiConnectionStatus::SignedOut;
    let mut output = context.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(980.0, 220.0))),
            ..Default::default()
        },
        |ui| show(ui, &mut app),
    );
    output.textures_delta.clear();
    assert!(context
        .read_response(egui::Id::unique("status.provider"))
        .is_none());
}

#[test]
fn indicator_follows_the_saved_provider_for_the_open_repository() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.settings.llm_config.chatgpt_subscription = true;
    app.settings.llm_config.subscription_provider = SubscriptionProvider::Copilot;
    assert!(connection_indicator(&app).is_none());

    open_repository(&mut app, "/project");
    let copilot = Some((Icon::GitHub, "GitHub Copilot".into()));
    let reads = crate::llm::CREDENTIAL_READS.with(|reads| reads.get());
    for status in [
        AiConnectionStatus::Unknown,
        AiConnectionStatus::Checking,
        AiConnectionStatus::SignedOut,
        AiConnectionStatus::ChangingSession { sign_in: true },
        AiConnectionStatus::Failed,
    ] {
        app.settings.settings_window.copilot_status = status;
        app.settings.settings_window.chatgpt_status = AiConnectionStatus::Connected;
        assert_eq!(connection_indicator(&app), None);
    }
    app.settings.settings_window.copilot_status = AiConnectionStatus::Connected;
    assert_eq!(connection_indicator(&app), copilot);
    assert_eq!(
        crate::llm::CREDENTIAL_READS.with(|reads| reads.get()),
        reads
    );

    app.settings.llm_config.subscription_provider = SubscriptionProvider::ChatGpt;
    app.settings.settings_window.chatgpt_status = AiConnectionStatus::SignedOut;
    app.settings.settings_window.copilot_status = AiConnectionStatus::Connected;
    assert_eq!(connection_indicator(&app), None);
    app.settings.settings_window.chatgpt_status = AiConnectionStatus::Connected;
    assert_eq!(
        connection_indicator(&app),
        Some((Icon::OpenAi, "OpenAI (ChatGPT)".into()))
    );

    app.settings.repository_llm_configs.insert(
        "/project".into(),
        Config {
            endpoint: "http://localhost:11434/v1/chat/completions".into(),
            model: String::new(),
            api_key: "repo-key".into(),
            ..Config::default()
        },
    );
    assert_eq!(
        connection_indicator(&app),
        Some((Icon::OpenAi, "OpenAI (ChatGPT)".into()))
    );
}

#[test]
fn indicator_keeps_the_applied_connection_until_settings_are_saved() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    open_repository(&mut app, "/project");
    app.settings.llm_config.chatgpt_subscription = true;
    app.settings.llm_config.subscription_provider = SubscriptionProvider::Copilot;
    app.settings.settings_window.copilot_status = AiConnectionStatus::Connected;
    let applied = Some((Icon::GitHub, "GitHub Copilot".into()));
    assert_eq!(connection_indicator(&app), applied);

    app.open_repository_llm_settings();
    app.settings.settings_window.llm.config.chatgpt_subscription = false;
    app.settings.settings_window.llm.config.endpoint =
        "http://localhost:1234/v1/chat/completions".into();
    app.settings.settings_window.llm.config.model = "google/gemma-4-e2b".into();
    app.sync_global_ai_connection_from_draft();
    app.settings.settings_window.llm_repositories.insert(
        "/project".into(),
        crate::app::LlmSettings {
            config: Config {
                endpoint: "http://localhost:1234/v1/chat/completions".into(),
                model: "google/gemma-4-e2b".into(),
                ..Config::default()
            },
            ..Default::default()
        },
    );
    assert!(!app.settings.llm_config.chatgpt_subscription);
    assert_eq!(connection_indicator(&app), applied);

    app.settings.settings_window.llm.config.chatgpt_subscription = true;
    app.settings
        .settings_window
        .llm
        .config
        .subscription_provider = SubscriptionProvider::ChatGpt;
    app.settings.settings_window.chatgpt_status = AiConnectionStatus::Connected;
    app.sync_global_ai_connection_from_draft();
    assert_eq!(
        app.settings.llm_config.subscription_provider,
        SubscriptionProvider::ChatGpt
    );
    assert_eq!(connection_indicator(&app), applied);

    app.discard_unsaved_global_ai_connection();
    assert!(app.settings.llm_config.chatgpt_subscription);
    assert_eq!(
        app.settings.llm_config.subscription_provider,
        SubscriptionProvider::Copilot
    );
    assert_eq!(connection_indicator(&app), applied);

    app.open_repository_llm_settings();
    app.settings.settings_window.llm.config.chatgpt_subscription = false;
    app.sync_global_ai_connection_from_draft();
    app.settings.repository_llm_configs.insert(
        "/project".into(),
        Config {
            endpoint: "http://localhost:1234/v1/chat/completions".into(),
            model: "google/gemma-4-e2b".into(),
            ..Config::default()
        },
    );
    assert_eq!(connection_indicator(&app), applied);
    app.commit_global_ai_connection_session();
    assert_eq!(
        connection_indicator(&app),
        Some((Icon::Code, "LM Studio (local) (google/gemma-4-e2b)".into()))
    );
}

#[test]
fn indicator_shows_the_saved_api_provider_without_reading_the_key() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    open_repository(&mut app, "/project");
    let reads = crate::llm::CREDENTIAL_READS.with(|reads| reads.get());
    assert!(app.settings.llm_config.api_key.is_empty());
    assert_eq!(
        connection_indicator(&app),
        Some((Icon::Code, "OpenAI (gpt-4.1-mini)".into()))
    );
    assert_eq!(
        crate::llm::CREDENTIAL_READS.with(|reads| reads.get()),
        reads
    );

    app.settings.llm_config.api_key = "  ".into();
    assert_eq!(
        connection_indicator(&app),
        Some((Icon::Code, "OpenAI (gpt-4.1-mini)".into()))
    );

    app.settings.llm_config.endpoint = "https://api.kimi.ai/coding/v1/chat/completions".into();
    app.settings.llm_config.model = "kimi-for-coding".into();
    assert_eq!(
        connection_indicator(&app),
        Some((Icon::Code, "Kimi (kimi-for-coding)".into()))
    );

    app.settings.llm_config.endpoint = "http://127.0.0.1:1234/v1/chat/completions".into();
    app.settings.llm_config.model.clear();
    assert_eq!(
        connection_indicator(&app),
        Some((Icon::Code, "OpenAI-compatible API".into()))
    );

    app.settings.llm_config.endpoint = "http://localhost:11434/v1/chat/completions".into();
    assert_eq!(
        connection_indicator(&app),
        Some((Icon::Code, "Ollama (local)".into()))
    );

    app.settings.llm_config.api_key.clear();
    app.settings.llm_config.endpoint = crate::llm::DEFAULT_ENDPOINT.into();
    app.settings.llm_config.model = crate::llm::DEFAULT_MODEL.into();
    app.settings.repository_llm_configs.insert(
        "/project".into(),
        Config {
            endpoint: "https://api.example.test/v1/chat/completions".into(),
            model: "custom-model".into(),
            api_key: Default::default(),
            ..Config::default()
        },
    );
    assert_eq!(
        connection_indicator(&app),
        Some((Icon::Code, "OpenAI-compatible API (custom-model)".into()))
    );

    app.repository_list.repositories.push(repository("/other"));
    app.repository_list.selected_repository = 1;
    assert_eq!(
        connection_indicator(&app),
        Some((Icon::Code, "OpenAI (gpt-4.1-mini)".into()))
    );
}

fn text_rect(shapes: &[ClippedShape], expected: &str) -> Rect {
    shapes
        .iter()
        .find_map(|shape| {
            let egui::Shape::Text(text) = &shape.shape else {
                return None;
            };
            (text.galley.job.text == expected).then(|| {
                text.galley
                    .rect
                    .translate(text.pos.to_vec2())
                    .intersect(shape.clip_rect)
            })
        })
        .unwrap_or_else(|| panic!("Missing {expected}"))
}

#[test]
fn saved_provider_icon_sits_to_the_right_of_the_path() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let context = Context::default();
        crate::theme::install_fonts(&context);
        egui_extras::install_image_loaders(&context);
        theme.apply(&context);
        let mut app = SannyGitApp::with_theme(theme);
        let path = r"D:\repositories\example".to_owned();
        open_repository(&mut app, &path);
        app.settings.llm_config.chatgpt_subscription = true;
        app.settings.llm_config.subscription_provider = SubscriptionProvider::Copilot;
        app.settings.settings_window.copilot_status = AiConnectionStatus::Connected;
        let size = Vec2::new(980.0, 220.0);
        let mut output = context.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                ..Default::default()
            },
            |ui| show(ui, &mut app),
        );
        let path_rect = text_rect(&output.shapes, &path);
        let icon = context
            .read_response(egui::Id::unique("status.provider"))
            .unwrap_or_else(|| panic!("Saved provider icon missing in {theme:?}"));
        assert!(
            icon.rect.left() + 1.0 >= path_rect.right(),
            "{theme:?}: icon {:?} should follow path {path_rect:?}",
            icon.rect
        );
        assert!(
            (icon.rect.width() - 16.0).abs() < 0.5 && (icon.rect.height() - 16.0).abs() < 0.5,
            "{theme:?}: provider indicator should be a single unified icon with AI badge: {:?}",
            icon.rect
        );
        assert!(icon.rect.center().y > size.y - 26.0);
        output.textures_delta.clear();
    }
}

#[test]
fn provider_icon_opens_repository_settings_only_when_they_override_the_application() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    open_repository(&mut app, "/project");
    open_ai_settings(&mut app);
    assert!(app.settings.settings_window.open);
    assert_eq!(app.settings.settings_window.page, SettingsPage::Llm);
    assert!(app.settings.settings_window.llm_repository.is_none());

    app.settings
        .repository_llm_instructions
        .insert("/project".into(), "Project instructions".into());
    open_ai_settings(&mut app);
    assert_eq!(
        app.settings.settings_window.llm_repository.as_deref(),
        Some("/project")
    );
    assert_eq!(app.settings.settings_window.page, SettingsPage::Llm);

    app.settings.repository_llm_instructions.clear();
    app.settings.repository_llm_configs.insert(
        "/other".into(),
        Config {
            model: "repo-model".into(),
            ..Config::default()
        },
    );
    open_ai_settings(&mut app);
    assert!(app.settings.settings_window.llm_repository.is_none());

    app.repository_list.repositories.push(repository("/other"));
    app.repository_list.selected_repository = 1;
    open_ai_settings(&mut app);
    assert_eq!(
        app.settings.settings_window.llm_repository.as_deref(),
        Some("/other")
    );
}

#[test]
fn clicking_the_provider_icon_opens_ai_settings() {
    let context = Context::default();
    crate::theme::install_fonts(&context);
    egui_extras::install_image_loaders(&context);
    ThemeChoice::Light.apply(&context);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    open_repository(&mut app, r"D:\repositories\example");
    app.settings.llm_config.chatgpt_subscription = true;
    app.settings.llm_config.subscription_provider = SubscriptionProvider::Copilot;
    app.settings.settings_window.copilot_status = AiConnectionStatus::Connected;
    let size = Vec2::new(980.0, 220.0);
    let render = |app: &mut SannyGitApp, events| {
        let mut output = context.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ui| show(ui, app),
        );
        output.textures_delta.clear();
        output
    };
    render(&mut app, vec![]);
    let target = context
        .read_response(egui::Id::unique("status.provider"))
        .expect("Provider icon")
        .rect
        .center();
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
    assert!(app.settings.settings_window.open);
    assert_eq!(app.settings.settings_window.page, SettingsPage::Llm);
    assert!(app.settings.settings_window.llm_repository.is_none());
}

fn text_rects(shapes: &[ClippedShape], expected: &str) -> Vec<Rect> {
    shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.job.text == expected => {
                Some(Rect::from_min_size(text.pos, text.galley.size()))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn operation_cancel_follows_the_message_in_the_status_bar() {
    use crate::theme::{InterfaceStyle, ThemeChoice};
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };

    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for style in [InterfaceStyle::Classic, InterfaceStyle::Modern] {
            for size in [Vec2::new(1100.0, 700.0), Vec2::new(1400.0, 900.0)] {
                let ctx = Context::default();
                crate::theme::install_fonts(&ctx);
                theme.apply(&ctx);
                theme.apply_style(&ctx, style);
                let mut app = SannyGitApp::with_theme(theme);
                app.settings.interface_style = style;
                app.repository_list.repositories.push(Repository {
                    name: "Test".into(),
                    path: "D:/repositories/example".into(),
                });
                app.repository_list.selected_repository = 0;
                app.branches.current_branch = "main".into();
                app.workspace.status = "Syncing with remote…".into();
                app.workspace.background_progress_only = true;
                app.manager.cancel = Some(Arc::new(AtomicBool::new(false)));

                let render = |app: &mut SannyGitApp, events: Vec<Event>| {
                    let mut output = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                            events,
                            ..Default::default()
                        },
                        |ui| crate::ui::show(ui, app),
                    );
                    output.textures_delta.clear();
                    output
                };

                let output = render(&mut app, vec![]);
                let messages = text_rects(&output.shapes, "Syncing with remote…");
                assert_eq!(
                    messages.len(),
                    1,
                    "Status should appear only in the status bar in {theme:?} {style:?} at {size:?}"
                );
                let status_message = messages[0];
                let cancel = ctx
                    .data(|data| data.get_temp::<Rect>(super::operation_cancel_id()))
                    .unwrap_or_else(|| {
                        panic!("Cancel cross missing in {theme:?} {style:?} at {size:?}")
                    });
                let window = Rect::from_min_size(Pos2::ZERO, size).expand(2.0);
                assert!(
                    window.contains_rect(cancel),
                    "Cancel cross {cancel:?} leaves the {size:?} window"
                );
                let gap = cancel.left() - status_message.right();
                assert!(
                    (CANCEL_MESSAGE_GAP - 2.0..CANCEL_MESSAGE_GAP + 6.0).contains(&gap),
                    "Expected about {CANCEL_MESSAGE_GAP}px between the message and cancel in {theme:?} {style:?} at {size:?}: message {status_message:?} cancel {cancel:?} gap {gap}"
                );
                assert!(
                    (cancel.center().y - status_message.center().y).abs() < 6.0,
                    "Cross left the status row"
                );
                assert!(status_message.top() > size.y - 40.0);
                let bar_top = size.y - HEIGHT;
                let bar_bottom = size.y;
                let edge = BORDER_WIDTH + CANCEL_EDGE_GAP;
                assert!(
                    cancel.top() >= bar_top + edge - 1.0,
                    "Cancel touches the top border in {theme:?} {style:?} at {size:?}: {cancel:?}"
                );
                assert!(
                    cancel.bottom() <= bar_bottom - edge + 1.0,
                    "Cancel touches the bottom border in {theme:?} {style:?} at {size:?}: {cancel:?}"
                );
                let disc = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Circle(circle)
                            if circle.center.distance(cancel.center()) < 1.0
                                && (circle.radius - CANCEL_DIAMETER * 0.5).abs() < 0.5 =>
                        {
                            Some(*circle)
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| {
                        panic!("Cancel disc missing in {theme:?} {style:?} at {size:?}")
                    });
                assert!(
                    disc.center.y - disc.radius >= bar_top + edge - 1.0
                        && disc.center.y + disc.radius <= bar_bottom - edge + 1.0,
                    "Cancel disc touches the status-bar border: {disc:?}"
                );
                let settings = text_rects(&output.shapes, "Settings")
                    .into_iter()
                    .min_by(|left, right| left.top().total_cmp(&right.top()))
                    .expect("Settings in toolbar");
                assert!(
                    settings.bottom() + 20.0 < cancel.top(),
                    "Cancel should not sit beside Settings: settings {settings:?}, cancel {cancel:?}"
                );

                let pointer = cancel.center();
                for pressed in [true, false] {
                    render(
                        &mut app,
                        vec![
                            Event::PointerMoved(pointer),
                            Event::PointerButton {
                                pos: pointer,
                                button: PointerButton::Primary,
                                pressed,
                                modifiers: Modifiers::NONE,
                            },
                        ],
                    );
                }
                assert!(
                    app.manager
                        .cancel
                        .as_ref()
                        .is_some_and(|cancel| cancel.load(Ordering::Relaxed)),
                    "Clicking the cross did not cancel"
                );
                assert_eq!(app.workspace.status, "Cancelling operation…");

                app.manager.cancel = Some(Arc::new(AtomicBool::new(false)));
                app.workspace.background_progress_only = true;
                app.workspace.status = "Pull in progress…".repeat(12);
                let output = render(&mut app, vec![]);
                let messages =
                    text_rects(&output.shapes, &crate::i18n::tr_msg(&app.workspace.status));
                assert_eq!(messages.len(), 1);
                let cancel = ctx
                    .data(|data| data.get_temp::<Rect>(super::operation_cancel_id()))
                    .expect("Cancel stays after a long status");
                let gap = cancel.left() - messages[0].right();
                assert!(
                    (CANCEL_MESSAGE_GAP - 2.0..CANCEL_MESSAGE_GAP + 6.0).contains(&gap),
                    "Long status lost the gap before cancel: message {:?} cancel {cancel:?} gap {gap}",
                    messages[0]
                );
                assert!(window.contains_rect(cancel));

                app.manager.cancel = None;
                app.workspace.background_progress_only = false;
                app.workspace.status = "Idle".into();
                let output = render(&mut app, vec![]);
                assert!(text_rects(&output.shapes, "Syncing with remote…").is_empty());
                let idle = text_rects(&output.shapes, &crate::i18n::tr_msg("Idle"));
                assert_eq!(idle.len(), 1);
                assert_eq!(idle[0].center().y, status_message.center().y);
            }
        }
    }
}

fn icon_rects(shapes: &[ClippedShape], bar_top: f32) -> Vec<Rect> {
    let mut rects: Vec<Rect> = shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Mesh(mesh) if mesh.texture_id != egui::TextureId::default() => {
                let rect = mesh.calc_bounds();
                (rect.top() >= bar_top - 1.0
                    && (rect.width() - 14.0).abs() < 1.5
                    && (rect.height() - 14.0).abs() < 1.5)
                    .then_some(rect)
            }
            egui::Shape::Rect(rect_shape)
                if rect_shape.fill_texture_id() != egui::TextureId::default() =>
            {
                let rect = rect_shape.rect;
                (rect.top() >= bar_top - 1.0
                    && (rect.width() - 14.0).abs() < 1.5
                    && (rect.height() - 14.0).abs() < 1.5)
                    .then_some(rect)
            }
            _ => None,
        })
        .collect();
    rects.sort_by(|left, right| left.left().total_cmp(&right.left()));
    rects
}

#[test]
fn repository_path_and_folder_icon_are_vertically_centered_on_the_right() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let context = Context::default();
        crate::theme::install_fonts(&context);
        egui_extras::install_image_loaders(&context);
        theme.apply(&context);
        let mut app = SannyGitApp::with_theme(theme);
        let path = "D:/Work/NaftaSimulator".to_owned();
        open_repository(&mut app, &path);
        app.workspace.status = "Idle".into();
        let size = Vec2::new(1100.0, 220.0);
        let bar_top = size.y - HEIGHT;
        let bar_center_y = size.y - HEIGHT * 0.5;

        let mut output = context.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                ..Default::default()
            },
            |ui| crate::ui::show(ui, &mut app),
        );
        output.textures_delta.clear();
        // Second frame ensures SVG image loaders have textures ready.
        let mut output = context.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                ..Default::default()
            },
            |ui| crate::ui::show(ui, &mut app),
        );

        let branch_rect = text_rect(&output.shapes, "main");
        let path_rect = text_rect(&output.shapes, &path);
        let status_rect = text_rect(&output.shapes, &crate::i18n::tr_msg("Idle"));
        let icons = icon_rects(&output.shapes, bar_top);
        assert!(
            icons.len() >= 2,
            "{theme:?}: expected branch and folder icons, got {icons:?}"
        );
        let branch_icon = icons[0];
        let folder_icon = icons[1];

        assert!(
            (path_rect.center().y - branch_rect.center().y).abs() < 0.5,
            "{theme:?}: path {path_rect:?} should match branch {branch_rect:?} vertically"
        );
        assert!(
            (folder_icon.center().y - branch_icon.center().y).abs() < 0.5,
            "{theme:?}: folder icon {folder_icon:?} should match branch icon {branch_icon:?} vertically"
        );
        assert!(
            (folder_icon.center().y - bar_center_y).abs() <= 1.0,
            "{theme:?}: folder icon {folder_icon:?} should be centered in bar (y={bar_center_y})"
        );
        assert!(
            (path_rect.center().y - bar_center_y).abs() <= 1.5,
            "{theme:?}: path {path_rect:?} should be centered in bar (y={bar_center_y})"
        );
        assert!(
            folder_icon.right() <= path_rect.left() + 0.5
                && path_rect.left() - folder_icon.right() <= 8.0,
            "{theme:?}: folder icon {folder_icon:?} should sit immediately left of path {path_rect:?}"
        );
        assert!(
            folder_icon.left() > status_rect.right(),
            "{theme:?}: repository chip ({folder_icon:?}) should sit right of status ({status_rect:?})"
        );
        let right_edge = context
            .read_response(egui::Id::unique("status.provider"))
            .map_or(size.x, |provider| provider.rect.left());
        assert!(
            right_edge - path_rect.right() < 24.0,
            "{theme:?}: path {path_rect:?} should sit near the right edge {right_edge}"
        );
        output.textures_delta.clear();

        // Without provider icon and with a long path, truncation stays within 45% width and centered.
        app.settings.llm_config.chatgpt_subscription = true;
        app.settings.llm_config.subscription_provider = SubscriptionProvider::Copilot;
        app.settings.settings_window.copilot_status = AiConnectionStatus::SignedOut;
        let long_path =
            "D:/Work/".to_owned() + &"VeryLongDirectoryName/".repeat(8) + "NaftaSimulator";
        open_repository(&mut app, &long_path);
        let mut output = context.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                ..Default::default()
            },
            |ui| crate::ui::show(ui, &mut app),
        );
        let long_icons = icon_rects(&output.shapes, bar_top);
        assert_eq!(
            long_icons.len(),
            2,
            "{theme:?}: expected branch and folder icons without provider, got {long_icons:?}"
        );
        let long_branch_icon = long_icons[0];
        let long_folder_icon = long_icons[1];
        let long_path_rect = text_rect(&output.shapes, &long_path);
        let long_status_rect = text_rect(&output.shapes, &crate::i18n::tr_msg("Idle"));
        assert!(
            (long_folder_icon.center().y - long_branch_icon.center().y).abs() < 0.5,
            "{theme:?}: truncated folder icon {long_folder_icon:?} should match branch icon {long_branch_icon:?}"
        );
        assert!(
            (long_path_rect.center().y - bar_center_y).abs() <= 1.5,
            "{theme:?}: truncated path {long_path_rect:?} should stay centered in bar (y={bar_center_y})"
        );
        assert!(
            long_folder_icon.right() <= long_path_rect.left() + 0.5
                && long_path_rect.left() - long_folder_icon.right() <= 8.0,
            "{theme:?}: truncated folder icon {long_folder_icon:?} should sit immediately left of path {long_path_rect:?}"
        );
        assert!(
            long_folder_icon.left() > long_status_rect.right(),
            "{theme:?}: truncated repository chip should sit right of status"
        );
        assert!(
            long_path_rect.width() <= size.x * 0.45,
            "{theme:?}: truncated path width {} should not exceed 45% of bar width {}",
            long_path_rect.width(),
            size.x
        );
        assert!(
            size.x - long_path_rect.right() < 20.0,
            "{theme:?}: truncated path {long_path_rect:?} should sit near the right edge {}",
            size.x
        );
        output.textures_delta.clear();
    }
}
