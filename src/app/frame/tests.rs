use super::*;
use crate::{
    models::Repository,
    test_support::TempRepo,
    theme::{InterfaceStyle, ThemeChoice},
};
use eframe::egui::{self, Context, Pos2, RawInput, Rect};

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

#[test]
fn window_ui_save_and_stop_exercise_frame_loop_and_availability_probes() {
    let repo = TempRepo::new();
    repo.write("a.txt", "hello\n");
    repo.git(&["add", "a.txt"]);
    repo.git(&["commit", "-m", "init"]);

    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);

    let mut app = SannyGitApp::with_theme(ThemeChoice::Dark);
    app.settings.interface_style = InterfaceStyle::Modern;
    app.settings.preferences.check_for_updates_automatically = false;
    app.repository_list.repositories = vec![Repository {
        name: "demo".into(),
        path: repo.0.to_string_lossy().into_owned(),
    }];
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.tracking.refs_changed = true;
    app.workspace.history.history_all_branches = true;

    // Run two frames so availability probes spawn and are polled.
    for _ in 0..2 {
        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1280.0, 800.0))),
                ..Default::default()
            },
            |ui| {
                app.window_ui(ui);
            },
        );
        out.textures_delta.clear();
        std::thread::sleep(std::time::Duration::from_millis(30));
    }

    // Exercise save_window (both normal and persistence_load_failed guard) and stop_window.
    let mut storage = MemStorage::default();
    app.save_window(&mut storage);
    assert!(!storage.0.is_empty());

    let state = app.persistable_state();
    assert_eq!(state.repository_paths.len(), 1);

    app.settings.persistence_load_failed = true;
    app.save_window(&mut storage);

    app.workspace.commit.generation_cancel = Some(std::sync::Arc::new(
        std::sync::atomic::AtomicBool::new(false),
    ));
    app.stop_window();
}

#[test]
fn idle_repaint_is_none_without_repositories_and_backs_off_when_unfocused() {
    let ctx = Context::default();
    crate::render_mode::set_software_renderer(&ctx, true);

    let mut app = SannyGitApp::with_theme(ThemeChoice::Dark);
    app.settings.preferences.check_for_updates_automatically = false;

    assert_eq!(app.next_idle_repaint_after(&ctx, &[], true), None);

    let repo = TempRepo::new();
    repo.write("a.txt", "hello\n");
    repo.git(&["add", "a.txt"]);
    repo.git(&["commit", "-m", "init"]);
    let path = repo.0.to_string_lossy().into_owned();
    app.repository_list.repositories = vec![Repository {
        name: "demo".into(),
        path: path.clone(),
    }];
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.workspace.working_tree.read_soon();

    // Run one unfocused frame so working_tree and tracking schedule software-renderer intervals.
    let mut input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1280.0, 800.0))),
        ..Default::default()
    };
    input
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .focused = Some(false);
    let mut out = ctx.run_ui(input, |ui| {
        app.window_ui(ui);
    });
    out.textures_delta.clear();

    let delay = app
        .next_idle_repaint_after(&ctx, &[path], true)
        .expect("open repo should schedule a background wakeup");
    assert!(
        delay >= std::time::Duration::from_secs(25),
        "unfocused software renderer should back off idle repaints, got {delay:?}"
    );
    app.stop_window();
}

#[test]
fn stale_view_does_not_schedule_a_continuous_working_tree_retry() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Dark);
    app.set_view_current(false);
    app.workspace.working_tree.read_soon();
    assert_eq!(
        app.workspace.working_tree.next_read(app.view_is_current()),
        None
    );
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.refresh_working_tree();
    assert!(app
        .workspace
        .working_tree
        .next_read(app.view_is_current())
        .is_some());
}
