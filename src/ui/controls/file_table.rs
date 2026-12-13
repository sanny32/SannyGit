use super::{
    icons::{self, Icon},
    table_header_separator, table_resize_style, TABLE_CELL_PADDING,
};
use crate::theme::Palette;
use eframe::egui;
use egui_extras::{Column, TableBuilder};

#[derive(Clone, Copy)]
pub(in crate::ui) enum Columns {
    Path,
    FileAndRelativePath,
}

pub(in crate::ui) fn show_paths(
    ui: &mut egui::Ui,
    palette: Palette,
    columns: Columns,
    paths: &[String],
) {
    show(ui, palette, columns, 110.0, paths.len(), |index| {
        (paths[index].as_str(), None)
    });
}

pub(in crate::ui) fn show<'a>(
    ui: &mut egui::Ui,
    palette: Palette,
    columns: Columns,
    max_height: f32,
    row_count: usize,
    entry: impl Fn(usize) -> (&'a str, Option<Icon>),
) {
    const HEADER_HEIGHT: f32 = 24.0;
    const ROW_HEIGHT: f32 = 22.0;
    const BORDER_WIDTH: f32 = 1.0;
    let frame_size = 2.0 * BORDER_WIDTH;
    let body_limit = max_height - HEADER_HEIGHT - frame_size;
    let width = ui.available_width() - frame_size;
    let titles: &[&str] = match columns {
        Columns::Path => &["Path"],
        Columns::FileAndRelativePath => &["File", "Relative path"],
    };
    egui::Frame::new()
        .fill(ui.visuals().text_edit_bg_color())
        .stroke((BORDER_WIDTH, palette.border))
        .show(ui, |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 0.0);
            let header_rect =
                egui::Rect::from_min_size(ui.cursor().min, egui::vec2(width, HEADER_HEIGHT));
            ui.painter().rect_filled(header_rect, 0.0, palette.header);
            table_resize_style(ui);
            let mut table = TableBuilder::new(ui)
                .id_salt("file_table")
                .striped(false)
                .min_scrolled_height(0.0)
                .max_scroll_height(body_limit)
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center));
            if let Columns::FileAndRelativePath = columns {
                table = table.column(Column::exact((width * 0.4).floor()).clip(true));
            }
            table
                .column(Column::remainder().clip(true))
                .header(HEADER_HEIGHT, |mut header| {
                    for (index, &title) in titles.iter().enumerate() {
                        header.col(|ui| {
                            ui.add_space(TABLE_CELL_PADDING);
                            ui.add(
                                egui::Label::new(crate::i18n::tr_msg(title))
                                    .truncate()
                                    .selectable(false),
                            );
                            if index + 1 < titles.len() {
                                table_header_separator(ui, palette);
                            }
                        });
                    }
                })
                .body(|body| {
                    body.rows(ROW_HEIGHT, row_count, |mut row| {
                        let (path, icon) = entry(row.index());
                        let label = match columns {
                            Columns::Path => path,
                            Columns::FileAndRelativePath => path
                                .trim_end_matches('/')
                                .rsplit_once('/')
                                .map_or(path, |(_, name)| name),
                        };
                        let icon = icon.unwrap_or_else(|| Icon::for_file(path));
                        row.col(|ui| {
                            ui.add_space(TABLE_CELL_PADDING);
                            ui.add(icons::image(icon, palette.muted, 14.0));
                            ui.add_space(TABLE_CELL_PADDING);
                            ui.add(egui::Label::new(label.escape_debug().to_string()).truncate());
                        });
                        if let Columns::FileAndRelativePath = columns {
                            row.col(|ui| {
                                ui.add_space(TABLE_CELL_PADDING);
                                ui.add(
                                    egui::Label::new(path.escape_debug().to_string()).truncate(),
                                );
                            });
                        }
                    });
                });
            crate::ui::header_separator(ui, header_rect, palette);
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeChoice;

    #[test]
    fn file_table_grows_until_its_height_limit() {
        for columns in [Columns::Path, Columns::FileAndRelativePath] {
            let ctx = egui::Context::default();
            let heights = [1, 2, 20, 40].map(|count| {
                let paths = vec!["path/to/file".into(); count];
                let mut height = 0.0;
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    let top = ui.next_widget_position().y;
                    show_paths(ui, ThemeChoice::Dark.palette(), columns, &paths);
                    height = ui.next_widget_position().y - top - ui.spacing().item_spacing.y;
                });
                output.textures_delta.clear();
                height
            });
            assert!(heights.windows(2).take(2).all(|pair| pair[0] < pair[1]));
            assert_eq!(heights[2], heights[3]);
            assert!(heights[3] <= 110.0, "{heights:?}");
        }
    }
}
