use super::*;

#[test]
fn credentials_scoping_and_fallback_lookup() {
    api_key_credentials_are_scoped_to_normalized_endpoints();
    repository_credentials_are_isolated_from_global_and_other_repositories();
    protected_key_does_not_read_the_login_keychain();
    protected_read_failures_never_fall_back_to_password_authentication();
    storage_lookup_stops_at_the_first_existing_key();
    scoped_read_success_or_failure_does_not_read_an_unrelated_key();
    scoped_key_is_read_once_without_accessing_legacy_storage();
    missing_or_cancelled_scoped_read_only_falls_back_when_absent();
    legacy_lookup_reads_once_and_returns_authentication_errors_without_retrying();
}

#[test]
fn credentials_model_restoration_and_validation() {
    saved_credentials_restore_the_model_when_no_model_is_configured();
    legacy_keys_keep_the_configured_model();
    invalid_saved_credentials_do_not_change_the_configuration_or_expose_secrets();
    explicitly_provided_api_key_is_not_replaced();
    omits_temperature_from_generation_requests();
    provider_errors_include_status_and_redacted_provider_detail();
    endpoints_require_secure_transport_and_separate_authentication();
    validates_configuration_without_exposing_key();
}

#[test]
fn credentials_keychain_fallback_and_saved_key_loading() {
    keychain_fallback_is_only_used_when_protected_storage_is_unavailable();
    keychain_fallback_reports_login_storage_failures();
    loading_saved_key_preserves_the_configured_model();
}

fn api_key_credentials_are_scoped_to_normalized_endpoints() {
    assert_eq!(
        credential_user(" https://api.kimi.ai/coding/v1/ ", None),
        credential_user("https://api.kimi.ai/coding/v1/chat/completions", None)
    );
    assert_ne!(
        credential_user(DEFAULT_ENDPOINT, None),
        credential_user("https://api.deepseek.com/v1/chat/completions", None)
    );
}

fn repository_credentials_are_isolated_from_global_and_other_repositories() {
    let global = credential_user(DEFAULT_ENDPOINT, None);
    let first = credential_user(DEFAULT_ENDPOINT, Some("/work/first"));
    let second = credential_user(DEFAULT_ENDPOINT, Some("/work/second"));
    assert_eq!(
        global,
        format!("llm-api-key:{DEFAULT_ENDPOINT}/chat/completions")
    );
    assert_ne!(global, first);
    assert_ne!(first, second);
    assert_eq!(
        first,
        credential_user("https://api.openai.com/v1/", Some("/work/first"))
    );
    assert_ne!(
        first,
        credential_user("https://other.example/v1", Some("/work/first"))
    );
}

fn protected_key_does_not_read_the_login_keychain() {
    let result = load_api_key_from_stores(
        || Ok(Some("protected-key".into())),
        || panic!("must not read the login keychain after Touch ID"),
        || panic!("must not migrate after Touch ID"),
    );
    assert_eq!(result, Ok(Some("protected-key".into())));
}

fn protected_read_failures_never_fall_back_to_password_authentication() {
    for error in [
        "Touch ID cancelled",
        "missing entitlement",
        "authentication failed",
    ] {
        let result = load_api_key_from_stores(
            || Err(error.into()),
            || panic!("must not ask for the login keychain password"),
            || panic!("must not migrate after a protected read error"),
        );
        assert_eq!(result, Err(error.into()));
    }
}

fn storage_lookup_stops_at_the_first_existing_key() {
    let calls = std::cell::RefCell::new(Vec::new());
    let result = load_api_key_from_stores(
        || {
            calls.borrow_mut().push("protected");
            Ok(None)
        },
        || {
            calls.borrow_mut().push("scoped");
            Ok(None)
        },
        || {
            calls.borrow_mut().push("legacy");
            Ok(Some("migrated-key".into()))
        },
    );
    assert_eq!(result, Ok(Some("migrated-key".into())));
    assert_eq!(*calls.borrow(), ["protected", "scoped", "legacy"]);
}

fn scoped_read_success_or_failure_does_not_read_an_unrelated_key() {
    for result in [
        Ok(Some("scoped-key".into())),
        Err("authentication cancelled".into()),
    ] {
        let expected = result.clone();
        assert_eq!(
            load_api_key_from_stores(
                || Ok(None),
                || result,
                || panic!("must not read a different key after scoped read"),
            ),
            expected,
        );
    }
}

fn scoped_key_is_read_once_without_accessing_legacy_storage() {
    let reads = std::cell::Cell::new(0);
    let result = load_api_key_from_stores(
        || with_keychain_fallback(|| Err(ProtectedKeychainError::Unavailable), || Ok(None)),
        || {
            reads.set(reads.get() + 1);
            Ok(Some("scoped-key".into()))
        },
        || panic!("must stop after reading the scoped key"),
    );
    assert_eq!(result, Ok(Some("scoped-key".into())));
    assert_eq!(reads.get(), 1);
}

