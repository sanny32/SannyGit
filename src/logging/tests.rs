use super::*;

fn log_path() -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    std::env::temp_dir()
        .join(format!(
            "sannygit-log-test-{}-{}-{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
        .join("sannygit.log")
}

#[test]
fn levels_filter_events_and_shutdown_drains_the_queue() {
    let path = log_path();
    let mut logger = Logger::start(path.clone(), Level::Warn).unwrap();
    logger.emit(
        &Event::new(Level::Info, Category::App, "app.filtered").detail("filtered information"),
        None,
    );
    logger.emit(
        &Event::new(Level::Warn, Category::Llm, "llm.models_refresh_failed")
            .outcome(Outcome::Err)
            .detail("model list failed"),
        None,
    );
    logger.emit(
        &Event::new(Level::Error, Category::Job, "job.failed")
            .outcome(Outcome::Err)
            .detail("operation failed"),
        None,
    );
    logger.level = Level::Off;
    logger.emit(
        &Event::new(Level::Error, Category::Job, "job.filtered").detail("filtered error"),
        None,
    );
    logger.finish();

    let log = fs::read_to_string(&path).unwrap();
    let lines: Vec<_> = log.lines().collect();
    assert_eq!(lines.len(), 2);
    let (timestamp, warning) = lines[0].split_once(' ').unwrap();
    assert!(chrono::DateTime::parse_from_rfc3339(timestamp).is_ok());
    assert_eq!(
        warning,
        "[WARN] cat=llm event=llm.models_refresh_failed outcome=err detail=\"model list failed\""
    );
    assert!(lines[1]
        .ends_with("[ERROR] cat=job event=job.failed outcome=err detail=\"operation failed\""));
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn operation_scope_correlates_nested_events_and_restores_previous_context() {
    assert!(current_operation().is_none());
    let outer = OperationContext::new(Some("D:/Work/repo-a".into()), Some("main".into()));
    let outer_id = outer.id;
    let path = log_path();
    let logger = Logger::start(path.clone(), Level::Debug).unwrap();

    {
        let _outer_guard = enter_operation(outer.clone());
        assert_eq!(current_operation().as_ref().map(|c| c.id), Some(outer_id));
        let ambient = current_operation();
        logger.emit(
            &Event::new(Level::Debug, Category::Git, "git.exec")
                .duration_ms(12)
                .outcome(Outcome::Ok)
                .field("cmd", "status")
                .field("exit", 0),
            ambient.as_ref(),
        );

        let inner = OperationContext::new(Some("D:/Work/repo-b".into()), Some("dev".into()));
        let inner_id = inner.id;
        {
            let _inner_guard = enter_operation(inner);
            assert_eq!(current_operation().as_ref().map(|c| c.id), Some(inner_id));
        }
        assert_eq!(current_operation().as_ref().map(|c| c.id), Some(outer_id));
    }
    assert!(current_operation().is_none());
    logger.finish();

    let log = fs::read_to_string(&path).unwrap();
    let line = log.lines().next().unwrap();
    assert!(line.contains(&format!("op={outer_id}")));
    assert!(line.contains("repo=\"D:/Work/repo-a\""));
    assert!(line.contains("branch=\"main\""));
    assert!(line.contains("duration_ms=12"));
    assert!(line.contains("outcome=ok"));
    assert!(line.contains("cmd=status"));
    assert!(line.contains("exit=0"));
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn structured_formatting_redacts_secrets_urls_and_multiline_injections() {
    let event = Event::new(Level::Error, Category::Llm, "llm.generate_finished")
        .repo("D:/Work/secret-project")
        .branch_opt(Some("feature/auth"))
        .outcome(Outcome::Err)
        .detail("Authorization: Bearer sk-live-12345\nhttps://alice:hunter2@example.invalid/repo");
    let line = format::format_event(Utc::now(), &event, None);
    assert_eq!(line.lines().count(), 1);
    assert!(line.contains("repo=\"D:/Work/secret-project\""));
    assert!(line.contains("branch=\"feature/auth\""));
    assert!(line.contains("potentially sensitive data"));
    for forbidden in ["sk-live-12345", "hunter2", "alice", "example.invalid"] {
        assert!(!line.contains(forbidden));
    }

    let provider = Event::new(Level::Error, Category::Llm, "llm.generate_finished")
        .outcome(Outcome::Err)
        .detail(format!(
            "LLM API returned HTTP 400. Check the endpoint, model, API key and provider limits.{}Engine protocol predict request returned 400:\n{{\n  \"n_prompt_tokens\": 9456,\n  \"message\": \"context size exceeded for sk-live-abcdefghijklmnopqrstuvwxyz\"\n}}",
            crate::llm::PROVIDER_DETAILS_SEPARATOR
        ));
    let provider_line = format::format_event(Utc::now(), &provider, None);
    assert_eq!(provider_line.lines().count(), 1);
    assert!(provider_line.contains("HTTP 400"));
    assert!(provider_line.contains("n_prompt_tokens"));
    assert!(provider_line.contains("context size exceeded"));
    assert!(provider_line.contains("[redacted]"));
    assert!(!provider_line.contains("sk-live-abcdefghijklmnopqrstuvwxyz"));

    let logged = Event::new(Level::Error, Category::Llm, "llm.generate_finished")
        .outcome(Outcome::Err)
        .detail(format!(
            "LLM API returned HTTP 400. request exceeds the available context size{}{{\"n_ctx\": 8192}}",
            crate::llm::PROVIDER_LOG_SEPARATOR
        ));
    let logged_line = format::format_event(Utc::now(), &logged, None);
    assert!(logged_line.contains("request exceeds the available context size"));
    assert!(logged_line.contains("n_ctx"));

    let git_details = Event::new(Level::Error, Category::Ui, "ui.error").detail(format!(
        "Git status failed.{}fatal: private helper output",
        crate::git::diagnostics::DETAILS_SEPARATOR
    ));
    let git_line = format::format_event(Utc::now(), &git_details, None);
    assert!(git_line.contains("Git status failed"));
    assert!(!git_line.contains("private helper output"));

    let url_repo = Event::new(Level::Info, Category::Job, "repo.opened")
        .repo("https://alice:hunter2@example.invalid/repo.git");
    let url_line = format::format_event(Utc::now(), &url_repo, None);
    assert!(url_line.contains("[Hidden: sensitive value]"));
    assert!(!url_line.contains("hunter2"));
}

#[test]
fn rotation_keeps_only_the_latest_backup() {
    let path = log_path();
    for line in ["first\n", "second\n", "third\n"] {
        append(&path, line, 8).unwrap();
    }
    assert_eq!(fs::read_to_string(&path).unwrap(), "third\n");
    assert_eq!(
        fs::read_to_string(path.with_extension("log.1")).unwrap(),
        "second\n"
    );
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn failed_writes_are_reported_to_the_application() {
    let path = log_path();
    let directory = path.parent().unwrap();
    fs::write(directory, "blocks creation of the log directory").unwrap();
    let logger = Logger::start(path.clone(), Level::Error).unwrap();
    let pending = Arc::clone(&logger.error);
    logger.emit(
        &Event::new(Level::Error, Category::App, "app.test").detail("First event"),
        None,
    );
    logger.emit(
        &Event::new(Level::Error, Category::App, "app.test").detail("Second event"),
        None,
    );
    logger.finish();
    assert!(pending
        .lock()
        .unwrap()
        .take()
        .unwrap()
        .starts_with("Cannot write the application log:"));
    fs::remove_file(directory).unwrap();
}
