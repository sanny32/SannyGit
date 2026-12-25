mod credentials;

use super::*;

#[test]
fn llm_config_urls_presets_timeouts_and_parsing() {
    prepare_patch_for_llm_rejects_an_oversized_diff();
    commit_message_language_defaults_and_updates_instructions();
    subscription_provider_defaults_to_chatgpt_and_persists_copilot();
    model_urls_accept_base_and_chat_endpoints();
    model_list_is_sorted_unique_and_validated();
    recognizes_only_loopback_servers_as_local();
    parses_openai_compatible_response();
    formats_token_counts_compactly();
    token_usage_stats_accumulate_and_clear_by_provider_and_repository();
    accepts_base_urls_and_full_chat_completions_endpoints();
    provider_presets_have_unique_endpoints_and_models();
    server_timeouts_default_clamp_and_round_trip();
}

#[test]
fn llm_http_models_local_generation_and_redirect_safety() {
    models_are_loaded_with_optional_auth_and_bounded_responses();
    local_generation_sends_patch_without_auth_and_handles_server_failures();
    redirects_are_not_followed_and_provider_errors_redact_secrets();
}

#[test]
fn llm_cancellation_and_timeout_close_stalled_requests() {
    stalled_request_is_closed(true);
    stalled_request_is_closed(false);
}

fn prepare_patch_for_llm_rejects_an_oversized_diff() {
    let config = Config {
        max_patch_bytes: 32,
        ..Config::default()
    };
    assert_eq!(prepare_patch_for_llm(&config, "ok".into()).unwrap(), "ok");
    assert!(prepare_patch_for_llm(&config, "x".repeat(64)).is_err());
}

fn commit_message_language_defaults_and_updates_instructions() {
    let mut config = Config::default();
    assert_eq!(
        config.commit_message_language,
        CommitMessageLanguage::English
    );
    config.apply_commit_message_language(CommitMessageLanguage::Russian);
    assert!(config.instructions.contains("русском"));
    assert!(config.instructions.contains("60"));
    let restored: Config = serde_json::from_value(json!({})).unwrap();
    assert_eq!(restored.max_patch_bytes, DEFAULT_MAX_PATCH_BYTES);
    assert_eq!(
        restored.commit_message_language,
        CommitMessageLanguage::English
    );
    assert_eq!(
        restored.instructions,
        CommitMessageLanguage::English.instructions()
    );
    assert_eq!(
        serde_json::to_value(CommitMessageLanguage::ChineseSimplified).unwrap(),
        json!("zh-CN")
    );
    assert_eq!(
        serde_json::from_value::<CommitMessageLanguage>(json!("zh-CN")).unwrap(),
        CommitMessageLanguage::ChineseSimplified
    );
}

fn subscription_provider_defaults_to_chatgpt_and_persists_copilot() {
    let config: Config = serde_json::from_value(json!({"chatgpt_subscription": true})).unwrap();
    assert_eq!(config.subscription_provider, SubscriptionProvider::ChatGpt);

    let config = Config {
        subscription_provider: SubscriptionProvider::Copilot,
        endpoint: String::new(),
        model: String::new(),
        ..config
    };
    let saved = serde_json::to_value(&config).unwrap();
    let restored: Config = serde_json::from_value(saved).unwrap();
    assert_eq!(restored, config);
    assert!(restored.validate().is_ok());

    let with_secret = Config {
        api_key: "sk-super-secret-debug-check".into(),
        ..Config::default()
    };
    let debug = format!("{with_secret:?}");
    assert!(!debug.contains("sk-super-secret-debug-check"));
    assert!(debug.contains("[redacted]"));
}