fn missing_or_cancelled_scoped_read_only_falls_back_when_absent() {
    for result in [Ok(None), Err("authentication cancelled".into())] {
        let legacy_reads = std::cell::Cell::new(0);
        let expected = result.clone();
        assert_eq!(
            load_api_key_from_stores(
                || Ok(None),
                || result,
                || {
                    legacy_reads.set(legacy_reads.get() + 1);
                    Ok(None)
                },
            ),
            expected,
        );
        assert_eq!(legacy_reads.get(), usize::from(expected.is_ok()));
    }
}

fn legacy_lookup_reads_once_and_returns_authentication_errors_without_retrying() {
    for result in [
        Ok(Some("legacy-key".into())),
        Ok(None),
        Err("authentication cancelled".into()),
    ] {
        let reads = std::cell::Cell::new(0);
        let expected = result.clone();
        let actual = load_api_key_from_stores(
            || Ok(None),
            || Ok(None),
            || {
                reads.set(reads.get() + 1);
                result
            },
        );
        assert_eq!(actual, expected);
        assert_eq!(reads.get(), 1);
    }
}

fn saved_credentials_restore_the_model_when_no_model_is_configured() {
    let secret = serde_json::to_string(&SavedCredential {
        model: "custom-model".into(),
        api_key: "test-key".into(),
    })
    .unwrap();
    let mut config = Config {
        model: String::new(),
        ..Config::default()
    };
    restore_credential(&mut config, secret).unwrap();
    assert_eq!(config.model, "custom-model");
    assert_eq!(config.api_key, "test-key");
}

fn legacy_keys_keep_the_configured_model() {
    let mut config = Config {
        model: "existing-model".into(),
        ..Config::default()
    };
    restore_credential(&mut config, "legacy-key".into()).unwrap();
    assert_eq!(config.model, "existing-model");
    assert_eq!(config.api_key, "legacy-key");
}

