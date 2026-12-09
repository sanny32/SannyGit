use crate::{
    git::index_files::IndexFlags,
    theme::Palette,
    ui::controls::{
        icons::{self, Icon},
        tooltips::TooltipResponse,
        TABLE_CELL_PADDING,
    },
};
use eframe::egui::{Label, RichText, Ui};
use egui_extras::TableRow;

pub(super) fn show(
    mut row: TableRow<'_, '_>,
    path: &str,
    flags: IndexFlags,
    palette: Palette,
    selected: bool,
    grouped: bool,
) -> eframe::egui::Response {
    let label = super::label::grouped_file_label(path, None, false, grouped);
    row.set_selected(selected);
    row.col(|_| {});
    row.col(|ui| {
        ui.add_space(TABLE_CELL_PADDING);
        icons::paint(ui, Icon::for_file(path), palette.muted, 16.0);
        ui.add_space(4.0);
        ui.add(
            Label::new(RichText::new(label).color(palette.text))
                .truncate()
                .show_tooltip_when_elided(false),
        )
        .help_text(path);
    });
    row.col(|ui| {
        ui.add_space(TABLE_CELL_PADDING);
        if flags == IndexFlags::default() {
            let label = crate::i18n::tr_msg("Unchanged");
            ui.add(
                Label::new(RichText::new(&label).color(palette.muted))
                    .truncate()
                    .show_tooltip_when_elided(false),
            )
            .help_text(label);
        } else {
            flag_labels(ui, flags, palette);
        }
    });
    row.response()
}

pub(super) fn flag_labels(ui: &mut Ui, flags: IndexFlags, palette: Palette) {
    for (enabled, code, label) in [
        (flags.assume_unchanged, "AU", "Assume unchanged"),
        (flags.skip_worktree, "SW", "Skip worktree"),
    ] {
        if enabled {
            ui.label(RichText::new(code).color(palette.muted))
                .help_text(crate::i18n::tr_msg(label));
        }
    }
}
