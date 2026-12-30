use super::*;
use crate::{app::operation::OperationKind, git, models::Repository, test_support::TempRepo};

#[test]
fn background_submodule_read_timeout_does_not_open_an_error_dialog() {
    let repo = TempRepo::new();
    let root = repo.0.to_string_lossy().into_owned();
    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    app.repository_list.repositories.push(Repository {
        name: "parent".into(),
        path: root.clone(),
    });
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.settings.preferences.show_submodule_files = true;

    let error = "Git operation timed out after 15 seconds";
    let (sender, receiver) = std::sync::mpsc::channel();
    sender.send(Err(error.into())).unwrap();
    let view = &mut app.workspace.submodule_changes;
    view.root = Some(root);
    view.options = (
        app.settings.preferences.show_ignored_files,
        app.settings.preferences.diff_ignore_whitespace,
    );
    view.task = Some(receiver.into());
    view.last_read = Some(Instant::now());

    app.update_submodule_files(&Context::default());

    assert!(app.workspace.error.is_none());
    assert_eq!(
        app.workspace.submodule_changes.error.as_deref(),
        Some(error)
    );

    app.request_submodule_refresh();
    let (sender, receiver) = std::sync::mpsc::channel();
    sender.send(Err(error.into())).unwrap();
    let view = &mut app.workspace.submodule_changes;
    view.task = Some(receiver.into());
    view.last_read = Some(Instant::now());
    app.update_submodule_files(&Context::default());
    app.collect_errors();
    assert!(app.workspace.error_dialogs.pending[0].contains(error));
}

#[test]
fn submodule_stage_worker_updates_the_child_row_without_switching_parent_commit_contents() {
    let source = TempRepo::new();
    source.write("file.txt", "original\n");
    source.git(&["add", "file.txt"]);
    source.git(&["commit", "-m", "source"]);
    let parent = TempRepo::new();
    let source = source.0.to_string_lossy().replace('\\', "/");
    parent.git(&[
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        "--",
        &source,
        "child",
    ]);
    parent.git(&["commit", "-m", "register module"]);
    let child = parent.0.join("child");
    std::fs::write(child.join("file.txt"), "changed\n").unwrap();
    let index = parent.git(&["ls-files", "--stage"]);

    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    let root = parent.0.to_string_lossy().into_owned();
    app.repository_list.repositories.push(Repository {
        name: "parent".into(),
        path: root,
    });
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.settings.preferences.show_submodule_files = true;
    app.settings.preferences.staged_only_after_staging = true;
    app.workspace.commit.contents = git::CommitContents::All;

    let ctx = Context::default();
    let await_read = |app: &mut SannyGitApp| {
        let deadline = Instant::now() + Duration::from_secs(8);
        app.update_submodule_files(&ctx);
        while app.workspace.submodule_changes.task.is_some() {
            assert!(Instant::now() < deadline, "submodule refresh timed out");
            std::thread::sleep(Duration::from_millis(10));
            app.update_submodule_files(&ctx);
        }
        assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    };
    await_read(&mut app);
    for stage in [true, false] {
        assert!(app.submodule_staging_allowed(0, stage));
        app.stage_submodule_file(0, stage);
        assert!(app.busy());
        let deadline = Instant::now() + Duration::from_secs(8);
        while app.busy() {
            assert!(
                Instant::now() < deadline,
                "submodule index operation timed out"
            );
            std::thread::sleep(Duration::from_millis(10));
            app.poll_worker();
        }
        assert!(!app.submodule_staging_allowed(0, !stage));
        await_read(&mut app);
        let entry = &app.workspace.submodule_changes.entries[0];
        assert_eq!(entry.display_path, "child/file.txt");
        assert_eq!(entry.change.staged, stage);
        assert_eq!(entry.change.unstaged, !stage);
        assert_eq!(app.workspace.commit.contents, git::CommitContents::All);
        assert_ne!(app.workspace.status, OperationKind::FileStaged.message());
    }
    assert_eq!(parent.git(&["ls-files", "--stage"]), index);
    assert_eq!(
        std::fs::read_to_string(child.join("file.txt")).unwrap(),
        "changed\n"
    );
}

