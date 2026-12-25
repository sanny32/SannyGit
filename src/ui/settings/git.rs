use super::{group, heading, subtitle};
use crate::{
    app::SannyGitApp,
    preferences::Preferences,
    theme::Palette,
    ui::controls::{
        icons::{self, Icon},
        singleline,
    },
};
use eframe::egui::{self, RichText, Ui};

pub(super) fn git_page(ui: &mut Ui, app: &mut SannyGitApp, palette: Palette) {
    heading(ui, &crate::i18n::tr_msg("Git executable"));
    subtitle(
        ui,
        palette,
        "Select the Git executable used to run repository commands.",
    );
    group(ui, palette, &crate::i18n::tr_msg("Command"), |ui| {
        ui.label(crate::i18n::tr_msg("Path to Git executable:"));
        ui.horizontal(|ui| {
            let value = &mut app.settings.settings_window.preferences.git_executable;
            ui.add_sized(
                [ui.available_width() - 34.0, ui.spacing().interact_size.y],
                singleline(value),
            );
            if icons::button(ui, Icon::Folder, "Choose Git executable").clicked() {
                let mut picker =
                    rfd::FileDialog::new().set_title(crate::i18n::tr_msg("Choose Git executable"));
                if let Some(parent) = std::path::Path::new(value).parent().filter(|p| p.is_dir()) {
                    picker = picker.set_directory(parent);
                }
                if let Some(path) = picker.pick_file() {
                    *value = path.to_string_lossy().into_owned();
                }
            }
        });
    });
    ui.add_space(6.0);
    group(ui, palette, &crate::i18n::tr_msg("Timeouts"), |ui| {
        egui::Grid::new("preferences.git.timeouts").show(ui, |ui| {
            let label = ui.add(
                egui::Label::new(crate::i18n::tr_msg("Command timeout (seconds):"))
                    .wrap_mode(egui::TextWrapMode::Extend),
            );
            ui.add(
                egui::DragValue::new(
                    &mut app.settings.settings_window.preferences.git_timeout_seconds,
                )
                .range(Preferences::GIT_TIMEOUT_RANGE),
            )
            .labelled_by(label.id);
            ui.end_row();
        });
        ui.add_space(4.0);
        ui.label(
            RichText::new(crate::i18n::tr_msg(
                "Applies to local and status Git commands. Cancellable network transfers wait until they finish or are cancelled.",
            ))
            .small()
            .color(palette.muted),
        );
    });
}
