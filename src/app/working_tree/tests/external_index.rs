use super::*;
use eframe::egui::{Context, RawInput, ViewportId};
use std::time::Duration;

fn finish_read(app: &mut SannyGitApp) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while app.workspace.working_tree.receiver.is_some() {
        assert!(Instant::now() < deadline, "Automatic refresh timed out");
        app.poll_working_tree();
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn defer_next_read(app: &mut SannyGitApp) {
    app.workspace.working_tree.next_read = Instant::now() + Duration::from_secs(3600);
}

fn focus(app: &mut SannyGitApp, context: &Context, focused: Option<bool>) {
    let mut input = RawInput::default();
    input
        .viewports
        .get_mut(&ViewportId::ROOT)
        .expect("root viewport")
        .focused = focused;
    let mut output = context.run_ui(input, |_| {});
    output.textures_delta.clear();
    app.check_working_tree(context);
}

#[test]
fn external_git_add_reloads_the_staged_count_without_waiting_out_the_interval() {
    let repo = TempRepo::new();
    repo.write("file", "base\n");
    repo.git(&["add", "file"]);
    repo.git(&["commit", "-m", "base"]);
    repo.write("file", "edited\n");
    let mut app = opened(&repo);
    refresh(&mut app);
    assert_eq!(app.workspace.changes.len(), 1);
    assert!(!app.workspace.changes[0].staged);
    assert_eq!(app.workspace.commit.contents, git::CommitContents::All);

    defer_next_read(&mut app);
    repo.git(&["add", "--", "file"]);
    app.check_working_tree(&Context::default());
    assert!(
        app.workspace.working_tree.receiver.is_some(),
        "an index write should start a status read before the idle interval"
    );
    finish_read(&mut app);
    assert_eq!(
        app.workspace
            .changes
            .iter()
            .filter(|change| change.staged)
            .count(),
        1
    );
    assert_eq!(app.workspace.commit.contents, git::CommitContents::Staged);

    app.workspace.commit.contents = git::CommitContents::All;
    refresh(&mut app);
    assert!(app.workspace.changes.iter().any(|change| change.staged));
    assert_eq!(app.workspace.commit.contents, git::CommitContents::All);
}

#[test]
fn external_git_add_keeps_all_contents_when_the_preference_is_off() {
    let repo = TempRepo::new();
    repo.write("file", "base\n");
    repo.git(&["add", "file"]);
    repo.git(&["commit", "-m", "base"]);
    repo.write("file", "edited\n");
    let mut app = opened(&repo);
    app.settings.preferences.staged_only_after_staging = false;
    refresh(&mut app);
    assert_eq!(app.workspace.commit.contents, git::CommitContents::All);

    defer_next_read(&mut app);
    repo.git(&["add", "--", "file"]);
    app.check_working_tree(&Context::default());
    assert!(app.workspace.working_tree.receiver.is_some());
    finish_read(&mut app);
    assert!(app.workspace.changes.iter().any(|change| change.staged));
    assert_eq!(app.workspace.commit.contents, git::CommitContents::All);
}

#[test]
fn window_focus_gain_reads_status_and_the_first_sample_does_not() {
    let repo = TempRepo::new();
    repo.write("file", "base\n");
    repo.git(&["add", "file"]);
    repo.git(&["commit", "-m", "base"]);
    let mut app = opened(&repo);
    defer_next_read(&mut app);
    let context = Context::default();
    focus(&mut app, &context, Some(true));
    assert!(app.workspace.working_tree.receiver.is_none());
    focus(&mut app, &context, Some(false));
    assert!(app.workspace.working_tree.receiver.is_none());
    focus(&mut app, &context, Some(true));
    assert!(
        app.workspace.working_tree.receiver.is_some(),
        "returning to the window should reload status"
    );
    finish_read(&mut app);
}
