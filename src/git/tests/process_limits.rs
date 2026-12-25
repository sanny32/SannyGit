use super::*;

#[test]
fn command_results_keep_exit_codes_and_distinguish_cancellation_from_git_failure() {
    let repo = TempRepo::new();
    let output = execute(
        &SYSTEM_GIT,
        &repo.0,
        &["--version"],
        None,
        Some(TIMEOUT),
        None,
        CommandMode::Normal,
    )
    .unwrap();
    assert!(output.status.success());
    assert!(output.stdout.starts_with(b"git version"));
    assert!(!format!("{output:?}").contains("git version"));
    for (args, expected) in [
        (vec!["config", "--local", "--get", "sannygit.missing"], 1),
        (vec!["rev-parse", "--verify", "HEAD"], 128),
    ] {
        let error = run_checked(&SYSTEM_GIT, &repo.0, &args, None, TIMEOUT, None).unwrap_err();
        assert_eq!(error.kind, FailureKind::Exit);
        assert_eq!(error.exit_code, Some(expected));
        assert!(error
            .to_string()
            .contains(&format!("exit code: {expected}")));
    }
    let silent = run_checked(
        &SYSTEM_GIT,
        &repo.0,
        &["config", "--local", "--get", "sannygit.missing"],
        None,
        TIMEOUT,
        None,
    )
    .unwrap_err();
    assert!(silent.to_string().contains("Git produced no output."));
    let cancelled = AtomicBool::new(true);
    let error = run_checked(
        &SYSTEM_GIT,
        &repo.0,
        &["status"],
        None,
        TIMEOUT,
        Some(&cancelled),
    )
    .unwrap_err();
    assert_eq!(error.kind, FailureKind::Cancelled);
    assert_eq!(error.exit_code, None);
}
#[cfg(unix)]
#[test]
fn structured_timeouts_output_limits_and_failed_symbolic_refs_keep_their_meaning() {
    use std::os::unix::fs::PermissionsExt;
    let repo = TempRepo::new();
    let timeout = execute(
        &SYSTEM_GIT,
        &repo.0,
        &["-c", "alias.wait=!sleep 30", "wait"],
        None,
        Some(Duration::from_millis(100)),
        None,
        CommandMode::Normal,
    )
    .unwrap_err();
    assert_eq!(timeout.kind, FailureKind::TimedOut);
    assert_eq!(timeout.exit_code, None);
    let executable = repo.0.join("mock-git");
    std::fs::write(&executable, "#!/bin/sh\nwhile [ \"$#\" -gt 0 ]; do\ncase \"$1\" in\nrev-parse) pwd; exit 0;;\nsymbolic-ref) echo 'fatal: repository not found' >&2; exit 128;;\nesac\nshift\ndone\nexit 1\n").unwrap();
    std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o700)).unwrap();
    // Thread-local configuration cannot affect other tests.
    thread::scope(|scope| {
        scope.spawn(|| {
            let git = &GitContext::new(executable.to_string_lossy().into_owned());
            let error = load(git, &repo.0).err().unwrap();
            assert!(error.contains("symbolic-ref exit code: 128"));
            assert!(!error.contains("Detached at"));
            // Both streams reach the dialog, while Debug excludes command output.
            std::fs::write(&executable, "#!/bin/sh\necho 'raw-stdout-private-value'\necho 'raw-stderr-private-value' >&2\nexit 7\n").unwrap();
            let error = execute(git, &repo.0, &["push"], None, Some(TIMEOUT), None, CommandMode::Normal).unwrap_err();
            assert_eq!(error.kind, FailureKind::Exit);
            assert_eq!(error.exit_code, Some(7));
            let shown = error.to_string();
            assert!(shown.contains("raw-stderr-private-value"));
            assert!(shown.contains("stdout:\nraw-stdout-private-value"));
            assert!(!format!("{error:?}").contains("private-value"));
            std::fs::write(&executable, "#!/bin/sh\nhead -c 2097153 /dev/zero\n").unwrap();
            let error = execute(git, &repo.0, &["status"], None, Some(TIMEOUT), None, CommandMode::Normal).unwrap_err();
            assert_eq!(error.kind, FailureKind::OutputLimit);
            assert_eq!(error.exit_code, Some(0));
            assert!(error.to_string().contains("2 MiB"));
            std::fs::write(&executable, "#!/bin/sh\necho 'partial private-value' >&2\nsleep 30\n").unwrap();
            let cancel = AtomicBool::new(false);
            thread::scope(|scope| {
                scope.spawn(|| {
                    thread::sleep(Duration::from_millis(50));
                    signal_cancel(&cancel);
                });
                let error = execute(git, &repo.0, &["status"], None, Some(TIMEOUT), Some(&cancel), CommandMode::Normal).unwrap_err();
                assert_eq!(error.kind, FailureKind::Cancelled);
                assert_eq!(error.exit_code, None);
                assert!(!error.to_string().contains("private-value"));
            });
        }).join().unwrap();
    });
}
#[cfg(unix)]
#[test]
fn a_timed_out_git_process_does_not_signal_a_reused_pid() {
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::Ordering;
    let repo = TempRepo::new();
    let executable = repo.0.join("mock-git");
    std::fs::write(&executable, "#!/bin/sh\nexit 7\n").unwrap();
    std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o700)).unwrap();
    let git = GitContext::new(executable.to_string_lossy().into_owned());
    let stop = AtomicBool::new(false);
    thread::scope(|scope| {
        scope.spawn(|| {
            let repo = TempRepo::new();
            while !stop.load(Ordering::Relaxed) {
                let error = execute(
                    &SYSTEM_GIT,
                    &repo.0,
                    &["-c", "alias.wait=!sleep 30", "wait"],
                    None,
                    Some(Duration::from_millis(20)),
                    None,
                    CommandMode::Normal,
                )
                .unwrap_err();
                assert_eq!(error.kind, FailureKind::TimedOut);
                assert_eq!(error.exit_code, None);
            }
        });
        for _ in 0..40 {
            let error = execute(
                &git,
                &repo.0,
                &["push"],
                None,
                Some(TIMEOUT),
                None,
                CommandMode::Normal,
            )
            .unwrap_err();
            assert_eq!(error.kind, FailureKind::Exit, "{error}");
            assert_eq!(error.exit_code, Some(7), "{error}");
        }
        stop.store(true, Ordering::Relaxed);
    });
}
#[test]
fn sync_accepts_only_a_single_non_fast_forward_porcelain_rejection() {
    for reason in ["fetch first", "non-fast-forward"] {
        assert!(push_needs_pull(
            format!("To hidden\n!\t123:refs/heads/main\t[rejected] ({reason})\nDone\n").as_bytes()
        ));
    }
    for output in [
        "!\t123:refs/heads/main\t[remote rejected] (pre-receive hook declined)\n",
        "!\t123:refs/heads/main\t[rejected] (stale info)\n",
        "!\t123:refs/heads/main\t[rejected] (fetch first)\n!\t456:refs/heads/other\t[rejected] (fetch first)\n",
        "fatal: authentication failed", "", "=\t123:refs/heads/main\t[up to date]\n",
    ] {
        assert!(!push_needs_pull(output.as_bytes()), "{output}");
    }
}
#[test]
fn path_discovery_returns_the_first_executable_as_an_absolute_path() {
    let repo = TempRepo::new();
    let first = repo.0.join("first Git directory");
    let second = repo.0.join("second");
    std::fs::create_dir(&first).unwrap();
    std::fs::create_dir(&second).unwrap();
    let name = if cfg!(windows) { "git.exe" } else { "git" };
    let candidate = second.join(name);
    std::fs::write(&candidate, "test executable").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // A non-executable earlier PATH entry must be skipped.
        std::fs::write(first.join(name), "not executable").unwrap();
        std::fs::set_permissions(first.join(name), std::fs::Permissions::from_mode(0o600)).unwrap();
        std::fs::set_permissions(&candidate, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let search =
        std::env::join_paths([Path::new("first Git directory"), Path::new("second")]).unwrap();
    assert_eq!(find_executable_in(&search, &repo.0), Some(candidate));
    assert_eq!(find_executable_in(first.as_os_str(), &repo.0), None);
}
#[test]
fn configured_executable_reports_missing_file_without_falling_back() {
    thread::spawn(|| {
        let directory = std::env::temp_dir();
        let missing = directory.join(format!("missing Git executable {}", std::process::id()));
        let git = &GitContext::new(missing.to_string_lossy().into_owned());
        let typed = execute(
            git,
            &directory,
            &["--version"],
            None,
            Some(TIMEOUT),
            None,
            CommandMode::Normal,
        )
        .unwrap_err();
        assert_eq!(typed.kind, FailureKind::Start);
        assert_eq!(typed.exit_code, None);
        let error = run(git, &directory, &["--version"]).unwrap_err();
        assert!(error.contains(&*missing.to_string_lossy()));
        assert!(error.contains("Preferences > Git > Executable"));
        let git = &SYSTEM_GIT;
        assert!(run(git, &directory, &["--version"])
            .unwrap()
            .starts_with(b"git version"));
    })
    .join()
    .unwrap();
}
#[cfg(unix)]
#[test]
fn configured_executable_supports_spaces_and_preserves_arguments() {
    thread::spawn(|| {
        use std::os::unix::fs::PermissionsExt;
        let repo = TempRepo::new();
        let executable = repo.0.join("custom Git executable");
        std::fs::write(&executable, "#!/bin/sh\nprintf '%s\\n' \"$@\"\n").unwrap();
        std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o700)).unwrap();
        let git = &GitContext::new(executable.to_string_lossy().into_owned());
        let output = run(
            git,
            &repo.0,
            &["--version", "argument with spaces", "$(literal)"],
        )
        .unwrap();
        let lines: Vec<_> = String::from_utf8(output)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(
            &lines[..4],
            ["--no-pager", "--no-optional-locks", "-c", "color.ui=false"]
        );
        assert_eq!(lines[4], "-c");
        assert!(
            lines[5].starts_with("credential.helper=!") && lines[5].ends_with(" credential"),
            "{}",
            lines[5]
        );
        assert_eq!(
            &lines[6..],
            ["--version", "argument with spaces", "$(literal)"]
        );
    })
    .join()
    .unwrap();
}

#[test]
fn git_context_from_preferences_applies_clamped_timeout() {
    let mut preferences = crate::preferences::Preferences::default();
    assert_eq!(
        GitContext::from_preferences(&preferences).timeout(),
        Duration::from_secs(u64::from(
            crate::preferences::Preferences::DEFAULT_GIT_TIMEOUT_SECONDS
        ))
    );
    preferences.git_timeout_seconds = 60;
    assert_eq!(
        GitContext::from_preferences(&preferences).timeout(),
        Duration::from_secs(60)
    );
    preferences.git_timeout_seconds = 1;
    assert_eq!(
        GitContext::from_preferences(&preferences).timeout(),
        Duration::from_secs(u64::from(
            *crate::preferences::Preferences::GIT_TIMEOUT_RANGE.start()
        ))
    );
}
