use crate::app::SannyGitApp;
use eframe::egui::{self, Ui};

use super::{
    commit_panel, commit_revert, conflict, controls::icons::Icon, dialog_style, diff_actions,
    discard, ignore, index_editor, journal, repository_dialogs, settings, show_errors, stash,
    tool_output,
};

pub(super) fn show(ui: &mut Ui, parent: &mut SannyGitApp) {
    let Some(session) = parent.workspace.submodule_action.as_mut() else {
        return;
    };
    let app = &mut session.app;
    let ctx = ui.ctx().clone();
    if session.commit_open && app.dialogs.commit_confirmation.is_none() && !app.blocks_reads() {
        let path = app.repository_list.repositories[app.repository_list.selected_repository]
            .path
            .clone();
        let mut close = false;
        let response = dialog_style::DialogScaffold::new("submodule.commit", 540.0)
            .header("Commit", &path, Icon::Repository)
            .show(&ctx, app.palette(), |ui| {
                ui.allocate_ui(egui::vec2(ui.available_width(), 220.0), |ui| {
                    commit_panel::show_with_message_id(
                        ui,
                        app,
                        egui::Id::unique("submodule.commit.message"),
                    )
                });
                close = ui.button(crate::i18n::tr_msg("Close")).clicked();
            });
        if close || dialog_style::dismissed(&response) {
            session.commit_open = false;
        }
    }
    if app.history_window().commit_details_open {
        let mut open = true;
        egui::Window::new(crate::i18n::tr_msg("Repository history"))
            .id(egui::Id::unique("submodule.file_history"))
            .default_size([900.0, 540.0])
            .open(&mut open)
            .show(&ctx, |ui| {
                app.with_history_window(|app| journal::history_contents(ui, app));
            });
        if !open {
            app.close_history_window();
        }
    }
    ui.push_id("submodule.action", |ui| {
        settings::show(ui, app);
        index_editor::show_with_id(ui.ctx(), app, "sannygit.submodule_index_editor");
        repository_dialogs::show(ui, app);
        stash::show(ui.ctx(), app);
        discard::show(ui.ctx(), app);
        diff_actions::show(ui.ctx(), app);
        ignore::show(ui.ctx(), app);
        commit_revert::show(ui.ctx(), app);
        conflict::show(ui.ctx(), app);
        tool_output::show(ui.ctx(), app);
        show_errors(ui, app);
    });
}

#[cfg(test)]
mod tests;
