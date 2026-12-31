//! Shared bottom action bar for dialogs with configurable background.
use crate::theme::Palette;
use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, Stroke, Ui};

/// Uniform bottom action bar for dialogs.
///
/// Uses `palette.dialog_footer` by default (white in the Light theme) and allows
/// overriding the background via [`DialogFooter::fill`].
pub struct DialogFooter {
    fill: Color32,
    border: Option<Color32>,
    margin: Margin,
    bottom_left_radius: u8,
}

impl DialogFooter {
    pub fn new(palette: Palette) -> Self {
        Self {
            fill: palette.dialog_footer,
            border: Some(palette.border),
            margin: Margin::symmetric(14, 10),
            bottom_left_radius: 7,
        }
    }

    /// Match the adjoining panel when the footer only spans part of the dialog.
    pub fn bottom_left_radius(mut self, radius: u8) -> Self {
        self.bottom_left_radius = radius;
        self
    }

    /// Override the footer background color (defaults to `palette.dialog_footer`).
    #[allow(dead_code)]
    pub fn fill(mut self, fill: Color32) -> Self {
        self.fill = fill;
        self
    }

    pub fn show<R>(self, ui: &mut Ui, buttons: impl FnOnce(&mut Ui) -> R) -> R {
        self.render(ui, |ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), 28.0),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                    buttons(ui)
                },
            )
            .inner
        })
    }

    pub fn show_with_left<R>(
        self,
        ui: &mut Ui,
        left: impl FnOnce(&mut Ui),
        right: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        self.render(ui, |ui| {
            egui::Sides::new()
                .height(28.0)
                .show(
                    ui,
                    |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                        left(ui);
                    },
                    |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                        right(ui)
                    },
                )
                .1
        })
    }

    fn render<R>(self, ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> R {
        let width = ui.available_width();
        let response = Frame::new()
            .fill(self.fill)
            .corner_radius(CornerRadius {
                nw: 0,
                ne: 0,
                sw: self.bottom_left_radius,
                se: 7,
            })
            .inner_margin(self.margin)
            .show(ui, |ui| {
                ui.set_width((width - self.margin.sum().x).max(0.0));
                content(ui)
            });
        if let Some(border) = self.border {
            let rect = response.response.rect;
            ui.painter().hline(
                rect.x_range(),
                rect.top() + 0.5,
                Stroke::new(1.0, border.gamma_multiply(0.45)),
            );
        }
        response.inner
    }
}
