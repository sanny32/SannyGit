use crate::{
    theme::Palette,
    ui::controls::icons::{self, Icon},
};
use eframe::egui::{Frame, Margin, RichText, Ui};

pub(super) fn ai_sign_in_banner(ui: &mut Ui, palette: Palette, instructions: &str) {
    Frame::new()
        .fill(palette.selection.gamma_multiply(0.4))
        .corner_radius(6)
        .inner_margin(Margin::symmetric(6, 6))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_top(|ui| {
                icons::paint(ui, Icon::Info, palette.accent, 17.0);
                ui.label(RichText::new(instructions).color(palette.muted));
            });
        });
}