fn model_urls_accept_base_and_chat_endpoints() {
    for endpoint in [
        " https://example.test/coding/v1/ ",
        "https://example.test/coding/v1/chat/completions",
        "https://example.test/coding/v1/chat/completions/",
    ] {
        assert_eq!(
            models_endpoint(endpoint).unwrap(),
            "https://example.test/coding/v1/models"
        );
    }
    assert_eq!(
        models_endpoint("http://localhost:11434/v1").unwrap(),
        "http://localhost:11434/v1/models"
    );
    assert!(models_endpoint("https://example.test/v1/chat/completions?version=1").is_err());
    for endpoint in ["", "invalid", "file:///tmp/models", "ftp://example.test/v1"] {
        assert!(models_endpoint(endpoint).is_err());
    }
}

fn model_list_is_sorted_unique_and_validated() {
    assert_eq!(
        parse_models(&json!({"data": [{"id": "z-model"}, {"id": "a-model"}, {"id": " a-model "}]}))
            .unwrap(),
        ["a-model", "z-model"]
    );
    assert!(parse_models(&json!({"data": []})).unwrap().is_empty());
    for value in [
        json!({}),
        json!({"data": {}}),
        json!({"data": [{"id": ""}]}),
        json!({"data": [{"id": 1}]}),
        json!({"data": [{}]}),
    ] {
        assert!(parse_models(&value).is_err());
    }
}

fn models_are_loaded_with_optional_auth_and_bounded_responses() {
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
    };
    for (status, body, key, expected) in [
        (
            200,
            r#"{"data":[{"id":"installed-model"}]}"#.to_owned(),
            "",
            Ok(vec!["installed-model".to_owned()]),
        ),
        (200, r#"{"data":[]}"#.to_owned(), "test-key", Ok(vec![])),
        (
            401,
            r#"{"error":{"message":"Invalid key"}}"#.to_owned(),
            "test-key",
            Err("Invalid key"),
        ),
        (404, "Not found".to_owned(), "", Err("Not found")),
        (200, "not json".to_owned(), "", Err("invalid JSON")),
        (
            200,
            " ".repeat(MAX_RESPONSE_BYTES + 1),
            "",
            Err("1 MiB limit"),
        ),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let server = std::thread::spawn(move || {
            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            let mut socket = loop {
                match listener.accept() {
                    Ok((socket, _)) => break socket,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(
                            std::time::Instant::now() < deadline,
                            "No model list request received"
                        );
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Err(error) => panic!("Cannot accept test request: {error}"),
                }
            };
            socket.set_nonblocking(false).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut headers = String::new();
            let mut reader = BufReader::new(&mut socket);
            loop {
                let mut line = String::new();
                assert!(reader.read_line(&mut line).unwrap() > 0);
                if line == "\r\n" {
                    break;
                }
                headers.push_str(&line);
            }
            write!(socket, "HTTP/1.1 {status} Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            headers
        });
        let config = Config {
            endpoint: format!("http://{address}/v1/chat/completions"),
            model: String::new(),
            instructions: String::new(),
            api_key: key.into(),
            store_api_key: false,
            chatgpt_subscription: false,
            subscription_models: Default::default(),
            subscription_provider: super::SubscriptionProvider::ChatGpt,
            ..Default::default()
        };
        let result = list_models(&config);
        let headers = server.join().unwrap();
        assert!(headers.starts_with("GET /v1/models HTTP/1.1\r\n"));
        let headers = headers.to_ascii_lowercase();
        if key.is_empty() {
            assert!(!headers.contains("authorization:"));
        } else {
            assert!(headers.contains("authorization: bearer test-key\r\n"));
        }
        match expected {
            Ok(models) => assert_eq!(result.unwrap(), models),
            Err(detail) => {
                let error = result.unwrap_err();
                assert!(error.contains(detail), "{error}");
                if status != 200 {
                    assert!(error.contains(&format!("HTTP {status}")), "{error}");
                }
            }
        }
    }
}

#[test]
fn list_models_respects_configured_response_timeout() {
    use std::io::{BufRead, BufReader};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    let server = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        let _ = socket.set_read_timeout(Some(Duration::from_secs(5)));
        let mut reader = BufReader::new(&mut socket);
        let mut line = String::new();
        while reader.read_line(&mut line).unwrap_or(0) > 0 {
            if line == "\r\n" {
                break;
            }
            line.clear();
        }
        let _ = done_rx.recv_timeout(Duration::from_secs(5));
    });
    let config = Config {
        endpoint: format!("http://{address}/v1"),
        response_timeout_seconds: 1,
        ..Default::default()
    };
    let start = std::time::Instant::now();
    let error = list_models(&config).unwrap_err();
    let elapsed = start.elapsed();
    let _ = done_tx.send(());
    server.join().unwrap();
    assert!(error.starts_with("Cannot load models:"), "{error}");
    assert!(
        elapsed < Duration::from_secs(5),
        "list_models should use configured 1s response timeout, took {elapsed:?}"
    );
}

