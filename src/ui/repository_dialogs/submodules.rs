use crate::{app::SannyGitApp, menu::MenuAction, ui::controls::dialog_style as style};
use eframe::egui;

pub(super) fn submodules_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    if app.manager.submodule_form.action.is_some() {
        super::submodule_forms::show(ctx, app);
        return;
    }
    let palette = app.palette();
    let busy = app.busy();
    let mut action = None;
    let mut close = false;
    let mut open = false;
    let response = style::modal(ctx, palette, "repository.submodules").show(ctx, |ui| {
        ui.set_width(580.0);
        style::setup(ui);
        style::header(ui, palette, "Submodules", "Select a submodule, then choose an operation.");
        style::section(ui, palette.header, egui::Margin::symmetric(14, 10), |ui| {
            egui::ScrollArea::vertical().id_salt("submodules.list").max_height(160.0).auto_shrink([false, false]).show(ui, |ui| {
                if !app.manager.submodules_loaded { ui.label(crate::i18n::tr_msg("Loading submodules…")); }
                else if app.manager.submodules.is_empty() { ui.label(crate::i18n::tr_msg("No submodules registered in this repository.")); }
                for entry in &app.manager.submodules {
                    if ui.selectable_label(app.manager.selected_submodule.as_deref() == Some(&entry.path), format!("{}  [{}] {} {}", entry.path, crate::i18n::tr_msg(entry.status.label()), entry.describe.as_deref().unwrap_or_default(), entry.short_commit())).clicked() {
                        app.manager.selected_submodule = Some(entry.path.clone());
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                open = ui.add_enabled(!busy && app.manager.selected_submodule.is_some(), style::button("Open")).clicked();
                for (label, command) in [("Initialize…", MenuAction::SubmoduleInitialize), ("Synchronize…", MenuAction::SubmoduleSynchronize), ("Reset…", MenuAction::SubmoduleReset), ("Add…", MenuAction::SubmoduleAdd), ("Deactivate…", MenuAction::SubmoduleDeactivate), ("Deinit…", MenuAction::SubmoduleDeinit), ("Unregister…", MenuAction::SubmoduleUnregister)] {
                    if ui.add_enabled(app.menu_action_enabled(command), style::button(label)).clicked() { action = Some(command); }
                }
            });
            ui.label(crate::i18n::tr_msg("Fetch and Pull do not recurse into submodules. Use Update to check out recorded commits; open a submodule to fetch or pull its branch."));
        });
        style::section(ui, palette.header, egui::Margin::symmetric(14, 10), |ui| {
            style::button_row(ui, |ui| { close = ui.add_enabled(!busy, style::button("Close")).clicked(); });
        });
    });
    if open {
        if let (Some(root), Some(path)) = (
            app.repository_list
                .repositories
                .get(app.repository_list.selected_repository),
            app.manager.selected_submodule.as_deref(),
        ) {
            let path = std::path::Path::new(&root.path)
                .join(path)
                .to_string_lossy()
                .into_owned();
            app.run_repository_job(crate::app::RepositoryJob::AddOrCreate(path));
        }
    } else if close || response.should_close() {
        app.manager.dialog = None;
    } else if let Some(action) = action {
        app.open_submodule_form(action);
    }
}
