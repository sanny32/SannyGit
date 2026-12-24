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
    let geometry = WindowGeometry {
        inner_size: egui::vec2(1320.0, 820.0),
        outer_position: Some(egui::pos2(148.0, 108.0)),
        maximized: false,
    };
    let mut requests = source.take_window_requests(geometry);
    let (path, target, captured) = requests.pop().unwrap();
    assert_eq!(path.as_deref(), Some("D:/second"));
    assert_eq!(captured, geometry);
    assert_eq!(source.current_repo_path(), Some("D:/first"));
    assert_eq!(target.current_repo_path(), None);
    assert!(source.take_window_requests(geometry).is_empty());

    // Exercise MainWindows lifecycle: new, add, clear_color, save, on_exit, copy_current_draft_to.
    use eframe::App as _;
    #[derive(Default)]
    struct MemStorage(std::collections::HashMap<String, String>);
    impl eframe::Storage for MemStorage {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.into(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
        fn flush(&mut self) {}
    }

    let mut windows = MainWindows::new(source);
    let _color = windows.clear_color(&egui::Visuals::light());
    let mut extra = SannyGitApp::with_theme(ThemeChoice::Dark);
    extra.repository_list.repositories = vec![crate::models::Repository {
        name: "second".into(),
        path: "D:/second".into(),
    }];
    extra.repository_list.selected_repository = 0;
    extra.set_view_current(true);
    extra.workspace.commit.message = "Draft from secondary window".into();
    windows.add(vec![(None, extra, geometry)]);
    assert_eq!(windows.windows.len(), 1);
    assert_eq!(windows.windows[0].initial_geometry, geometry);

    let mut storage = MemStorage::default();
    windows.save(&mut storage);
    assert!(windows
        .root
        .workspace
        .commit
        .commit_drafts
        .contains_key("D:/second"));

    // Clearing draft removes it when copied back.
    windows.windows[0].app.workspace.commit.message.clear();
    windows.save(&mut storage);
    assert!(!windows
        .root
        .workspace
        .commit
        .commit_drafts
        .contains_key("D:/second"));

    windows.on_exit(None);
}

#[test]
fn main_window_paints_opaque_viewport_background_under_modal() {
    use eframe::egui::{pos2, vec2, Context, RawInput, Rect, Shape};

    let size = vec2(1200.0, 800.0);
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        app.dialogs.welcome_open = true;
        let palette = app.palette();
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                ..Default::default()
            },
            |ui| app.window_ui(ui),
        );
        output.textures_delta.clear();
        let has_opaque_background = output.shapes.iter().any(|clipped| {
            matches!(
                &clipped.shape,
                Shape::Rect(rect)
                    if rect.fill == palette.background
                        && rect.rect.width() >= size.x - 1.0
                        && rect.rect.height() >= size.y - 1.0
            )
        });
        assert!(
            has_opaque_background,
            "main window left viewport background uncovered under modal ({theme:?})"
        );
    }
}

#[test]
fn new_window_inherits_and_syncs_pending_clone_status() {
    let mut source = SannyGitApp::with_theme(ThemeChoice::Light);
    source.repository_list.repositories = vec![
        crate::models::Repository {
            name: "first".into(),
            path: "D:/first".into(),
        },
        crate::models::Repository {
            name: "cloning".into(),
            path: "D:/cloning".into(),
        },
    ];
    source.repository_list.selected_repository = 1;
    source.manager.pending_clone_path = Some("D:/cloning".into());

    source.run_repository_job(RepositoryJob::NewWindow);
    let geometry = WindowGeometry {
        inner_size: egui::vec2(1320.0, 820.0),
        outer_position: Some(egui::pos2(148.0, 108.0)),
        maximized: false,
    };
    let mut requests = source.take_window_requests(geometry);
    let (path, target, _) = requests.pop().unwrap();
    assert_eq!(path, None);
    assert_eq!(target.pending_clone_paths(), vec!["D:/cloning".to_owned()]);

    let mut windows = MainWindows::new(source);
    windows.add(vec![(None, target, geometry)]);
    assert!(!windows.sync_pending_clones());
    assert_eq!(
        windows.windows[0].app.pending_clone_paths(),
        vec!["D:/cloning".to_owned()]
    );

    windows.root.manager.pending_clone_path = None;
    assert!(windows.sync_pending_clones());
    assert!(windows.windows[0].app.pending_clone_paths().is_empty());
}
