//! Confirmation for discarding diff lines, and the rename-file dialog.
use super::controls::dialog_style::{self, DialogResponse};
use super::controls::tooltips::TooltipResponse;
use crate::app::SannyGitApp;
use eframe::egui::{self, RichText};

mod case_change;
mod line_endings;

pub fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    if !app
        .dialogs
        .index_editor
        .as_ref()
        .is_some_and(|editor| editor.reviewing_discard)
    {
        show_discard(ctx, app);
    }
    show_rename(ctx, app);
    line_endings::show(ctx, app);
    case_change::show(ctx, app);
}

pub(super) fn show_discard(ctx: &egui::Context, app: &mut SannyGitApp) {
    let Some(request) = app.dialogs.diff_discard.clone() else {
        return;
    };
    let palette = app.palette();
    let busy = app.busy();
    let mut confirm = false;
    let mut cancel = false;
    dialog_style::DialogScaffold::new("diff.line_discard", 480.0)
        .header(
            if request.fragment.is_some() { "Discard fragment" } else { "Discard lines" },
            if request.fragment.is_some() {
                "The selected text changes will be discarded from the working tree."
            } else {
                "The selected lines are removed from the working tree. Other changes in the file stay."
            },
            super::controls::icons::Icon::Repository,
        )
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 10), |ui| {
                let summary = request.summary.clone();
                dialog_style::text_line(ui, RichText::new(&summary), 44.0).help_text(&summary);
            });
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 12), |ui| {
                dialog_style::button_row(ui, |ui| {
                    confirm = ui
                        .add_enabled(!busy, dialog_style::primary("Discard", palette))
                        .dialog_accept();
                    cancel = ui
                        .add_enabled(!busy, dialog_style::button("Cancel"))
                        .dialog_cancel();
                });
            });
        });
    if cancel {
        app.dialogs.diff_discard = None;
    } else if confirm {
        app.confirm_diff_discard();
    }
}

fn show_rename(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let busy = app.busy();
    let Some(dialog) = app.dialogs.rename_dialog.as_mut() else {
        return;
    };
    let mut confirm = false;
    let mut cancel = false;
    dialog_style::DialogScaffold::new("diff.rename", 480.0)
        .header(
            "Rename file",
            "Move the file inside this repository. The destination directory must already exist.",
            super::controls::icons::Icon::Repository,
        )
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 10), |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                let from = crate::i18n::tr_args("From: %{path}", &[("path", &dialog.from)]);
                dialog_style::text_line(ui, RichText::new(&from).monospace(), 26.0)
                    .help_text(&from);
                ui.label(crate::i18n::tr_msg("To"));
                ui.add_enabled(
                    !busy,
                    crate::ui::controls::singleline(&mut dialog.to).desired_width(f32::INFINITY),
                );
            });
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 12), |ui| {
                dialog_style::button_row(ui, |ui| {
                    let ready =
                        !busy && crate::app::diff_actions::destination_error(&dialog.to).is_none();
                    confirm = ui
                        .add_enabled(ready, dialog_style::primary("Rename", palette))
                        .disabled_help_text(crate::i18n::tr_msg(
                            "Enter a different relative path inside the repository.",
                        ))
                        .dialog_accept();
                    cancel = ui
                        .add_enabled(!busy, dialog_style::button("Cancel"))
                        .dialog_cancel();
                });
            });
        });
    match dialog_style::DialogOutcome::from_actions(cancel, confirm.then_some(()), false) {
        dialog_style::DialogOutcome::Closed => app.dialogs.rename_dialog = None,
        dialog_style::DialogOutcome::Submitted(()) => app.confirm_rename_path(),
        dialog_style::DialogOutcome::Open | dialog_style::DialogOutcome::Reload => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rename_draft_stays_in_place_until_escape_closes_it() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
        app.dialogs.rename_dialog = Some(crate::app::diff_actions::RenamePathDialog {
            root: "unused-test-root".into(),
            from: "before".into(),
            to: "after".into(),
            error: None,
        });
        for frame in 0..4 {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1100.0, 700.0),
                    )),
                    events: if frame == 3 {
                        vec![egui::Event::Key {
                            key: egui::Key::Escape,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: egui::Modifiers::NONE,
                        }]
                    } else {
                        vec![]
                    },
                    ..Default::default()
                },
                |ui| show_rename(ui.ctx(), &mut app),
            );
            output.textures_delta.clear();
            if frame < 3 {
                assert_eq!(
                    app.dialogs
                        .rename_dialog
                        .as_ref()
                        .map(|draft| draft.to.as_str()),
                    Some("after")
                );
            }
        }
        assert!(app.dialogs.rename_dialog.is_none());
        assert!(!app.busy());
    }
}