#[test]
fn context_action_keeps_the_parent_selected_and_changes_only_the_child_index_flags() {
    use crate::{git::index_files::IndexFlag, ui::FileAction};

    let source = TempRepo::new();
    source.write("file.txt", "child original\n");
    source.git(&["add", "file.txt"]);
    source.git(&["commit", "-m", "source"]);
    let parent = TempRepo::new();
    parent.write("file.txt", "parent original\n");
    parent.git(&["add", "file.txt"]);
    parent.git(&["commit", "-m", "parent"]);
    let source_url = source.0.to_string_lossy().replace('\\', "/");
    parent.git(&[
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        "--",
        &source_url,
        "child",
    ]);
    parent.git(&["commit", "-m", "register module"]);
    let child = parent.0.join("child");
    std::fs::write(child.join("file.txt"), "child change\n").unwrap();
    parent.write("file.txt", "parent change\n");
    let parent_index = parent.git(&["ls-files", "-v"]);

    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    let git = GitContext::new(String::new());
    app.apply_snapshot(git::load(&git, &parent.0).unwrap());
    app.settings.preferences.show_submodule_files = true;
    let ctx = Context::default();
    let deadline = Instant::now() + Duration::from_secs(8);
    app.update_submodule_files(&ctx);
    while app.workspace.submodule_changes.entries.is_empty() {
        assert!(Instant::now() < deadline, "submodule status timed out");
        std::thread::sleep(Duration::from_millis(10));
        app.update_submodule_files(&ctx);
    }

    app.select_submodule_file(0, ChangesScope::All, &ctx);
    let selected_parent = app.current_repo_path().unwrap().to_owned();
    let wait = |app: &mut SannyGitApp| {
        while app.busy() {
            assert!(Instant::now() < deadline, "submodule command timed out");
            std::thread::sleep(Duration::from_millis(10));
            app.poll_worker();
            app.run_submodule_file_action(&ctx);
            assert_eq!(app.current_repo_path(), Some(selected_parent.as_str()));
        }
    };

    app.open_submodule_file_action(0, FileAction::Rename);
    wait(&mut app);
    assert!(app.modal_dialog_open());
    let size = eframe::egui::vec2(1280.0, 800.0);
    let mut render = || {
        let mut output = ctx.run_ui(
            eframe::egui::RawInput {
                screen_rect: Some(eframe::egui::Rect::from_min_size(
                    eframe::egui::Pos2::ZERO,
                    size,
                )),
                ..Default::default()
            },
            |ui| crate::ui::show(ui, &mut app),
        );
        output.textures_delta.clear();
        output
    };
    render();
    let rendered = render();
    assert!(rendered.shapes.iter().any(|shape| matches!(
        &shape.shape, eframe::egui::Shape::Text(text) if text.galley.text() == "Rename file"
    )));
    assert_eq!(app.current_repo_path(), Some(selected_parent.as_str()));

    let session = app.workspace.submodule_action.as_mut().unwrap();
    let rename = session.app.dialogs.rename_dialog.take().unwrap();
    assert_eq!(rename.from, "file.txt");
    assert_eq!(
        Path::new(&rename.root).canonicalize().unwrap(),
        child.canonicalize().unwrap()
    );
    app.run_submodule_file_action(&ctx);
    assert!(app.workspace.submodule_action.is_none());

    app.open_submodule_file_action(0, FileAction::IndexFlag(IndexFlag::AssumeUnchanged, true));
    assert!(app.busy());
    wait(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert!(app.workspace.submodule_action.is_none());
    assert_eq!(app.current_repo_path(), Some(selected_parent.as_str()));
    assert_eq!(
        app.workspace
            .submodule_changes
            .selected
            .as_ref()
            .unwrap()
            .0
            .path,
        "file.txt"
    );
    assert_eq!(parent.git(&["ls-files", "-v"]), parent_index);
    assert_eq!(
        git::run(&git, &child, &["ls-files", "-v", "--", "file.txt"]).unwrap(),
        b"h file.txt\n"
    );
}

#[test]
fn submodule_deadline_follows_focus_and_waits_for_an_in_flight_read() {
    let now = Instant::now();
    let mut view = View {
        last_read: Some(now),
        ..Default::default()
    };
    assert_eq!(view.next_wakeup(false), Some(now + Duration::from_secs(30)));
    assert_eq!(view.next_wakeup(true), Some(now + Duration::from_secs(3)));
    let (_sender, receiver) = std::sync::mpsc::channel();
    view.task = Some(receiver.into());
    assert_eq!(view.next_wakeup(false), None);
}
