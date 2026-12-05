//! Compact desktop dialog chrome shared by repository dialogs.
use super::icons::{self, Icon};
use crate::theme::{semibold_family, Palette, DIALOG_TITLE_FONT_SIZE};
use eframe::egui::{self, Button, Frame, Id, Margin, Modal, RichText, Ui};

/// Shared dialog chrome. Sections inside the body retain their own compact margins.
pub struct DialogScaffold<'a> {
    id: &'static str,
    width: f32,
    heading: Option<(&'a str, &'a str, Icon)>,
    order: egui::Order,
}

impl<'a> DialogScaffold<'a> {
    pub fn new(id: &'static str, width: f32) -> Self {
        Self {
            id,
            width,
            heading: None,
            order: egui::Order::Foreground,
        }
    }

    pub fn above_dialogs(mut self) -> Self {
        self.order = egui::Order::Tooltip;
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
        modal_with_order(ctx, palette, self.id, self.order).show(ctx, |ui| {
            ui.set_width(self.width);
            setup(ui);
            ui.spacing_mut().item_spacing.y = 0.0;
            if let Some((title, description, icon)) = self.heading {
                header_with_icon(ui, palette, title, description, icon);
            }
            contents(ui)
        })
    }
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
            let header_id = ui.layer_id().id.with("dialog.header");
            ui.data_mut(|data| data.insert_temp(header_id, None::<DialogHeader>));
            let inner = contents(ui);
            let header = ui
                .data_mut(|data| data.remove_temp::<Option<DialogHeader>>(header_id))
                .flatten();
            if let Some(header) = header {
                let mut rect = header.rect;
                rect.max.x = ui.min_rect().right();
                header.paint(ui, rect);

                let layer = ui.layer_id();
                if ctx.memory(|memory| memory.top_modal_layer()) == Some(layer) {
                    let drag = ui.interact(rect, layer.id.with("header_drag"), egui::Sense::drag());
                    if drag.dragged_by(egui::PointerButton::Primary) {
                        ctx.set_cursor_icon(egui::CursorIcon::Move);
                    } else if drag.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::Default);
                    }
                }
            }
            inner
        })
    }
}

pub fn modal(ctx: &egui::Context, palette: Palette, id: &'static str) -> DialogModal {
    modal_with_order(ctx, palette, id, egui::Order::Foreground)
}

