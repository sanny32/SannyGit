use crate::{
    app::{commit_actions::CommitAction, Action, SannyGitApp},
    models::RefKind,
    ui::controls::popup_menu::Entry,
};

pub(super) fn commit_menu(
    app: &SannyGitApp,
    index: usize,
    history_window: bool,
) -> Vec<Entry<CommitAction>> {
    let Some(commit) = app.workspace.history.commits.get(index) else {
        return Vec::new();
    };
    let hash = &commit.hash;
    let message = &commit.message;
    let commit_id = crate::branches::is_commit_id(hash);
    let head = hash.eq_ignore_ascii_case(&app.branches.head_commit);
    let refs_ready = app.allows(Action::RefsReady);
    let operation_ready = app.merge_allowed() && commit_id && !head;
    let merge_commit = commit.parents.len() > 1;
    let reset_ready = app.ref_reset_allowed() && commit_id;
    let create_ref_ready = refs_ready && commit_id && app.branches.branch_head_exists;
    let tracked_branch = app
        .branches
        .entries
        .iter()
        .any(|entry| entry.kind == RefKind::Local && entry.current && entry.upstream.is_some());
    let full_id = "Refresh history to load the full commit id";
    let refresh = "Refresh the repository and wait for the current operation";
    let needs_head = "An existing HEAD and fresh repository data are required";
    let operation_help = if !commit_id {
        full_id
    } else if head {
        "Select a commit other than HEAD"
    } else {
        needs_head
    };
    let target_help = if commit_id { needs_head } else { full_id };
    let bindings = &app.settings.preferences.shortcuts;
    let item = |label, enabled, action: CommitAction, help| {
        let shortcut = action.shortcut_id().and_then(|id| bindings.effective(id));
        Entry::item(label, enabled, action)
            .help(help)
            .maybe_shortcut(shortcut)
    };

    let mut entries = vec![
        item(
            "Log",
            app.allows(Action::Refresh) && !hash.is_empty(),
            CommitAction::Log(hash.clone()),
            "Open a repository and wait for the current operation",
        ),
        Entry::Separator,
        item(
            "Merge…",
            operation_ready,
            CommitAction::Merge(hash.clone()),
            operation_help,
        ),
        item(
            "Cherry-Pick…",
            operation_ready && !merge_commit,
            CommitAction::CherryPick(hash.clone()),
            if operation_ready && merge_commit {
                "Cherry-picking merge commits is not supported"
            } else {
                operation_help
            },
        ),
        item(
            "Revert…",
            operation_ready,
            CommitAction::Revert(hash.clone()),
            operation_help,
        ),
        item(
            "Rebase…",
            operation_ready,
            CommitAction::Rebase(hash.clone()),
            operation_help,
        ),
        Entry::Separator,
    ];
    let rewrite_ready = app.can_rewrite_commit(hash);
    let rebase_rewrite_ready = rewrite_ready && !merge_commit;
    let rewrite_help = "Select a commit on the current branch and wait for the current operation";
    let rebase_rewrite_help = if rewrite_ready && merge_commit {
        "Rewriting merge commits is not supported"
    } else {
        rewrite_help
    };
    entries.extend([
        item(
            "Modify…",
            rebase_rewrite_ready,
            CommitAction::Modify(hash.clone()),
            rebase_rewrite_help,
        ),
        item(
            "Split…",
            rebase_rewrite_ready,
            CommitAction::Split(hash.clone()),
            rebase_rewrite_help,
        ),
        item(
            "Squash…",
            app.can_squash_from(hash) && !merge_commit,
            CommitAction::Squash(hash.clone()),
            if rewrite_ready && merge_commit {
                "Rewriting merge commits is not supported"
            } else {
                "Select a commit on the current branch to squash with its descendants"
            },
        ),
        item(
            "Edit Message…",
            app.can_edit_commit_message(hash),
            CommitAction::EditMessage(hash.clone()),
            rewrite_help,
        ),
        item(
            "AI Explain Commit…",
            app.ai_explain_commit_blocker(hash).is_none(),
            CommitAction::ExplainCommit(hash.clone()),
            app.ai_explain_commit_blocker(hash)
                .unwrap_or("Explain this commit using AI"),
        ),
        item(
            "Edit Author…",
            app.can_edit_commit_author(hash),
            CommitAction::EditAuthor(hash.clone()),
            rewrite_help,
        ),
        item(
            "Git Note…",
            app.can_edit_commit_note(hash),
            CommitAction::EditNote(hash.clone()),
            "Attach, edit, or remove a Git note on this commit",
        ),
        item(
            "Rebase Interactive From…",
            rebase_rewrite_ready,
            CommitAction::RebaseInteractiveFrom(hash.clone()),
            rebase_rewrite_help,
        ),
    ]);
    entries.extend([
        Entry::Separator,
        item(
            "Add Branch…",
            create_ref_ready,
            CommitAction::AddBranch(hash.clone()),
            target_help,
        ),
        item(
            "Add Tag…",
            create_ref_ready,
            CommitAction::AddTag(hash.clone()),
            target_help,
        ),
        Entry::Separator,
        item(
            "Reset…",
            reset_ready,
            CommitAction::Reset(hash.clone()),
            target_help,
        ),
        item(
            "Reset Advanced…",
            reset_ready,
            CommitAction::ResetAdvanced(hash.clone()),
            target_help,
        ),
        Entry::Separator,
        item(
            "Push Up To…",
            refs_ready && commit_id && tracked_branch,
            CommitAction::PushUpTo(hash.clone()),
            if !commit_id {
                full_id
            } else if !refs_ready {
                refresh
            } else {
                "The current branch must track a remote branch"
            },
        ),
        Entry::Separator,
        item(
            "Use Message for Commit",
            app.can_use_commit_message(message),
            CommitAction::UseMessage(message.clone()),
            "Select a commit with a message and wait for the current operation",
        ),
        Entry::item(
            "Copy Message",
            true,
            CommitAction::CopyMessage(message.clone()),
        )
        .maybe_shortcut(bindings.effective("edit.copy_message")),
        Entry::item(
            "Copy ID",
            !hash.is_empty(),
            CommitAction::CopyId(hash.clone()),
        )
        .maybe_shortcut(bindings.effective("edit.copy_id")),
    ]);

    if history_window {
        let views_ready = app.allows(Action::ViewsReady) && commit_id;
        entries.extend([
            Entry::Separator,
            Entry::item(
                "Check Out",
                refs_ready && commit_id,
                CommitAction::Checkout(hash.clone()),
            )
            .help(if !commit_id { full_id } else { refresh }),
            Entry::item(
                "Compare with HEAD",
                views_ready && !head && app.branches.branch_head_exists,
                CommitAction::CompareWithHead,
            )
            .help("Show a diff against the current branch tip"),
            Entry::item(
                "Set as Comparison Commit",
                views_ready,
                CommitAction::SetComparison(hash.clone()),
            )
            .help("Remember this commit for a two-commit comparison"),
            Entry::item(
                "Compare with Comparison Commit",
                views_ready
                    && app
                        .workspace
                        .history
                        .comparison_commit
                        .as_deref()
                        .is_some_and(|base| base != hash),
                CommitAction::CompareWithComparison,
            )
            .help("Compare the selected commit with the remembered comparison commit"),
            Entry::item(
                "Clear Comparison",
                app.workspace.history.comparison_commit.is_some()
                    || app.workspace.history.comparing_with.is_some(),
                CommitAction::ClearComparison,
            ),
        ]);
    }

    entries
}

