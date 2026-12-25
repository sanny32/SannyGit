use eframe::egui::{Layout, Response, Ui, Vec2};

pub(super) fn is_path(pending_paths: &[String], path: &str) -> bool {
    pending_paths
        .iter()
        .any(|pending| crate::repository::same_path(path, pending))
}

pub(super) fn spinner(ui: &mut Ui) -> Response {
    ui.allocate_ui_with_layout(
        Vec2::splat(16.0),
        Layout::centered_and_justified(eframe::egui::Direction::LeftToRight),
        |ui| ui.add(crate::ui::controls::spinner::Spinner::new().size(14.0)),
    )
    .inner
}
