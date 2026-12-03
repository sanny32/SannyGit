use super::*;
use crate::{app::RepositoryJob, theme::ThemeChoice};

#[test]
fn opening_a_different_repository_while_busy_queues_a_new_window() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list
        .repositories
        .push(crate::models::Repository {
            name: "first".into(),
            path: "D:/first".into(),
        });
    app.repository_list.selected_repository = 0;
    let (_sender, receiver) = std::sync::mpsc::channel();
    app.tasks.worker = Some(receiver.into());

    app.open_repository("D:/first".into());
    app.open_repository("D:/second".into());

    assert_eq!(app.window_requests, vec![Some("D:/second".into())]);
    assert_eq!(app.current_repo_path(), Some("D:/first"));
    assert!(app.tasks.worker.is_some());
}

#[test]
fn opening_a_new_main_window_queues_its_repository_without_switching_the_source() {
    let mut source = SannyGitApp::with_theme(ThemeChoice::Light);
    source
        .repository_list
        .repositories
        .push(crate::models::Repository {
            name: "first".into(),
            path: "D:/first".into(),
        });
    source.repository_list.selected_repository = 0;
    source.run_repository_job(RepositoryJob::NewRepositoryWindow("D:/second".into()));
    let mut requests = source.take_window_requests();
    let (path, target) = requests.pop().unwrap();
    assert_eq!(path.as_deref(), Some("D:/second"));
    assert_eq!(source.current_repo_path(), Some("D:/first"));
    assert_eq!(target.current_repo_path(), None);
    assert!(source.take_window_requests().is_empty());
}
