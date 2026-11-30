use super::*;

#[test]
fn url_diagnostics_hide_complete_addresses_even_when_malformed_or_encoded() {
    for url in [
        "https://alice:hunter2@example.invalid/repo?auth=abc123#fragment",
        "ssh://alice:hunter2@example.invalid/repo",
        "https://example.invalid/abc123/repo",
        "https://alice%3Ahunter2@example.invalid/%61%62%63",
        "https://[malformed/alice:hunter2",
        "alice:hunter2@example.invalid:repo",
    ] {
        let error = CommandError::exited(
            "status",
            Some(128),
            format!("fatal: cannot access '{url}': connection refused").as_bytes(),
        );
        let shown = error.to_string();
        assert!(shown.contains("connection refused"));
        assert!(shown.contains("exit code: 128"));
        for hidden in [
            "alice",
            "hunter2",
            "abc123",
            "fragment",
            "%61",
            "example.invalid",
        ] {
            assert!(!shown.contains(hidden));
            assert!(!format!("{error:?}").contains(hidden));
        }
    }
}

#[test]
fn credential_markers_hide_the_entire_diagnostic_before_truncation() {
    for text in [
        "Authorization: Basic YWxhZGRpbjpvcGVuIHNlc2FtZQ==",
        "access_token=unlabelled-value",
        "API-Key: unlabelled-value",
        "client-secret: unlabelled-value",
        "pass\nword=unlabelled-value",
        "-----BEGIN OPENSSH PRIVATE KEY-----\nunlabelled-value\n-----END OPENSSH PRIVATE KEY-----",
        "ghp_unlabelled-value",
        "glpat-unlabelled-value",
        "sk-unlabelled-value",
        "eyJhbGciOiJIUzI1NiJ9.unlabelled-value.signature",
    ] {
        let raw = format!("{}\n{text}", "ordinary text ".repeat(DISPLAY_LIMIT));
        let error = CommandError::exited("config", Some(1), raw.as_bytes());
        let shown = error.to_string();
        assert!(shown.contains("potentially sensitive data"));
        assert!(!shown.contains("unlabelled-value"));
        assert!(!shown.contains("YWxh"));
        assert!(!shown.contains("ordinary text"));
        assert!(!format!("{error:?}").contains("unlabelled-value"));
    }
}

#[test]
fn hook_network_and_unknown_operations_never_display_unlabelled_output() {
    for operation in [
        "commit",
        "stash",
        "switch",
        "checkout",
        "branch",
        "tag",
        "restore",
        "update-ref",
        "worktree",
        "fetch",
        "push",
        "clone",
        "ls-remote",
        "command",
    ] {
        let error = CommandError::exited(operation, Some(1), b"unlabelled-private-content");
        assert!(error.to_string().contains("Operation output hidden"));
        assert!(!format!("{error:?}").contains("unlabelled-private-content"));
    }
    assert_eq!(
        operation(&[
            "-c",
            "http.extraHeader=Authorization: Bearer hidden",
            "push"
        ]),
        "push"
    );
    assert_eq!(
        operation(&["https://alice:password@example.invalid"]),
        "command"
    );
    assert_eq!(operation(&["-c", "status"]), "command");
}

#[test]
fn localized_diagnostics_are_bounded_and_control_or_binary_output_is_hidden() {
    let message = "fatal: dépôt introuvable\r\n";
    let error = CommandError::exited("status", Some(128), message.as_bytes());
    assert!(error.to_string().contains("fatal: dépôt introuvable"));
    assert_eq!(error.kind, FailureKind::Exit);
    assert_eq!(error.exit_code, Some(128));
    let long = CommandError::exited("status", None, "é".repeat(DISPLAY_LIMIT).as_bytes());
    assert!(long.diagnostic.len() < DISPLAY_LIMIT + 100);
    assert!(long.to_string().contains("without an exit code"));
    assert!(long.diagnostic.ends_with("[Diagnostic truncated]"));
    for bytes in [
        b"\xffprivate".as_slice(),
        b"\x1b[31mprivate",
        b"private\0rest",
        "\u{202e}private".as_bytes(),
    ] {
        let error = CommandError::exited("status", Some(1), bytes);
        assert!(!error.to_string().contains("private"));
    }
    let huge = CommandError::exited(
        "status",
        Some(1),
        &vec![b'x'; super::super::OUTPUT_LIMIT + 1],
    );
    assert!(huge.diagnostic.contains("capture limit"));
}

#[test]
fn argv_summary_and_log_diagnostic_stay_single_line_and_secret_free() {
    assert_eq!(
        argv_summary(&["status", "--porcelain=v1", "-z", "--untracked-files=all"]),
        "status --porcelain=v1 -z --untracked-files=all"
    );
    assert_eq!(
        argv_summary(&[
            "-c",
            "http.extraHeader=Authorization: Bearer topsecret",
            "push",
            "--porcelain",
            "https://alice:hunter2@example.invalid/repo",
            "refs/heads/main",
        ]),
        "push --porcelain pos=2"
    );
    assert_eq!(
        argv_summary(&["commit", "-m", "private text", "--", "a.rs", "b.rs"]),
        "commit -m pos=1 paths=2"
    );
    let err = CommandError::exited("status", Some(128), b"fatal: line1\nline2\n");
    assert_eq!(err.log_diagnostic().as_deref(), Some("fatal: line1 line2"));
    let hidden = CommandError::exited("push", Some(1), b"secret-hook-output");
    assert!(hidden
        .log_diagnostic()
        .unwrap()
        .contains("Operation output hidden"));
}
