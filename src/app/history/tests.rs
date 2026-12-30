use super::*;
use crate::test_support::SYSTEM_GIT;
use crate::{models::DiffPreview, test_support::linear_repo, theme::ThemeChoice};
use std::time::{Duration, Instant};

fn wait(app: &mut SannyGitApp) {
    app.load_history();
    let deadline = Instant::now() + Duration::from_secs(15);
    while app.workspace.history.history_worker.is_some() {
        assert!(!app.busy(), "History reads must not disable other controls");
        assert!(Instant::now() < deadline);
        app.poll_view_reads();
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn journal_reveals_head_after_open_and_successful_operations() {
    let repo = crate::test_support::TempRepo::new();
    repo.git(&["commit", "--allow-empty", "-m", "Current commit"]);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let snapshot = || crate::git::load(&SYSTEM_GIT, &repo.0);
    app.apply_worker_result(WorkerResult::Repository(snapshot()));
    wait(&mut app);
    let head = app.workspace.history.commits[0].hash.clone();
    assert_eq!(app.take_history_scroll(), Some((head.clone(), 0.0)));

    for (success, committed, succeeded) in [
        (OperationKind::CommitCreated, true, true),
        (OperationKind::Pull, false, true),
        (OperationKind::Push, false, true),
        (OperationKind::Push, false, false),
        (OperationKind::Fetch, false, true),
        (OperationKind::Checkout, false, true),
        (OperationKind::StashApplied, false, true),
    ] {
        app.workspace.history.journal_filter = "hidden".into();
        app.remember_history_scroll(head.clone(), 8.0);
        app.apply_worker_result(WorkerResult::Operation {
            committed,
            kind: success,
            outcome: if succeeded {
                Ok(())
            } else {
                Err("Failed".into())
            },
            snapshot: snapshot(),
        });
        assert_eq!(app.take_history_scroll(), None);
        wait(&mut app);
        let reveal = succeeded;
        assert_eq!(
            app.take_history_scroll(),
            Some((head.clone(), if reveal { 0.0 } else { 8.0 }))
        );
        assert_eq!(
            app.workspace.history.journal_filter,
            if reveal { "" } else { "hidden" }
        );
    }
}

#[test]
fn head_log_opens_the_current_commit_and_closes_a_ref_log() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let head = "a".repeat(40);
    let other = "b".repeat(40);
    app.repository_list
        .repositories
        .push(crate::models::Repository {
            name: "Repo".into(),
            path: "/repo".into(),
        });
    app.repository_list.selected_repository = 0;
    app.workspace.history.commits = vec![
        crate::models::Commit::new(
            "Head",
            String::new(),
            String::new(),
            String::new(),
            head.clone(),
            Vec::new(),
            0,
        ),
        crate::models::Commit::new(
            "Older",
            String::new(),
            String::new(),
            String::new(),
            other,
            Vec::new(),
            0,
        ),
    ];
    app.branches.entries.push(crate::models::BranchRef {
        created_unix: 0,
        name: "main".into(),
        full_name: "refs/heads/main".into(),
        hash: head.clone(),
        upstream: None,
        upstream_remote: None,
        upstream_delta: None,
        upstream_gone: false,
        worktree_path: None,
        tag_subject: None,
        current: true,
        kind: crate::models::RefKind::Local,
    });
    app.workspace.history.journal_filter = "noise".into();
    app.workspace.tag_log = Some(View {
        tag: Some("refs/tags/v1".into()),
        commit_details_open: true,
        ..View::default()
    });
    app.open_head_log();
    assert!(app.workspace.tag_log.is_none());
    assert!(app.workspace.history.commit_details_open);
    assert_eq!(
        app.workspace.history.selected_commit.as_deref(),
        Some(head.as_str())
    );
    assert!(app.workspace.history.journal_filter.is_empty());
    assert_eq!(
        app.workspace.history.reveal_commit.as_deref(),
        Some(head.as_str())
    );
}

#[test]
fn ref_log_selects_the_target_commit_and_preserves_the_journal() {
    let repo = crate::test_support::TempRepo::new();
    repo.write("base.txt", "Base\n");
    repo.git(&["add", "base.txt"]);
    repo.git(&["commit", "-m", "Base"]);
    repo.git(&["switch", "-c", "release"]);
    repo.write("release.txt", "Release content\n");
    repo.git(&["add", "release.txt"]);
    repo.git(&["commit", "-m", "Release"]);
    let tag_commit = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&["tag", "-a", "-m", "Release notes", "v1"]);
    repo.git(&["update-ref", "refs/remotes/origin/release", &tag_commit]);
    repo.git(&["switch", "main"]);
    repo.git(&["commit", "--allow-empty", "-m", "Main only"]);
    let head = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&["switch", "-c", "unrelated", "HEAD~"]);
    repo.git(&["commit", "--allow-empty", "-m", "Unrelated only"]);
    repo.git(&["switch", "main"]);

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(crate::git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.branches.entries = crate::branches::load(&SYSTEM_GIT, &repo.0).unwrap().refs;
    wait(&mut app);
    app.workspace.history.selected_commit = Some(head.clone());
    app.workspace.history.journal_filter = "Main only".into();
    for (reference, name) in [
        ("refs/tags/v1", "v1"),
        ("refs/remotes/origin/release", "origin/release"),
    ] {
        app.open_ref_log(reference.into());
        assert_eq!(app.history_window().ref_name(), Some(name));
        assert!(app.history_window().commit_details_open);
        let deadline = Instant::now() + Duration::from_secs(30);
        while app.history_window().commit_preview.is_none() {
            app.with_history_window(|app| {
                app.load_history();
                app.load_commit_preview();
            });
            app.poll_view_reads();
            let view = app.history_window();
            assert!(view.history_error.is_none(), "{:?}", view.history_error);
            assert!(
                view.commit_preview_error.is_none(),
                "{:?}",
                view.commit_preview_error
            );
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
        let view = app.history_window();
        assert_eq!(view.selected_commit.as_ref(), Some(&tag_commit));
        assert_eq!(view.reveal_commit.as_ref(), Some(&tag_commit));
        assert_eq!(view.selected_commit_file.as_deref(), Some("release.txt"));
        assert_eq!(view.commit_preview.as_ref().unwrap().added, 1);
        assert!(view.commits.iter().any(|commit| commit.hash == head));
        assert!(!view
            .commits
            .iter()
            .any(|commit| commit.subject() == "Unrelated only"));
        assert_eq!(app.workspace.history.selected_commit.as_ref(), Some(&head));
        assert_eq!(app.workspace.history.journal_filter, "Main only");
        assert!(!app
            .workspace
            .history
            .commits
            .iter()
            .any(|commit| commit.hash == tag_commit));
        app.close_history_window();
    }
    assert!(!app.history_window().commit_details_open);
    assert!(!app.history_window().history_loading);
    assert_eq!(app.history_window().selected_commit.as_ref(), Some(&head));
}

fn opened() -> (crate::test_support::TempRepo, SannyGitApp) {
    let repo = linear_repo(620);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(crate::git::load(&SYSTEM_GIT, &repo.0).unwrap());
    wait(&mut app);
    assert_eq!(app.workspace.history.commits.len(), backend::PAGE_SIZE);
    assert!(app.history_can_load_more());
    assert!(app.take_history_scroll().is_some());
    (repo, app)
}

#[test]
fn appending_preserves_loaded_rows_selection_preview_draft_and_scroll_anchor() {
    let (_repo, mut app) = opened();
    let hashes = app
        .workspace
        .history
        .commits
        .iter()
        .map(|commit| commit.hash.clone())
        .collect::<Vec<_>>();
    app.select_commit(hashes[450].clone());
    app.workspace.commit.message = "Keep draft".into();
    app.workspace.history.commit_preview = Some(DiffPreview::new("+selected commit diff\n"));
    let preview = app
        .workspace
        .history
        .commit_preview
        .as_ref()
        .unwrap()
        .lines
        .as_ptr();
    app.remember_history_scroll(hashes[400].clone(), 7.0);
    app.load_more_history();
    wait(&mut app);
    assert_eq!(app.workspace.history.commits.len(), 620);
    assert!(!app.history_can_load_more());
    assert_eq!(
        app.workspace
            .history
            .commits
            .iter()
            .take(backend::PAGE_SIZE)
            .map(|commit| commit.hash.clone())
            .collect::<Vec<_>>(),
        hashes
    );
    assert_eq!(
        app.workspace.history.selected_commit.as_deref(),
        Some(hashes[450].as_str())
    );
    assert_eq!(
        app.workspace
            .history
            .commit_preview
            .as_ref()
            .unwrap()
            .lines
            .as_ptr(),
        preview
    );
    assert_eq!(app.workspace.commit.message, "Keep draft");
    assert!(app.take_history_scroll().is_none());
    assert!(app
        .workspace
        .history
        .history_edges
        .at_row(500)
        .any(|edge| edge.child == 499 && edge.parent == 500));
}

#[test]
fn cancellation_discards_late_pages_and_retry_does_not_duplicate_rows() {
    let (repo, mut app) = opened();
    app.workspace.history.selected_commit = Some(app.workspace.history.commits[400].hash.clone());
    let selected = app.workspace.history.selected_commit.clone();
    app.load_more_history();
    app.load_history();
    let generation = app.workspace.history.history_session.generation;
    let flag = app
        .workspace
        .history
        .history_session
        .cancel
        .clone()
        .unwrap();
    app.cancel_history();
    assert!(flag.load(std::sync::atomic::Ordering::Relaxed));
    assert!(!app.busy());
    assert_eq!(app.workspace.history.commits.len(), 500);
    assert_eq!(app.workspace.history.selected_commit, selected);
    assert!(app.history_notice().is_some());
    let page = backend::more(
        &SYSTEM_GIT,
        &repo.0,
        app.workspace
            .history
            .history_session
            .cursor
            .as_ref()
            .unwrap(),
        app.workspace.history.commits.clone(),
        &AtomicBool::new(false),
    )
    .unwrap();
    let path = app.repository_list.repositories[0].path.clone();
    app.apply_history(path, false, generation, true, Ok(page));
    assert_eq!(app.workspace.history.commits.len(), 500);
    app.load_more_history();
    wait(&mut app);
    assert_eq!(app.workspace.history.commits.len(), 620);
    assert_eq!(app.workspace.history.selected_commit, selected);
    assert!(app.history_notice().is_none());
}

#[test]
fn cancelling_queued_history_does_not_detach_another_worker() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.queue_history_reload();
    let (sender, receiver) = std::sync::mpsc::channel();
    app.tasks.worker = Some(receiver.into());
    app.cancel_history();
    assert!(app.busy());
    assert!(!app.workspace.history.history_pending && !app.workspace.history.history_loading);
    sender
        .send(WorkerResult::AmendMessage(Ok((
            "a".repeat(40),
            "message".into(),
        ))))
        .unwrap();
    app.poll_worker();
    assert!(!app.busy());
}