fn invalid_saved_credentials_do_not_change_the_configuration_or_expose_secrets() {
    let mut config = Config::default();
    let original = config.clone();
    let error = restore_credential(&mut config, r#"{"api_key":"secret"}"#.into()).unwrap_err();
    assert_eq!(config, original);
    assert!(!error.contains("secret"));
}

fn explicitly_provided_api_key_is_not_replaced() {
    let mut config = Config {
        api_key: "from-environment".into(),
        ..Config::default()
    };
    load_api_key_if_needed(&mut config, None).unwrap();
    assert_eq!(config.api_key, "from-environment");

    config.api_key.clear();
    config.store_api_key = false;
    load_api_key_if_needed(&mut config, Some("/repo")).unwrap();
    assert!(config.api_key.is_empty());
}

fn omits_temperature_from_generation_requests() {
    let body = request_body(&Config::default(), "diff --git a/file b/file", None);
    assert!(body.get("temperature").is_none());
    assert_eq!(body.get("model"), Some(&json!(DEFAULT_MODEL)));
}

fn provider_errors_include_status_and_redacted_provider_detail() {
    for status in [302, 400, 401, 429, 500] {
        let error = api_error(status, "", &[]);
        assert!(error.contains(&format!("HTTP {status}")));
        assert!(!error.contains("hidden"));
    }
    let detailed = api_error(
        400,
        r#"{"error":{"message":"Model gpt-missing does not exist","code":"model_not_found"}}"#,
        &[],
    );
    let (shown, log) = detailed.split_once(PROVIDER_LOG_SEPARATOR).unwrap();
    assert!(shown.contains("HTTP 400"));
    assert!(shown.contains("Model gpt-missing does not exist"));
    assert!(!shown.contains("model_not_found"));
    assert!(log.contains("model_not_found"));
    assert!(!detailed.contains(PROVIDER_DETAILS_SEPARATOR));
    let secret = "sk-live-abcdefghijklmnopqrstuvwxyz";
    let redacted = api_error(
        401,
        &format!(r#"{{"error":{{"message":"bad key {secret} and quota exceeded"}}}}"#),
        &[secret],
    );
    assert!(redacted.contains("quota exceeded"));
    assert!(redacted.contains("[redacted]"));
    assert!(!redacted.contains(secret));
    let plain = api_error(404, "model is not installed", &[]);
    assert!(plain.contains("HTTP 404"));
    assert!(plain.contains("model is not installed"));
    let wrapped = api_error(
        400,
        r#"Engine protocol predict request returned 400: {"error":{"code":400,"message":"request exceeds the available context size","type":"exceed_context_size_error","n_prompt_tokens":9456,"n_ctx":8192}}"#,
        &[],
    );
    let (shown, log) = wrapped.split_once(PROVIDER_LOG_SEPARATOR).unwrap();
    assert!(shown.contains("HTTP 400"));
    assert!(shown.contains("request exceeds the available context size"));
    assert!(!shown.contains("n_ctx"));
    assert!(log.contains("\"n_ctx\": 8192"));
    assert!(log.contains("exceed_context_size_error"));
    assert!(!log.contains("\\\""));
    let nested = api_error(
        400,
        r#"{"error":"Engine protocol predict request returned 400: {\"error\":{\"code\":400,\"message\":\"request (13431 tokens) exceeds the available context size (8192 tokens), try increasing it\",\"type\":\"exceed_context_size_error\",\"n_prompt_tokens\":13431,\"n_ctx\":8192}}"}"#,
        &[],
    );
    let (shown, log) = nested.split_once(PROVIDER_LOG_SEPARATOR).unwrap();
    assert!(shown.contains("request (13431 tokens) exceeds the available context size (8192 tokens), try increasing it"));
    assert!(!shown.contains("n_prompt_tokens"));
    assert!(log.contains("\"n_ctx\": 8192"));
    assert!(!log.contains("\\\""));
    let complex = api_error(500, r#"{"status":"failed","attempt":2,"retry":false}"#, &[]);
    let (shown, details) = complex.split_once(PROVIDER_DETAILS_SEPARATOR).unwrap();
    assert!(shown.contains("HTTP 500"));
    assert!(details.contains("\"attempt\": 2"));
    assert!(!complex.contains(PROVIDER_LOG_SEPARATOR));
    let echoed = api_error(
        403,
        "Bearer ghp_abcdefghijklmnopqrstuvwxyz was rejected",
        &[],
    );
    assert!(echoed.contains("was rejected"));
    assert!(!echoed.contains("ghp_abcdefghijklmnopqrstuvwxyz"));
}

fn endpoints_require_secure_transport_and_separate_authentication() {
    for endpoint in [
        "http://example.test/v1",
        "http://192.168.1.2/v1",
        "https://user:secret@example.test/v1",
        "https://example.test/v1?token=secret",
        "https://example.test/v1#secret",
        "https://",
        "file:///tmp/key",
    ] {
        let config = Config {
            endpoint: endpoint.into(),
            ..Config::default()
        };
        assert!(config.validate().is_err(), "{endpoint}");
        assert!(models_endpoint(endpoint).is_err());
        assert!(request_endpoint(&config).is_err());
        assert!(!config.validate().unwrap_err().contains("secret"));
    }
    for endpoint in [
        DEFAULT_ENDPOINT,
        "http://127.0.0.1:1234/v1",
        "http://[::1]:1234/v1",
    ] {
        let config = Config {
            endpoint: endpoint.into(),
            ..Config::default()
        };
        assert!(config.validate().is_ok());
        assert!(request_endpoint(&config)
            .unwrap()
            .ends_with("/chat/completions"));
    }
}

fn validates_configuration_without_exposing_key() {
    let mut config = Config::default();
    assert!(config.validate().is_ok());
    config.api_key = "secret".into();
    assert!(config.validate().is_ok());
    let saved = serde_json::to_string(&config).unwrap();
    assert!(!saved.contains("secret"));
    let saved: Value = serde_json::from_str(&saved).unwrap();
    assert!(saved.get("api_key").is_none());
    assert_eq!(saved.get("store_api_key"), Some(&Value::Bool(true)));
}

fn keychain_fallback_is_only_used_when_protected_storage_is_unavailable() {
    assert_eq!(
        with_keychain_fallback(
            || Ok("protected-key"),
            || panic!("must not read the login keychain after protected access"),
        ),
        Ok("protected-key"),
    );
    assert_eq!(
        with_keychain_fallback(
            || Err(ProtectedKeychainError::Unavailable),
            || Ok("login-key"),
        ),
        Ok("login-key"),
    );
    for error in [
        "Touch ID cancelled",
        "authentication failed",
        "invalid UTF-8",
    ] {
        assert_eq!(
            with_keychain_fallback(
                || Err::<(), _>(ProtectedKeychainError::Failed(error.into())),
                || panic!("must not fall back after a protected access failure"),
            ),
            Err(error.into()),
        );
    }
}

fn keychain_fallback_reports_login_storage_failures() {
    let result = with_keychain_fallback(
        || Err::<(), _>(ProtectedKeychainError::Unavailable),
        || Err("login keychain locked".into()),
    );
    assert_eq!(result, Err("login keychain locked".into()));
}

fn loading_saved_key_preserves_the_configured_model() {
    let mut config = Config {
        model: "new-selection".into(),
        ..Config::default()
    };
    restore_credential(
        &mut config,
        r#"{"model":"old-selection","api_key":"saved-key"}"#.into(),
    )
    .unwrap();
    assert_eq!(config.model, "new-selection");
    assert_eq!(config.api_key, "saved-key");
}
