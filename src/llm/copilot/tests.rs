use super::*;

#[test]
fn chat_url_uses_the_public_endpoint_or_the_returned_api_host() {
    assert_eq!(chat_url(None).unwrap(), DEFAULT_CHAT_URL);
    assert_eq!(
        chat_url(Some("https://api.individual.githubcopilot.com/".into())).unwrap(),
        "https://api.individual.githubcopilot.com/chat/completions"
    );
    assert_eq!(
        chat_url(Some("https://api.business.githubcopilot.com/v1".into())).unwrap(),
        "https://api.business.githubcopilot.com/v1/chat/completions"
    );
    assert!(chat_url(Some("http://api.githubcopilot.com".into())).is_err());
    assert!(chat_url(Some("https://evil.example/chat".into())).is_err());
    assert!(chat_url(Some("https://user:secret@api.githubcopilot.com".into())).is_err());
}

#[test]
fn chat_headers_use_the_copilot_client_identity() {
    let exchange = identity_headers(false);
    let chat = identity_headers(true);
    assert_eq!(exchange["copilot-integration-id"], "copilot-developer-cli");
    assert!(exchange.get("x-github-api-version").is_none());
    assert_eq!(chat["editor-version"], CLIENT_IDENTITY);
    assert_eq!(chat["copilot-harness-id"], "copilot-sdk");
    assert_eq!(chat["x-github-api-version"], "2026-08-01");
    assert_eq!(chat["x-initiator"], "user");
}

#[test]
fn direct_session_keeps_the_github_token_on_the_public_chat_endpoint() {
    let session = direct_session("gho_example");
    assert_eq!(session.token, "gho_example");
    assert_eq!(session.chat_url, DEFAULT_CHAT_URL);
}

#[test]
fn request_sends_instructions_and_the_diff_without_streaming() {
    let config = Config {
        instructions: "Write a subject.".into(),
        ..Config::default()
    };
    let body = request_body(&config, "diff", Some("main"));
    assert_eq!(body["model"], MODEL);
    assert_eq!(body["stream"], false);
    assert_eq!(body["messages"][0]["content"], "Write a subject.");
    assert!(body["messages"][1]["content"]
        .as_str()
        .unwrap()
        .contains("diff"));
}

#[test]
fn client_id_uses_the_default_unless_an_override_is_set() {
    assert_eq!(resolve_client_id(None).as_deref(), Some(DEFAULT_CLIENT_ID));
    assert_eq!(
        resolve_client_id(Some("  ")).as_deref(),
        Some(DEFAULT_CLIENT_ID)
    );
    assert_eq!(
        resolve_client_id(Some(" test_client ")).as_deref(),
        Some("test_client")
    );
    assert_eq!(resolve_client_id(Some("invalid/id")), None);
}

