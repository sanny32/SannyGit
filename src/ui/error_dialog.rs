//! Application modal error dialog with bounded Git details and explicit trust recovery.
use super::controls::{
    dialog_style::{self, DialogResponse},
    icons::Icon,
    tooltips::TooltipResponse,
};
use crate::app::SannyGitApp;
use eframe::egui::{Frame, Label, Margin, RichText, ScrollArea, Ui};

/// Show errors above every other dialog in the active viewport.
pub(super) fn show(ui: &mut Ui, app: &mut SannyGitApp) {
    app.collect_errors();
    let palette = app.palette();
    let Some(error) = app.workspace.error_dialogs.pending.front().cloned() else {
        return;
    };
    let (summary, details) = error
        .split_once("\n\nGit diagnostic:\n")
        .map_or((error.as_str(), None), |(summary, details)| {
            (summary, Some(details.trim_end()))
        });
    let dubious_directory = crate::git::diagnostics::dubious_ownership_directory(&error);
    let busy = app.busy();
    let mut dismiss = false;
    let mut trust = None;
    dialog_style::DialogScaffold::new("application.error", 460.0)
        .header(
            "Attention required",
            "The operation could not be completed.",
            Icon::Warning,
        )
        .show(ui.ctx(), palette, |ui| {
            dialog_style::section(ui, palette.panel, Margin::same(18), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ScrollArea::vertical()
                    .id_salt("application.error.message")
                    .max_height(if details.is_some() { 110.0 } else { 240.0 })
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.add(Label::new(summary).wrap().selectable(true));
                    });
                if let Some(details) = details {
                    ui.add_space(12.0);
                    ui.label(crate::i18n::tr_msg("Git details"));
                    ui.add_space(4.0);
                    Frame::new()
                        .fill(palette.header)
                        .stroke((1.0, palette.border))
                        .inner_margin(8)
                        .show(ui, |ui| {
                            ScrollArea::vertical()
                                .id_salt("application.error.details")
                                .min_scrolled_height(200.0)
                                .max_height(200.0)
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    let text = RichText::new(details).monospace();
                                    ui.add(Label::new(text).wrap().selectable(true));
                                });
                        });
                }
            });
            dialog_style::section(ui, palette.header, Margin::symmetric(18, 12), |ui| {
                dialog_style::button_row(ui, |ui| {
                    if let Some(directory) = dubious_directory.as_ref() {
                        if ui
                            .add_enabled(
                                !busy,
                                dialog_style::primary("Trust Repository", palette),
                            )
                            .help_text(crate::i18n::tr_msg(
                                "Add this directory to Git's global safe.directory list and open it.",
                            ))
                            .clicked()
                        {
                            trust = Some(directory.clone());
                        }
                        if ui.add(dialog_style::button("Cancel")).dialog_cancel() {
                            dismiss = true;
                        }
                    } else if ui.add(dialog_style::primary("OK", palette)).dialog_close() {
                        dismiss = true;
                    }
                });
            });
        });
    if let Some(directory) = trust {
        app.trust_repository(directory);
    } else if dismiss {
        app.dismiss_error();
    }
}
