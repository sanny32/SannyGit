use crate::{
    app::{RepositoryJob, SannyGitApp},
    theme::Palette,
    ui::controls::{
        dialog_style::{self, DialogResponse},
        icons::{self, Icon},
        singleline,
    },
};
use eframe::egui::{self, Margin, Ui};

pub(super) fn show(ui: &mut Ui, app: &mut SannyGitApp, palette: Palette) {
    if !app.repository_list.open_dialog || app.workspace.background_progress_only {
        return;
    }
    let ctx = ui.ctx().clone();
    let busy = app.busy();
    dialog_style::DialogScaffold::new("repository.add", 560.0)
        .header(
            "Add existing or create new repository",
            "Specify the local Git repository to open. To create a new repository, specify an empty directory.",
            Icon::Repository,
        )
        .show(&ctx, palette, |ui| {
            dialog_style::section(ui, palette.header, Margin::symmetric(18, 12), |ui| {
                ui.add_enabled_ui(!busy, |ui| {
                    egui::Grid::new("repository.add.fields")
                        .num_columns(2)
                        .spacing([8.0, 6.0])
                        .show(ui, |ui| {
                            let label = ui.add(
                                egui::Label::new(crate::i18n::tr_msg("Repository:")).extend(),
                            );
                            ui.horizontal(|ui| {
                                let folder_space =
                                    icons::BUTTON_SIZE + ui.spacing().item_spacing.x;
                                let width = (ui.available_width() - folder_space).max(100.0);
                                ui.add_sized(
                                    [width, crate::theme::CONTROL_HEIGHT],
                                    singleline(&mut app.repository_list.repository_path),
                                )
                                .labelled_by(label.id);
                                crate::ui::clone_dialog::choose_folder(
                                    ui,
                                    &mut app.repository_list.repository_path,
                                );
                            });
                            ui.end_row();
                            if !app.manager.preferences.groups.is_empty() {
                                let label = ui.add(
                                    egui::Label::new(crate::i18n::tr_msg("Group:")).extend(),
                                );
                                crate::ui::repository_dialogs::group_picker(
                                    ui,
                                    &app.manager.preferences.groups,
                                    &mut app.repository_list.add_group,
                                )
                                .labelled_by(label.id);
                                ui.end_row();
                            }
                        });
                });
            });
            dialog_style::section(ui, palette.header, Margin::symmetric(18, 8), |ui| {
                dialog_style::button_row(ui, |ui| {
                    if ui
                        .add_enabled(
                            !busy && !app.repository_list.repository_path.trim().is_empty(),
                            dialog_style::primary("OK", palette),
                        )
                        .dialog_accept()
                    {
                        app.run_repository_job(RepositoryJob::AddOrCreate {
                            path: app.repository_list.repository_path.clone(),
                            group: app.repository_list.add_group.clone(),
                        });
                    }
                    if ui
                        .add_enabled(!busy, dialog_style::button("Cancel"))
                        .dialog_cancel()
                    {
                        app.repository_list.open_dialog = false;
                    }
                });
            });
        });
}