#[test]
fn saved_tokens_keep_expiry_and_legacy_tokens_remain_readable() {
    let credential = Credential::from_response(
        serde_json::from_str(r#"{"access_token":"gho_example","expires_in":100,"refresh_token":"ghr_example","refresh_token_expires_in":200}"#).unwrap(),
        "test-client", 1000,
    ).unwrap();
    let stored = Credential::decode(serde_json::to_string(&credential).unwrap()).unwrap();
    assert!(!stored.needs_refresh(1039));
    assert!(stored.needs_refresh(1040));
    assert_eq!(stored.refresh_expires_at, Some(1200));
    assert_eq!(stored.refresh_token.as_deref(), Some("ghr_example"));
    let legacy = Credential::decode("gho_legacy".into()).unwrap();
    assert!(!legacy.needs_refresh(u64::MAX));
    assert!(legacy.refresh_token.is_none());
}

#[tokio::test]
async fn refresh_exchanges_and_rotates_both_tokens() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut reader = BufReader::new(&mut stream);
        let mut length = 0;
        loop {
            let mut line = String::new();
            assert!(reader.read_line(&mut line).await.unwrap() > 0);
            if line == "\r\n" {
                break;
            }
            if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                length = value.trim().parse().unwrap();
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).await.unwrap();
        assert_eq!(
            String::from_utf8(body).unwrap(),
            "client_id=test_client&grant_type=refresh_token&refresh_token=ghr_previous"
        );
        let reply = r#"{"access_token":"gho_new","expires_in":3600,"refresh_token":"ghr_new","refresh_token_expires_in":7200}"#;
        stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}", reply.len()).as_bytes()).await.unwrap();
    });
    let mut previous = Credential::decode("gho_previous".into()).unwrap();
    let now = unix_time().unwrap();
    previous.refresh_token = Some("ghr_previous".into());
    previous.refresh_expires_at = Some(now + 1);
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    let url = format!("http://{addr}/");
    let rotated = refresh_token(&client, &url, "test_client", &previous, now, None)
        .await
        .unwrap();
    server.await.unwrap();
    assert_eq!(rotated.access_token, "gho_new");
    assert_eq!(rotated.refresh_token.as_deref(), Some("ghr_new"));
    assert!(rotated.expires_at.unwrap() >= now + 3600);
    assert!(rotated.refresh_expires_at.unwrap() >= now + 7200);
    assert_eq!(
        refresh_token(&client, &url, "test_client", &previous, now + 1, None)
            .await
            .err()
            .as_deref(),
        Some(SIGN_IN_AGAIN)
    );
}

#[test]
fn build_client_id_accepts_github_ids_and_rejects_missing_or_invalid_values() {
    assert!(valid_client_id("012345abcdef01234567"));
    assert!(valid_client_id("Iv1_example"));
    assert!(!valid_client_id(""));
    assert!(!valid_client_id("https://github.com"));
    assert!(can_sign_in());
}

#[test]
fn verification_uri_allows_only_https_github_hosts_without_credentials() {
    assert!(valid_verification_uri("https://github.com/login/device"));
    assert!(valid_verification_uri(
        "https://enterprise.github.com/login/device"
    ));
    assert!(!valid_verification_uri("http://github.com/login/device"));
    assert!(!valid_verification_uri("https://evil.example/login/device"));
    assert!(!valid_verification_uri(
        "https://user:pass@github.com/login/device"
    ));
}

#[tokio::test]
async fn request_device_code_posts_only_client_id_and_parses_prompt() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut reader = BufReader::new(&mut stream);
        let mut length = 0;
        loop {
            let mut line = String::new();
            assert!(reader.read_line(&mut line).await.unwrap() > 0);
            if line == "\r\n" {
                break;
            }
            if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                length = value.trim().parse().unwrap();
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).await.unwrap();
        assert_eq!(String::from_utf8(body).unwrap(), "client_id=test_client");
        let reply = r#"{"device_code":"dev-code","user_code":"WDJB-MJHT","verification_uri":"https://github.com/login/device","expires_in":900,"interval":5}"#;
        stream
            .write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                    reply.len()
                )
                .as_bytes(),
            )
            .await
            .unwrap();
    });
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    let response = request_device_code(&client, &format!("http://{addr}/"), "test_client")
        .await
        .unwrap();
    server.await.unwrap();
    assert_eq!(response.device_code, "dev-code");
    assert_eq!(response.user_code, "WDJB-MJHT");
    assert_eq!(response.verification_uri, "https://github.com/login/device");
    assert_eq!(response.expires_in, Some(900));
    assert_eq!(response.interval, Some(5));
}

