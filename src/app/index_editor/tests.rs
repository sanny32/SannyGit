use super::*;
use crate::{
    diff_edit::DiffEdit,
    git::index_editor::Version,
    models::DiffPreview,
    test_support::{TempRepo, SYSTEM_GIT},
};
use std::time::{Duration, Instant};

fn settle(app: &mut SannyGitApp, ctx: &Context) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while app.busy()
        || app
            .dialogs
            .index_editor
            .as_ref()
            .is_some_and(Editor::loading)
    {
        assert!(Instant::now() < deadline);
        app.poll_worker();
        app.poll_index_editor(ctx);
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn editor_reports_explicit_reload_failure_and_keeps_background_failure_quiet() {
    let repo = TempRepo::new();
    repo.write("file", "contents");
    let ctx = Context::default();
    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.open_index_editor(&ctx);
    settle(&mut app, &ctx);

    for automatic in [true, false] {
        app.queue_index_editor_read(automatic);
        let (sender, receiver) = std::sync::mpsc::channel();
        sender.send(Err("Cannot load index editor".into())).unwrap();
        let editor = app.dialogs.index_editor.as_mut().unwrap();
        editor.pending = false;
        editor.reader = Some(receiver.into());
        app.poll_index_editor(&ctx);
        app.collect_errors();
        assert!(app
            .dialogs
            .index_editor
            .as_ref()
            .unwrap()
            .versions
            .is_some());
        assert_eq!(
            app.workspace.error_dialogs.pending.len(),
            usize::from(!automatic)
        );
    }
}

#[test]
fn editor_reloads_its_pinned_file_after_staging() {
    let repo = TempRepo::new();
    repo.write("file", "before\n");
    repo.git(&["add", "file"]);
    repo.git(&["commit", "-m", "base"]);
    repo.write("file", "after\n");

    let ctx = Context::default();
    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.open_index_editor(&ctx);
    settle(&mut app, &ctx);
    let expect_index = |app: &SannyGitApp, text| {
        let editor = app.dialogs.index_editor.as_ref().unwrap();
        assert_eq!(editor.path, "file");
        let versions = editor.versions.as_ref().unwrap();
        assert!(matches!(&versions.index, Version::Text(lines) if lines == &[text]));
    };
    expect_index(&app, "before");
    let diff = git::file_diff(
        &SYSTEM_GIT,
        &repo.0,
        "file",
        crate::models::ChangeKind::Modified,
        None,
        false,
    )
    .unwrap();
    let preview = DiffPreview::new(&diff);
    let hunk = preview
        .lines
        .iter()
        .position(|line| line.kind == crate::models::DiffLineKind::Hunk)
        .unwrap();
    app.workspace.diff_line_selection = crate::diff_edit::hunk_changes(&preview.lines, hunk);
    app.workspace.changes[0].diff = diff;
    app.show_diff_preview_for_test(preview);
    app.open_diff_edit(DiffEdit::Stage);
    assert!(app.busy());
    settle(&mut app, &ctx);
    expect_index(&app, "after");
    assert!(matches!(
        &app.dialogs.index_editor.as_ref().unwrap().versions.as_ref().unwrap().head,
        Version::Text(lines) if lines == &["before"]
    ));
}
