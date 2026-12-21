use super::recovery::dubious_ownership_directory;
use super::*;

#[test]
fn git_add_and_trust_recovery_diagnostics() {
    git_add_recovery_matches_the_index_lock_failure();
    git_add_filter_output_cannot_offer_a_trust_repair();
    git_add_shows_the_index_lock_error_in_the_dialog();
    git_add_shows_the_unreadable_file_before_line_ending_warnings();
    dubious_ownership_directory_extracts_paths_and_rejects_wildcards();
    stdout_cannot_offer_trust_recovery();
}

#[test]
fn diagnostic_redaction_encoding_and_log_sanitization() {
    url_diagnostics_keep_full_addresses_in_error_messages();
    credential_markers_are_not_hidden_in_git_error_messages();
    hook_network_and_unknown_operations_show_output_only_in_display();
    localized_diagnostics_are_bounded_and_never_hidden_on_control_or_non_utf8();
    #[cfg(windows)]
    windows_ansi_diagnostics_decode_mixed_utf8_and_preserve_error_output();
    argv_summary_and_log_diagnostic_stay_single_line_and_secret_free();
}

#[test]
fn switch_and_worktree_diagnostics() {
    switch_recognizes_common_failures_and_keeps_stderr_in_details();
    switch_fallback_is_sanitized_and_excluded_from_logs();
    worktree_details_identify_subcommand_and_show_output();
}

fn git_add_recovery_matches_the_index_lock_failure() {
    use recovery::Recovery;

    for (reason, expected) in [
        ("File exists.", Some(Recovery::IndexLocked)),
        ("Permission denied.", Some(Recovery::IndexPermissionDenied)),
        ("No space left on device", Some(Recovery::IndexDiskFull)),
        ("Invalid argument", None),
    ] {
        let stderr = format!("fatal: Unable to create '/repo/.git/index.lock': {reason}");
        let error = CommandError::exited("add", Some(128), stderr.as_bytes());
        assert_eq!(recovery::for_error(&error.to_string()), expected);
    }
}

fn git_add_filter_output_cannot_offer_a_trust_repair() {
    let path = if cfg!(windows) {
        "D:/Work/Example"
    } else {
        "/work/example"
    };
    let stderr = format!("fatal: detected dubious ownership in repository at '{path}'");
    let error = CommandError::exited("add", Some(128), stderr.as_bytes());
    assert!(recovery::for_error(&error.to_string()).is_none());

    let error = CommandError::exited("rev-parse", Some(128), stderr.as_bytes());
    assert!(matches!(
        recovery::for_error(&error.to_string()),
        Some(recovery::Recovery::TrustRepository(directory)) if directory == path
    ));
}

fn url_diagnostics_keep_full_addresses_in_error_messages() {
    for url in [
        "https://example.invalid/repo?ref=main#top",
        "ssh://git@example.invalid/repo",
        "https://example.invalid/org/repo",
        "git@example.invalid:org/repo.git",
    ] {
        let error = CommandError::exited(
            "fetch",
            Some(128),
            format!("fatal: unable to access '{url}': connection refused").as_bytes(),
        );
        let shown = error.to_string();
        assert!(shown.contains(url), "{shown}");
        assert!(shown.contains("connection refused"));
        assert!(shown.contains("exit code: 128"));
        assert!(!shown.contains("[URL hidden]"));
        assert!(!format!("{error:?}").contains(url));
        assert!(!redact_for_log(&shown).contains(url));
    }
}

fn credential_markers_are_not_hidden_in_git_error_messages() {
    for text in [
        "remote: Invalid username or token.",
        "fatal: Authentication failed for 'https://github.com/org/repo.git/'",
        "error: cannot read password from terminal",
        "Permission denied (publickey): ssh-ed25519 key rejected",
    ] {
        let error = CommandError::exited("push", Some(128), text.as_bytes());
        let shown = error.to_string();
        assert!(shown.contains(text), "{shown}");
        assert!(!shown.contains("potentially sensitive data"));
        assert!(!format!("{error:?}").contains(text));
        assert!(!redact_for_log(&shown).contains(text));
    }
}

fn git_add_shows_the_index_lock_error_in_the_dialog() {
    let diagnostic = "fatal: Unable to create 'D:/Work/Repo/.git/index.lock': Permission denied";
    let error = CommandError::exited("add", Some(128), diagnostic.as_bytes());
    assert!(error.to_string().contains(diagnostic));
}

