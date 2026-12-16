use super::*;
use crate::{test_support::TempRepo, theme::ThemeChoice};
use std::time::{Duration, Instant};

fn wait_until(app: &mut SannyGitApp, ctx: &Context, pred: impl Fn(&SannyGitApp) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        app.poll_investigate(ctx);
        if pred(app) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("timed out waiting for investigate result");
}

#[test]
fn build_query_validates_all_modes_and_error_cases() {
    let ctx = Context::default();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.open_investigate_for(&ctx, ".".into(), "src/lib.rs".into(), None, None);
    let win = app.dialogs.investigate.as_mut().unwrap();
    assert!(win.loading());

    // Default LineRange 1..50 succeeds.
    assert!(matches!(
        win.build_query().unwrap().mode,
        InvestigateMode::LineRange { start: 1, end: 50 }
    ));

    // Invalid start/end lines.
    win.start_line = "abc".into();
    assert!(win.build_query().is_err());
    win.start_line = "5".into();
    win.end_line = "xyz".into();
    assert!(win.build_query().is_err());
    win.start_line = "0".into();
    win.end_line = "5".into();
    assert!(win.build_query().is_err());
    win.start_line = "10".into();
    win.end_line = "5".into();
    assert!(win.build_query().is_err());

    // Text mode.
    win.mode_kind = InvestigateModeKind::Text;
    win.search_text.clear();
    assert!(win.build_query().is_err());
    win.search_text = "needle".into();
    assert_eq!(
        win.build_query().unwrap().mode,
        InvestigateMode::Text {
            query: "needle".into()
        }
    );

    // Regex mode.
    win.mode_kind = InvestigateModeKind::Regex;
    win.search_text.clear();
    assert!(win.build_query().is_err());
    win.search_text = "fn\\s+foo".into();
    assert_eq!(
        win.build_query().unwrap().mode,
        InvestigateMode::Regex {
            pattern: "fn\\s+foo".into()
        }
    );

    // Symbol mode.
    win.mode_kind = InvestigateModeKind::Symbol;
    win.search_text = "   ".into();
    assert!(win.build_query().is_err());
    win.search_text = " my_func ".into();
    assert_eq!(
        win.build_query().unwrap().mode,
        InvestigateMode::Symbol {
            name: "my_func".into()
        }
    );
}

#[test]
fn open_investigate_for_sets_all_modes_and_polls_real_repo() {
    let ctx = Context::default();
    let repo = TempRepo::new();
    repo.write("hello.txt", "line1\nline2\nline3\n");
    repo.git(&["add", "hello.txt"]);
    repo.git(&["commit", "-m", "Add hello.txt"]);
    repo.write("hello.txt", "line1\nline2 changed\nline3\n");
    repo.git(&["add", "hello.txt"]);
    repo.git(&["commit", "-m", "Change line2"]);

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let root = repo.0.to_string_lossy().into_owned();
    app.repository_list.repositories = vec![crate::models::Repository {
        name: "test".into(),
        path: root.clone(),
    }];
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);

    // Test each mode constructor.
    for mode in [
        InvestigateMode::LineRange { start: 1, end: 3 },
        InvestigateMode::Text {
            query: "line2".into(),
        },
        InvestigateMode::Regex {
            pattern: "line[0-9]".into(),
        },
        InvestigateMode::Symbol {
            name: "main".into(),
        },
    ] {
        app.open_investigate_for(&ctx, root.clone(), "hello.txt".into(), None, Some(mode));
        assert!(app.dialogs.investigate.is_some());
    }

    // Run real LineRange query through poll_investigate.
    app.open_investigate_for(
        &ctx,
        root,
        "hello.txt".into(),
        Some("HEAD".into()),
        Some(InvestigateMode::LineRange { start: 1, end: 3 }),
    );
    wait_until(&mut app, &ctx, |app| {
        app.dialogs
            .investigate
            .as_ref()
            .is_some_and(|w| !w.loading() && w.result.is_some())
    });
    let win = app.dialogs.investigate.as_ref().unwrap();
    assert!(!win.result.as_ref().unwrap().entries.is_empty());
    assert_eq!(win.selected_entry, Some(0));

    // Invalid query on run_investigate_query reports error without starting pending load.
    app.workspace.error = None;
    app.dialogs.investigate.as_mut().unwrap().start_line = "0".into();
    app.run_investigate_query();
    assert!(app.workspace.error.is_some());

    // Valid rerun sets pending.
    app.dialogs.investigate.as_mut().unwrap().start_line = "1".into();
    app.run_investigate_query();
    assert!(app.dialogs.investigate.as_ref().unwrap().pending);

    app.close_investigate();
    assert!(app.dialogs.investigate.is_none());
    app.run_investigate_query();
    app.poll_investigate(&ctx);
}
