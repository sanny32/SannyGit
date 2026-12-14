mod checkout_dialogs;
mod dialogs;
mod menus;
mod row;
mod stashes;
mod tree;

use self::{
    checkout_dialogs::{remote_dialog, worktree_checkout_dialog},
    dialogs::{create_dialog, rename_dialog, tag_dialog},
    menus::branch_menu,
    stashes::StashRequest,
    tree::{branch_group, local_folder_groups, LocalTree},
};
#[cfg(test)]
use self::{
    row::branch_tooltip,
    tree::{group_title, is_group_folder},
};
#[cfg(test)]
use super::controls::section_header;
use super::controls::{
    icons::{self, Icon},
    popup_menu,
};
#[cfg(test)]
use crate::models::BranchRef;
use crate::{
    app::{ref_management::BranchAction, SannyGitApp},
    models::RefKind,
};
use eframe::egui::{self, Align, Layout, RichText, ScrollArea, Ui, Vec2};
#[derive(Clone, Debug, PartialEq, Eq)]
enum BranchRequest {
    Switch(String),
    Rename(String),
    Delete(String),
    DeleteTag(String),
    PushTag(String),
    PushTagTo(String),
    MergeTag(String),
    LogRef(String),
    ResetRef(String),
    ResetRefAdvanced(String),
    CopyRefName(String),
    CopyCommitMessage(String),
    CopyCommitId(String),
    CopyTagMessage(String),
    FormatTagPatch(String),
    MergeBranch(String),
    RebaseBranch(String),
    FastForward(String),
    PushLocal(String, bool),
    SetTracking(String),
    StopTracking(String),
    PushRemoteBranch(String),
    DeleteRemoteBranch(String),
    Unavailable,
}

#[derive(Default)]
struct BranchRequests {
    action: Option<BranchRequest>,
    rename_allowed: bool,
    tag_add_allowed: bool,
    tag_actions_allowed: bool,
    tag_merge_allowed: bool,
    tag_log_allowed: bool,
    tag_patch_allowed: bool,
    ref_reset_allowed: bool,
    has_remote_refs: bool,
}

