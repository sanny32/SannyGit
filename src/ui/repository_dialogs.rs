mod bookmarks;
mod search_settings;
mod settings_tabs;
mod submodule_forms;
mod submodules;

pub(super) use bookmarks::group_picker;

use self::{
    bookmarks::{
        add_worktree_dialog, delete_group_dialog, remove_repository_dialog, rename_group_dialog,
        rename_repository_dialog,
    },
    search_settings::{search_dialog, settings_dialog},
    submodules::submodules_dialog,
};
use super::controls::dialog_style::DialogResponse;
use crate::app::{RepositoryDialog as Dialog, RepositoryJob as Job, SannyGitApp};
use eframe::egui::{self, Button, ComboBox, ScrollArea, Ui};

pub fn show(ui: &mut Ui, app: &mut SannyGitApp) {
    if app.manager.dialog != Some(Dialog::Clone) {
        app.reset_clone_clipboard_prefill(ui.ctx());
    }
    if app.manager.dialog == Some(Dialog::AddWorktree) {
        add_worktree_dialog(ui.ctx(), app);
        return;
    }
    if app.manager.dialog == Some(Dialog::Submodules) {
        submodules_dialog(ui.ctx(), app);
        return;
    }
    if let Some(Dialog::Subtree(kind)) = app.manager.dialog {
        super::subtree_dialog::show(ui.ctx(), app, kind);
        return;
    }
    if let Some(Dialog::Lfs(kind)) = app.manager.dialog {
        super::lfs_dialogs::show(ui.ctx(), app, kind);
        return;
    }
    if let Some(Dialog::GitFlow(kind)) = app.manager.dialog {
        super::gitflow_dialog::show(ui.ctx(), app, kind);
        return;
    }
    if app.dialogs.network_dialog.is_some() {
        super::remote_dialog::show(ui.ctx(), app);
        return;
    }
    if app.manager.dialog == Some(Dialog::Clone) {
        if app.manager.clone_ssl_prompt.is_some() {
            super::clone_dialog::show_ssl_prompt(ui.ctx(), app);
        } else if !app.clone_retry_waiting_for_error() {
            super::clone_dialog::show(ui.ctx(), app);
        }
        return;
    }
    if app.manager.dialog == Some(Dialog::Settings) {
        settings_dialog(ui.ctx(), app);
        return;
    }
    if app.manager.dialog == Some(Dialog::RemoveRepository) {
        remove_repository_dialog(ui.ctx(), app);
        return;
    }
    if app.manager.dialog == Some(Dialog::RenameRepository) {
        rename_repository_dialog(ui.ctx(), app);
        return;
    }
    if app.manager.dialog == Some(Dialog::RenameGroup) {
        rename_group_dialog(ui.ctx(), app);
        return;
    }
    if app.manager.dialog == Some(Dialog::DeleteGroup) {
        delete_group_dialog(ui.ctx(), app);
        return;
    }
    if app.manager.dialog == Some(Dialog::Search) {
        search_dialog(ui.ctx(), app);
        return;
    }
    if app.manager.dialog == Some(Dialog::Obsolete) {
        obsolete_dialog(ui.ctx(), app);
        return;
    }
    let Some(dialog) = app.manager.dialog else {
        return;
    };
    let title = match dialog {
        Dialog::Group => "Add Group",
        Dialog::RenameGroup => "Rename Group",
        Dialog::DeleteGroup => "Delete Group",
        Dialog::RenameRepository => "Rename Repository",
        Dialog::Clone => "Clone Repository",
        Dialog::Search => "Search for Repositories",
        Dialog::Obsolete => "Obsolete Repositories",
        Dialog::Worktrees => "Worktrees",
        Dialog::AddWorktree => "Add Worktree",
        Dialog::Prune => "Prune Obsolete Worktrees",
        Dialog::Submodules => "Submodules",
        Dialog::Subtree(_) => "Subtree",
        Dialog::Lfs(_) => "Git LFS",
        Dialog::GitFlow(_) => "Git-Flow",
        Dialog::Settings => "Repository Settings",
        Dialog::CloseRepository => "Close Repository",
        Dialog::RemoveRepository => "Remove Repository",
    };
    let mut close = false;
    let mut job = None;
    let palette = app.palette();
    super::controls::dialog_style::modal(ui.ctx(), palette, "repository.management")
        .show(ui.ctx(), |ui| {
            ui.set_width(540.0);
            super::controls::dialog_style::setup(ui);
            ui.spacing_mut().item_spacing.y = 0.0;
            let description = match dialog {
                Dialog::Group => "Organize repositories into a named group.",
                Dialog::RenameGroup => "Change the group name. Repositories in the group stay where they are.",
                Dialog::DeleteGroup => "Remove the group. Its repositories stay in the list.",
                Dialog::RenameRepository => "Change the name shown in the repository list. The directory name stays the same.",
                Dialog::Search => "Find Git repositories in a local directory.",
                Dialog::Worktrees => "Manage working directories attached to this repository.",
                Dialog::Prune => "Review obsolete worktree metadata before pruning.",
                Dialog::CloseRepository => "Close the active repository.",
                _ => "Manage your local repositories.",
            };
            super::controls::dialog_style::header(ui, palette, title, description);
            super::controls::dialog_style::section(ui, palette.header, egui::Margin::same(18), |ui| {
            ScrollArea::vertical()
                .id_salt(("repository.management.content", title))
                .max_height((ui.ctx().content_rect().height() - 210.0).max(120.0))
                .show(ui, |ui| {
            let busy = app.busy();
            ui.add_enabled_ui(!busy, |ui| match dialog {
                Dialog::Group => {
                    ui.label(crate::i18n::tr_msg("Group name")); ui.add(crate::ui::controls::singleline(&mut app.manager.group_name).desired_width(f32::INFINITY));
                }
                Dialog::Clone | Dialog::Search | Dialog::Obsolete => {}
                Dialog::Worktrees => {
                    let active = app.repository_list.repositories.get(app.repository_list.selected_repository).map(|r| r.path.as_str());
                    ScrollArea::vertical().id_salt("repository.worktrees").max_height(180.0).show(ui, |ui| {
                        for tree in &app.manager.worktrees {
                            let label = format!("{}  {}{}{}{}", tree.path, tree.branch.as_deref().unwrap_or("detached"), if tree.main { " [main]" } else { "" }, if tree.locked { " [locked]" } else { "" }, if tree.prunable { " [missing]" } else { "" });
                            if ui.selectable_label(app.manager.selected_worktree.as_deref() == Some(&tree.path), label).clicked() { app.manager.selected_worktree = Some(tree.path.clone()); app.manager.confirm_remove = false; }
                        }
                    });
                    let removable = app.manager.worktrees.iter().find(|t| Some(&t.path) == app.manager.selected_worktree.as_ref()).is_some_and(|t| !t.main && !t.locked && !t.bare && Some(t.path.as_str()) != active && !t.prunable);
                    if ui.add_enabled(removable, Button::new(crate::i18n::tr_msg("Remove Selected…"))).clicked() { app.manager.confirm_remove = true; }
                    if app.manager.confirm_remove {
                        ui.separator();
                        ui.label(crate::i18n::tr_args(
                            "Remove worktree directory %{path}?",
                            &[("path", app.manager.selected_worktree.as_deref().unwrap_or(""))],
                        ));
                        ui.label(crate::i18n::tr_msg("Removal checks for local, untracked and ignored files. The branch is kept."));
                        ui.horizontal(|ui| {
                            if ui.button(crate::i18n::tr_msg("Cancel removal")).clicked() { app.manager.confirm_remove = false; }
                            if ui.add_enabled(removable, Button::new(crate::i18n::tr_msg("Remove Worktree"))).clicked() { if let Some(path) = app.manager.selected_worktree.clone() { job = Some(Job::RemoveWorktree(path)); } }
                        });
                    }
                    ui.separator(); ui.label(crate::i18n::tr_msg("Add worktree: destination (new directory)"));
                    ui.add(crate::ui::controls::singleline(&mut app.manager.destination).desired_width(f32::INFINITY));
                    ui.checkbox(
                        &mut app.manager.worktree_new_branch,
                        crate::i18n::tr_msg("Create a new branch from HEAD"),
                    );
                    if app.manager.worktree_new_branch {
                        ui.label(crate::i18n::tr_msg("New branch name")); ui.add(crate::ui::controls::singleline(&mut app.manager.worktree_branch).desired_width(f32::INFINITY));
                    } else {
                        ComboBox::from_id_salt("worktree.branch").selected_text(if app.manager.worktree_branch.is_empty() { crate::i18n::tr_msg("Select a local branch") } else { app.manager.worktree_branch.clone() }).show_ui(ui, |ui| {
                            for branch in app.branches.entries.iter().filter(|r| r.kind == crate::models::RefKind::Local) { ui.selectable_value(&mut app.manager.worktree_branch, branch.name.clone(), &branch.name); }
                        });
                    }
                    if ui.add_enabled(!app.manager.destination.is_empty() && !app.manager.worktree_branch.is_empty(), Button::new(crate::i18n::tr_msg("Add Worktree"))).clicked() { job = Some(Job::AddWorktree { destination: app.manager.destination.clone(), branch: app.manager.worktree_branch.clone(), new_branch: app.manager.worktree_new_branch }); }
                    if ui.button(crate::i18n::tr_msg("Reload Worktrees")).clicked() { job = Some(Job::ListWorktrees); }
                }
                Dialog::Prune => {
                    if let Some(preview) = &app.manager.prune_preview {
                        ui.label(crate::i18n::tr_msg("Only obsolete administrative metadata is removed; working directories are not deleted."));
                        ScrollArea::vertical().max_height(240.0).show(ui, |ui| { ui.add(egui::Label::new(preview).wrap().selectable(true)); });
                        if preview.is_empty() { ui.label(crate::i18n::tr_msg("No obsolete worktree metadata to prune.")); }
                        if ui.add_enabled(!preview.is_empty(), Button::new(crate::i18n::tr_msg("Prune Obsolete Metadata"))).clicked() { job = Some(Job::Prune); }
                    }
                }
                Dialog::Settings
                | Dialog::RemoveRepository
                | Dialog::AddWorktree
                | Dialog::Submodules
                | Dialog::Subtree(_)
                | Dialog::Lfs(_)
                | Dialog::GitFlow(_)
                | Dialog::RenameGroup
                | Dialog::DeleteGroup
                | Dialog::RenameRepository => {}
                Dialog::CloseRepository => {
                    ui.label(crate::i18n::tr_msg("Close this repository and discard its commit message drafts?"));
                    ui.horizontal(|ui| {
                        if ui.button(crate::i18n::tr_msg("Cancel")).clicked() { app.manager.dialog = None; }
                        if ui.button(crate::i18n::tr_msg("Close Repository")).clicked() { app.close_repository(true); }
                    });
                }
            });
            });
            });
            super::controls::dialog_style::footer(ui, palette, |ui| {
                if matches!(dialog, Dialog::Group)
                    && ui
                        .add_enabled(
                            !app.busy() && !app.manager.group_name.trim().is_empty(),
                            super::controls::dialog_style::primary("Add Group", palette),
                        )
                        .dialog_accept()
                {
                    app.add_group();
                }
                close = ui
                    .add(super::controls::dialog_style::button("Close"))
                    .dialog_cancel();
            });
        });
    if close {
        app.manager.dialog = None;
    }
    if let Some(job) = job {
        app.run_repository_job(job);
    }
}

