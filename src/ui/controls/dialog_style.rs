//! Compact desktop dialog chrome shared by repository dialogs.
pub use super::dialog_footer::DialogFooter;
pub use super::dialog_header::DialogHeader;
use super::icons::{self, Icon};
use crate::theme::Palette;
use eframe::egui::{self, Button, Frame, Id, Margin, Modal, RichText, Ui};

struct ResizableDialog {
    default_size: egui::Vec2,
    min_size: egui::Vec2,
}

/// Shared dialog chrome. Sections inside the body retain their own compact margins.
pub struct DialogScaffold<'a> {
    id: &'static str,
    width: f32,
    heading: Option<(&'a str, &'a str, Icon)>,
    order: egui::Order,
    resizable: Option<ResizableDialog>,
}

impl<'a> DialogScaffold<'a> {
    pub fn new(id: &'static str, width: f32) -> Self {
        Self {
            id,
            width,
            heading: None,
            order: egui::Order::Foreground,
            resizable: None,
        }
    }

    pub fn above_dialogs(mut self) -> Self {
        self.order = egui::Order::Tooltip;
        self
    }

    /// Drag any edge to resize. No resize decoration is painted.
    pub fn resizable(
        mut self,
        default_size: impl Into<egui::Vec2>,
        min_size: impl Into<egui::Vec2>,
    ) -> Self {
        self.resizable = Some(ResizableDialog {
            default_size: default_size.into(),
            min_size: min_size.into(),
        });
        self
    }

    pub fn header(mut self, title: &'a str, description: &'a str, icon: Icon) -> Self {
        self.heading = Some((title, description, icon));
        self
    }

    pub fn show<T>(
        self,
        ctx: &egui::Context,
        palette: Palette,
        contents: impl FnOnce(&mut Ui) -> T,
    ) -> egui::ModalResponse<T> {
        let DialogScaffold {
            id,
            width,
            heading,
            order,
            resizable,
        } = self;
        let forced_size = resizable
            .as_ref()
            .map(|resize| applied_dialog_size(ctx, id, resize.default_size, resize.min_size));
        let response =
            modal_with_order(ctx, palette, id, order, resizable.is_some()).show(ctx, |ui| {
                setup(ui);
                let body = |ui: &mut Ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    if let Some((title, description, icon)) = heading {
                        header_with_icon(ui, palette, title, description, icon);
                    }
                    contents(ui)
                };
                if let Some(size) = forced_size {
                    ui.set_max_size(size);
                    ui.set_min_size(size);
                    let inner = body(ui);
                    install_resize_handles(ui, Id::unique(id));
                    inner
                } else {
                    ui.set_width(width);
                    body(ui)
                }
            });
        if resizable.is_some() {
            if let Some(rect) = ctx.memory(|memory| memory.area_rect(Id::unique(id))) {
                ctx.data_mut(|data| data.insert_temp(Id::unique(id).with("pinned_pos"), rect.min));
            }
        }
        response
    }
}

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