#[tokio::test]
async fn poll_device_token_waits_for_pending_and_exchanges_without_secret() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let replies = [
            r#"{"error":"authorization_pending"}"#,
            r#"{"access_token":"ghu_new","expires_in":28800,"refresh_token":"ghr_new","refresh_token_expires_in":15897600}"#,
        ];
        for reply in replies {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut reader = BufReader::new(&mut stream);
            let mut length = 0;
            loop {
                let mut line = String::new();
                assert!(reader.read_line(&mut line).await.unwrap() > 0);
                if line == "\r\n" {
                    break;
                }
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap();
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).await.unwrap();
            assert_eq!(
                String::from_utf8(body).unwrap(),
                "client_id=test_client&device_code=dev-code&grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code"
            );
            stream
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                        reply.len()
                    )
                    .as_bytes(),
                )
                .await
                .unwrap();
        }
    });
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    let cancel = AtomicBool::new(false);
    let credential = poll_device_token(
        &client,
        &format!("http://{addr}/"),
        "test_client",
        "dev-code",
        Duration::from_millis(10),
        Instant::now() + Duration::from_secs(5),
        &cancel,
    )
    .await
    .unwrap();
    server.await.unwrap();
    assert_eq!(credential.access_token, "ghu_new");
    assert_eq!(credential.refresh_token.as_deref(), Some("ghr_new"));
    assert!(credential.expires_at.is_some());
}

#[tokio::test]
async fn poll_device_token_stops_when_canceled_or_denied() {
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    let canceled = AtomicBool::new(true);
    let err = poll_device_token(
        &client,
        "http://127.0.0.1:1/",
        "test_client",
        "dev-code",
        Duration::from_millis(10),
        Instant::now() + Duration::from_secs(5),
        &canceled,
    )
    .await
    .err()
    .unwrap();
    assert_eq!(err, SIGN_IN_CANCELED);

    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut reader = BufReader::new(&mut stream);
        let mut length = 0;
        loop {
            let mut line = String::new();
            assert!(reader.read_line(&mut line).await.unwrap() > 0);
            if line == "\r\n" {
                break;
            }
            if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                length = value.trim().parse().unwrap();
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).await.unwrap();
        let reply = r#"{"error":"access_denied"}"#;
        stream
            .write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                    reply.len()
                )
                .as_bytes(),
            )
            .await
            .unwrap();
    });
    let active = AtomicBool::new(false);
    let err = poll_device_token(
        &client,
        &format!("http://{addr}/"),
        "test_client",
        "dev-code",
        Duration::from_millis(10),
        Instant::now() + Duration::from_secs(5),
        &active,
    )
    .await
    .err()
    .unwrap();
    server.await.unwrap();
    assert_eq!(err, "GitHub sign-in was declined.");
}

#[test]
fn copilot_headers_direct_session_api_errors_and_reply_parsing() {
    let h_no_chat = identity_headers(false);
    assert!(h_no_chat.contains_key("user-agent"));
    assert!(!h_no_chat.contains_key("openai-intent"));
    let h_chat = identity_headers(true);
    assert!(h_chat.contains_key("openai-intent"));
    assert!(h_chat.contains_key("x-github-api-version"));

    let session = direct_session("gho_test");
    assert_eq!(session.token, "gho_test");
    assert_eq!(session.chat_url, DEFAULT_CHAT_URL);

    assert_eq!(
        copilot_api_error("LLM API returned HTTP 401: bad".into()),
        format!("{SIGN_IN_AGAIN}\nLLM API returned HTTP 401: bad")
    );
    assert_eq!(
        copilot_api_error("LLM API returned HTTP 403: forbidden".into()),
        format!("{SIGN_IN_AGAIN}\nLLM API returned HTTP 403: forbidden")
    );
    assert_eq!(
        copilot_api_error("LLM API returned HTTP 500: quota exceeded".into()),
        "LLM API returned HTTP 500: quota exceeded"
    );

    assert!(api_client(Duration::from_secs(5)).is_ok());

    let parsed = parse_raw_reply(
        &json!({
            "model": "gpt-4.1-mini",
            "choices": [{"message": {"content": "  Fix bug  "}}],
            "usage": {"prompt_tokens": 10, "completion_tokens": 4, "total_tokens": 14}
        }),
        "empty",
    )
    .unwrap();
    assert_eq!(parsed.message, "Fix bug");
    assert_eq!(parsed.model.as_deref(), Some("gpt-4.1-mini"));
    assert_eq!(parsed.usage.unwrap().total, 14);
    assert_eq!(
        parse_raw_reply(
            &json!({"choices": [{"message": {"content": "  "}}]}),
            "empty"
        )
        .err()
        .as_deref(),
        Some("empty")
    );
}
