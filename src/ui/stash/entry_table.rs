use crate::{
    app::stash::Dialog,
    i18n::tr_msg,
    theme::Palette,
    ui::controls::{
        framed_table, tooltips::TooltipResponse, TABLE_CELL_PADDING, TABLE_HEADER_HEIGHT,
    },
};
use eframe::egui::{self, Align, Label, Layout, Sense, Ui};
use egui_extras::{Column, TableBuilder};

pub(super) fn show(ui: &mut Ui, dialog: &Dialog, palette: Palette, enabled: bool) -> Option<usize> {
    const ROW_HEIGHT: f32 = 22.0;
    const BODY_HEIGHT: f32 = 3.0 * ROW_HEIGHT;
    const REFERENCE_WIDTH: f32 = 120.0;
    framed_table(ui, palette, Some(REFERENCE_WIDTH), |ui| {
        let mut selected = None;
        TableBuilder::new(ui)
            .id_salt("stash.entries")
            .striped(false)
            .min_scrolled_height(BODY_HEIGHT)
            .max_scroll_height(BODY_HEIGHT)
            .auto_shrink([false, false])
            .sense(if enabled {
                Sense::click()
            } else {
                Sense::hover()
            })
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::exact(REFERENCE_WIDTH).clip(true))
            .column(Column::remainder().clip(true))
            .header(TABLE_HEADER_HEIGHT, |mut header| {
                header.col(|ui| {
                    cell(ui, tr_msg("Stash"));
                });
                header.col(|ui| {
                    cell(ui, tr_msg("Message"));
                });
            })
            .body(|mut body| {
                if dialog.entries.is_empty() {
                    body.row(ROW_HEIGHT, |mut row| {
                        row.col(|_| {});
                        row.col(|ui| {
                            cell(
                                ui,
                                tr_msg(if dialog.entries_current {
                                    "No saved stashes"
                                } else {
                                    "Loading stashes…"
                                }),
                            );
                        });
                    });
                    return;
                }
                body.rows(ROW_HEIGHT, dialog.entries.len(), |mut row| {
                    let index = row.index();
                    let entry = &dialog.entries[index];
                    let reference = format!("stash@{{{index}}}");
                    row.set_selected(dialog.selected == Some(index));
                    row.col(|ui| {
                        cell(ui, &reference);
                    });
                    row.col(|ui| {
                        cell(ui, &entry.message);
                    });
                    let response = row
                        .response()
                        .help_text(format!("{reference}  {}\n{}", entry.message, entry.oid));
                    if enabled && response.clicked() {
                        selected = Some(index);
                    }
                });
            });
        selected
    })
}

fn cell(ui: &mut Ui, text: impl Into<egui::WidgetText>) {
    ui.add_space(TABLE_CELL_PADDING);
    ui.add(Label::new(text).truncate().selectable(false));
}