#[test]
fn stale_head_keeps_rows_until_reload_which_retains_deep_selection() {
    let (repo, mut app) = opened();
    let selected = app.workspace.history.commits[499].hash.clone();
    let anchor = app.workspace.history.commits[490].hash.clone();
    app.workspace.history.selected_commit = Some(selected.clone());
    app.remember_history_scroll(anchor.clone(), 7.0);
    repo.git(&["commit", "--allow-empty", "-m", "External HEAD"]);
    app.load_more_history();
    wait(&mut app);
    assert!(app
        .workspace
        .history
        .history_error
        .as_deref()
        .unwrap()
        .contains("History changed"));
    assert_eq!(app.workspace.history.commits.len(), 500);
    assert_eq!(
        app.workspace.history.selected_commit.as_deref(),
        Some(selected.as_str())
    );
    app.reload_history();
    wait(&mut app);
    assert!(app.workspace.history.history_error.is_none());
    assert_eq!(app.workspace.history.commits.len(), 501);
    assert_eq!(app.workspace.history.commits[500].hash, selected);
    let head = app.workspace.history.commits[0].hash.clone();
    assert_eq!(app.take_history_scroll(), Some((head, 0.0)));
}

#[test]
fn scope_generation_and_repository_changes_reject_late_valid_pages() {
    let (repo, mut app) = opened();
    let path = app.repository_list.repositories[0].path.clone();
    let generation = app.workspace.history.history_session.generation;
    let page = backend::reload(
        &SYSTEM_GIT,
        &repo.0,
        false,
        500,
        &[],
        &AtomicBool::new(false),
    )
    .unwrap();
    app.workspace.history.history_all_branches = true;
    app.queue_history_reload();
    app.apply_history(path.clone(), false, generation, false, Ok(page));
    assert!(app.workspace.history.history_pending);
    app.close_repository(true);
    assert!(app.workspace.history.commits.is_empty());
    let page = backend::reload(
        &SYSTEM_GIT,
        &repo.0,
        true,
        500,
        &[],
        &AtomicBool::new(false),
    )
    .unwrap();
    app.apply_history(
        path,
        true,
        app.workspace.history.history_session.generation,
        false,
        Ok(page),
    );
    assert!(app.workspace.history.commits.is_empty());
}

