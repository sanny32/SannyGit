use super::*;

#[test]
fn request_uses_the_selected_providers_model_and_reasoning() {
    let models = parse_models(&json!({
        "models": [
            {"slug": "gpt-6.2-astra", "visibility": "list"},
            {"slug": "hidden", "visibility": "hide"},
            {"slug": "gpt-6-luna", "display_name": "Luna", "visibility": "list",
             "supported_reasoning_levels": [{"effort": "none"}, {"effort": "low"}, {"effort": "high"}]},
            {"slug": "second", "display_name": "Second", "visibility": "list",
             "supported_reasoning_levels": [{"effort": "low"}, {"effort": "high"}]}
        ]
    }))
    .unwrap();
    let mut config = Config::default();
    config.subscription_models.insert(
        "another-provider".into(),
        super::super::SubscriptionModelSettings {
            model: "hidden".into(),
            reasoning_effort: "max".into(),
        },
    );
    let default = request_body(&config, "patch", None, &models).unwrap();
    assert_eq!(default["model"], "gpt-6-luna");
    assert_eq!(default["reasoning"]["effort"], "none");
    assert_eq!(models.len(), 3);
    assert_eq!(models[1].display_name, "Luna");
    let selection = config
        .subscription_models
        .entry(PROVIDER_ID.into())
        .or_default();
    selection.model = "second".into();
    selection.reasoning_effort = "high".into();
    let selected = request_body(&config, "patch", None, &models).unwrap();
    assert_eq!(selected["model"], "second");
    assert_eq!(selected["reasoning"]["effort"], "high");
    config
        .subscription_models
        .get_mut(PROVIDER_ID)
        .unwrap()
        .reasoning_effort = "max".into();
    assert!(request_body(&config, "patch", None, &models).is_err());
}

#[test]
fn callback_page_keeps_the_sign_in_instruction_local() {
    let success = callback_page(true);
    let rejected = callback_page(false);
    assert!(success.contains("<span>Sanny</span><span class=\"git\">Git</span>"));
    assert!(success.contains("class=\"ok\""));
    assert!(success.contains("Sign-in received"));
    assert!(success.contains("Return to SannyGit to see the result of ChatGPT sign-in."));
    assert!(success.contains("You can close this tab."));
    assert!(rejected.contains("class=\"bad\""));
    assert!(rejected.contains("Sign-in was not accepted"));
    assert!(rejected.contains("This request does not match the pending sign-in."));
    assert!(!success.contains("__"));
    assert!(!rejected.contains("__"));
    for page in [&success, &rejected] {
        assert!(page.starts_with("<!DOCTYPE html>"));
        assert!(!page.contains("https://") && !page.contains("http://"));
    }
}

#[test]
fn callback_checks_state_and_registered_client() {
    assert!(parse_callback(
        "GET /auth/callback?state=bad&code=abc&client_id=oaiapp_test HTTP/1.1\r\n",
        "good",
        None
    )
    .is_none());
    assert!(parse_callback(
        "GET /auth/callback?state=good&state=bad&code=abc HTTP/1.1\r\n",
        "good",
        Some("oaiapp_test")
    )
    .is_none());
    assert_eq!(
        parse_callback(
            "GET /auth/callback?state=good&code=abc&client_id=oaiapp_test HTTP/1.1\r\n",
            "good",
            None
        ),
        Some(Ok(("abc".into(), "oaiapp_test".into())))
    );
    assert!(parse_callback(
        "GET /auth/callback?state=good&code=abc&client_id=oaiapp_other HTTP/1.1\r\n",
        "good",
        Some("oaiapp_test")
    )
    .unwrap()
    .is_err());
}

#[test]
fn response_requires_completion_and_reassembles_text() {
    let partial = b"data: {\"type\":\"response.output_text.delta\",\"delta\":\"Fix \"}\r\n\r\ndata: {\"type\":\"response.output_text.delta\",\"delta\":\"parsing\"}\n\n";
    assert!(parse_response(partial).is_err());
    let mut complete = partial.to_vec();
    complete.extend(b"data: {\"type\":\"response.completed\"}\n\n");
    assert_eq!(parse_response(&complete).unwrap().message, "Fix parsing");
    let mut with_usage = partial.to_vec();
    with_usage.extend(
        b"data: {\"type\":\"response.completed\",\"response\":{\"usage\":{\"input_tokens\":10,\"output_tokens\":3,\"total_tokens\":13}}}\n\n",
    );
    let parsed = parse_response(&with_usage).unwrap();
    assert_eq!(parsed.message, "Fix parsing");
    assert_eq!(parsed.usage.unwrap().total, 13);

    let failed = br#"data: {"type":"error","error":{"message":"quota exceeded for sk-testtokenvalue1234567890","code":"insufficient_quota"}}

"#;
    let error = parse_response(failed).unwrap_err();
    assert!(error.contains("quota exceeded"), "{error}");
    assert!(error.contains("insufficient_quota"), "{error}");
    assert!(!error.contains("sk-testtokenvalue1234567890"), "{error}");
}

