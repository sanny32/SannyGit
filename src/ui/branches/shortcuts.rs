use super::{branch_requests, dispatch_branch_request, menus::branch_menu, BranchRequest};
use crate::{app::SannyGitApp, models::RefKind, ui::controls::popup_menu};
use eframe::egui;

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
    let has_text_selection = crate::ui::diff_view::has_copy_selection(ctx)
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
