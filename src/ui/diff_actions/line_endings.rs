use crate::{
    app::SannyGitApp,
    git::line_endings::LineEnding,
    i18n,
    ui::controls::{
        dialog_style::{self, DialogResponse},
        icons::Icon,
    },
};
use eframe::egui::{self, RichText};

pub(super) fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let enabled = app.allows(crate::app::Action::MutateOpen) && !app.workspace.merging;
    let Some(dialog) = app.dialogs.line_endings.as_mut() else {
        return;
    };
    let mut convert = false;
    let mut cancel = false;
    dialog_style::DialogScaffold::new("diff.fix_line_endings", 480.0)
        .header(
            "Fix line endings",
            "Convert the selected text files in the working tree.",
            Icon::Repository,
        )
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 10), |ui| {
                let count = dialog.paths.len().to_string();
                let label = if let [path] = dialog.paths.as_slice() {
                    path.clone()
                } else {
                    i18n::tr_args("Selected files: %{count}", &[("count", &count)])
                };
                dialog_style::text_line(ui, RichText::new(label), 26.0);
                ui.horizontal(|ui| {
                    ui.radio_value(&mut dialog.ending, LineEnding::Lf, "LF");
                    ui.radio_value(&mut dialog.ending, LineEnding::CrLf, "CRLF");
                });
            });
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 12), |ui| {
                dialog_style::button_row(ui, |ui| {
                    convert = ui
                        .add_enabled(enabled, dialog_style::primary("Convert", palette))
                        .dialog_accept();
                    cancel = ui.add(dialog_style::button("Cancel")).dialog_cancel();
                });
            });
        });
    if cancel {
        app.dialogs.line_endings = None;
    } else if convert {
        app.confirm_line_endings();
    }
}
