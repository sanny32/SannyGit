use crate::{
    app::{commit_actions::CommitAction, SannyGitApp},
    models::RefKind,
    ui::controls::popup_menu::Entry,
};
pub(super) fn commit_menu(app: &SannyGitApp, index: usize) -> Vec<Entry<CommitAction>> {
    let Some(commit) = app.workspace.history.commits.get(index) else {
        return Vec::new();
    };
    let hash = commit.hash.clone();
    let message = commit.message.clone();
    let commit_id = crate::branches::is_commit_id(&hash);
    let head = !hash.is_empty() && app.branches.head_commit == hash;
    let repository_open = app
        .repository_list
        .repositories
        .get(app.repository_list.selected_repository)
        .is_some();
    let refs_ready = app.allows(crate::app::Action::RefsReady);
    let views_ready = app.allows(crate::app::Action::ViewsReady);
    let operation_ready = app.merge_allowed() && commit_id && !head;
    let reset_ready = app.ref_reset_allowed() && commit_id;
    let tracked_branch = app
        .branches
        .entries
        .iter()
        .any(|entry| entry.kind == RefKind::Local && entry.current && entry.upstream.is_some());
    let push_ready = refs_ready && commit_id && tracked_branch;
    let needs_head = "An existing HEAD and fresh repository data are required";
    let other_commit = "Select a commit other than HEAD";
    let full_id = "Refresh history to load the full commit id";
    let operation_help = if operation_ready {
        ""
    } else if !commit_id {
        full_id
    } else if head {
        other_commit
    } else {
        needs_head
    };
    let reset_help = if reset_ready {
        ""
    } else if commit_id {
        needs_head
    } else {
        full_id
    };
    vec![
        Entry::item(
            "Log",
            !app.blocks_reads() && repository_open,
            CommitAction::Log(hash.clone()),
        )
        .help("Open a repository and wait for the current operation"),
        Entry::Separator,
        Entry::item("Merge…", operation_ready, CommitAction::Merge(hash.clone()))
            .help(operation_help),
        Entry::item(
            "Rebase…",
            operation_ready,
            CommitAction::Rebase(hash.clone()),
        )
        .help(operation_help),
        Entry::item(
            "Cherry-Pick",
            operation_ready,
            CommitAction::CherryPick(hash.clone()),
        )
        .help(operation_help),
        Entry::item(
            "Revert",
            operation_ready,
            CommitAction::Revert(hash.clone()),
        )
        .help(operation_help),
        Entry::item(
            "Check Out",
            refs_ready && commit_id,
            CommitAction::Checkout(hash.clone()),
        )
        .help(if refs_ready {
            "Check out this commit as detached HEAD"
        } else if !commit_id {
            full_id
        } else {
            "Refresh the repository and wait for the current operation"
        }),
        Entry::item(
            "New Branch…",
            refs_ready && commit_id,
            CommitAction::NewBranch(hash.clone()),
        )
        .help("Create a local branch starting at this commit"),
        Entry::Separator,
        Entry::item(
            "Compare with HEAD",
            views_ready && commit_id && hash != app.branches.head_commit,
            CommitAction::CompareWithHead,
        )
        .help("Show a diff against the current branch tip"),
        Entry::item(
            "Set as Comparison Commit",
            views_ready && commit_id,
            CommitAction::SetComparison(hash.clone()),
        )
        .help("Remember this commit for a two-commit comparison"),
        Entry::item(
            "Compare with Comparison Commit",
            views_ready
                && commit_id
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
        Entry::Separator,
        Entry::item("Reset…", reset_ready, CommitAction::Reset(hash.clone())).help(reset_help),
        Entry::item(
            "Reset Advanced…",
            reset_ready,
            CommitAction::ResetAdvanced(hash.clone()),
        )
        .help(reset_help),
        Entry::Separator,
        Entry::item("Push", push_ready, CommitAction::Push(hash.clone())).help(if push_ready {
            ""
        } else if !commit_id {
            full_id
        } else if !refs_ready {
            "Refresh the repository and wait for the current operation"
        } else {
            "The current branch must track a remote branch"
        }),
        Entry::Separator,
        Entry::item("Copy Message", true, CommitAction::CopyMessage(message)),
        Entry::item("Copy ID", true, CommitAction::CopyId(hash)),
    ]
}
