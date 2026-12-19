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
}

#[test]
fn authorize_url_opens_the_github_account_page() {
    let url = authorize_url(
        "Ov23li_test",
        "http://127.0.0.1:9/callback",
        "state-value",
        "challenge-value",
    )
    .unwrap();
    assert!(url.starts_with("https://github.com/login/oauth/authorize?"));
    assert!(url.contains("client_id=Ov23li_test"));
    assert!(url.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A9%2Fcallback"));
    assert!(url.contains("state=state-value"));
    assert!(url.contains("code_challenge=challenge-value"));
    assert!(url.contains("code_challenge_method=S256"));
    assert!(url.contains("prompt=select_account"));
    assert_eq!(callback_url(), "http://127.0.0.1:53617/callback");
    assert!(!url.contains("/login/device"));
    let connected = result_page(true);
    let failed = result_page(false);
    assert!(connected.contains("class=\"ok\""));
    assert!(connected.contains("GitHub Copilot connected"));
    assert!(failed.contains("class=\"bad\""));
    assert!(!connected.contains("__") && !failed.contains("__"));
    assert!(!connected.contains("https://"));
}

#[test]
fn callback_accepts_one_matching_code_and_rejects_anything_else() {
    let line = |query: &str| format!("GET /callback?{query} HTTP/1.1\r\n");
    assert!(matches!(
        classify_callback(&line("code=abc&state=good"), "good"),
        Callback::Code(code) if code == "abc"
    ));
    assert!(matches!(
        classify_callback(&line("error=access_denied&state=good"), "good"),
        Callback::Denied
    ));
    assert!(matches!(
        classify_callback(&line("code=abc&state=bad"), "good"),
        Callback::Reject
    ));
    assert!(matches!(
        classify_callback(&line("code=abc&code=def&state=good"), "good"),
        Callback::Reject
    ));
    assert!(matches!(
        classify_callback("GET / HTTP/1.1\r\n", "good"),
        Callback::Ignore
    ));
    assert!(!valid_auth_code("") && !valid_auth_code("code with space"));
    assert!(!valid_client_secret("") && !valid_client_secret("secret with space"));
}

#[tokio::test]
async fn callback_returns_only_the_code_for_the_pending_sign_in() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let pending = receive_authorization(
            listener,
            "expected-state",
            Instant::now() + Duration::from_secs(5),
        )
        .await
        .unwrap();
        assert_eq!(pending.code, "auth-code");
        pending.finish(true).await;
    });
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    assert_eq!(
        client
            .get(format!("http://{addr}/"))
            .send()
            .await
            .unwrap()
            .status(),
        reqwest::StatusCode::NOT_FOUND
    );
    assert_eq!(
        client
            .get(format!("http://{addr}/callback?code=auth-code&state=other"))
            .send()
            .await
            .unwrap()
            .status(),
        reqwest::StatusCode::BAD_REQUEST
    );
    let page = client
        .get(format!(
            "http://{addr}/callback?code=auth-code&state=expected-state"
        ))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(page.contains("GitHub Copilot connected"));
    assert!(!page.contains("auth-code"));
    server.await.unwrap();
}

#[tokio::test]
async fn code_exchange_posts_the_verifier_and_optional_secret() {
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
            "client_id=test_client&grant_type=authorization_code&code=auth-code&redirect_uri=http%3A%2F%2F127.0.0.1%3A53617%2Fcallback&code_verifier=verifier&client_secret=secret"
        );
        let reply = r#"{"access_token":"ghu_new","expires_in":28800,"refresh_token":"ghr_new","refresh_token_expires_in":15897600}"#;
        stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}", reply.len()).as_bytes()).await.unwrap();
    });
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    let credential = exchange_code(
        &client,
        &format!("http://{addr}/"),
        "test_client",
        "auth-code",
        &callback_url(),
        "verifier",
        Some("secret"),
    )
    .await
    .unwrap();
    server.await.unwrap();
    assert_eq!(credential.access_token, "ghu_new");
    assert_eq!(credential.refresh_token.as_deref(), Some("ghr_new"));
    assert!(credential.expires_at.is_some());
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