pub(super) fn focus_id(history_window: bool) -> eframe::egui::Id {
    eframe::egui::Id::unique(("journal.focus", history_window))
}

fn focused_row(
    ctx: &eframe::egui::Context,
    app: &SannyGitApp,
    history_window: bool,
) -> Option<usize> {
    if !ctx.input(|input| input.focused)
        || app.modal_dialog_open()
        || eframe::egui::Popup::is_any_open(ctx)
        || ctx.memory(|memory| {
            memory.focused() != Some(focus_id(history_window)) || memory.top_modal_layer().is_some()
        })
    {
        return None;
    }
    let view = &app.workspace.history;
    let selected = view.selected_commit.as_deref()?;
    view.commits
        .iter()
        .position(|commit| commit.hash == selected)
}

pub(crate) fn handle_journal_shortcut(ctx: &eframe::egui::Context, app: &mut SannyGitApp) {
    handle_shortcut(ctx, app, false);
}

pub(super) fn handle_shortcut(
    ctx: &eframe::egui::Context,
    app: &mut SannyGitApp,
    history_window: bool,
) {
    let Some(row) = focused_row(ctx, app, history_window) else {
        return;
    };
    if !ctx.input(|input| {
        input
            .events
            .iter()
            .any(|event| matches!(event, eframe::egui::Event::Key { pressed: true, .. }))
    }) {
        return;
    }
    for entry in commit_menu(app, row, history_window) {
        let Entry::Item {
            enabled,
            action,
            shortcut: Some(shortcut),
            ..
        } = entry
        else {
            continue;
        };
        let mut pressed = false;
        ctx.input_mut(|input| {
            input.events.retain(|event| {
                if let eframe::egui::Event::Key {
                    key,
                    modifiers,
                    pressed: true,
                    repeat,
                    ..
                } = event
                {
                    if *key == shortcut.logical_key && modifiers.matches_exact(shortcut.modifiers) {
                        pressed |= !repeat;
                        return false;
                    }
                }
                true
            })
        });
        if pressed {
            if enabled
                && app
                    .apply_commit_action(ctx, action, history_window)
                    .is_some()
            {
                super::focus_history(ctx);
            }
            break;
        }
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn handle_native_journal_action(
    ctx: &eframe::egui::Context,
    app: &mut SannyGitApp,
    menu_action: crate::menu::MenuAction,
) -> bool {
    let Some(row) = focused_row(ctx, app, false) else {
        return false;
    };
    let Some(command) = crate::shortcuts::catalog()
        .iter()
        .find(|command| command.menu_action == Some(menu_action))
    else {
        return false;
    };
    for entry in commit_menu(app, row, false) {
        if let Entry::Item {
            enabled, action, ..
        } = entry
        {
            if action.shortcut_id() == Some(command.id) {
                if enabled && app.apply_commit_action(ctx, action, false).is_some() {
                    super::focus_history(ctx);
                }
                return true;
            }
        }
    }
    false
}