pub fn show(ui: &mut Ui, app: &mut SannyGitApp) {
    if !app.workspace.background_progress_only {
        create_dialog(ui, app);
        rename_dialog(ui, app);
        tag_dialog(ui, app);
        remote_dialog(ui, app);
        worktree_checkout_dialog(ui, app);
    }
    let has_repository = app
        .repository_list
        .repositories
        .get(app.repository_list.selected_repository)
        .is_some();
    let palette = app.palette();
    let header = ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), super::WORKSPACE_HEADER_HEIGHT),
        Layout::left_to_right(Align::Center),
        |ui| {
            let title = ui
                .heading(RichText::new(crate::i18n::tr_msg("Branches")).color(palette.text))
                .rect;
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_enabled_ui(has_repository && !app.busy(), |ui| {
                    if icons::button(ui, Icon::Plus, "Create local branch from HEAD").clicked() {
                        app.branches.branch_dialog_open = true;
                    }
                });
                ui.add_enabled_ui(has_repository && !app.blocks_reads(), |ui| {
                    if icons::button(ui, Icon::Fetch, "Reload branches and tags").clicked() {
                        app.reload_refs();
                    }
                });
            });
            title
        },
    );
    super::header_separator(
        ui,
        header.response.rect.expand2(Vec2::new(8.0, 0.0)),
        palette,
    );
    super::panel_focus_underline(ui, header.response.rect, header.inner, palette);
    let mut requested = branch_requests(app);
    let mut add_tag_requested = false;
    let mut stash_request = None;
    let stash_allowed = app.stash_allowed();
    let repository = app
        .repository_list
        .repositories
        .get(app.repository_list.selected_repository)
        .map(|repository| &repository.path);
    let height = ui.available_height();
    ScrollArea::vertical()
        .id_salt("branches")
        .max_height(height)
        .min_scrolled_height(0.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let Some(repository) = repository else {
                return;
            };
            // Keep existing rows on later refreshes.
            if !app.branches.current
                && app.branches.entries.is_empty()
                && app.branches.stashes.is_empty()
            {
                return;
            }
            ui.spacing_mut().item_spacing.y = 0.0;
            // The open state is stored on the header id. This scope makes that
            // id include the repository path, so each repository keeps its own
            // expanded and collapsed groups across switches and restarts.
            let local_tree = LocalTree::build(
                app.branches
                    .entries
                    .iter()
                    .filter(|entry| entry.kind == RefKind::Local),
            );
            let previous_branch = app.branches.selected_branch.clone();
            let previous_group = app.branches.selected_ref_group;
            ui.push_id(repository, |ui| {
                local_folder_groups(
                    ui,
                    &local_tree,
                    palette,
                    &mut app.branches.selected_branch,
                    &mut app.branches.selected_ref_group,
                    &mut requested,
                    &app.settings.preferences.shortcuts,
                );
                for kind in [RefKind::Local, RefKind::Remote, RefKind::Tag] {
                    add_tag_requested |= branch_group(
                        ui,
                        &app.branches.entries,
                        (kind == RefKind::Local).then_some(&local_tree),
                        &mut app.branches.selected_branch,
                        &mut app.branches.selected_ref_group,
                        kind,
                        palette,
                        &mut requested,
                        &app.settings.preferences.shortcuts,
                    );
                }
                if app.branches.selected_branch != previous_branch
                    || app.branches.selected_ref_group != previous_group
                {
                    app.branches.selected_stash = None;
                    app.branches.selected_stashes_group = false;
                }
                stash_request = stashes::group(
                    ui,
                    &app.branches.stashes,
                    &mut app.branches.selected_stash,
                    &mut app.branches.selected_branch,
                    &mut app.branches.selected_ref_group,
                    &mut app.branches.selected_stashes_group,
                    palette,
                    &app.settings.preferences,
                    stash_allowed,
                );
            });
        });
    if let Some(request) = requested.action {
        dispatch_branch_request(ui.ctx(), app, request);
    }
    if let Some(request) = stash_request {
        dispatch_stash_request(ui.ctx(), app, request);
    }
    if add_tag_requested {
        app.open_tag_dialog(None);
    }
}

fn branch_requests(app: &SannyGitApp) -> BranchRequests {
    let refs_current = app.allows(crate::app::Action::RefsCurrent);
    let has_repository = app
        .repository_list
        .repositories
        .get(app.repository_list.selected_repository)
        .is_some();
    let tag_actions_allowed = refs_current && has_repository;
    BranchRequests {
        rename_allowed: refs_current,
        tag_add_allowed: has_repository && !app.busy(),
        tag_actions_allowed,
        tag_merge_allowed: app.merge_allowed(),
        tag_log_allowed: has_repository && !app.blocks_reads(),
        tag_patch_allowed: tag_actions_allowed && !app.tag_patch_pending(),
        ref_reset_allowed: app.ref_reset_allowed(),
        has_remote_refs: app
            .branches
            .entries
            .iter()
            .any(|entry| entry.kind == RefKind::Remote),
        ..Default::default()
    }
}

