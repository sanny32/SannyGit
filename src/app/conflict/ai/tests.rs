use crate::{
    app::{conflict::Dialog, AiConnectionStatus, SannyGitApp},
    conflict::{self, Action},
    git,
    llm::{Config, SubscriptionProvider, TokenUsage},
    models::Repository,
    test_support::{TempRepo, SYSTEM_GIT},
    theme::ThemeChoice,
};
use serde_json::json;
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    sync::Arc,
    time::{Duration, Instant},
};

fn conflicted_app() -> (TempRepo, SannyGitApp) {
    let repo = TempRepo::new();
    repo.write("file.txt", "start\nbase\nend\n");
    repo.git(&["add", "file.txt"]);
    repo.git(&["commit", "-m", "base"]);
    repo.git(&["checkout", "-b", "incoming"]);
    repo.write("file.txt", "start\ntheirs\nend\n");
    repo.git(&["add", "file.txt"]);
    repo.git(&["commit", "-m", "incoming"]);
    repo.git(&["checkout", "main"]);
    repo.write("file.txt", "start\nours\nend\n");
    repo.git(&["add", "file.txt"]);
    repo.git(&["commit", "-m", "ours"]);
    assert!(git::run(
        &SYSTEM_GIT,
        &repo.0,
        &["-c", "merge.conflictStyle=diff3", "merge", "incoming"],
    )
    .is_err());

    let review = conflict::prepare(&SYSTEM_GIT, &repo.0, "file.txt", Action::Edit).unwrap();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = vec![Repository {
        name: "repo".into(),
        path: repo.0.to_string_lossy().into_owned(),
    }];
    app.repository_list.selected_repository = 0;
    app.branches.current_branch = "main".into();
    let mut dialog = Dialog::new(repo.0.clone(), "file.txt".into(), Action::Edit);
    dialog.set_review(Arc::new(review));
    app.dialogs.conflict_dialog = Some(dialog);
    (repo, app)
}

fn spawn_one_shot_server(
    status: u16,
    body: String,
    delay: Duration,
) -> (String, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        let Ok((mut socket, _)) = listener.accept() else {
            return;
        };
        let _ = socket.set_read_timeout(Some(Duration::from_secs(5)));
        let mut reader = BufReader::new(&mut socket);
        let mut length = 0usize;
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                break;
            }
            if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                length = value.trim().parse::<usize>().unwrap_or(0);
            }
        }
        let mut raw = vec![0u8; length];
        let _ = reader.read_exact(&mut raw);
        if !delay.is_zero() {
            std::thread::sleep(delay);
        }
        let _ = write!(
            socket,
            "HTTP/1.1 {status} Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
    });
    (format!("http://{address}/v1"), handle)
}

