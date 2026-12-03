use crate::diff_edit::Fragment;
use eframe::egui::{self, Color32, CursorIcon, Galley, Rect, Sense, Ui};
use std::sync::Arc;

pub(super) fn show(
    ui: &mut Ui,
    galley: Arc<Galley>,
    rect: Rect,
    line: usize,
    selection: &mut Option<Fragment>,
) -> bool {
    let response = ui
        .interact(
            rect,
            ui.scope_id().with(("diff.fragment", line)),
            Sense::click_and_drag(),
        )
        .on_hover_cursor(CursorIcon::Text);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Label, ui.is_enabled(), galley.text())
    });
    let anchor_id = response.id.with("anchor");
    if response.drag_started_by(egui::PointerButton::Primary) {
        if let Some(origin) = ui.input(|input| input.pointer.press_origin()) {
            let start = usize::from(galley.cursor_from_pos(origin - rect.min).index);
            ui.data_mut(|data| data.insert_temp(anchor_id, start));
        }
    }
    let released = response.drag_stopped_by(egui::PointerButton::Primary);
    if released || response.dragged_by(egui::PointerButton::Primary) {
        let start = ui.data_mut(|data| {
            let anchor = data.get_temp::<usize>(anchor_id);
            if released {
                data.remove::<usize>(anchor_id);
            }
            anchor
        });
        if let (Some(pointer), Some(start)) = (response.interact_pointer_pos(), start) {
            let end = usize::from(galley.cursor_from_pos(pointer - rect.min).index);
            *selection = (start != end).then(|| Fragment {
                line,
                chars: start.min(end)..start.max(end),
            });
        }
    }
    if let Some(fragment) = selection.as_ref().filter(|fragment| fragment.line == line) {
        let cursor = |index| galley.pos_from_cursor(egui::text::CCursor::new(index));
        let bounds = Rect::from_min_max(
            rect.min + cursor(fragment.chars.start).min.to_vec2(),
            rect.min + cursor(fragment.chars.end).max.to_vec2(),
        );
        ui.painter()
            .rect_filled(bounds, 0.0, ui.visuals().selection.bg_fill);
    }
    ui.painter().galley(rect.min, galley, Color32::PLACEHOLDER);
    response.clicked()
}