fn stalled_request_is_closed(cancel_request: bool) {
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
        sync::{mpsc, Arc},
    };

    for partial_body in [false, true] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let (ready_sender, ready_receiver) = mpsc::channel();
        let server = std::thread::spawn(move || {
            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            let mut socket = loop {
                match listener.accept() {
                    Ok((socket, _)) => break socket,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(std::time::Instant::now() < deadline);
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(error) => panic!("Cannot accept test request: {error}"),
                }
            };
            socket.set_nonblocking(false).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut reader = BufReader::new(&mut socket);
            let mut length = 0;
            loop {
                let mut line = String::new();
                assert!(reader.read_line(&mut line).unwrap() > 0);
                if line == "\r\n" {
                    break;
                }
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse::<usize>().unwrap();
                }
            }
            reader.read_exact(&mut vec![0; length]).unwrap();
            if partial_body {
                socket
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n{")
                    .unwrap();
                socket.flush().unwrap();
            }
            ready_sender.send(()).unwrap();
            let result = socket.read(&mut [0; 1]);
            assert!(
                matches!(result, Ok(0))
                    || matches!(result, Err(ref error) if error.kind() == std::io::ErrorKind::ConnectionReset),
                "Request was not closed: {result:?}"
            );
        });
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        let (sender, receiver) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            let config = Config {
                endpoint: format!("http://{address}/v1"),
                model: "test-model".into(),
                response_timeout_seconds: if cancel_request { 60 } else { 1 },
                ..Config::default()
            };
            sender
                .send(generate(&config, "test patch", None, &worker_cancel))
                .unwrap();
        });
        ready_receiver.recv_timeout(Duration::from_secs(5)).unwrap();
        if cancel_request {
            cancel.store(true, Ordering::Relaxed);
        }
        let result = receiver.recv_timeout(Duration::from_secs(2)).unwrap();
        let expected = if cancel_request {
            "Commit message generation cancelled".to_owned()
        } else {
            crate::i18n::tr_args(
                "The AI server did not complete its response within %{seconds} seconds. Increase the response timeout in AI settings and try again.",
                &[("seconds", "1")],
            )
        };
        assert_eq!(result.unwrap_err(), expected);
        worker.join().unwrap();
        server.join().unwrap();
    }
}

fn recognizes_only_loopback_servers_as_local() {
    for endpoint in [
        "http://localhost:11434/v1",
        " http://127.0.0.1:1234/v1/ ",
        "http://127.0.0.2:8080/v1",
        "http://[::1]:8080/v1",
    ] {
        assert!(Config {
            endpoint: endpoint.into(),
            ..Config::default()
        }
        .is_local());
    }
    for endpoint in [
        DEFAULT_ENDPOINT,
        "http://localhost.example/v1",
        "http://192.168.1.2/v1",
        "invalid",
    ] {
        assert!(!Config {
            endpoint: endpoint.into(),
            ..Config::default()
        }
        .is_local());
    }
}

