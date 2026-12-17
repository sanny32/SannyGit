use super::*;

#[test]
fn message_generation_drafts_cancellation_and_modes() {
    changing_selection_hides_previous_diff_and_discards_late_result();
    cancelling_generation_preserves_draft_and_discards_late_results();
    cancelling_generation_does_not_cancel_other_workers();
    generated_commit_message_updates_draft_and_errors_preserve_it();
    staged_mode_gates_commit_preview_and_generation_but_allows_message_only_amend();
    generation_requires_files_in_the_selected_mode_even_when_amending();
    commit_and_generation_accept_unstaged_and_untracked_files();
    amend_loads_head_message_restores_draft_and_allows_rewording();
}

#[test]
fn message_generation_requests_concurrency_and_usage() {
    check_generation_request(false);
    check_generation_request(true);
    generation_keeps_reads_available_and_blocks_file_changes();
    generation_preparation_failure_preserves_draft_and_reports_a_modal_error();
    generation_records_session_and_persisted_token_usage_by_provider_and_repository();
}

#[test]
fn message_generation_automatic_staged_mode_and_amend_protection() {
    automatic_staged_mode_requires_successful_staging_and_enabled_preference();
    opening_repository_uses_staged_mode_only_when_enabled_and_index_has_changes();
    empty_index_restores_all_changes_after_unstaging_last_file_when_enabled();
    amend_protects_published_head_and_preserves_draft_and_index();
}