#[test]
fn journal_keeps_rows_visible_until_reload_reveals_head() {
    use crate::theme::InterfaceStyle;
    use eframe::egui::{self, Context, Event, Modifiers, Pos2, RawInput, Rect};
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for style in [InterfaceStyle::Classic, InterfaceStyle::Modern] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let (repo, mut app) = opened();
                app.settings.theme = theme;
                app.settings.interface_style = style;
                app.workspace.history.selected_commit =
                    Some(app.workspace.history.commits[0].hash.clone());
                let selected = app.workspace.history.selected_commit.clone();
                let ctx = Context::default();
                crate::theme::install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                theme.apply(&ctx);
                let mut time = 0.0;
                let mut render = |app: &mut SannyGitApp, events| {
                    time += 0.1;
                    let mut output = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                            time: Some(time),
                            events,
                            ..Default::default()
                        },
                        |ui| crate::ui::show(ui, app),
                    );
                    output.textures_delta.clear();
                    output
                };
                let rows = |output: &egui::FullOutput| {
                    output
                        .shapes
                        .iter()
                        .filter_map(|shape| match &shape.shape {
                            egui::Shape::Text(text)
                                if text.galley.job.text.starts_with("History commit ")
                                    || text.galley.job.text == "New HEAD" =>
                            {
                                Some((text.galley.job.text.clone(), text.pos))
                            }
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                };
                for _ in 0..4 {
                    render(&mut app, vec![]);
                }
                let initial = render(&mut app, vec![]);
                let pointer = rows(&initial)[0].1;
                render(
                    &mut app,
                    vec![
                        Event::PointerMoved(pointer),
                        Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: egui::vec2(0.0, -100000.0),
                            phase: egui::TouchPhase::Move,
                            source: egui::MouseWheelSource::Wheel,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
                render(&mut app, vec![Event::PointerMoved(Pos2::ZERO)]);
                for _ in 0..12 {
                    render(&mut app, vec![]);
                }
                let before = rows(&render(&mut app, vec![]));
                assert_ne!(before, rows(&initial));
                repo.git(&["commit", "--allow-empty", "-m", "New HEAD"]);
                app.reload_history();
                assert_eq!(before, rows(&render(&mut app, vec![])));
                wait(&mut app);
                assert!(app.workspace.history.history_error.is_none());
                assert_eq!(app.workspace.history.commits.len(), 501);
                assert_eq!(app.workspace.history.selected_commit, selected);
                for _ in 0..3 {
                    render(&mut app, vec![]);
                }
                assert_eq!(
                    rows(&render(&mut app, vec![]))[0].0,
                    "New HEAD",
                    "HEAD was not visible: {theme:?} {style:?} {size:?}"
                );
            }
        }
    }
}