fn local_generation_sends_patch_without_auth_and_handles_server_failures() {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;

    for (status, body, expected) in [
        (
            200,
            r#"{"choices":[{"message":{"content":"  Update local generation\n"}}]}"#,
            Ok("Update local generation"),
        ),
        (
            404,
            r#"{"error":{"message":"model is not installed"}}"#,
            Err("model is not installed"),
        ),
        (
            200,
            r#"{"choices":[{"message":{"content":" "}}]}"#,
            Err("does not contain a commit message"),
        ),
        (200, "invalid json", Err("invalid JSON")),
        (302, "", Err("HTTP 302")),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let server = std::thread::spawn(move || {
            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            let mut socket = loop {
                match listener.accept() {
                    Ok((socket, _)) => break socket,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(
                            std::time::Instant::now() < deadline,
                            "No local LLM request received"
                        );
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(error) => panic!("Cannot accept test request: {error}"),
                }
            };
            socket.set_nonblocking(false).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut reader = BufReader::new(&mut socket);
            let mut headers = String::new();
            let mut length = 0;
            loop {
                let mut line = String::new();
                assert!(reader.read_line(&mut line).unwrap() > 0);
                if line == "\r\n" {
                    break;
                }
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse::<usize>().unwrap();
                }
                headers.push_str(&line);
            }
            let mut request = vec![0; length];
            reader.read_exact(&mut request).unwrap();
            write!(socket, "HTTP/1.1 {status} Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            (headers, serde_json::from_slice::<Value>(&request).unwrap())
        });
        let config = Config {
            endpoint: format!("http://{address}/v1"),
            model: "installed-local-model".into(),
            store_api_key: false,
            ..Config::default()
        };
        let result = generate(
            &config,
            "diff --git a/file b/file",
            None,
            &AtomicBool::new(false),
        );
        let (headers, request) = server.join().unwrap();
        assert!(headers.starts_with("POST /v1/chat/completions HTTP/1.1\r\n"));
        assert!(!headers.to_ascii_lowercase().contains("authorization:"));
        assert_eq!(request["model"], "installed-local-model");
        assert_eq!(request["stream"], false);
        assert!(request["messages"][1]["content"]
            .as_str()
            .unwrap()
            .contains("diff --git a/file b/file"));
        match expected {
            Ok(message) => assert_eq!(result.unwrap().message, message),
            Err(detail) => {
                let error = result.unwrap_err();
                assert!(error.contains(detail), "{error}");
                if status != 200 {
                    assert!(error.contains(&format!("HTTP {status}")), "{error}");
                }
            }
        }
    }
}

fn parses_openai_compatible_response() {
    let value = json!({"choices": [{"message": {"content": "  Add LLM commit messages\n"}}]});
    let parsed = parse_chat_completion(&value).unwrap();
    assert_eq!(parsed.message, "Add LLM commit messages");
    assert!(parsed.usage.is_none());
    let with_usage = json!({
        "choices": [{"message": {"content": "Done"}}],
        "usage": {"prompt_tokens": 120, "completion_tokens": 8, "total_tokens": 128}
    });
    assert_eq!(
        parse_chat_completion(&with_usage)
            .unwrap()
            .usage
            .unwrap()
            .total,
        128
    );
    assert!(parse_chat_completion(&json!({"choices": []})).is_err());
}

fn formats_token_counts_compactly() {
    assert_eq!(super::format_token_count(42), "42");
    assert_eq!(super::format_token_count(1_500), "1.5k");
    assert_eq!(super::format_token_count(12_000), "12k");
    assert_eq!(super::format_token_count_u64(250_400), "250k");
    assert_eq!(super::format_token_count_u64(1_250_000), "1.2M");
    assert_eq!(
        super::format_token_count_u64(u64::from(u32::MAX) + 1),
        "4295.0M"
    );
}