fn wait_for_conflict_ai(app: &mut SannyGitApp) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while app.tasks.conflict_ai_worker.is_some() {
        app.poll_conflict_ai();
        assert!(Instant::now() < deadline, "timed out waiting for AI Solver");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn blocker_reflects_provider_configuration_and_dialog_state() {
    let (_repo, mut app) = conflicted_app();

    // Unconfigured cloud API without stored or session key (assuming env var unset).
    app.settings.llm_config = Config {
        endpoint: "https://api.openai.com/v1".into(),
        model: "gpt-4.1-mini".into(),
        store_api_key: false,
        api_key: Default::default(),
        ..Config::default()
    };
    if std::env::var_os("SANNYGIT_LLM_API_KEY").is_none() {
        assert_eq!(
            app.conflict_ai_solver_blocker(),
            Some("Configure an AI provider in Settings → AI.")
        );
    }

    // Empty model disables AI Solver even on local endpoints.
    app.settings.llm_config = Config {
        endpoint: "http://127.0.0.1:1234/v1".into(),
        model: String::new(),
        store_api_key: false,
        ..Config::default()
    };
    assert_eq!(
        app.conflict_ai_solver_blocker(),
        Some("Configure an AI provider in Settings → AI.")
    );

    // Local endpoint with a model is enabled without an API key.
    app.settings.llm_config.model = "local-model".into();
    assert_eq!(app.conflict_ai_solver_blocker(), None);

    // Base Changes view disables AI Solver.
    app.dialogs.conflict_dialog.as_mut().unwrap().toggle_base();
    assert_eq!(
        app.conflict_ai_solver_blocker(),
        Some("Return from Base Changes before running AI Solver.")
    );
    app.dialogs.conflict_dialog.as_mut().unwrap().toggle_base();
    assert_eq!(app.conflict_ai_solver_blocker(), None);

    // Subscription mode checks connection status without touching keychain.
    app.settings.llm_config.chatgpt_subscription = true;
    app.settings.llm_config.subscription_provider = SubscriptionProvider::ChatGpt;
    app.settings.settings_window.chatgpt_status = AiConnectionStatus::Checking;
    assert_eq!(
        app.conflict_ai_solver_blocker(),
        Some("Checking AI connection…")
    );
    app.settings.settings_window.chatgpt_status = AiConnectionStatus::SignedOut;
    assert_eq!(
        app.conflict_ai_solver_blocker(),
        Some("Configure an AI provider in Settings → AI.")
    );
    app.settings.settings_window.chatgpt_status = AiConnectionStatus::Connected;
    assert_eq!(app.conflict_ai_solver_blocker(), None);

    // Resolving all blocks disables AI Solver.
    app.dialogs
        .conflict_dialog
        .as_mut()
        .unwrap()
        .take_conflict(0, 0);
    assert_eq!(
        app.conflict_ai_solver_blocker(),
        Some("No unresolved conflicts remain.")
    );
}

#[test]
fn solve_conflict_with_ai_applies_draft_only_without_modifying_disk_or_commit_last_tokens() {
    let (repo, mut app) = conflicted_app();
    let on_disk_before = fs::read_to_string(repo.0.join("file.txt")).unwrap();
    let commit_tokens = TokenUsage {
        input: 10,
        output: 5,
        total: 15,
    };
    app.workspace.commit.last_generation_tokens = Some(commit_tokens);

    let body = json!({
        "model": "local-solver",
        "choices": [{
            "message": {
                "content": r#"{"resolutions":[{"id":0,"content":"ours\ntheirs\n"}]}"#
            }
        }],
        "usage": {
            "prompt_tokens": 80,
            "completion_tokens": 20,
            "total_tokens": 100
        }
    })
    .to_string();
    let (endpoint, server) = spawn_one_shot_server(200, body, Duration::ZERO);
    app.settings.llm_config = Config {
        endpoint,
        model: "local-solver".into(),
        store_api_key: false,
        ..Config::default()
    };

    app.dialogs.conflict_dialog.as_mut().unwrap().last_ai_tokens = Some(TokenUsage {
        input: 1,
        output: 1,
        total: 2,
    });
    app.solve_conflict_with_ai();
    assert!(app.busy());
    assert!(app.dialogs.conflict_dialog.as_ref().unwrap().ai_solving);
    assert!(app
        .dialogs
        .conflict_dialog
        .as_ref()
        .unwrap()
        .last_ai_tokens
        .is_none());
    wait_for_conflict_ai(&mut app);
    server.join().unwrap();

    assert!(!app.busy());
    assert!(app.workspace.error.is_none());
    let dialog = app.dialogs.conflict_dialog.as_ref().unwrap();
    assert!(!dialog.ai_solving);
    assert_eq!(dialog.draft.as_deref(), Some("start\nours\ntheirs\nend\n"));
    assert!(dialog.dirty());
    assert!(dialog.ready());
    assert_eq!(
        dialog.ai_status.as_deref(),
        Some("AI draft applied. Review and save when ready.")
    );
    assert_eq!(
        dialog.last_ai_tokens,
        Some(TokenUsage {
            input: 80,
            output: 20,
            total: 100,
        })
    );
    // Token usage totals updated, commit panel's last_generation_tokens preserved.
    assert_eq!(app.session_generation_tokens(), 100);
    assert_eq!(app.settings.llm_usage.total.total, 100);
    assert_eq!(
        app.workspace.commit.last_generation_tokens,
        Some(commit_tokens)
    );
    // Working tree file on disk and Git index are untouched (no silent auto-stage).
    assert_eq!(
        fs::read_to_string(repo.0.join("file.txt")).unwrap(),
        on_disk_before
    );
    let status =
        git::text(git::run(&SYSTEM_GIT, &repo.0, &["status", "--porcelain"]).unwrap()).unwrap();
    assert!(status.starts_with("UU file.txt"));
}

#[test]
fn solve_conflict_with_ai_error_shows_modal_and_preserves_existing_draft() {
    let (_repo, mut app) = conflicted_app();
    let dialog = app.dialogs.conflict_dialog.as_mut().unwrap();
    dialog.begin_draft(0);
    dialog
        .draft
        .as_mut()
        .unwrap()
        .insert_str(0, "// user note\n");
    dialog.draft_text_changed();
    let existing_draft = dialog.draft.clone().unwrap();

    let (endpoint, server) = spawn_one_shot_server(
        500,
        r#"{"error":{"message":"internal failure"}}"#.into(),
        Duration::ZERO,
    );
    app.settings.llm_config = Config {
        endpoint,
        model: "local-solver".into(),
        store_api_key: false,
        ..Config::default()
    };

    app.dialogs.conflict_dialog.as_mut().unwrap().last_ai_tokens = Some(TokenUsage {
        input: 9,
        output: 9,
        total: 18,
    });
    app.solve_conflict_with_ai();
    wait_for_conflict_ai(&mut app);
    server.join().unwrap();

    assert!(app
        .workspace
        .error
        .as_deref()
        .is_some_and(|e| e.contains("HTTP 500")));
    let dialog = app.dialogs.conflict_dialog.as_ref().unwrap();
    assert!(!dialog.ai_solving);
    assert!(dialog.last_ai_tokens.is_none());
    assert_eq!(dialog.draft.as_deref(), Some(existing_draft.as_str()));
}

#[test]
fn cancel_conflict_ai_solver_aborts_and_discards_late_response() {
    let (_repo, mut app) = conflicted_app();
    let body = json!({
        "choices": [{
            "message": {
                "content": r#"{"resolutions":[{"id":0,"content":"late\n"}]}"#
            }
        }]
    })
    .to_string();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (accepted_tx, accepted_rx) = std::sync::mpsc::channel();
    let server = std::thread::spawn(move || {
        let Ok((mut socket, _)) = listener.accept() else {
            return;
        };
        let _ = accepted_tx.send(());
        let _ = socket.set_read_timeout(Some(Duration::from_secs(5)));
        let mut reader = BufReader::new(&mut socket);
        let mut length = 0usize;
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                break;
            }
            if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                length = value.trim().parse::<usize>().unwrap_or(0);
            }
        }
        let mut raw = vec![0u8; length];
        let _ = reader.read_exact(&mut raw);
        std::thread::sleep(Duration::from_millis(200));
        let _ = write!(
            socket,
            "HTTP/1.1 200 Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
    });
    app.settings.llm_config = Config {
        endpoint: format!("http://{address}/v1"),
        model: "local-solver".into(),
        store_api_key: false,
        ..Config::default()
    };

    app.solve_conflict_with_ai();
    assert!(app.busy());
    accepted_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("worker did not connect to mock server");
    app.cancel_conflict_ai_solver();
    assert!(!app.busy());
    assert!(!app.dialogs.conflict_dialog.as_ref().unwrap().ai_solving);
    assert_eq!(app.workspace.status, "AI conflict resolution cancelled");
    server.join().unwrap();
    app.poll_conflict_ai();
    assert!(app
        .dialogs
        .conflict_dialog
        .as_ref()
        .unwrap()
        .draft
        .is_none());
}

