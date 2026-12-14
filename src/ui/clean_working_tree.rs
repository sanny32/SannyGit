use eframe::egui;

use super::controls::{
    dialog_style::{self, DialogResponse},
    file_table::{self, Columns},
    icons::Icon,
};
use crate::{app::SannyGitApp, i18n::tr_msg};

pub(super) fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let enabled = app.can_clean_working_tree();
    let Some(dialog) = &mut app.dialogs.clean_working_tree else {
        return;
    };
    let review = dialog.preview.is_some();
    let description = if review {
        "Review the Git cleanup preview before permanently deleting files."
    } else {
        "Select which untracked files should be removed."
    };
    let mut submit = false;
    let mut cancel = false;
    const TITLE: &str = "Clean Working Tree";
    dialog_style::DialogScaffold::new("local.clean_working_tree", 460.0)
        .header(TITLE, description, Icon::Discard)
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 10), |ui| {
                ui.spacing_mut().item_spacing.y = 5.0;
                if let Some(preview) = &dialog.preview {
                    if preview.entries.is_empty() {
                        ui.label(tr_msg("No files match the selected options."));
                    } else {
                        file_table::show_at_least(
                            ui,
                            palette,
                            Columns::Path,
                            file_table::MIN_VISIBLE_ROWS,
                            206.0,
                            preview.entries.len(),
                            |index| {
                                let entry = &preview.entries[index];
                                (entry.path.as_str(), entry.directory.then_some(Icon::Folder))
                            },
                        );
                    }
                } else {
                    ui.add_enabled_ui(enabled, |ui| {
                        ui.checkbox(
                            &mut dialog.options.only_ignored,
                            tr_msg("Remove only ignored files"),
                        );
                        ui.checkbox(
                            &mut dialog.options.directories,
                            tr_msg("Remove untracked directories"),
                        );
                    });
                }
            });
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 12), |ui| {
                dialog_style::button_row(ui, |ui| {
                    let can_submit = enabled
                        && dialog
                            .preview
                            .as_ref()
                            .is_none_or(|preview| !preview.entries.is_empty());
                    let label = if review {
                        "Delete Files"
                    } else {
                        "local.clean_working_tree_button"
                    };
                    submit = ui
                        .add_enabled(can_submit, dialog_style::primary(label, palette))
                        .dialog_accept();
                    cancel = ui.add(dialog_style::button("Cancel")).dialog_cancel();
                });
            });
        });
    if cancel {
        app.dialogs.clean_working_tree = None;
    } else if submit && review {
        app.confirm_clean_working_tree();
    } else if submit {
        app.preview_clean_working_tree();
    }
}
