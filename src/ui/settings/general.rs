use super::{form_label, group, heading, subtitle};
use crate::{app::SannyGitApp, i18n, theme::Palette, ui::controls::tooltips::TooltipResponse};
use eframe::egui::{self, RichText, Ui};

pub(super) fn general_page(ui: &mut Ui, app: &mut SannyGitApp, palette: Palette) {
    ui.spacing_mut().item_spacing.y = 3.0;
    heading(ui, &i18n::tr_msg("User Interface"));
    subtitle(
        ui,
        palette,
        "Configure language, working tree behavior, confirmations, and updates.",
    );
    ui.horizontal(|ui| {
        form_label(ui, "Language:");
        egui::ComboBox::from_id_salt("preferences.language")
            .selected_text(app.settings.settings_window.preferences.language.label())
            .width(150.0)
            .show_ui(ui, |ui| {
                for language in crate::preferences::Language::ALL {
                    ui.selectable_value(
                        &mut app.settings.settings_window.preferences.language,
                        language,
                        language.label(),
                    );
                }
            })
            .response
            .help_text(i18n::tr_msg(
                "Choose the language used throughout the application",
            ));
    });
    // Keep the remaining checkbox and radio sections compact; the language
    // field above uses the application's shared input height.
    ui.spacing_mut().interact_size.y = 18.0;
    ui.add_space(2.0);
    group(ui, palette, &i18n::tr_msg("Behavior"), |ui| {
        ui.checkbox(
            &mut app.settings.settings_window.preferences.show_welcome,
            i18n::tr_msg("Show welcome dialog if no repository is reopened"),
        );
        ui.checkbox(
            &mut app
                .settings
                .settings_window
                .preferences
                .staged_only_after_staging,
            i18n::tr_msg("Use Staged only when opening or staging files"),
        )
        .help_text(i18n::tr_msg("Use only staged changes for commits and message generation when opening a repository with staged files or after staging a file. Switch back to All changes when the index is empty."));
    });
    ui.add_space(2.0);
    group(
        ui,
        palette,
        &i18n::tr_msg("Double-clicking a local file"),
        |ui| {
            ui.radio_value(
                &mut app.settings.settings_window.preferences.file_double_click,
                crate::preferences::FileDoubleClick::ShowDiff,
                i18n::tr_msg("Show changes in the diff panel"),
            );
            ui.radio_value(
                &mut app.settings.settings_window.preferences.file_double_click,
                crate::preferences::FileDoubleClick::ToggleStage,
                i18n::tr_msg("Stage or unstage changes"),
            );
        },
    );
    ui.add_space(2.0);
    group(ui, palette, &i18n::tr_msg("Confirmations"), |ui| {
        ui.checkbox(
            &mut app
                .settings
                .settings_window
                .preferences
                .confirm_pick_or_revert,
            i18n::tr_msg("Confirm Cherry-Pick and Revert"),
        );
        let restore_enabled = app.settings.settings_window.skip_push_confirmation
            || app
                .settings
                .settings_window
                .preferences
                .skip_sync_confirmation;
        ui.add_enabled(
            restore_enabled,
            egui::Checkbox::new(
                &mut app.settings.settings_window.restore_all_confirmations,
                i18n::tr_msg("Restore all confirmation dialogs"),
            ),
        )
        .help_text(i18n::tr_msg(
            "Re-enable upstream push and sync confirmations",
        ))
        .disabled_help_text(i18n::tr_msg("All confirmation dialogs are already enabled"));
    });
    ui.add_space(4.0);
    group(ui, palette, &i18n::tr_key("updates.settings_group"), |ui| {
        ui.checkbox(
            &mut app
                .settings
                .settings_window
                .preferences
                .check_for_updates_automatically,
            i18n::tr_key("updates.settings_auto_check"),
        )
        .help_text(i18n::tr_key("updates.settings_auto_check_help"));
        ui.checkbox(
            &mut app
                .settings
                .settings_window
                .preferences
                .include_prerelease_updates,
            i18n::tr_key("updates.settings_include_prerelease"),
        );
        let skipped = app
            .settings
            .settings_window
            .preferences
            .skipped_update_version
            .clone();
        if !skipped.is_empty() {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(i18n::tr_args(
                        "updates.settings_skipped_info",
                        &[("version", &skipped)],
                    ))
                    .small()
                    .color(palette.muted),
                );
                if ui
                    .button(i18n::tr_key("updates.settings_reset_skipped"))
                    .clicked()
                {
                    app.settings
                        .settings_window
                        .preferences
                        .skipped_update_version
                        .clear();
                }
            });
        }
    });
}
