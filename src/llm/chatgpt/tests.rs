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
}

#[test]
fn chatgpt_http_error_and_access_token_validity_helpers() {
    assert!(http_error(reqwest::StatusCode::UNAUTHORIZED).contains("Sign in"));
    assert!(http_error(reqwest::StatusCode::FORBIDDEN).contains("plan"));
    assert!(http_error(reqwest::StatusCode::TOO_MANY_REQUESTS).contains("usage limit"));
    assert!(http_error(reqwest::StatusCode::BAD_GATEWAY).contains("502"));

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
}