fn applied_dialog_size(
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

fn install_resize_handles(ui: &Ui, id: Id) {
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

/// Apply only one final action after the dialog has released its state borrow.
pub enum DialogOutcome<T> {
    Open,
    Closed,
    Submitted(T),
    Reload,
}

impl<T> DialogOutcome<T> {
    pub fn from_actions(closed: bool, submitted: Option<T>, reload: bool) -> Self {
        if closed {
            Self::Closed
        } else if let Some(action) = submitted {
            Self::Submitted(action)
        } else if reload {
            Self::Reload
        } else {
            Self::Open
        }
    }
}

/// Escape or an explicit close request. A click outside the dialog does not dismiss it.
pub fn dismissed<T>(response: &egui::ModalResponse<T>) -> bool {
    let escape = response.is_top_modal
        && !response.any_popup_open
        && response
            .response
            .ctx
            .input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    escape || response.response.should_close()
}

/// Keyboard activation shares the exact availability and action of a dialog button.
pub trait DialogResponse {
    fn dialog_accept(self) -> bool;
    fn dialog_cancel(self) -> bool;
    fn dialog_close(self) -> bool;
}

impl DialogResponse for egui::Response {
    fn dialog_accept(self) -> bool {
        keyboard_action(&self, &[egui::Key::Enter]) || self.clicked()
    }

    fn dialog_cancel(self) -> bool {
        keyboard_action(&self, &[egui::Key::Escape]) || self.clicked()
    }

    fn dialog_close(self) -> bool {
        keyboard_action(&self, &[egui::Key::Escape, egui::Key::Enter]) || self.clicked()
    }
}

fn keyboard_action(response: &egui::Response, keys: &[egui::Key]) -> bool {
    let ctx = &response.ctx;
    if !response.enabled()
        || ctx.memory(|memory| {
            memory
                .top_modal_layer()
                .is_some_and(|layer| layer != response.layer_id)
        })
        || ctx
            .data(|data| data.get_temp::<bool>(response.layer_id.id.with("dialog.popup")))
            .unwrap_or(false)
    {
        return false;
    }
    let enter_allowed = ctx.memory(|memory| memory.focused()).is_none_or(|id| {
        !ctx.data(|data| {
            data.get_temp::<bool>(id.with("dialog.multiline"))
                .unwrap_or(false)
        }) && (id == response.id || egui::TextEdit::load_state(ctx, id).is_some())
    });
    ctx.input_mut(|input| {
        let mut activated = false;
        input.events.retain(|event| {
            if let egui::Event::Key {
                key,
                pressed: true,
                repeat,
                modifiers,
                ..
            } = event
            {
                if keys.contains(key)
                    && modifiers.is_none()
                    && (*key != egui::Key::Enter || enter_allowed)
                {
                    activated |= !repeat;
                    return false;
                }
            }
            true
        });
        activated
    })
}

/// Multiline editors keep Enter for inserting a newline.
pub fn preserve_multiline_enter(response: &egui::Response) {
    response
        .ctx
        .data_mut(|data| data.insert_temp(response.id.with("dialog.multiline"), true));
}

pub fn frame(ctx: &egui::Context, palette: Palette) -> Frame {
    Frame::window(&ctx.global_style())
        .fill(palette.header)
        .stroke((1.0, palette.border))
        .corner_radius(8)
        .inner_margin(1)
}

pub struct DialogModal(Modal);

impl DialogModal {
    pub fn show<T>(
        self,
        ctx: &egui::Context,
        contents: impl FnOnce(&mut Ui) -> T,
    ) -> egui::ModalResponse<T> {
        self.0.show(ctx, |ui| {
            super::dialog_header::begin_modal_header(ui);
            let inner = contents(ui);
            super::dialog_header::finish_modal_header(ui, ctx);
            inner
        })
    }
}

pub fn modal(ctx: &egui::Context, palette: Palette, id: &'static str) -> DialogModal {
    modal_with_order(ctx, palette, id, egui::Order::Foreground, false)
}

fn modal_with_order(
    ctx: &egui::Context,
    palette: Palette,
    id: &'static str,
    order: egui::Order,
    pin_position: bool,
) -> DialogModal {
    let id = Id::unique(id);
    let offset_id = id.with("header_offset");
    let drag_origin_id = id.with("header_drag_origin");
    let pinned_pos_id = id.with("pinned_pos");
    let drag_id = id.with("header_drag");
    let dragging = ctx.is_being_dragged(drag_id) && ctx.input(|input| input.pointer.primary_down());
    let drag_delta = dragging
        .then(|| ctx.input(|input| input.pointer.total_drag_delta()))
        .flatten();
    let area_rect = ctx.memory(|memory| memory.area_rect(id));
    let bounds = ctx.content_rect();
    let mut area = egui::Area::new(id)
        .kind(egui::UiKind::Modal)
        .sense(egui::Sense::hover())
        .order(order)
        .interactable(true);
    if pin_position {
        // A centered anchor would move every edge when the size changes, so the
        // corner grip would not follow the pointer. Keep the top-left instead.
        let pos = ctx.data_mut(|data| {
            if let (Some(delta), Some(area_rect)) = (drag_delta, area_rect) {
                let start = *data.get_temp_mut_or(drag_origin_id, area_rect.min);
                let limit_max = (bounds.max - area_rect.size()).max(bounds.min);
                let pos = egui::pos2(
                    (start.x + delta.x).clamp(bounds.min.x, limit_max.x),
                    (start.y + delta.y).clamp(bounds.min.y, limit_max.y),
                );
                data.insert_temp(pinned_pos_id, pos);
                Some(pos)
            } else {
                if !dragging {
                    data.remove::<egui::Pos2>(drag_origin_id);
                }
                data.get_temp::<egui::Pos2>(pinned_pos_id)
            }
        });
        area = match pos {
            Some(pos) => area.current_pos(pos),
            None => area.anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO),
        };
    } else {
        let offset = ctx.data_mut(|data| {
            let offset = data.get_temp::<egui::Vec2>(offset_id).unwrap_or_default();
            if let (Some(delta), Some(area_rect)) = (drag_delta, area_rect) {
                // A fixed origin prevents pixel rounding from discarding small pointer movements.
                let start =
                    *data.get_temp_mut_or(drag_origin_id, area_rect.center() - bounds.center());
                let limit = ((bounds.size() - area_rect.size()) / 2.0).max(egui::Vec2::ZERO);
                let offset = (start + delta).clamp(-limit, limit);
                data.insert_temp(offset_id, offset);
                offset
            } else {
                if !dragging {
                    data.remove::<egui::Vec2>(drag_origin_id);
                }
                offset
            }
        });
        area = area.anchor(egui::Align2::CENTER_CENTER, offset);
    }
    DialogModal(
        Modal::new(id)
            .area(area)
            .frame(frame(ctx, palette))
            .backdrop_color(egui::Color32::TRANSPARENT),
    )
}

pub fn prepare_keyboard(ui: &mut Ui) {
    let popup_open = egui::Popup::is_any_open(ui.ctx());
    ui.data_mut(|data| data.insert_temp(ui.layer_id().id.with("dialog.popup"), popup_open));
}

pub fn setup(ui: &mut Ui) {
    prepare_keyboard(ui);
    ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
    ui.spacing_mut().button_padding = egui::vec2(12.0, 4.0);
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
}

pub fn section(ui: &mut Ui, fill: egui::Color32, margin: Margin, contents: impl FnOnce(&mut Ui)) {
    let width = ui.available_width();
    Frame::new()
        .fill(fill)
        .corner_radius(7)
        .inner_margin(margin)
        .show(ui, |ui| {
            ui.set_width(width - margin.sum().x);
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                // Section spacing must not inherit the gapless outer dialog layout.
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                contents(ui);
            });
        });
}