#[test]
fn more_click_is_not_reinterpreted_as_cancel_in_a_second_layout_pass() {
    use eframe::egui::{self, Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect};
    let (_repo, mut app) = opened();
    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    let render = |app: &mut SannyGitApp, events| {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1100.0, 700.0))),
                events,
                ..Default::default()
            },
            |ui| crate::ui::show(ui, app),
        );
        output.textures_delta.clear();
        output
    };
    for _ in 0..4 {
        render(&mut app, vec![]);
    }
    let output = render(&mut app, vec![]);
    let pointer = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.job.text == "More" => {
                Some(text.pos + text.galley.size() / 2.0)
            }
            _ => None,
        })
        .unwrap();
    render(
        &mut app,
        vec![
            Event::PointerMoved(pointer),
            Event::PointerButton {
                pos: pointer,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    app.workspace.history.history_session.restore =
        app.workspace.history.history_session.anchor.clone();
    let passes = ctx.cumulative_pass_nr();
    render(
        &mut app,
        vec![
            Event::PointerMoved(pointer),
            Event::PointerButton {
                pos: pointer,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    assert!(ctx.cumulative_pass_nr() >= passes + 2);
    assert!(app.workspace.history.history_pending && app.workspace.history.history_loading);
    assert!(app.history_notice().is_none());
    assert_eq!(app.workspace.history.commits.len(), 500);
}

#[test]
fn journal_commit_log_replaces_a_ref_log_and_reveals_that_commit() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let hash = "c".repeat(40);
    app.repository_list
        .repositories
        .push(crate::models::Repository {
            name: "Repo".into(),
            path: "/repo".into(),
        });
    app.repository_list.selected_repository = 0;
    app.workspace.history.commits = vec![crate::models::Commit::new(
        "Chosen",
        String::new(),
        String::new(),
        String::new(),
        hash.clone(),
        Vec::new(),
        0,
    )];
    app.workspace.tag_log = Some(View {
        tag: Some("refs/tags/v1".into()),
        commit_details_open: true,
        ..View::default()
    });
    assert!(app.open_commit_history(&hash));
    assert!(app.workspace.tag_log.is_none());
    assert!(app.workspace.history.commit_details_open);
    assert_eq!(
        app.workspace.history.selected_commit.as_deref(),
        Some(hash.as_str())
    );
    assert_eq!(
        app.workspace.history.reveal_commit.as_deref(),
        Some(hash.as_str())
    );
    assert!(!app.workspace.history.history_all_branches);
    assert!(!app.workspace.history.history_pending);
    assert!(!app.open_commit_history("missing"));
    assert_eq!(
        app.workspace.history.selected_commit.as_deref(),
        Some(hash.as_str())
    );
    app.workspace.history.history_all_branches = true;
    assert!(app.open_commit_history(&hash));
    assert!(!app.workspace.history.history_all_branches);
    assert!(app.workspace.history.history_pending && app.workspace.history.history_loading);
    assert_eq!(
        app.workspace.history.reveal_commit.as_deref(),
        Some(hash.as_str())
    );
}

#[test]
fn graph_row_lookup_matches_full_scan_across_merges_and_gaps() {
    let endpoints = [(0, 1), (0, 7), (1, 2), (3, 5), (4, 5), (7, 8), (10, 11)];
    let edges = GraphEdges::from(
        endpoints
            .map(|(child, parent)| HistoryEdge {
                child,
                parent,
                child_lane: 0,
                parent_lane: 0,
            })
            .into_iter()
            .collect::<Vec<_>>(),
    );
    for row in 0..=12 {
        let expected: Vec<_> = endpoints
            .iter()
            .copied()
            .filter(|&(child, parent)| child <= row && row <= parent)
            .collect();
        let actual: Vec<_> = edges
            .at_row(row)
            .map(|edge| (edge.child, edge.parent))
            .collect();
        assert_eq!(actual, expected, "row {row}");
    }
}
