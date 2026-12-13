use crate::{
    app::SannyGitApp,
    ui::controls::{
        dialog_style::{self, DialogResponse},
        file_table::{self, Columns},
        icons::Icon,
    },
};
use eframe::egui;

pub(super) fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let Some(dialog) = &app.dialogs.case_change else {
        return;
    };
    let palette = app.palette();
    let enabled = app.case_change_available();
    let mut fix = false;
    let mut cancel = false;
    dialog_style::DialogScaffold::new("diff.fix_case_change", 480.0)
        .header(
            "Fix file name case",
            "Stage the case-only name changes found on disk for the selected files.",
            Icon::Repository,
        )
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 10), |ui| {
                file_table::show_paths(ui, palette, Columns::FileAndRelativePath, &dialog.paths);
            });
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 12), |ui| {
                dialog_style::button_row(ui, |ui| {
                    fix = ui
                        .add_enabled(enabled, dialog_style::primary("Stage renames", palette))
                        .dialog_accept();
                    cancel = ui.add(dialog_style::button("Cancel")).dialog_cancel();
                });
            });
        });
    if cancel {
        app.dialogs.case_change = None;
    } else if fix {
        app.confirm_case_change();
    }
}