/// Keep action rows compact when the preceding dialog content shrinks.
#[cfg(test)]
pub fn button_row(ui: &mut Ui, contents: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 28.0),
        egui::Layout::right_to_left(egui::Align::Center),
        contents,
    );
}

/// Shared bottom dialog footer with configurable theme background (`palette.dialog_footer`).
pub fn footer<R>(ui: &mut Ui, palette: Palette, buttons: impl FnOnce(&mut Ui) -> R) -> R {
    DialogFooter::new(palette).show(ui, buttons)
}

/// Shared bottom dialog footer with left-aligned auxiliary action(s) and right-aligned buttons.
pub fn footer_with_left<R>(
    ui: &mut Ui,
    palette: Palette,
    left: impl FnOnce(&mut Ui),
    right: impl FnOnce(&mut Ui) -> R,
) -> R {
    DialogFooter::new(palette).show_with_left(ui, left, right)
}

pub fn header(ui: &mut Ui, palette: Palette, title: &str, description: &str) -> egui::Rect {
    DialogHeader::new(palette, title, description).show(ui)
}

pub fn header_with_icon(
    ui: &mut Ui,
    palette: Palette,
    title: &str,
    description: &str,
    icon: Icon,
) -> egui::Rect {
    DialogHeader::new(palette, title, description)
        .icon(icon)
        .show(ui)
}

pub fn header_with_icon_and_gap(
    ui: &mut Ui,
    palette: Palette,
    title: &str,
    description: &str,
    icon: Icon,
    title_gap: f32,
) -> egui::Rect {
    DialogHeader::new(palette, title, description)
        .icon(icon)
        .title_gap(title_gap)
        .show(ui)
}

/// Reserve a stable row while keeping short or truncated text left-aligned.
pub fn text_line(ui: &mut Ui, text: impl Into<egui::WidgetText>, height: f32) -> egui::Response {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), height),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.add(
                egui::Label::new(text)
                    .truncate()
                    .show_tooltip_when_elided(false),
            )
        },
    )
    .inner
}

pub fn button(label: &str) -> Button<'static> {
    Button::new(crate::i18n::tr_msg(label)).min_size(egui::vec2(82.0, 28.0))
}

#[must_use]
pub struct PrimaryButton {
    label: String,
    palette: Palette,
    icon: Option<Icon>,
}

impl PrimaryButton {
    /// Paint an icon to the left of the label, in the same color as the text.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
}

impl egui::Widget for PrimaryButton {
    fn ui(self, ui: &mut Ui) -> egui::Response {
        let original = ui.visuals().widgets.clone();
        let corner_radius = original.inactive.corner_radius;
        {
            let widgets = &mut ui.visuals_mut().widgets;
            for (state, color) in [
                (&mut widgets.noninteractive, self.palette.accent),
                (&mut widgets.inactive, self.palette.accent),
                (&mut widgets.hovered, self.palette.accent_hover),
                (&mut widgets.active, self.palette.accent_active),
            ] {
                state.weak_bg_fill = color;
                state.bg_fill = color;
                state.bg_stroke = egui::Stroke::new(1.0, color);
                state.corner_radius = corner_radius;
            }
        }
        let text = RichText::new(self.label).color(self.palette.on_accent);
        let button = match self.icon {
            Some(icon) => {
                Button::image_and_text(icons::image(icon, self.palette.on_accent, 14.0), text)
                    .gap(6.0)
            }
            None => Button::new(text),
        };
        let response = ui.add(button.min_size(egui::vec2(82.0, 28.0)));
        ui.visuals_mut().widgets = original;
        response
    }
}

pub fn primary(label: &str, palette: Palette) -> PrimaryButton {
    PrimaryButton {
        label: crate::i18n::tr_msg(label),
        palette,
        icon: None,
    }
}

#[cfg(test)]
mod tests;
