use super::*;
use crate::{test_support::linear_repo, theme::ThemeChoice};
use std::time::{Duration, Instant};

fn wait_for_idle(app: &mut SannyGitApp) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        app.poll_worker();
        if !app.busy() {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("timed out waiting for worker");
}

#[test]
fn clean_working_tree_preview_error_and_confirm_flow_on_temp_repo() {
    let repo = linear_repo(1);
    repo.write("junk.tmp", "temp file\n");

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    // Guards before repo loaded.
    assert!(!app.can_clean_working_tree());
    app.open_clean_working_tree();
    app.preview_clean_working_tree();
    app.confirm_clean_working_tree();
    assert!(app.dialogs.clean_working_tree.is_none());

    app.open_repository(repo.0.to_string_lossy().into_owned());
    wait_for_idle(&mut app);
    assert!(app.can_clean_working_tree());

    app.open_clean_working_tree();
    assert!(app.dialogs.clean_working_tree.is_some());

    // Confirm before preview keeps dialog open.
    app.confirm_clean_working_tree();
    assert!(app.dialogs.clean_working_tree.is_some());

    // Preview finds junk.tmp when untracked files are included.
    app.dialogs
        .clean_working_tree
        .as_mut()
        .unwrap()
        .options
        .only_ignored = false;
    app.preview_clean_working_tree();
    wait_for_idle(&mut app);
    let preview = app
        .dialogs
        .clean_working_tree
        .as_ref()
        .and_then(|d| d.preview.as_ref())
        .expect("cleanup preview");
    assert!(preview.entries.iter().any(|e| e.path == "junk.tmp"));

    // Error handling in finish_clean_preview.
    app.finish_clean_preview(Err("preview failed".into()));
    assert_eq!(app.workspace.error.as_deref(), Some("preview failed"));
    app.workspace.error = None;

    // Confirm removes junk.tmp.
    app.confirm_clean_working_tree();
    wait_for_idle(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert!(!repo.0.join("junk.tmp").exists());
}
