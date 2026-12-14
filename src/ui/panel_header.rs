use crate::theme::Palette;
use eframe::egui::{
    Align, Color32, CornerRadius, Id, InnerResponse, Layout, Rect, Sense, Ui, UiBuilder, Vec2,
};

pub(super) fn header<R>(
    ui: &mut Ui,
    height: f32,
    palette: Palette,
    contents: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    ui.painter().rect_filled(
        rect,
        CornerRadius {
            nw: palette.panel_radius,
            ne: palette.panel_radius,
            sw: 0,
            se: 0,
        },
        palette.header,
    );
    header_separator(ui, rect, palette);
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink2(Vec2::new(8.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    InnerResponse::new(contents(&mut child), response)
}

pub(super) fn header_separator(ui: &Ui, rect: Rect, palette: Palette) {
    paint_header_separator(ui, rect, palette.border);
}

pub(super) fn panel_header(
    ui: &mut Ui,
    height: f32,
    palette: Palette,
    contents: impl FnOnce(&mut Ui) -> Rect,
) {
    let response = header(ui, height, palette, contents);
    panel_focus_underline(ui, response.response.rect, response.inner, palette);
}

pub(super) fn panel_focus_underline(ui: &Ui, header: Rect, title: Rect, palette: Palette) {
    if !ui.is_enabled() || !ui.input(|input| input.focused) {
        return;
    }

    let panel = ui.max_rect().intersect(ui.clip_rect());
    let ctx = ui.ctx();
    let viewport_id = ctx.viewport_id();
    let clicked_panel_id = Id::unique(("clicked_panel", viewport_id));
    let pressed_focus_id = Id::unique(("clicked_panel_pressed_focus", viewport_id));
    let pressed_pass_id = Id::unique(("clicked_panel_pressed_pass", viewport_id));
    let panel_id = ui.scope_id();
    // Reading a widget response during a click can make egui surrender its focus.
    // Focus also stays on the previous widget until release, so a held click would
    // flash the underline back onto that widget's panel.
    let (pointer_click, pointer_down, pointer_pressed) = ui.input(|input| {
        (
            input.pointer.any_pressed() || input.pointer.any_click(),
            input.pointer.any_down(),
            input.pointer.any_pressed(),
        )
    });
    let focused = if pointer_click {
        let inside = ui.rect_contains_pointer(panel);
        let focused_widget = ui.memory(|memory| memory.focused());
        let pass = ctx.cumulative_pass_nr();
        ui.data_mut(|data| {
            if pointer_pressed && data.get_temp::<u64>(pressed_pass_id) != Some(pass) {
                data.insert_temp(pressed_pass_id, pass);
                data.insert_temp(pressed_focus_id, focused_widget);
            }
            if inside {
                data.insert_temp(clicked_panel_id, panel_id);
            } else if data.get_temp(clicked_panel_id) == Some(panel_id) {
                data.remove::<Id>(clicked_panel_id);
            }
        });
        inside
    } else if pointer_down
        && ui.data(|data| data.get_temp::<Option<Id>>(pressed_focus_id))
            == Some(ui.memory(|memory| memory.focused()))
    {
        ui.data(|data| data.get_temp(clicked_panel_id)) == Some(panel_id)
    } else if let Some(response) = ui
        .memory(|memory| memory.focused())
        .and_then(|id| ctx.read_response(id))
    {
        response.layer_id == ui.layer_id() && panel.intersects(response.interact_rect)
    } else {
        ui.data(|data| data.get_temp(clicked_panel_id)) == Some(panel_id)
    };
    if focused {
        // Same mark as the earlier panel indicator: 3px on the header bottom,
        // 6px wider than the title on each side.
        ui.painter().rect_filled(
            Rect::from_min_max(
                eframe::egui::pos2(title.left() - 6.0, header.bottom() - 3.0),
                eframe::egui::pos2(title.right() + 6.0, header.bottom()),
            ),
            0,
            palette.accent,
        );
    }
}

fn paint_header_separator(ui: &Ui, rect: Rect, color: Color32) {
    ui.painter().line_segment(
        [
            rect.left_bottom() - Vec2::new(0.0, 0.5),
            rect.right_bottom() - Vec2::new(0.0, 0.5),
        ],
        (1.0, color),
    );
}
