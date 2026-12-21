use super::*;
use crate::{
    models::{Commit, Repository},
    test_support::TempRepo,
    theme::ThemeChoice,
};
use std::time::{Duration, Instant};

fn poll_until(
    app: &mut SannyGitApp,
    ctx: &eframe::egui::Context,
    done: impl Fn(&SannyGitApp) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        app.poll_tag_message(ctx);
        app.poll_tag_patch();
        if done(app) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("timed out waiting for tag action reader");
}

#[test]
fn copy_commit_and_tag_messages_and_format_tag_patch_flow() {
    let ctx = eframe::egui::Context::default();
    let repo = TempRepo::new();
    repo.write("hello.txt", "world\n");
    repo.git(&["add", "hello.txt"]);
    repo.git(&["commit", "-m", "Commit subject"]);
    repo.git(&["tag", "-a", "v1.0.0", "-m", "Release 1.0"]);
    let head = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    let tag_oid = repo
        .git(&["rev-parse", "refs/tags/v1.0.0"])
        .trim()
        .to_owned();

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    // Guards when no repository is open or invalid hash.
    app.copy_commit_message(&ctx, "not-a-hash".into());
    app.copy_commit_message(&ctx, head.clone());
    app.copy_tag_message(&ctx, tag_oid.clone());
    app.format_tag_patch(&ctx, head.clone(), repo.0.clone());

    // Cached commit message copies immediately without spawning a reader.
    app.workspace.history.commits.push(Commit::new(
        "Cached message",
        "Alice",
        "a@b.c",
        "2026-12-16",
        head.clone(),
        vec![],
        0,
    ));
    app.copy_commit_message(&ctx, head.clone());
    assert!(app.branches.commit_message_reader.is_none());

    // Attach repository and read commit message, tag message, and patch from Git.
    app.workspace.history.commits.clear();
    app.repository_list.repositories = vec![Repository {
        name: "repo".into(),
        path: repo.0.to_string_lossy().into_owned(),
    }];
    app.repository_list.selected_repository = 0;

    app.copy_commit_message(&ctx, head.clone());
    assert!(app.branches.commit_message_reader.is_some());
    poll_until(&mut app, &ctx, |a| {
        a.branches.commit_message_reader.is_none()
    });
    assert!(app.workspace.error.is_none());

    app.copy_tag_message(&ctx, tag_oid);
    assert!(app.branches.tag_message_reader.is_some());
    poll_until(&mut app, &ctx, |a| a.branches.tag_message_reader.is_none());
    assert!(app.workspace.error.is_none());

    let export_dir = repo.0.join("patches");
    std::fs::create_dir_all(&export_dir).unwrap();
    app.format_tag_patch(&ctx, head, export_dir.clone());
    assert!(app.tag_patch_pending());
    // Calling while pending is a no-op.
    app.format_tag_patch(&ctx, "0".repeat(40), export_dir);
    poll_until(&mut app, &ctx, |a| !a.tag_patch_pending());
    assert!(app.workspace.error.is_none());
    assert!(app.workspace.status.contains("Patch exported"));

    // Error branch on invalid object id for tag patch.
    app.format_tag_patch(&ctx, "deadbeef".into(), repo.0.clone());
    poll_until(&mut app, &ctx, |a| !a.tag_patch_pending());
    assert_eq!(app.workspace.status, "Patch export failed");
    assert!(app.workspace.error.is_some());

    // Error branch on finish_copied_text.
    app.workspace.error = None;
    app.finish_copied_text(&ctx, Err("copy failed".into()));
    assert_eq!(app.workspace.error.as_deref(), Some("copy failed"));
}

#[test]
fn load_tag_message_for_dialog_loads_annotated_and_clears_lightweight() {
    let ctx = eframe::egui::Context::default();
    let repo = TempRepo::new();
    repo.write("hello.txt", "world\n");
    repo.git(&["add", "hello.txt"]);
    repo.git(&["commit", "-m", "Initial commit"]);
    repo.git(&["tag", "-a", "v1.0.0", "-m", "Release 1.0\n\nDetailed notes"]);
    repo.git(&["tag", "v0.1.0"]);

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = vec![Repository {
        name: "repo".into(),
        path: repo.0.to_string_lossy().into_owned(),
    }];
    app.repository_list.selected_repository = 0;
    app.branches.entries =
        crate::branches::load(&crate::git::GitContext::new("git".into()), &repo.0)
            .unwrap()
            .refs;
    app.branches.tag_dialog_open = true;

    app.load_tag_message_for_dialog(&ctx, "v1.0.0");
    assert!(app.branches.tag_template_reader.is_some());
    poll_until(&mut app, &ctx, |a| a.branches.tag_template_reader.is_none());
    assert_eq!(
        app.branches.new_tag_message,
        "Release 1.0\n\nDetailed notes"
    );

    // Lightweight tag clears the draft immediately without spawning a reader.
    app.load_tag_message_for_dialog(&ctx, "v0.1.0");
    assert!(app.branches.tag_template_reader.is_none());
    assert!(app.branches.new_tag_message.is_empty());

    // Closing the dialog ignores a late reader result.
    app.branches.new_tag_message = "kept".into();
    app.load_tag_message_for_dialog(&ctx, "v1.0.0");
    assert!(app.branches.tag_template_reader.is_some());
    app.branches.tag_dialog_open = false;
    poll_until(&mut app, &ctx, |a| a.branches.tag_template_reader.is_none());
    assert_eq!(app.branches.new_tag_message, "kept");
}