fn dispatch_branch_request(ctx: &egui::Context, app: &mut SannyGitApp, request: BranchRequest) {
    app.branches.selected_ref_group = None;
    app.branches.clear_stash_selection();
    match request {
        BranchRequest::Switch(target) => {
            app.branches.selected_branch = target;
            if let Some(reason) = app.switch_branch_blocker() {
                app.workspace.error = Some(reason.into());
            } else {
                app.switch_branch();
            }
        }
        BranchRequest::Delete(target) => {
            app.branches.selected_branch = target;
            app.open_delete_branch();
        }
        BranchRequest::DeleteTag(target) => {
            app.branches.selected_branch = target;
            app.open_delete_tag();
        }
        BranchRequest::PushTag(target) => {
            app.branches.selected_branch = target;
            app.push_selected_tag();
        }
        BranchRequest::PushTagTo(target) => {
            app.branches.selected_branch = target;
            app.open_push_tag();
        }
        BranchRequest::MergeTag(target) => {
            app.branches.selected_branch = target.clone();
            app.open_merge_tag(target);
        }
        BranchRequest::LogRef(target) => {
            app.branches.selected_branch = target.clone();
            app.open_ref_log(target);
            super::journal::focus_history(ctx);
        }
        BranchRequest::ResetRef(target) => {
            app.branches.selected_branch = target.clone();
            app.open_ref_reset(target);
        }
        BranchRequest::ResetRefAdvanced(target) => {
            app.branches.selected_branch = target.clone();
            app.open_advanced_ref_reset(target);
        }
        BranchRequest::MergeBranch(target) => {
            app.branches.selected_branch = target;
            app.open_merge();
        }
        BranchRequest::RebaseBranch(target) => {
            app.branches.selected_branch = target;
            app.open_rebase();
        }
        BranchRequest::FastForward(target) => app.open_fast_forward(target),
        BranchRequest::PushLocal(target, choose_destination) => app.open_branch_action(
            target,
            BranchAction::PushLocal {
                remote: String::new(),
                custom: false,
                destination: String::new(),
                choose_destination,
                force_with_lease: false,
            },
        ),
        BranchRequest::SetTracking(target) => app.open_branch_action(
            target,
            BranchAction::SetTracking {
                upstream: String::new(),
            },
        ),
        BranchRequest::StopTracking(target) => {
            app.open_branch_action(target, BranchAction::StopTracking)
        }
        BranchRequest::PushRemoteBranch(target) => app.open_branch_action(
            target,
            BranchAction::Push {
                custom: false,
                destination: String::new(),
                force_with_lease: false,
            },
        ),
        BranchRequest::DeleteRemoteBranch(target) => {
            app.open_branch_action(target, BranchAction::Delete { also_remote: false })
        }
        BranchRequest::Rename(target) => {
            app.branches.selected_branch = target;
            app.open_rename_branch();
        }
        BranchRequest::CopyRefName(name) => ctx.copy_text(name),
        BranchRequest::CopyCommitMessage(hash) => app.copy_commit_message(ctx, hash),
        BranchRequest::CopyCommitId(hash) => ctx.copy_text(hash),
        BranchRequest::CopyTagMessage(oid) => app.copy_tag_message(ctx, oid),
        BranchRequest::FormatTagPatch(oid) => {
            // The click frame still paints the menu. Wait until a later frame has
            // presented it closed, then open the modal directory dialog.
            app.branches.pending_tag_patch = Some(crate::app::ref_management::PendingTagPatch {
                oid,
                menu_painted_closed: false,
            });
            ctx.request_repaint();
        }
        BranchRequest::Unavailable => {}
    }
}

fn dispatch_stash_request(ctx: &egui::Context, app: &mut SannyGitApp, request: StashRequest) {
    match request {
        StashRequest::OpenEntry {
            index,
            focus_rename,
        } => {
            app.branches.selected_stash = Some(index);
            app.branches.selected_stashes_group = false;
            app.branches.selected_ref_group = None;
            app.branches.selected_branch.clear();
            app.open_stash_entry(index, focus_rename);
        }
        StashRequest::OpenSave => app.open_save_stash(),
        StashRequest::OpenManage => app.open_stashes(),
        StashRequest::CopyMessage(message) => ctx.copy_text(message),
        StashRequest::CopyId(oid) => ctx.copy_text(oid),
    }
}

