use eframe::egui;

use super::controls::{
    dialog_style::{self, DialogResponse},
    icons::Icon,
};
use crate::{app::SannyGitApp, i18n::tr_msg};

pub(super) fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let enabled = app.can_run_garbage_collector();
    let Some(dialog) = &mut app.dialogs.garbage_collection else {
        return;
    };
    let title = "Run Garbage Collector";
    let mut run = false;
    let mut cancel = false;
    dialog_style::DialogScaffold::new("local.run_gc", 490.0)
        .header(
            title,
            "Remove unreachable Git objects and optimize the local repository.",
            Icon::Repository,
        )
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 10), |ui| {
                ui.spacing_mut().item_spacing.y = 5.0;
                ui.checkbox(
                    &mut dialog.options.prune_recent,
                    tr_msg("Also prune recently created unreachable objects"),
                );
                ui.checkbox(
                    &mut dialog.options.aggressive,
                    tr_msg("Optimize more aggressively (may take a while)"),
                );
                ui.checkbox(
                    &mut dialog.options.expire_reflogs,
                    tr_msg("Expire reflogs now and delete all stashes"),
                );
            });
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 12), |ui| {
                dialog_style::button_row(ui, |ui| {
                    run = ui
                        .add_enabled(enabled, dialog_style::primary(title, palette))
                        .dialog_accept();
                    cancel = ui.add(dialog_style::button("Cancel")).dialog_cancel();
                });
            });
        });
    if cancel {
        app.dialogs.garbage_collection = None;
    } else if run {
        app.confirm_garbage_collection();
    }
}
