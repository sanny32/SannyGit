use super::form_label;
use crate::{
    preferences::Preferences,
    theme::typography::{UiFontFamily, FONT_SIZES},
};
use eframe::egui::{self, Ui};

pub(super) fn fields(ui: &mut Ui, preferences: &mut Preferences, width: f32) {
    // Reserve more of the shared width for font names at the largest text size.
    const SIZE_WIDTH: f32 = 72.0;
    const GAP: f32 = 6.0;
    form_label(ui, "Font:");
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        let size_label = egui::WidgetText::from(crate::i18n::tr_msg("Size:")).into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Body,
        );
        let family = &mut preferences.ui_font_family;
        egui::ComboBox::from_id_salt("preferences.ui_font_family")
            .selected_text(crate::i18n::tr_msg(family.label()))
            .width(width - SIZE_WIDTH - size_label.size().x - 2.0 * GAP)
            .truncate()
            .show_ui(ui, |ui| {
                for choice in UiFontFamily::ALL {
                    ui.selectable_value(family, choice, crate::i18n::tr_msg(choice.label()));
                }
            });

        let size_label = ui.label(size_label);
        let size = &mut preferences.ui_font_size;
        let auto = crate::i18n::tr_msg("Auto");
        egui::ComboBox::from_id_salt("preferences.ui_font_size")
            .selected_text(size.map_or_else(|| auto.clone(), |value| value.to_string()))
            .width(SIZE_WIDTH)
            .truncate()
            .show_ui(ui, |ui| {
                ui.selectable_value(size, None, auto);
                for value in FONT_SIZES {
                    ui.selectable_value(size, Some(value), value.to_string());
                }
            })
            .response
            .labelled_by(size_label.id)
            .on_hover_text(crate::i18n::tr_msg("Font size"));
    });
    ui.end_row();
}
