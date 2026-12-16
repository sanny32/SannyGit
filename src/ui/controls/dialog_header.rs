//! Shared top header bar for dialogs with configurable background.
use super::icons::{self, Icon};
use crate::theme::{semibold_family, Palette, DIALOG_TITLE_FONT_SIZE};
use eframe::egui::{self, Color32, CornerRadius, Frame, RichText, Stroke, Ui};

/// Uniform top header bar for dialogs.
///
/// Uses `palette.dialog_header` by default (white in the Light theme) and allows
/// overriding the background via [`DialogHeader::fill`].
pub struct DialogHeader<'a> {
    palette: Palette,
    title: &'a str,
    description: &'a str,
    icon: Icon,
    title_gap: f32,
    fill: Color32,
    border: Option<Color32>,
}

impl<'a> DialogHeader<'a> {
    pub fn new(palette: Palette, title: &'a str, description: &'a str) -> Self {
        Self {
            palette,
            title,
            description,
            icon: Icon::Repository,
            title_gap: 6.0,
            fill: palette.dialog_header,
            border: Some(palette.border),
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = icon;
        self
    }

    pub fn title_gap(mut self, title_gap: f32) -> Self {
        self.title_gap = title_gap;
        self
    }

    /// Override the header background color (defaults to `palette.dialog_header`).
    #[allow(dead_code)]
    pub fn fill(mut self, fill: Color32) -> Self {
        self.fill = fill;
        self
    }

    #[allow(dead_code)]
    pub fn border(mut self, border: Option<Color32>) -> Self {
        self.border = border;
        self
    }

    pub fn show(self, ui: &mut Ui) -> egui::Rect {
        let title = crate::i18n::tr_msg(self.title);
        let description = crate::i18n::tr_msg(self.description);
        let width = ui.available_width();
        let background = ui.painter().add(egui::Shape::Noop);
        let rect = Frame::new()
            .inner_margin(18)
            .show(ui, |ui| {
                ui.set_width(width - 36.0);
                ui.spacing_mut().item_spacing.y = self.title_gap;
                let origin = ui.next_widget_position();
                let content_width = ui.available_width();
                let warning = self.icon == Icon::Warning;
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

        let painted = PaintedHeader {
            background,
            rect,
            palette: self.palette,
            icon: self.icon,
            fill: self.fill,
            border: self.border,
        };
        let header_id = deferred_header_id(ui);
        // Keep the background behind the text, then fill it once the body has been laid out.
        let deferred = ui.data_mut(|data| {
            if data.get_temp::<Option<PaintedHeader>>(header_id).is_some() {
                data.insert_temp(header_id, Some(painted.clone()));
                true
            } else {
                false
            }
        });
        if !deferred {
            painted.paint(ui, rect);
        }
        rect
    }
}

#[derive(Clone)]
pub(super) struct PaintedHeader {
    background: egui::layers::ShapeIdx,
    rect: egui::Rect,
    palette: Palette,
    icon: Icon,
    fill: Color32,
    border: Option<Color32>,
}

impl PaintedHeader {
    fn paint(&self, ui: &Ui, rect: egui::Rect) {
        if !ui.is_visible() {
            return;
        }
        ui.painter().set(
            self.background,
            egui::Shape::rect_filled(
                rect,
                CornerRadius {
                    nw: 7,
                    ne: 7,
                    sw: 0,
                    se: 0,
                },
                self.fill,
            ),
        );
        if let Some(border) = self.border {
            ui.painter().hline(
                rect.x_range(),
                rect.bottom() - 0.5,
                Stroke::new(1.0, border.gamma_multiply(0.45)),
            );
        }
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

fn deferred_header_id(ui: &Ui) -> egui::Id {
    ui.layer_id().id.with("dialog.header")
}

pub(super) fn begin_modal_header(ui: &mut Ui) {
    let header_id = deferred_header_id(ui);
    ui.data_mut(|data| data.insert_temp(header_id, None::<PaintedHeader>));
}

pub(super) fn finish_modal_header(ui: &mut Ui, ctx: &egui::Context) {
    let header_id = deferred_header_id(ui);
    let header = ui
        .data_mut(|data| data.remove_temp::<Option<PaintedHeader>>(header_id))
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
}