#[test]
fn conflict_solver_toolbar_renders_ai_solver_and_progress_cancel_in_both_themes() {
    use eframe::egui::{Context, Pos2, RawInput, Rect, Shape, Vec2};

    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let (_repo, mut app) = conflicted_app();
        app.settings.theme = theme;
        app.settings.llm_config = Config {
            endpoint: "http://127.0.0.1:1234/v1".into(),
            model: "local-solver".into(),
            store_api_key: false,
            ..Config::default()
        };
        let ctx = Context::default();
        ctx.set_embed_viewports(true);
        egui_extras::install_image_loaders(&ctx);
        crate::theme::install_fonts(&ctx);
        theme.select(&ctx, false);

        let run_frame = |app: &mut SannyGitApp| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 760.0))),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                crate::ui::show(ui, app);
            });
            output.textures_delta.clear();
            output
        };

        let _ = run_frame(&mut app);
        let output = run_frame(&mut app);
        let texts: Vec<String> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Text(text) => Some(text.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        assert!(
            texts.iter().any(|t| t == "AI Solver" || t == "AI"),
            "missing AI Solver button caption in {theme:?} theme: {texts:?}"
        );

        // Simulate in-flight state and verify status bar progress copy renders cleanly.
        app.dialogs.conflict_dialog.as_mut().unwrap().ai_solving = true;
        let busy_output = run_frame(&mut app);
        let busy_texts: Vec<String> = busy_output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Text(text) => Some(text.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        assert!(
            busy_texts
                .iter()
                .any(|t| t.contains("Resolving conflict with AI")),
            "missing AI solving status in {theme:?} theme: {busy_texts:?}"
        );
    }
}
