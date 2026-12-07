use super::*;
use crate::{app::operation::OperationKind, git, models::Repository, test_support::TempRepo};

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