fn token_usage_stats_accumulate_and_clear_by_provider_and_repository() {
    let mut stats = super::TokenUsageStats::default();
    let mut session = super::SessionTokenUsage::default();
    assert!(stats.is_empty());
    assert!(session.is_empty());

    let first = super::TokenUsage {
        input: 1_200,
        output: 45,
        total: 1_245,
    };
    let second = super::TokenUsage {
        input: 800,
        output: 30,
        total: 830,
    };

    let openai = Config::default();
    assert_eq!(super::provider_usage_key(&openai), "OpenAI");
    let chatgpt = Config {
        chatgpt_subscription: true,
        subscription_provider: SubscriptionProvider::ChatGpt,
        ..Config::default()
    };
    assert_eq!(
        super::provider_usage_label(&super::provider_usage_key(&chatgpt)),
        "OpenAI (ChatGPT)"
    );
    let copilot = Config {
        chatgpt_subscription: true,
        subscription_provider: SubscriptionProvider::Copilot,
        ..Config::default()
    };
    assert_eq!(
        super::provider_usage_label(&super::provider_usage_key(&copilot)),
        "GitHub Copilot"
    );
    let local = Config {
        endpoint: "http://127.0.0.1:8080/v1".into(),
        ..Config::default()
    };
    assert_eq!(super::provider_usage_key(&local), "local");
    let custom = Config {
        endpoint: "https://private.example.invalid/secret-path/v1".into(),
        ..Config::default()
    };
    let custom_key = super::provider_usage_key(&custom);
    assert_eq!(custom_key, "custom");
    assert!(!custom_key.contains("private.example.invalid"));

    assert_eq!(super::model_usage_key(&openai, None), openai.model);
    assert_eq!(
        super::model_usage_key(&openai, Some("gpt-5.4-mini-2026-03")),
        "gpt-5.4-mini-2026-03"
    );
    assert_eq!(
        super::model_usage_key(&copilot, None),
        super::copilot::MODEL
    );

    stats.record(
        first,
        &super::provider_usage_key(&openai),
        "gpt-5.4-mini",
        Some("/repo/a"),
    );
    session.record(first, "gpt-5.4-mini", Some("/repo/a"));
    stats.record(
        second,
        &super::provider_usage_key(&chatgpt),
        "gpt-5.4",
        Some("/repo/b"),
    );
    session.record(second, "gpt-5.4", Some("/repo/b"));

    assert_eq!(stats.total.requests, 2);
    assert_eq!(stats.total.input, 2_000);
    assert_eq!(stats.total.output, 75);
    assert_eq!(stats.total.total, 2_075);
    assert_eq!(session.last, Some(second));
    assert_eq!(session.last_model.as_deref(), Some("gpt-5.4"));
    assert_eq!(session.total, stats.total);
    assert_eq!(stats.by_model["gpt-5.4-mini"].total, 1_245);
    assert_eq!(stats.by_model["gpt-5.4"].total, 830);
    assert_eq!(stats.repository("/repo/a").total, 1_245);
    assert_eq!(
        stats.repository_models("/repo/a")["gpt-5.4-mini"].total,
        1_245
    );
    assert_eq!(stats.repository_providers("/repo/a")["OpenAI"].total, 1_245);
    assert_eq!(stats.repository("/repo/b").total, 830);
    let chatgpt_key = super::provider_usage_key(&chatgpt);
    assert_eq!(
        stats.repository_providers("/repo/b")[chatgpt_key.as_str()].total,
        830
    );
    assert_eq!(session.repository("/repo/a").total, 1_245);

    stats.clear_repository("/repo/a");
    session.clear_repository("/repo/a");
    assert!(stats.repository("/repo/a").is_empty());
    assert!(stats.repository_models("/repo/a").is_empty());
    assert!(stats.repository_providers("/repo/a").is_empty());
    assert!(session.repository("/repo/a").is_empty());
    assert_eq!(stats.repository("/repo/b").total, 830);
    assert_eq!(stats.repository_models("/repo/b")["gpt-5.4"].total, 830);
    assert_eq!(
        stats.repository_providers("/repo/b")[chatgpt_key.as_str()].total,
        830
    );
    assert_eq!(stats.total.total, 2_075);

    stats.clear();
    session.clear();
    assert!(stats.is_empty());
    assert!(session.is_empty());
}