fn changing_selection_hides_previous_diff_and_discards_late_result() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Dark);
    app.workspace.changes = crate::mock_data::changes();
    app.workspace.selection.active = 0;
    app.workspace.loaded_diff = Some(0);
    app.workspace.diff_preview = Some(crate::models::DiffPreview::new("+old"));
    assert!(app.selected_diff().is_some());
    app.workspace.selection.active = 1;
    assert!(app.selected_diff().is_none());
    deliver(
        &mut app,
        WorkerResult::Diff {
            index: 0,
            result: Err("stale error".into()),
        },
    );
    assert!(app.workspace.error.is_none());
    assert!(app.selected_diff().is_none());
}
fn cancelling_generation_preserves_draft_and_discards_late_results() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.workspace.commit.message = "Existing draft".into();
    let cancel = Arc::new(AtomicBool::new(false));
    app.workspace.commit.generation_cancel = Some(cancel.clone());
    app.workspace.commit.generating_message = true;
    let (sender, receiver) = mpsc::channel();
    app.tasks.generation_worker = Some(receiver.into());
    sender
        .send(commit_message_result(Ok("Already queued response".into())))
        .unwrap();
    app.cancel_commit_message_generation();
    assert!(cancel.load(Ordering::Relaxed));
    assert!(!app.busy());
    assert!(!app.workspace.commit.generating_message);
    assert!(app.workspace.commit.generation_cancel.is_none());
    assert_eq!(app.workspace.commit.message, "Existing draft");
    assert!(app.workspace.error.is_none());
    assert_eq!(app.workspace.status, "Commit message generation cancelled");
    assert!(sender
        .send(commit_message_result(Ok("Late response".into())))
        .is_err());

    // A new generation can finish normally; the old sender is isolated.
    app.workspace.commit.generating_message = true;
    deliver(&mut app, commit_message_result(Ok("New response".into())));
    assert_eq!(app.workspace.commit.message, "New response");
}
fn cancelling_generation_does_not_cancel_other_workers() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let (_sender, receiver) = mpsc::channel();
    app.tasks.worker = Some(receiver.into());
    app.workspace.status = "Loading repository".into();
    app.cancel_commit_message_generation();
    assert!(app.busy());
    assert_eq!(app.workspace.status, "Loading repository");
}
fn generated_commit_message_updates_draft_and_errors_preserve_it() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.workspace.commit.message = "Existing draft".into();
    app.workspace.commit.generating_message = true;
    deliver(
        &mut app,
        commit_message_result(Ok("Generated message".into())),
    );
    assert_eq!(app.workspace.commit.message, "Generated message");
    assert_eq!(app.workspace.status, "Commit message generated");
    assert!(!app.workspace.commit.generating_message);

    app.workspace.commit.generating_message = true;
    deliver(
        &mut app,
        commit_message_result(Err("Provider unavailable".into())),
    );
    assert_eq!(app.workspace.commit.message, "Generated message");
    assert_eq!(app.workspace.error.as_deref(), Some("Provider unavailable"));
    assert!(!app.workspace.commit.generating_message);
}
fn staged_mode_gates_commit_preview_and_generation_but_allows_message_only_amend() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    assert_eq!(app.workspace.commit.contents, git::CommitContents::All);
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.workspace.commit.message = "Draft".into();
    app.workspace.changes = crate::mock_data::changes();
    for change in &mut app.workspace.changes {
        change.staged = false;
        change.kind = crate::models::ChangeKind::Modified;
    }
    app.workspace.commit.contents = git::CommitContents::Staged;
    assert!(app.commit_blocker().unwrap().contains("no staged"));
    assert!(app
        .generate_commit_message_blocker()
        .unwrap()
        .contains("no staged"));
    app.workspace.changes[0].staged = true;
    assert!(app.commit_blocker().is_none());
    assert!(app.generate_commit_message_blocker().is_none());
    app.workspace.changes.clear();
    app.workspace.commit.amend = true;
    app.workspace.commit.amend_head = Some("a".repeat(40));
    assert!(app.commit_blocker().is_none());
    assert!(app.generate_commit_message_blocker().is_some());
    assert_eq!(app.workspace.commit.message, "Draft");
}
fn generation_requires_files_in_the_selected_mode_even_when_amending() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.workspace.commit.message = "Draft".into();
    for amend in [false, true] {
        app.workspace.commit.amend = amend;
        app.workspace.commit.amend_head = amend.then(|| "a".repeat(40));
        for mode in [git::CommitContents::All, git::CommitContents::Staged] {
            app.workspace.commit.contents = mode;
            app.workspace.changes.clear();
            assert!(app.generate_commit_message_blocker().is_some());
            app.generate_commit_message();
            assert!(!app.busy());
            assert!(!app.workspace.commit.generating_message);
            assert_eq!(app.workspace.commit.message, "Draft");

            app.workspace.changes = crate::mock_data::changes();
            for change in &mut app.workspace.changes {
                change.staged = false;
            }
            assert_eq!(
                app.generate_commit_message_blocker().is_none(),
                mode == git::CommitContents::All
            );
            app.workspace.changes[0].staged = true;
            assert!(app.generate_commit_message_blocker().is_none());
        }
    }
}
fn commit_and_generation_accept_unstaged_and_untracked_files() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    assert!(app.commit_blocker().is_some());
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.workspace.changes = crate::mock_data::changes();
    app.workspace.commit.message = "Message".into();
    assert!(app.commit_blocker().unwrap().contains("Refresh"));
    app.set_view_current(true);
    for change in &mut app.workspace.changes {
        change.staged = false;
    }
    assert!(app.commit_blocker().is_none());
    assert!(app.generate_commit_message_blocker().is_none());
    for change in &mut app.workspace.changes {
        change.kind = crate::models::ChangeKind::Untracked;
    }
    assert!(app.commit_blocker().is_none());
    assert!(app.generate_commit_message_blocker().is_none());
    let changes = std::mem::take(&mut app.workspace.changes);
    assert!(app.commit_blocker().is_some());
    assert!(app.generate_commit_message_blocker().is_some());
    app.workspace.changes = changes;
    app.workspace.changes[0].kind = crate::models::ChangeKind::Modified;
    app.workspace.commit.message = " \n\t".into();
    assert!(app.commit_blocker().unwrap().contains("message"));
    app.create_commit();
    assert!(!app.busy());
    app.workspace.commit.message = "Valid message".into();
    assert!(app.commit_blocker().is_none());
    app.workspace.changes[0].staged = true;
    assert!(app.staging_allowed(0, false));
    app.workspace.changes[0].kind = crate::models::ChangeKind::Conflicted;
    assert!(app.commit_blocker().unwrap().contains("conflicts"));
    assert!(!app.staging_allowed(0, true));
    assert!(!app.staging_allowed(0, false));
}
fn amend_loads_head_message_restores_draft_and_allows_rewording() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    assert!(app.amend_blocker().is_some());
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.branches.current = true;
    assert!(app.amend_blocker().unwrap().contains("no commit"));
    app.branches.branch_head_exists = true;
    assert!(app.amend_blocker().is_none());
    app.workspace.commit.message = "Draft".into();
    deliver(
        &mut app,
        WorkerResult::AmendMessage(Err("Cannot read HEAD".into())),
    );
    assert_eq!(app.workspace.commit.message, "Draft");
    assert!(!app.workspace.commit.amend);
    deliver(
        &mut app,
        WorkerResult::AmendMessage(Ok(("a".repeat(40), "Last message\n\nBody".into()))),
    );
    assert!(app.workspace.commit.amend);
    assert_eq!(app.workspace.commit.message, "Last message\n\nBody");
    assert!(app.workspace.changes.is_empty());
    assert!(app.commit_blocker().is_none());
    app.workspace.commit.message = "Edited message".into();
    app.set_amend(false);
    assert_eq!(app.workspace.commit.message, "Draft");
    assert!(!app.workspace.commit.amend);
    assert!(app.workspace.commit.amend_head.is_none());
    assert!(app.commit_blocker().unwrap().contains("no changes"));
}
fn commit_message_result(result: Result<String, String>) -> WorkerResult {
    WorkerResult::CommitMessage {
        result: result.map(|message| crate::llm::GenerationResult {
            message,
            usage: None,
            model: None,
        }),
        config: crate::llm::Config::default(),
        repository: None,
        repository_path: None,
    }
}
fn check_generation_request(stage_first: bool) {
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
        time::{Duration, Instant},
    };
    let repo = crate::test_support::TempRepo::new();
    repo.write("review.txt", "reviewed contents\n");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.settings.llm_config.endpoint = format!("http://{}/v1", listener.local_addr().unwrap());
    app.settings.llm_config.store_api_key = false;
    app.workspace.commit.message = "Keep draft".into();
    if stage_first {
        let index = app
            .workspace
            .changes
            .iter()
            .position(|file| file.path == "review.txt")
            .unwrap();
        app.set_staged(index, true);
        let deadline = Instant::now() + Duration::from_secs(30);
        while app.busy() {
            assert!(Instant::now() < deadline);
            app.poll_worker();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
        assert_eq!(app.workspace.commit.contents, git::CommitContents::Staged);
        repo.write("review.txt", "unstaged edits in the staged file\n");
        repo.write("excluded.txt", "unstaged file must not reach the LLM\n");
    }
    let patch = git::commit_patch(
        &SYSTEM_GIT,
        &repo.0,
        app.workspace.commit.contents,
        None,
        git::CommitPatchOptions {
            max_new_file_content_bytes: usize::MAX,
            ..git::CommitPatchOptions::default()
        },
    )
    .unwrap();
    if stage_first {
        assert!(!patch.contains("unstaged edits"));
        assert!(!patch.contains("excluded.txt"));
    }
    app.settings.repository_llm_instructions.insert(
        app.repository_list.repositories[app.repository_list.selected_repository]
            .path
            .clone(),
        "Repository-specific instructions".into(),
    );
    assert!(patch.contains("reviewed contents"));
    let server = std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut socket = loop {
            match listener.accept() {
                Ok((socket, _)) => break socket,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(Instant::now() < deadline);
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(error) => panic!("{error}"),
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
        let mut bytes = vec![0; length];
        reader.read_exact(&mut bytes).unwrap();
        let body = r#"{"choices":[{"message":{"content":"Reviewed message"}}]}"#;
        write!(
            socket,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        serde_json::from_slice::<serde_json::Value>(&bytes).unwrap()
    });
    app.generate_commit_message();
    assert!(app.workspace.commit.generating_message);
    assert_eq!(app.workspace.commit.message, "Keep draft");
    let deadline = Instant::now() + Duration::from_secs(10);
    while app.busy() {
        assert!(Instant::now() < deadline);
        app.poll_worker();
        std::thread::sleep(Duration::from_millis(5));
    }
    let request = server.join().unwrap();
    assert_eq!(
        request["messages"][0]["content"],
        "Repository-specific instructions"
    );
    assert_eq!(
        request["messages"][1]["content"],
        format!("Generate a commit message for these changes:\n\n{patch}")
    );
    assert_eq!(app.workspace.commit.message, "Reviewed message");
    assert_eq!(
        std::fs::read_to_string(repo.0.join("review.txt")).unwrap(),
        if stage_first {
            "unstaged edits in the staged file\n"
        } else {
            "reviewed contents\n"
        }
    );
}
fn generation_keeps_reads_available_and_blocks_file_changes() {
    use crate::menu::MenuAction;

    let repo = crate::test_support::TempRepo::new();
    repo.write("a.txt", "alpha\n");
    repo.write("b.txt", "beta\n");
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.settings.llm_config.endpoint = "http://127.0.0.1:1/v1".into();
    app.settings.llm_config.store_api_key = false;
    let ctx = egui::Context::default();
    let first = app
        .workspace
        .changes
        .iter()
        .position(|change| change.path == "a.txt")
        .unwrap();
    app.workspace.selection.active = first;
    app.load_selected_diff(&ctx);
    assert!(app.tasks.diff_worker.is_some());
    app.generate_commit_message();
    assert!(app.workspace.commit.generating_message);
    assert!(app.busy());
    assert!(!app.blocks_reads());
    assert!(
        app.tasks.diff_worker.is_some(),
        "generation must not cancel an in-flight diff"
    );
    assert!(!app.staging_allowed(first, true));
    assert!(app.commit_blocker().is_some());
    assert!(!app.menu_action_enabled(MenuAction::Stage));
    assert!(!app.menu_action_enabled(MenuAction::Commit));
    assert!(!app.menu_action_enabled(MenuAction::Discard));
    assert!(app.menu_action_enabled(MenuAction::Refresh));
    assert!(app.menu_action_enabled(MenuAction::ReloadHistory));

    let second = app
        .workspace
        .changes
        .iter()
        .position(|change| change.path == "b.txt")
        .unwrap();
    app.workspace.selection.active = second;
    app.load_selected_diff(&ctx);
    assert!(
        app.tasks.diff_worker.is_some(),
        "selecting another file must load its diff during generation"
    );
    app.reload_history();
    assert!(app.workspace.history.history_pending);
    app.load_history();
    assert!(app.workspace.history.history_worker.is_some());
    app.reload_refs();
    assert!(app.branches.pending);
    app.cancel_commit_message_generation();
    assert!(!app.workspace.commit.generating_message);
    assert!(app.tasks.diff_worker.is_some());
    assert!(app.workspace.history.history_worker.is_some());
}
fn generation_preparation_failure_preserves_draft_and_reports_a_modal_error() {
    use std::time::{Duration, Instant};

    let repo = crate::test_support::TempRepo::new();
    repo.write("file", "initial contents\n");
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.settings.llm_config.endpoint = "http://127.0.0.1:1/v1".into();
    app.settings.llm_config.store_api_key = false;
    app.workspace.commit.message = "Keep draft".into();
    // The selected changes disappear before the worker reads the diff.
    std::fs::remove_file(repo.0.join("file")).unwrap();
    app.generate_commit_message();
    assert!(app.workspace.commit.generating_message);
    let deadline = Instant::now() + Duration::from_secs(10);
    while app.busy() {
        assert!(Instant::now() < deadline);
        app.poll_worker();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!app.workspace.commit.generating_message);
    assert!(app.workspace.commit.generation_cancel.is_none());
    assert_eq!(app.workspace.commit.message, "Keep draft");
    assert_eq!(
        app.workspace.error.as_deref(),
        Some("The commit diff is empty")
    );
    app.collect_errors();
    assert!(app
        .workspace
        .error_dialogs
        .pending
        .iter()
        .any(|error| error == "The commit diff is empty"));
}
fn automatic_staged_mode_requires_successful_staging_and_enabled_preference() {
    let repo = crate::test_support::TempRepo::new();
    repo.write("file.txt", "staged contents\n");
    repo.git(&["add", "--", "file.txt"]);
    for enabled in [false, true] {
        for (success, outcome, expected) in [
            (OperationKind::FileStaged, Ok(()), enabled),
            (
                OperationKind::FileStaged,
                Err("Staging failed".to_owned()),
                false,
            ),
            (OperationKind::IndexUpdated, Ok(()), false),
            (OperationKind::Fetch, Ok(()), false),
        ] {
            let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
            app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
            app.workspace.commit.contents = git::CommitContents::All;
            app.settings.preferences.staged_only_after_staging = enabled;
            deliver(
                &mut app,
                WorkerResult::Operation {
                    committed: false,
                    kind: success,
                    outcome,
                    snapshot: git::load(&SYSTEM_GIT, &repo.0),
                },
            );
            assert_eq!(
                app.workspace.commit.contents == git::CommitContents::Staged,
                expected
            );
        }
    }
}
fn opening_repository_uses_staged_mode_only_when_enabled_and_index_has_changes() {
    let repo = crate::test_support::TempRepo::new();
    repo.write("staged.txt", "index contents\n");
    for staged in [false, true] {
        if staged {
            repo.git(&["add", "--", "staged.txt"]);
        }
        for enabled in [false, true] {
            let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
            app.settings.preferences.staged_only_after_staging = enabled;
            // Reproduce reopening a saved repository before its first snapshot arrives.
            let snapshot = git::load(&SYSTEM_GIT, &repo.0).unwrap();
            app.repository_list.repositories.push(Repository {
                name: snapshot.repository.name.clone(),
                path: snapshot.repository.path.clone(),
            });
            app.apply_snapshot(snapshot);
            assert_eq!(
                app.workspace.commit.contents == git::CommitContents::Staged,
                enabled && staged
            );
            app.workspace.commit.contents = git::CommitContents::All;
            app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
            assert_eq!(
                app.workspace.commit.contents,
                git::CommitContents::All,
                "Refresh must preserve the user's mode"
            );
        }
    }
}
fn empty_index_restores_all_changes_after_unstaging_last_file_when_enabled() {
    for enabled in [false, true] {
        let repo = crate::test_support::TempRepo::new();
        repo.write("first.txt", "first\n");
        repo.write("last.txt", "last\n");
        repo.git(&["add", "--", "first.txt", "last.txt"]);
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
        app.settings.preferences.staged_only_after_staging = enabled;
        app.workspace.commit.contents = git::CommitContents::Staged;
        app.workspace.commit.message = "Keep draft".into();
        for path in ["first.txt", "last.txt"] {
            let index = app
                .workspace
                .changes
                .iter()
                .position(|change| change.path == path)
                .unwrap();
            app.set_staged(index, false);
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
            while app.busy() {
                assert!(std::time::Instant::now() < deadline);
                app.poll_worker();
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
            assert_eq!(
                app.workspace.commit.contents,
                if enabled && path == "last.txt" {
                    git::CommitContents::All
                } else {
                    git::CommitContents::Staged
                }
            );
            assert_eq!(app.workspace.commit.message, "Keep draft");
        }
    }
}

fn generation_records_session_and_persisted_token_usage_by_provider_and_repository() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let usage = crate::llm::TokenUsage {
        input: 1_500,
        output: 40,
        total: 1_540,
    };
    deliver(
        &mut app,
        WorkerResult::CommitMessage {
            result: Ok(crate::llm::GenerationResult {
                message: "feat: track token usage".into(),
                usage: Some(usage),
                model: Some("gpt-5.4-mini".into()),
            }),
            config: crate::llm::Config::default(),
            repository: None,
            repository_path: Some("/projects/alpha".into()),
        },
    );
    assert_eq!(app.workspace.commit.last_generation_tokens, Some(usage));
    assert_eq!(app.session_generation_tokens(), 1_540);
    assert_eq!(app.settings.llm_session_usage.last, Some(usage));
    assert_eq!(
        app.settings.llm_session_usage.last_model.as_deref(),
        Some("gpt-5.4-mini")
    );
    assert_eq!(app.settings.llm_session_usage.total.input, 1_500);
    assert_eq!(app.settings.llm_session_usage.total.output, 40);
    assert_eq!(app.settings.llm_usage.total.total, 1_540);
    assert_eq!(app.settings.llm_usage.by_provider["OpenAI"].total, 1_540);
    assert_eq!(app.settings.llm_usage.by_model["gpt-5.4-mini"].total, 1_540);
    assert_eq!(
        app.settings.llm_usage.repository("/projects/alpha").total,
        1_540
    );
    assert_eq!(
        app.settings.llm_usage.repository_models("/projects/alpha")["gpt-5.4-mini"].total,
        1_540
    );

    // Committing clears the commit-box badge without discarding session or lifetime stats.
    app.workspace.commit.finish_commit();
    assert_eq!(app.workspace.commit.last_generation_tokens, None);
    assert_eq!(app.settings.llm_session_usage.last, Some(usage));
    assert_eq!(app.session_generation_tokens(), 1_540);
    assert_eq!(app.settings.llm_usage.total.total, 1_540);
}

fn amend_protects_published_head_and_preserves_draft_and_index() {
    use crate::test_support::TempRepo;
    use std::time::{Duration, Instant};

    let repo = TempRepo::new();
    let remote_parent = TempRepo::new();
    let remote = remote_parent.0.join("remote.git");
    let remote = remote.to_str().unwrap();
    repo.git(&["init", "--bare", "--initial-branch=main", remote]);
    repo.git(&["remote", "add", "origin", remote]);
    repo.write("tracked", "original\n");
    repo.git(&["add", "tracked"]);
    repo.git(&["commit", "-m", "Original"]);
    let head = git::head_oid(&SYSTEM_GIT, &repo.0).unwrap();
    repo.write("tracked", "staged\n");
    repo.git(&["add", "tracked"]);
    repo.write("tracked", "unstaged\n");
    let index = repo.git(&["ls-files", "--stage"]);

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.branches.current = true;
    app.branches.branch_head_exists = true;
    app.workspace.commit.contents = git::CommitContents::All;
    app.workspace.commit.message = "Original draft".into();
    let wait = |app: &mut SannyGitApp| {
        let deadline = Instant::now() + Duration::from_secs(20);
        while app.busy() {
            app.poll_worker();
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
    };

    app.set_amend(true);
    wait(&mut app);
    assert!(app.workspace.commit.amend);
    app.workspace.commit.message = "Amend draft".into();

    // Publish HEAD after Amend has loaded, with no upstream on the local branch.
    repo.git(&["push", "origin", "HEAD:refs/heads/shared"]);
    app.create_commit();
    wait(&mut app);
    assert_eq!(app.workspace.error.as_deref(), Some(git::PUSHED_COMMIT));
    assert!(app.workspace.commit.amend);
    assert_eq!(app.workspace.commit.message, "Amend draft");
    assert_eq!(git::head_oid(&SYSTEM_GIT, &repo.0).unwrap(), head);
    assert_eq!(repo.git(&["ls-files", "--stage"]), index);
    assert_eq!(
        std::fs::read_to_string(repo.0.join("tracked")).unwrap(),
        "unstaged\n"
    );

    app.set_amend(false);
    app.branches.current = true;
    app.set_amend(true);
    wait(&mut app);
    assert_eq!(app.workspace.error.as_deref(), Some(git::PUSHED_COMMIT));
    assert!(!app.workspace.commit.amend);
    assert_eq!(app.workspace.commit.message, "Original draft");

    app.settings.preferences.allow_modifying_pushed_commits = true;
    app.set_amend(true);
    wait(&mut app);
    assert!(app.workspace.commit.amend);
    app.workspace.commit.message = "Allowed amend".into();
    app.create_commit();
    wait(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert_eq!(
        repo.git(&["show", "-s", "--format=%s", "HEAD"]).trim(),
        "Allowed amend"
    );
    assert_eq!(
        repo.git(&["rev-parse", "refs/remotes/origin/shared"])
            .trim(),
        head
    );
}
