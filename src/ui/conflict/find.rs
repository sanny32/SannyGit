use crate::{
    app::conflict::Dialog,
    theme::{Palette, CONTROL_HEIGHT},
    ui::controls::{
        self,
        icons::{self, Icon},
    },
};
use eframe::egui::{self, Button, Frame, Id, Key, Margin, Panel, Ui, Vec2};

pub(super) fn find_bar(ui: &mut Ui, dialog: &mut Dialog, palette: Palette) {
    if !dialog.find.open {
        return;
    }
    Panel::top("conflict.find")
        .frame(
            Frame::new()
                .fill(palette.panel_alt)
                .inner_margin(Margin::symmetric(8, 4)),
        )
        .show(ui, |ui| {
            let rect = ui.max_rect();
            ui.painter().hline(
                ui.clip_rect().x_range(),
                rect.bottom(),
                (1.0, palette.border),
            );
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(crate::i18n::tr_msg("Find:"));

                let input_id = Id::unique("conflict.find.input");
                let response = ui.add(
                    controls::singleline(&mut dialog.find.query)
                        .id(input_id)
                        .hint_text(crate::i18n::tr_msg("Find in Conflict Solver…"))
                        .desired_width(220.0),
                );
                if dialog.find.focus_input {
                    response.request_focus();
                    if let Some(mut state) =
                        egui::text_edit::TextEditState::load(ui.ctx(), input_id)
                    {
                        let len = dialog.find.query.chars().count();
                        state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::two(
                                egui::text::CCursor::new(0),
                                egui::text::CCursor::new(len),
                            )));
                        state.store(ui.ctx(), input_id);
                    }
                    dialog.find.focus_input = false;
                }
                if response.changed() {
                    dialog.find.active = None;
                    dialog.refresh_find_matches();
                    dialog.jump_to_active_find_match();
                }
                if response.has_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                    let backward = ui.input(|input| input.modifiers.shift);
                    dialog.step_find_match(!backward);
                    response.request_focus();
                }

                let button_size = Vec2::new(28.0, CONTROL_HEIGHT);
                let case_btn = ui
                    .add(
                        Button::new("Aa")
                            .min_size(button_size)
                            .selected(dialog.find.case_sensitive),
                    )
                    .on_hover_text(crate::i18n::tr_msg("Match case"));
                if case_btn.clicked() {
                    dialog.find.case_sensitive = !dialog.find.case_sensitive;
                    dialog.find.active = None;
                    dialog.refresh_find_matches();
                    dialog.jump_to_active_find_match();
                }

                let has_matches = !dialog.find.matches.is_empty();
                if ui
                    .add_enabled(has_matches, Button::new("↑").min_size(button_size))
                    .on_hover_text(crate::i18n::tr_msg("Previous match (Shift+F3)"))
                    .clicked()
                {
                    dialog.step_find_match(false);
                }
                if ui
                    .add_enabled(has_matches, Button::new("↓").min_size(button_size))
                    .on_hover_text(crate::i18n::tr_msg("Next match (F3)"))
                    .clicked()
                {
                    dialog.step_find_match(true);
                }

                if !dialog.find.query.is_empty() {
                    if let Some(active) = dialog.find.active {
                        ui.label(
                            egui::RichText::new(format!(
                                "{} / {}",
                                active + 1,
                                dialog.find.matches.len()
                            ))
                            .color(palette.muted),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new(crate::i18n::tr_msg("No matches"))
                                .color(palette.removed_text),
                        );
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let close_btn = ui
                        .add(
                            Button::image(icons::image(Icon::Close, palette.text, 14.0))
                                .frame(true)
                                .frame_when_inactive(false)
                                .min_size(Vec2::splat(CONTROL_HEIGHT)),
                        )
                        .on_hover_text(crate::i18n::tr_msg("Close Find (Esc)"));
                    if close_btn.clicked() {
                        dialog.close_find();
                    }
                });
            });
        });
}
