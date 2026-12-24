use eframe::egui::{Layout, Response, Ui, Vec2};

pub(super) fn is_path(pending_path: Option<&str>, path: &str) -> bool {
    pending_path.is_some_and(|pending| crate::repository::same_path(path, pending))
}

pub(super) fn spinner(ui: &mut Ui) -> Response {
    ui.allocate_ui_with_layout(
        Vec2::splat(16.0),
        Layout::centered_and_justified(eframe::egui::Direction::LeftToRight),
        |ui| ui.add(eframe::egui::Spinner::new().size(14.0)),
    )
    .inner
}