fn obsolete_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    use super::controls::dialog_style;
    use eframe::egui::{Margin, RichText};
    let palette = app.palette();
    let mut remove = false;
    let mut close = false;
    dialog_style::modal(ctx, palette, "repositories.obsolete").show(ctx, |ui| {
        ui.set_width(500.0);
        dialog_style::setup(ui);
        dialog_style::header(
            ui,
            palette,
            "Obsolete Repositories",
            "Repositories whose folders or .git directories no longer exist on disk.",
        );
        dialog_style::section(ui, palette.panel, Margin::same(10), |ui| {
            if app.manager.obsolete_entries.is_empty() {
                ui.label(
                    RichText::new(crate::i18n::tr_msg("No obsolete repositories were found."))
                        .color(palette.muted),
                );
            } else {
                ScrollArea::vertical()
                    .id_salt("repositories.obsolete.scroll")
                    .max_height(240.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (name, path, selected) in &mut app.manager.obsolete_entries {
                            ui.horizontal(|ui| {
                                ui.checkbox(selected, name.as_str());
                                ui.label(RichText::new(path.as_str()).small().color(palette.muted));
                            });
                        }
                    });
            }
        });
        let selected_count = app
            .manager
            .obsolete_entries
            .iter()
            .filter(|(_, _, selected)| *selected)
            .count();
        dialog_style::footer(ui, palette, |ui| {
            if !app.manager.obsolete_entries.is_empty() {
                let label = crate::i18n::tr_args(
                    "Remove Selected (%{count})",
                    &[("count", &selected_count.to_string())],
                );
                if ui
                    .add_enabled(
                        selected_count > 0 && !app.busy(),
                        dialog_style::primary(&label, palette),
                    )
                    .clicked()
                {
                    remove = true;
                }
            }
            if ui
                .add(Button::new(crate::i18n::tr_msg("Close")))
                .dialog_cancel()
            {
                close = true;
            }
        });
    });
    if remove {
        app.remove_selected_obsolete_repositories();
    } else if close {
        app.manager.dialog = None;
        app.manager.obsolete_entries.clear();
    }
}

#[cfg(test)]
mod tests;
