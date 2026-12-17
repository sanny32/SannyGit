use super::*;
use crate::{
    test_support::{TempRepo, SYSTEM_GIT},
    theme::ThemeChoice,
};
use std::time::{Duration, Instant};

fn wait(app: &mut SannyGitApp) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while app.busy() {
        app.poll_worker();
        assert!(Instant::now() < deadline, "timed out waiting for worker");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn commit_note_open_save_remove_and_guards_on_temp_repo() {
    let ctx = egui::Context::default();
    let repo = TempRepo::new();
    repo.write("a.txt", "hello\n");
    repo.git(&["add", "a.txt"]);
    repo.git(&["commit", "-m", "Initial"]);
    let head = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    // Guards before repo loaded.
    assert!(!app.can_edit_commit_note(&head));
    app.open_commit_note(&ctx, &head);
    app.submit_save_commit_note();
    app.submit_remove_commit_note();

    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    assert!(app.can_edit_commit_note(&head));

    // Open note (initially empty) and render the Git Note dialog UI.
    app.open_commit_note(&ctx, &head);
    wait(&mut app);
    let dialog = app.dialogs.git_note.as_mut().expect("note dialog opened");
    assert!(dialog.original_note.is_none());
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    let render_note = |app: &mut SannyGitApp| {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1024.0, 680.0),
                )),
                ..Default::default()
            },
            |ui| crate::ui::show(ui, app),
        );
        out.textures_delta.clear();
    };
    render_note(&mut app);

    // Empty draft does not start save; remove without original_note does not start.
    app.submit_save_commit_note();
    app.submit_remove_commit_note();
    assert!(!app.busy());

    // Save a note.
    app.dialogs.git_note.as_mut().unwrap().draft = "Reviewed by CI".into();
    app.submit_save_commit_note();
    wait(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert!(repo
        .git(&["notes", "show", &head])
        .contains("Reviewed by CI"));

    // Reopen reads the saved note; render UI with Remove Note button; unchanged draft does not save.
    app.open_commit_note(&ctx, &head);
    wait(&mut app);
    render_note(&mut app);
    assert_eq!(
        app.dialogs
            .git_note
            .as_ref()
            .unwrap()
            .original_note
            .as_deref(),
        Some("Reviewed by CI")
    );
    app.submit_save_commit_note();
    assert!(!app.busy());

    app.submit_remove_commit_note();
    wait(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);

    // Error branch and stale root in apply_note_prepared.
    let root = app.current_repo_path().unwrap().to_owned();
    app.apply_note_prepared(
        Dialog {
            root: "/other".into(),
            commit: head.clone(),
            original_note: None,
            draft: String::new(),
            viewport: egui::ViewportId::ROOT,
            visible: true,
            focus: false,
        },
        Err("ignored".into()),
    );
    assert!(app.workspace.error.is_none());

    app.apply_note_prepared(
        Dialog {
            root,
            commit: head,
            original_note: None,
            draft: String::new(),
            viewport: egui::ViewportId::ROOT,
            visible: true,
            focus: false,
        },
        Err("note read error".into()),
    );
    assert_eq!(app.workspace.error.as_deref(), Some("note read error"));
}