fn git_add_shows_the_unreadable_file_before_line_ending_warnings() {
    let lf_warning = "warning: in the working copy of 'app.rs', LF will be replaced by CRLF the next time Git touches it";
    let crlf_warning = "warning: in the working copy of 'view.rs', CRLF will be replaced by LF the next time Git touches it";
    let failure = "error: open(\"assets/icons/aux.svg\"): No such file or directory\nerror: unable to index file 'assets/icons/aux.svg'\nfatal: adding files failed";
    let warnings = format!("{lf_warning}\r\n{crlf_warning}\r\n").repeat(60);
    let stderr = format!("{warnings}{failure}\n");

    let error = CommandError::exited("add", Some(128), stderr.as_bytes()).to_string();
    let (_, details) = error.split_once(DETAILS_SEPARATOR).unwrap();
    assert!(details.starts_with(&format!("{failure}\n{lf_warning}\n{crlf_warning}")));
    assert!(details.ends_with("[Diagnostic truncated]"));
}

fn hook_network_and_unknown_operations_show_output_only_in_display() {
    for operation in [
        "commit",
        "stash",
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
        assert!(error.to_string().contains("unlabelled-private-content"));
        assert!(!redact_for_log(&error.to_string()).contains("unlabelled-private-content"));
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

fn localized_diagnostics_are_bounded_and_never_hidden_on_control_or_non_utf8() {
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
        b"\x1b[31mfatal: colored error".as_slice(),
        b"fatal: detail\0rest",
        "\u{202e}fatal: bidi detail".as_bytes(),
    ] {
        let error = CommandError::exited("status", Some(1), bytes);
        let shown = error.to_string();
        assert!(shown.contains("fatal:"), "{shown}");
        assert!(!shown.contains("unsupported control characters"));
    }
    let non_utf8 = CommandError::exited("status", Some(1), b"\xffinvalid-utf8-detail");
    let shown = non_utf8.to_string();
    assert!(shown.contains("invalid-utf8-detail"), "{shown}");
    assert!(!shown.contains("Non-UTF-8 Git diagnostic hidden"));

    let huge = CommandError::exited(
        "status",
        Some(1),
        &vec![b'x'; super::super::OUTPUT_LIMIT + 1],
    );
    assert!(huge.diagnostic.starts_with("xxxx"));
    assert!(huge.diagnostic.ends_with("[Diagnostic truncated]"));
    assert!(!huge.diagnostic.contains("capture limit"));
}

#[cfg(windows)]
fn windows_ansi_diagnostics_decode_mixed_utf8_and_preserve_error_output() {
    let mut mixed = Vec::new();
    mixed.extend_from_slice(
        "fatal: detected dubious ownership in repository at 'D:/Work/Проект'\n\
         'D:/Work/Проект' is owned by:\n\tBUILTIN/"
            .as_bytes(),
    );
    // "Администраторы" in Windows-1251, as emitted by Git for Windows LookupAccountSidA.
    mixed.extend_from_slice(&[
        0xc0, 0xe4, 0xec, 0xe8, 0xed, 0xe8, 0xf1, 0xf2, 0xf0, 0xe0, 0xf2, 0xee, 0xf0, 0xfb,
    ]);
    mixed.extend_from_slice(
        b" (S-1-5-32-544)\nTo add an exception for this directory, call:\n\n\
          \tgit config --global --add safe.directory D:/Work/\xd0\x9f\xd1\x80\xd0\xbe\xd0\xb5\xd0\xba\xd1\x82\n",
    );

    let decoded = decode_windows_stderr(&mixed, 1251).expect("mixed UTF-8 + CP1251 should decode");
    let shown = format_diagnostic(&decoded, false);
    assert!(shown.contains("fatal: detected dubious ownership in repository at 'D:/Work/Проект'"));
    assert!(shown.contains("BUILTIN/Администраторы (S-1-5-32-544)"));
    assert!(shown.contains("git config --global --add safe.directory D:/Work/Проект"));
    assert_eq!(decode_windows_stderr(b"\xffprivate", 65001), None);

    // Log redaction continues to protect structured log files.
    let sensitive = decode_windows_stderr(b"password=\xc0\xe4\xecsecret", 1251).unwrap();
    assert_eq!(
        redact(&sensitive),
        "[Diagnostic hidden: potentially sensitive data]"
    );

    #[link(name = "kernel32")]
    extern "system" {
        fn GetACP() -> u32;
    }
    // SAFETY: `GetACP` takes no arguments and returns the process ANSI code page.
    if unsafe { GetACP() } == 1251 {
        let error = CommandError::exited("rev-parse", Some(128), &mixed);
        let displayed = error.to_string();
        assert!(displayed.contains("BUILTIN/Администраторы (S-1-5-32-544)"));
        assert!(displayed.contains("git config --global --add safe.directory D:/Work/Проект"));
        assert!(!displayed.contains("Non-UTF-8 Git diagnostic hidden"));
    }
}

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
    assert!(!redact_for_log(&err.to_string()).contains("line1"));
}

