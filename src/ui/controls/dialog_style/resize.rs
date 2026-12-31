use eframe::egui::{self, Id, Ui};

#[derive(Clone, Copy)]
struct ResizeDrag {
    origin_pos: egui::Pos2,
    origin_size: egui::Vec2,
    left: bool,
    right: bool,
    top: bool,
    bottom: bool,
}

/// Clear stored resize geometry so the next open recomputes from `default_size`.
pub fn reset_resizable_size(ctx: &egui::Context, id: &'static str) {
    let id = Id::unique(id);
    ctx.data_mut(|data| {
        data.remove::<egui::Vec2>(id.with("dialog_size"));
        data.remove::<egui::Pos2>(id.with("pinned_pos"));
        data.remove::<ResizeDrag>(id.with("resize_drag"));
    });
}

pub(super) fn applied_dialog_size(
    ctx: &egui::Context,
    id: &'static str,
    default_size: egui::Vec2,
    min_size: egui::Vec2,
) -> egui::Vec2 {
    let id = Id::unique(id);
    let size_id = id.with("dialog_size");
    let drag_id = id.with("resize_drag");
    let pinned_id = id.with("pinned_pos");
    let mut size = ctx
        .data(|data| data.get_temp::<egui::Vec2>(size_id))
        .unwrap_or(default_size);
    let bounds = ctx.content_rect();
    let max_size = ctx
        .data(|data| data.get_temp::<egui::Pos2>(pinned_id))
        .map(|pos| (bounds.right_bottom() - pos - egui::vec2(8.0, 8.0)).max(min_size))
        .unwrap_or_else(|| (bounds.size() - egui::vec2(48.0, 48.0)).max(min_size));
    if ctx
        .data(|data| data.get_temp::<egui::Pos2>(pinned_id))
        .is_none()
    {
        let initial = size.clamp(min_size, max_size.max(min_size));
        let centered = (bounds.center() - initial * 0.5).max(bounds.min + egui::vec2(8.0, 8.0));
        ctx.data_mut(|data| data.insert_temp(pinned_id, centered));
    }
    let (left, right, top, bottom) = dragged_resize_edges(ctx, id);
    let pointer_down = ctx.input(|input| input.pointer.primary_down());
    if !pointer_down {
        ctx.data_mut(|data| data.remove::<ResizeDrag>(drag_id));
    } else if left || right || top || bottom {
        let delta = ctx
            .input(|input| input.pointer.total_drag_delta())
            .unwrap_or_default();
        let origin_pos = ctx
            .data(|data| data.get_temp::<egui::Pos2>(pinned_id))
            .or_else(|| {
                ctx.memory(|memory| memory.area_rect(id))
                    .map(|rect| rect.min)
            })
            .unwrap_or(egui::Pos2::ZERO);
        let drag = ctx.data_mut(|data| {
            *data.get_temp_mut_or(
                drag_id,
                ResizeDrag {
                    origin_pos,
                    origin_size: size,
                    left,
                    right,
                    top,
                    bottom,
                },
            )
        });
        let mut next = drag.origin_size;
        let mut pos = drag.origin_pos;
        if drag.right {
            next.x += delta.x;
        }
        if drag.bottom {
            next.y += delta.y;
        }
        if drag.left {
            next.x -= delta.x;
        }
        if drag.top {
            next.y -= delta.y;
        }
        next = next.clamp(min_size, max_size.max(min_size));
        if drag.left {
            pos.x = drag.origin_pos.x + (drag.origin_size.x - next.x);
        }
        if drag.top {
            pos.y = drag.origin_pos.y + (drag.origin_size.y - next.y);
        }
        size = next;
        ctx.data_mut(|data| data.insert_temp(pinned_id, pos));
    }
    size = size.clamp(min_size, max_size.max(min_size));
    ctx.data_mut(|data| data.insert_temp(size_id, size));
    size
}

fn dragged_resize_edges(ctx: &egui::Context, id: Id) -> (bool, bool, bool, bool) {
    let dragged = |salt: &str| {
        ctx.read_response(id.with(salt))
            .is_some_and(|response| response.dragged())
    };
    let mut left = dragged("resize.left");
    let mut right = dragged("resize.right");
    let mut top = dragged("resize.top");
    let mut bottom = dragged("resize.bottom");
    if dragged("resize.nw") {
        left = true;
        top = true;
    }
    if dragged("resize.ne") {
        right = true;
        top = true;
    }
    if dragged("resize.sw") {
        left = true;
        bottom = true;
    }
    if dragged("resize.se") {
        right = true;
        bottom = true;
    }
    (left, right, top, bottom)
}

pub(super) fn install_resize_handles(ui: &Ui, id: Id) {
    let rect = ui.min_rect();
    let side = 5.0;
    let corner = 10.0;
    let handle = |salt: &str, rect: egui::Rect, cursor: egui::CursorIcon| {
        let response = ui.interact(rect, id.with(salt), egui::Sense::DRAG);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Splitter, true, "Resize"));
        if response.hovered() || response.dragged() {
            ui.ctx().set_cursor_icon(cursor);
        }
    };
    handle(
        "resize.left",
        egui::Rect::from_min_max(
            egui::pos2(rect.left(), rect.top() + corner),
            egui::pos2(rect.left() + side, rect.bottom() - corner),
        ),
        egui::CursorIcon::ResizeHorizontal,
    );
    handle(
        "resize.right",
        egui::Rect::from_min_max(
            egui::pos2(rect.right() - side, rect.top() + corner),
            egui::pos2(rect.right(), rect.bottom() - corner),
        ),
        egui::CursorIcon::ResizeHorizontal,
    );
    handle(
        "resize.top",
        egui::Rect::from_min_max(
            egui::pos2(rect.left() + corner, rect.top()),
            egui::pos2(rect.right() - corner, rect.top() + side),
        ),
        egui::CursorIcon::ResizeVertical,
    );
    handle(
        "resize.bottom",
        egui::Rect::from_min_max(
            egui::pos2(rect.left() + corner, rect.bottom() - side),
            egui::pos2(rect.right() - corner, rect.bottom()),
        ),
        egui::CursorIcon::ResizeVertical,
    );
    handle(
        "resize.nw",
        egui::Rect::from_min_size(rect.left_top(), egui::Vec2::splat(corner)),
        egui::CursorIcon::ResizeNwSe,
    );
    handle(
        "resize.ne",
        egui::Rect::from_min_size(
            egui::pos2(rect.right() - corner, rect.top()),
            egui::Vec2::splat(corner),
        ),
        egui::CursorIcon::ResizeNeSw,
    );
    handle(
        "resize.sw",
        egui::Rect::from_min_size(
            egui::pos2(rect.left(), rect.bottom() - corner),
            egui::Vec2::splat(corner),
        ),
        egui::CursorIcon::ResizeNeSw,
    );
    handle(
        "resize.se",
        egui::Rect::from_min_size(
            egui::pos2(rect.right() - corner, rect.bottom() - corner),
            egui::Vec2::splat(corner),
        ),
        egui::CursorIcon::ResizeNwSe,
    );
}
