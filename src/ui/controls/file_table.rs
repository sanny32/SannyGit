use super::{
    framed_table,
    icons::{self, Icon},
    TABLE_CELL_PADDING, TABLE_FRAME_SIZE, TABLE_HEADER_HEIGHT,
};
use crate::theme::Palette;
use eframe::egui;
use egui_extras::{Column, TableBuilder};

const ROW_HEIGHT: f32 = 22.0;

/// Body rows reserved when this table is the main control in a dialog.
/// A short selection keeps the frame at this height; a longer one still scrolls.
pub(in crate::ui) const MIN_VISIBLE_ROWS: usize = 4;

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
    show_paths_with_min_rows(ui, palette, columns, paths, 0);
}

pub(in crate::ui) fn show_paths_with_min_rows(
    ui: &mut egui::Ui,
    palette: Palette,
    columns: Columns,
    paths: &[String],
    min_rows: usize,
) {
    let min_height = TABLE_HEADER_HEIGHT + ROW_HEIGHT * min_rows as f32;
    let max_height = 110.0_f32.max(min_height + TABLE_FRAME_SIZE);
    show_with_height(
        ui,
        palette,
        columns,
        min_height,
        max_height,
        paths.len(),
        |index| (paths[index].as_str(), None),
    );
}

pub(in crate::ui) fn show<'a>(
    ui: &mut egui::Ui,
    palette: Palette,
    columns: Columns,
    max_height: f32,
    row_count: usize,
    entry: impl Fn(usize) -> (&'a str, Option<Icon>),
) {
    show_with_height(ui, palette, columns, 0.0, max_height, row_count, entry);
}

/// Like [`show`], but the frame stays at least `min_rows` tall and can still grow to `max_height`.
pub(in crate::ui) fn show_at_least<'a>(
    ui: &mut egui::Ui,
    palette: Palette,
    columns: Columns,
    min_rows: usize,
    max_height: f32,
    row_count: usize,
    entry: impl Fn(usize) -> (&'a str, Option<Icon>),
) {
    let min_height = TABLE_HEADER_HEIGHT + ROW_HEIGHT * min_rows as f32;
    show_with_height(
        ui,
        palette,
        columns,
        min_height,
        max_height.max(min_height + TABLE_FRAME_SIZE),
        row_count,
        entry,
    );
}

fn show_with_height<'a>(
    ui: &mut egui::Ui,
    palette: Palette,
    columns: Columns,
    min_height: f32,
    max_height: f32,
    row_count: usize,
    entry: impl Fn(usize) -> (&'a str, Option<Icon>),
) {
    let body_limit = max_height - TABLE_HEADER_HEIGHT - TABLE_FRAME_SIZE;
    let titles: &[&str] = match columns {
        Columns::Path => &["Path"],
        Columns::FileAndRelativePath => &["File", "Relative path"],
    };
    let file_width = matches!(columns, Columns::FileAndRelativePath)
        .then(|| ((ui.available_width() - TABLE_FRAME_SIZE) * 0.4).floor());
    framed_table(ui, palette, file_width, |ui| {
        ui.set_min_height(min_height);
        let mut table = TableBuilder::new(ui)
            .id_salt("file_table")
            .striped(false)
            .min_scrolled_height(0.0)
            .max_scroll_height(body_limit)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center));
        if let Some(width) = file_width {
            table = table.column(Column::exact(width).clip(true));
        }
        table
            .column(Column::remainder().clip(true))
            .header(TABLE_HEADER_HEIGHT, |mut header| {
                for &title in titles {
                    header.col(|ui| {
                        ui.add_space(TABLE_CELL_PADDING);
                        ui.add(
                            egui::Label::new(crate::i18n::tr_msg(title))
                                .truncate()
                                .selectable(false),
                        );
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
                            ui.add(egui::Label::new(path.escape_debug().to_string()).truncate());
                        });
                    }
                });
            });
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

    #[test]
    fn file_table_reserves_four_rows_inside_the_frame() {
        let ctx = egui::Context::default();
        for count in [1, 4, 20] {
            let paths = vec!["path/to/file".into(); count];
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let top = ui.next_widget_position().y;
                show_paths_with_min_rows(
                    ui,
                    ThemeChoice::Dark.palette(),
                    Columns::FileAndRelativePath,
                    &paths,
                    MIN_VISIBLE_ROWS,
                );
                let height = ui.next_widget_position().y - top - ui.spacing().item_spacing.y;
                assert_eq!(
                    height,
                    TABLE_HEADER_HEIGHT + 4.0 * ROW_HEIGHT + TABLE_FRAME_SIZE
                );
            });
            output.textures_delta.clear();
        }
    }

    #[test]
    fn file_table_keeps_four_rows_and_still_grows_toward_its_limit() {
        let ctx = egui::Context::default();
        let heights = [1, 4, 12].map(|count| {
            let mut height = 0.0;
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let top = ui.next_widget_position().y;
                show_at_least(
                    ui,
                    ThemeChoice::Dark.palette(),
                    Columns::Path,
                    MIN_VISIBLE_ROWS,
                    206.0,
                    count,
                    |_| ("path/to/file", None),
                );
                height = ui.next_widget_position().y - top - ui.spacing().item_spacing.y;
            });
            output.textures_delta.clear();
            height
        });
        let minimum = TABLE_HEADER_HEIGHT + MIN_VISIBLE_ROWS as f32 * ROW_HEIGHT + TABLE_FRAME_SIZE;
        assert_eq!(heights[0], minimum);
        assert_eq!(heights[1], minimum);
        assert!(heights[2] > minimum);
        assert!(heights[2] <= 206.0, "{heights:?}");
    }
}
