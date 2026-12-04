use crate::{
    app::SannyGitApp,
    i18n,
    ui::controls::{
        dialog_style::{self, DialogResponse},
        icons::Icon,
    },
};
use eframe::egui::{self, RichText};

pub(super) fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let Some(dialog) = &app.dialogs.case_change else {
        return;
    };
    let palette = app.palette();
    let enabled = app.case_change_available();
    let count = dialog.paths.len().to_string();
    let label = if let [path] = dialog.paths.as_slice() {
        path.clone()
    } else {
        i18n::tr_args("Selected files: %{count}", &[("count", &count)])
    };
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
                dialog_style::text_line(ui, RichText::new(label), 26.0);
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