fn accepts_base_urls_and_full_chat_completions_endpoints() {
    for (input, expected) in [
        (
            "https://api.kimi.ai/coding/v1",
            "https://api.kimi.ai/coding/v1/chat/completions",
        ),
        (
            "https://api.kimi.ai/coding/v1/",
            "https://api.kimi.ai/coding/v1/chat/completions",
        ),
        (
            " https://api.kimi.ai/coding/v1/chat/completions ",
            "https://api.kimi.ai/coding/v1/chat/completions",
        ),
        (
            DEFAULT_ENDPOINT,
            "https://api.openai.com/v1/chat/completions",
        ),
    ] {
        assert_eq!(chat_completions_endpoint(input), expected);
    }
}

fn provider_presets_have_unique_endpoints_and_models() {
    let mut endpoints = std::collections::HashSet::new();
    for provider in PROVIDER_PRESETS.iter() {
        assert!(!provider.name.is_empty());
        assert!(!provider.model.is_empty() || provider.name.ends_with("(local)"));
        assert!(!provider.endpoint.ends_with("/chat/completions"));
        let config = Config {
            endpoint: provider.endpoint.clone(),
            ..Config::default()
        };
        assert_eq!(
            request_endpoint(&config).unwrap(),
            format!("{}/chat/completions", provider.endpoint)
        );
        assert!(endpoints.insert(&provider.endpoint));
    }
    assert_eq!(PROVIDER_PRESETS[0].endpoint, DEFAULT_ENDPOINT);
    assert_eq!(PROVIDER_PRESETS[0].model, DEFAULT_MODEL);
}

fn redirects_are_not_followed_and_provider_errors_redact_secrets() {
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
    };
    for status in [301, 302, 303, 307, 308, 401, 500] {
        let target = TcpListener::bind("127.0.0.1:0").unwrap();
        target.set_nonblocking(true).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let location = format!(
            "http://{}/stolen?token=secret",
            target.local_addr().unwrap()
        );
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut reader = BufReader::new(&mut socket);
            let mut length = 0;
            loop {
                let mut line = String::new();
                assert!(reader.read_line(&mut line).unwrap() > 0);
                if line == "\r\n" {
                    break;
                }
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse::<usize>().unwrap();
                }
            }
            reader.read_exact(&mut vec![0; length]).unwrap();
            let body = r#"{"error":{"message":"secret credential and submitted patch"}}"#;
            write!(socket, "HTTP/1.1 {status} Test\r\nLocation: {location}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        });
        let config = Config {
            endpoint: format!("http://{address}/v1"),
            api_key: "secret".into(),
            ..Config::default()
        };
        let error =
            generate(&config, "submitted patch", None, &AtomicBool::new(false)).unwrap_err();
        server.join().unwrap();
        assert!(error.contains(&format!("HTTP {status}")));
        assert!(error.contains("submitted patch"), "{error}");
        assert!(!error.contains("secret"), "{error}");
        assert!(!error.contains("stolen"), "{error}");
        assert!(
            matches!(target.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock)
        );
    }
}

fn server_timeouts_default_clamp_and_round_trip() {
    for (json, connect, response) in [
        (json!({}), 10, 60),
        (
            json!({"connect_timeout_seconds": 0, "response_timeout_seconds": 0}),
            1,
            1,
        ),
        (
            json!({"connect_timeout_seconds": 25, "response_timeout_seconds": 240}),
            25,
            240,
        ),
        (
            json!({"connect_timeout_seconds": 5000, "response_timeout_seconds": 5000}),
            300,
            1800,
        ),
    ] {
        let config: Config = serde_json::from_value(json).unwrap();
        assert_eq!(config.connect_timeout(), Duration::from_secs(connect));
        assert_eq!(config.response_timeout(), Duration::from_secs(response));
        let saved: Config = serde_json::from_value(serde_json::to_value(&config).unwrap()).unwrap();
        assert_eq!(saved, config);
    }
}