pub(super) fn pick_pending_tag_patch(ctx: &egui::Context, app: &mut SannyGitApp) {
    let Some(pending) = &mut app.branches.pending_tag_patch else {
        return;
    };
    if !pending.menu_painted_closed {
        pending.menu_painted_closed = true;
        ctx.request_repaint();
        return;
    }
    let Some(pending) = app.branches.pending_tag_patch.take() else {
        return;
    };
    egui::Popup::close_all(ctx);
    let mut picker = rfd::FileDialog::new()
        .set_title(crate::i18n::tr_msg("Select Directory"))
        .set_can_create_directories(true);
    // Own the picker by the window that opened it. rfd then keeps it modal
    // on Windows, macOS, and Linux (X11 and Wayland).
    if let Some(parent) = eframe::viewport_winit_window(ctx, ctx.viewport_id())
        .or_else(|| eframe::viewport_winit_window(ctx, egui::ViewportId::ROOT))
    {
        picker = picker.set_parent(&*parent);
    }
    if let Some(directory) = picker.pick_folder() {
        app.format_tag_patch(ctx, pending.oid, directory);
    }
}

#[cfg(any(not(target_os = "macos"), test))]
pub(crate) fn branch_shortcut_handles(
    app: &SannyGitApp,
    key: egui::Key,
    modifiers: egui::Modifiers,
) -> bool {
    if app.branches.selected_ref_group.is_some()
        || app.branches.selected_stashes_group
        || app.branches.selected_stash.is_some()
    {
        return false;
    }
    let Some(branch) = app.branches.entries.iter().find(|branch| {
        branch.kind != RefKind::Tag && branch.full_name == app.branches.selected_branch
    }) else {
        return false;
    };
    branch_menu(
        branch,
        &branch_requests(app),
        &app.settings.preferences.shortcuts,
    )
    .iter()
    .any(|entry| match entry {
        popup_menu::Entry::Item {
            enabled: true,
            shortcut: Some(shortcut),
            ..
        } => shortcut.logical_key == key && modifiers.matches_exact(shortcut.modifiers),
        _ => false,
    })
}

pub(crate) fn handle_branch_shortcuts(ctx: &egui::Context, app: &mut SannyGitApp) {
    if app.branches.selected_ref_group.is_some()
        || app.branches.selected_stashes_group
        || app.branches.selected_stash.is_some()
        || app.modal_dialog_open()
        || app.history_window().commit_details_open
        || ctx.text_edit_focused()
        || ctx.memory(|memory| memory.top_modal_layer().is_some())
        || egui::Popup::is_any_open(ctx)
    {
        return;
    }
    let Some(branch) = app.branches.entries.iter().find(|branch| {
        branch.kind != RefKind::Tag && branch.full_name == app.branches.selected_branch
    }) else {
        return;
    };
    let has_text_selection = super::diff_view::has_copy_selection(ctx)
        || ctx
            .plugin::<egui::text_selection::LabelSelectionState>()
            .lock()
            .has_selection();
    let request = ctx.input_mut(|input| {
        if !input.events.iter().any(|event| {
            matches!(
                event,
                egui::Event::Key { pressed: true, .. } | egui::Event::Copy
            )
        }) {
            return None;
        }
        let mut request = None;
        let entries = branch_menu(
            branch,
            &branch_requests(app),
            &app.settings.preferences.shortcuts,
        );
        input.events.retain(|event| {
            let Some((action, enabled)) = entries.iter().find_map(|entry| {
                let popup_menu::Entry::Item {
                    action,
                    enabled,
                    shortcut: Some(shortcut),
                    ..
                } = entry
                else {
                    return None;
                };
                let matches = match event {
                    egui::Event::Key {
                        key,
                        modifiers,
                        pressed: true,
                        ..
                    } => {
                        shortcut.logical_key == *key && modifiers.matches_exact(shortcut.modifiers)
                    }
                    egui::Event::Copy => {
                        !has_text_selection
                            && matches!(action, BranchRequest::CopyRefName(_))
                            && crate::shortcuts::chords_equivalent(
                                *shortcut,
                                egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::C),
                            )
                    }
                    _ => false,
                };
                matches.then_some((action, *enabled))
            }) else {
                return true;
            };
            if enabled
                && request.is_none()
                && !matches!(event, egui::Event::Key { repeat: true, .. })
            {
                request = Some(action.clone());
            }
            false
        });
        request
    });
    if let Some(request) = request {
        dispatch_branch_request(ctx, app, request);
    }
}

#[cfg(test)]
mod tests;