fn dubious_ownership_directory_extracts_paths_and_rejects_wildcards() {
    let error = CommandError::exited(
        "rev-parse",
        Some(128),
        b"fatal: detected dubious ownership in repository at 'D:/Work/NaftaSimulator'\n\
          To add an exception for this directory, call:\n\n\
          \tgit config --global --add safe.directory D:/Work/NaftaSimulator\n",
    )
    .to_string();
    assert_eq!(
        dubious_ownership_directory(&error).as_deref(),
        Some("D:/Work/NaftaSimulator")
    );

    let with_spaces = "Git rev-parse failed.\n\nGit diagnostic:\n\
        fatal: detected dubious ownership in repository at 'D:/My Work/Bob's Repo'\n";
    assert_eq!(
        dubious_ownership_directory(with_spaces).as_deref(),
        Some("D:/My Work/Bob's Repo")
    );

    let localized = "Git rev-parse failed.\n\nGit diagnostic:\n\
        фатальная ошибка: обнаружен сомнительный владелец\n\
        \tgit config --global --add safe.directory '/mnt/my work/Bob'\\''s Repo'\n";
    assert_eq!(
        dubious_ownership_directory(localized).as_deref(),
        Some("/mnt/my work/Bob's Repo")
    );

    assert_eq!(
        dubious_ownership_directory("git config --global --add safe.directory *"),
        None
    );
    assert_eq!(
        dubious_ownership_directory("fatal: not a git repository"),
        None
    );
}

fn switch_recognizes_common_failures_and_keeps_stderr_in_details() {
    for (stderr, expected) in [
        (
            "error: Your local changes to the following files would be overwritten by checkout:\n\tnotes.md\nAborting",
            "Switching branches would overwrite local changes.",
        ),
        (
            "fatal: 'topic' is already used by worktree at '/other'",
            "This branch is checked out in another worktree.",
        ),
        (
            "fatal: cannot switch branch while rebasing",
            "A Git operation is in progress.",
        ),
        (
            "fatal: Unable to create '/repo/.git/index.lock': File exists.",
            "The Git index is locked.",
        ),
    ] {
        let error = CommandError::exited("switch", Some(1), stderr.as_bytes());
        let shown = error.to_string();
        assert!(shown.starts_with(expected), "{shown}");
        assert!(shown.contains(SWITCH_DETAILS_SEPARATOR));
        assert!(shown.contains(stderr.lines().next().unwrap()));
    }
}

fn switch_fallback_is_sanitized_and_excluded_from_logs() {
    let stderr = b"fatal: external helper failed at https://example.invalid/repo";
    let error = CommandError::exited("switch", Some(1), stderr);
    let shown = error.to_string();
    let (_, details) = shown.split_once(SWITCH_DETAILS_SEPARATOR).unwrap();
    assert_eq!(
        details,
        "fatal: external helper failed at https://example.invalid/repo"
    );
    assert!(!redact_for_log(&shown).contains("external helper"));

    let error = CommandError::exited("switch", Some(1), b"remote: invalid token");
    assert!(error.to_string().contains("remote: invalid token"));
    assert!(!redact_for_log(&error.to_string()).contains("invalid token"));
}
fn worktree_details_identify_subcommand_and_show_output() {
    let op = operation(&["worktree", "add", "--", "private-path", "main"]);
    let error = CommandError::exited(op, Some(129), b"private hook output").to_string();
    assert!(error.contains("Git worktree add exit code: 129."));
    assert!(error.contains("Git diagnostic:\nprivate hook output"));
}

fn stdout_cannot_offer_trust_recovery() {
    let error = CommandError::exited("rev-parse", Some(128), b"fatal: bad revision")
        .with_stdout(b"git config --global --add safe.directory /tmp/untrusted");
    assert!(recovery::for_error(&error.to_string()).is_none());
}