fn modal_with_order(
    ctx: &egui::Context,
    palette: Palette,
    id: &'static str,
    order: egui::Order,
) -> DialogModal {
    let id = Id::unique(id);
    let offset_id = id.with("header_offset");
    let drag_origin_id = id.with("header_drag_origin");
    let drag_id = id.with("header_drag");
    let dragging = ctx.is_being_dragged(drag_id) && ctx.input(|input| input.pointer.primary_down());
    let drag_delta = dragging
        .then(|| ctx.input(|input| input.pointer.total_drag_delta()))
        .flatten();
    let area = ctx.memory(|memory| memory.area_rect(id));
    let bounds = ctx.content_rect();
    let offset = ctx.data_mut(|data| {
        let offset = data.get_temp::<egui::Vec2>(offset_id).unwrap_or_default();
        if let (Some(delta), Some(area)) = (drag_delta, area) {
            // A fixed origin prevents pixel rounding from discarding small pointer movements.
            let start = *data.get_temp_mut_or(drag_origin_id, area.center() - bounds.center());
            let limit = ((bounds.size() - area.size()) / 2.0).max(egui::Vec2::ZERO);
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
    DialogModal(
        Modal::new(id)
            .area(
                Modal::default_area(id)
                    .order(order)
                    .anchor(egui::Align2::CENTER_CENTER, offset),
            )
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
pub fn button_row(ui: &mut Ui, contents: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 28.0),
        egui::Layout::right_to_left(egui::Align::Center),
        contents,
    );
}

pub fn header(ui: &mut Ui, palette: Palette, title: &str, description: &str) -> egui::Rect {
    header_with_icon(ui, palette, title, description, Icon::Repository)
}

pub fn header_with_icon(
    ui: &mut Ui,
    palette: Palette,
    title: &str,
    description: &str,
    icon: Icon,
) -> egui::Rect {
    header_with_icon_and_gap(ui, palette, title, description, icon, 6.0)
}

#[derive(Clone)]
struct DialogHeader {
    background: egui::layers::ShapeIdx,
    rect: egui::Rect,
    palette: Palette,
    icon: Icon,
}

impl DialogHeader {
    fn paint(&self, ui: &Ui, rect: egui::Rect) {
        if !ui.is_visible() {
            return;
        }
        ui.painter().set(
            self.background,
            egui::Shape::rect_filled(
                rect,
                egui::CornerRadius {
                    nw: 7,
                    ne: 7,
                    sw: 0,
                    se: 0,
                },
                self.palette.panel,
            ),
        );
        let warning = self.icon == Icon::Warning;
        let center = egui::pos2(
            if warning {
                rect.left() + 42.0
            } else {
                rect.right() - 42.0
            },
            rect.center().y,
        );
        let color = if warning {
            self.palette.warning
        } else {
            self.palette.accent
        };
        icons::image(self.icon, color, 48.0).paint_at(
            ui,
            egui::Rect::from_center_size(center, egui::Vec2::splat(48.0)),
        );
    }
}

pub fn header_with_icon_and_gap(
    ui: &mut Ui,
    palette: Palette,
    title: &str,
    description: &str,
    icon: Icon,
    title_gap: f32,
) -> egui::Rect {
    let title = crate::i18n::tr_msg(title);
    let description = crate::i18n::tr_msg(description);
    let width = ui.available_width();
    let background = ui.painter().add(egui::Shape::Noop);
    let rect = Frame::new()
        .inner_margin(18)
        .show(ui, |ui| {
            ui.set_width(width - 36.0);
            ui.spacing_mut().item_spacing.y = title_gap;
            let origin = ui.next_widget_position();
            let content_width = ui.available_width();
            let warning = icon == Icon::Warning;
            let text_origin = if warning {
                origin + egui::vec2(64.0, 0.0)
            } else {
                origin
            };
            let mut text = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(egui::Rect::from_min_size(
                        text_origin,
                        egui::vec2(content_width - 64.0, 0.0),
                    ))
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            text.add(
                egui::Label::new(
                    RichText::new(title)
                        .size(DIALOG_TITLE_FONT_SIZE)
                        .family(semibold_family()),
                )
                .selectable(false),
            );
            text.add(egui::Label::new(description).wrap().selectable(false));
            // Size the row from its text. A fixed 48px floor left a gap under a
            // title and one description line and pushed the action button down.
            let height = text.min_rect().height();
            ui.allocate_exact_size(egui::vec2(content_width, height), egui::Sense::hover());
        })
        .response
        .rect;
    let header = DialogHeader {
        background,
        rect,
        palette,
        icon,
    };
    let header_id = ui.layer_id().id.with("dialog.header");
    // Keep the background behind the text, then fill it once the body has been laid out.
    let deferred = ui.data_mut(|data| {
        if data.get_temp::<Option<DialogHeader>>(header_id).is_some() {
            data.insert_temp(header_id, Some(header.clone()));
            true
        } else {
            false
        }
    });
    if !deferred {
        header.paint(ui, rect);
    }
    rect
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
        let response = ui.add(
            Button::new(RichText::new(self.label).color(self.palette.on_accent))
                .min_size(egui::vec2(82.0, 28.0)),
        );
        ui.visuals_mut().widgets = original;
        response
    }
}

pub fn primary(label: &str, palette: Palette) -> PrimaryButton {
    PrimaryButton {
        label: crate::i18n::tr_msg(label),
        palette,
    }
}

#[cfg(test)]
mod tests;
