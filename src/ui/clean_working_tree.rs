use eframe::egui;

use super::controls::{
    dialog_style::{self, DialogResponse},
    icons::{self, Icon},
    tooltips::TooltipResponse,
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
                        let row_height = ui.text_style_height(&egui::TextStyle::Body).max(16.0);
                        egui::ScrollArea::vertical()
                            .id_salt("clean_working_tree.entries")
                            .max_height(180.0)
                            .show_rows(ui, row_height, preview.entries.len(), |ui, rows| {
                                for entry in &preview.entries[rows] {
                                    ui.horizontal(|ui| {
                                        let icon = if entry.directory {
                                            Icon::Folder
                                        } else {
                                            Icon::File
                                        };
                                        ui.add(icons::image(icon, palette.muted, 16.0));
                                        ui.add(egui::Label::new(&entry.path).truncate())
                                            .help_text(&entry.path);
                                    });
                                }
                            });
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