#[test]
fn chatgpt_http_error_and_access_token_validity_helpers() {
    assert!(http_error(reqwest::StatusCode::UNAUTHORIZED).contains("Sign in"));
    assert!(http_error(reqwest::StatusCode::FORBIDDEN).contains("plan"));
    assert!(http_error(reqwest::StatusCode::TOO_MANY_REQUESTS).contains("usage limit"));
    assert!(http_error(reqwest::StatusCode::BAD_GATEWAY).contains("502"));
    let detailed = http_error_with_body(
        reqwest::StatusCode::BAD_REQUEST,
        r#"{"error":{"message":"Unknown model o4","code":"model_not_found"}}"#,
        &[],
    );
    let (shown, log) = detailed
        .split_once(crate::llm::PROVIDER_LOG_SEPARATOR)
        .unwrap();
    assert!(shown.contains("400"));
    assert!(shown.contains("Unknown model o4"));
    assert!(!shown.contains("model_not_found"));
    assert!(log.contains("model_not_found"));

    let now = chrono::Utc::now().timestamp();
    let valid = Access {
        token: "tok-valid".into(),
        expires: now + 300,
    };
    assert_eq!(valid.valid_token(), Some("tok-valid"));

    let expiring = Access {
        token: "tok-expiring".into(),
        expires: now + 10,
    };
    assert_eq!(expiring.valid_token(), None);

    assert!(runtime().is_ok());
    assert!(client().is_ok());
    assert!(random::<16>().is_ok());

    // Exercise wait_for_callback over a local TCP listener (bad request followed by valid callback).
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let client_thread = std::thread::spawn(move || {
        use std::io::{Read, Write};
        if let Ok(mut s1) = std::net::TcpStream::connect(("127.0.0.1", port)) {
            let _ = s1.write_all(b"GET /wrong HTTP/1.1\r\nHost: localhost\r\n\r\n");
            let mut buf = [0u8; 256];
            let _ = s1.read(&mut buf);
        }
        if let Ok(mut s2) = std::net::TcpStream::connect(("127.0.0.1", port)) {
            let _ = s2.write_all(
                b"GET /auth/callback?state=st1&code=cd1&client_id=oaiapp_123 HTTP/1.1\r\nHost: localhost\r\n\r\n",
            );
            let mut buf = [0u8; 512];
            let _ = s2.read(&mut buf);
        }
    });
    let (code, cid) = wait_for_callback(&listener, "st1", None).unwrap();
    let _ = client_thread.join();
    assert_eq!(code, "cd1");
    assert_eq!(cid, "oaiapp_123");

    // Exercise validate_id_token rejection paths.
    let jwks = json!({"keys": []});
    assert!(validate_id_token("not-a-jwt", &jwks, "cid", "nonce").is_none());
    let bad_alg = format!(
        "{}.{}.sig",
        URL_SAFE_NO_PAD.encode(r#"{"alg":"HS256","kid":"k1"}"#),
        URL_SAFE_NO_PAD.encode(r#"{"sub":"u1"}"#),
    );
    assert!(validate_id_token(&bad_alg, &jwks, "cid", "nonce").is_none());
    let missing_key = format!(
        "{}.{}.sig",
        URL_SAFE_NO_PAD.encode(r#"{"alg":"RS256","kid":"k1"}"#),
        URL_SAFE_NO_PAD.encode(r#"{"sub":"u1","iss":"https://auth.openai.com","aud":"cid","nonce":"nonce","exp":9999999999}"#),
    );
    assert!(validate_id_token(&missing_key, &jwks, "cid", "nonce").is_none());

    // Exercise send + read_json against a local HTTP server (200 and 401).
    let rt = runtime().unwrap();
    let http = client().unwrap();
    for (status_line, body, expect_ok) in [
        ("200 OK", r#"{"ok":true}"#, true),
        ("401 Unauthorized", "{}", false),
    ] {
        let srv_listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let addr = srv_listener.local_addr().unwrap();
        let resp = format!(
            "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let t = std::thread::spawn(move || {
            use std::io::{Read, Write};
            if let Ok((mut s, _)) = srv_listener.accept() {
                let mut b = [0u8; 256];
                let _ = s.read(&mut b);
                let _ = s.write_all(resp.as_bytes());
            }
        });
        let res: Result<Value, String> =
            rt.block_on(read_json(http.get(format!("http://{addr}/")), &[]));
        let _ = t.join();
        assert_eq!(res.is_ok(), expect_ok);
    }
}
