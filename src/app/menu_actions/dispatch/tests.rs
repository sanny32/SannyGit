use crate::{
    app::SannyGitApp,
    menu::MenuAction,
    models::{BranchRef, ChangeFile, ChangeKind, Commit, RefKind, Repository},
    theme::ThemeChoice,
};
use eframe::egui::Context;
use std::collections::BTreeSet;

#[test]
fn handle_menu_action_dispatches_window_edit_view_branch_and_dialog_commands() {
    let ctx = Context::default();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = vec![Repository {
        name: "demo".into(),
        path: ".".into(),
    }];
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.branches.current = true;
    app.branches.branch_head_exists = true;
    let oid = "a".repeat(40);
    app.branches.head_commit = oid.clone();
    app.branches.current_branch = "main".into();
    app.branches.entries = vec![BranchRef {
        name: "main".into(),
        full_name: "refs/heads/main".into(),
        hash: oid.clone(),
        upstream: None,
        upstream_remote: None,
        upstream_delta: None,
        upstream_gone: false,
        worktree_path: None,
        tag_subject: None,
        created_unix: 0,
        current: true,
        kind: RefKind::Local,
    }];
    app.branches.selected_branch = "refs/heads/main".into();
    app.workspace.history.commits = vec![Commit::new(
        "Initial",
        "Alice",
        "a@b.c",
        "2026-12-16",
        oid.clone(),
        vec![],
        0,
    )];
    app.workspace.history.selected_commit = Some(oid);
    app.workspace.changes = vec![ChangeFile {
        path: "src/lib.rs".into(),
        original_path: None,
        kind: ChangeKind::Modified,
        conflict_status: None,
        staged: false,
        unstaged: true,
        diff: String::new(),
    }];
    app.workspace.selection.paths = BTreeSet::from(["src/lib.rs".into()]);
    app.workspace.selection.active = 0;

    // Safe non-mutating UI/dialog/view/clipboard/window actions.
    let actions = [
        MenuAction::MaximizeWindow,
        MenuAction::MinimizeWindow,
        MenuAction::FullScreen,
        MenuAction::AddGroup,
        MenuAction::SearchRepositories,
        MenuAction::Open,
        MenuAction::FilterFiles,
        MenuAction::SelectCommittableFiles,
        MenuAction::SelectDirectory,
        MenuAction::SelectRepositoryRoot,
        MenuAction::CopyName,
        MenuAction::CopyPath,
        MenuAction::CopyRelativePath,
        MenuAction::ShowToolbar,
        MenuAction::ShowToolbar,
        MenuAction::ShowUnchangedFiles,
        MenuAction::ShowUnversionedFiles,
        MenuAction::ShowIgnoredFiles,
        MenuAction::ShowSubdirectoryFiles,
        MenuAction::NextChange,
        MenuAction::PreviousChange,
        MenuAction::ShowChanges,
        MenuAction::ReloadHistory,
        MenuAction::RepositorySettings,
        MenuAction::Submodules,
        MenuAction::PruneWorktrees,
        MenuAction::RemoveWorktree,
        MenuAction::AddWorktree,
        MenuAction::Clone,
        MenuAction::ManageRemotes,
        MenuAction::Reset,
        MenuAction::Merge,
        MenuAction::Rebase,
        MenuAction::Preferences,
        MenuAction::About,
        MenuAction::BisectStart,
        MenuAction::CleanWorkingTree,
        MenuAction::CreateBranch,
        MenuAction::AddTag,
        MenuAction::StashAll,
        MenuAction::ApplyStash,
        MenuAction::StandardWindow,
        MenuAction::ReviewPullRequests,
        MenuAction::ReviewConfigure,
        MenuAction::Blame,
        MenuAction::Investigate,
        MenuAction::SubtreeAdd,
        MenuAction::SubtreeMerge,
        MenuAction::SubtreePush,
        MenuAction::SubtreeReset,
        MenuAction::SubtreeSplit,
        MenuAction::GitFlow,
        MenuAction::GitFlowConfigure,
        MenuAction::GitFlowStartFeature,
        MenuAction::GitFlowIntegrateDevelop,
        MenuAction::GitFlowFinishFeature,
        MenuAction::GitFlowStartHotfix,
        MenuAction::GitFlowFinishHotfix,
        MenuAction::GitFlowStartRelease,
        MenuAction::GitFlowFinishRelease,
        MenuAction::GitFlowStartSupport,
        MenuAction::SubmoduleInitialize,
        MenuAction::SubmoduleSynchronize,
        MenuAction::SubmoduleAdd,
        MenuAction::SubmoduleReset,
        MenuAction::SubmoduleDeactivate,
        MenuAction::SubmoduleDeinit,
        MenuAction::SubmoduleUnregister,
        MenuAction::LfsInstall,
        MenuAction::LfsTrack,
        MenuAction::LfsLock,
        MenuAction::LfsUnlock,
        MenuAction::LfsPrune,
        MenuAction::Fetch,
        MenuAction::Pull,
        MenuAction::Push,
        MenuAction::FetchMore,
        MenuAction::SetDepth,
        MenuAction::GitVersion,
        MenuAction::GitLfsVersion,
        MenuAction::GitConfig,
        MenuAction::VerifyDatabase,
        MenuAction::EditCommitMessage,
        MenuAction::EditCommitAuthor,
        MenuAction::ModifyCommit,
        MenuAction::SplitCommit,
        MenuAction::SquashCommits,
        MenuAction::RebaseInteractiveFrom,
        MenuAction::CopyMessage,
        MenuAction::CopyId,
        MenuAction::ReviewCreatePullRequest,
        MenuAction::ReviewSync,
        MenuAction::Refresh,
        MenuAction::SeparateWorkingTreeAndIndex,
        MenuAction::ShowSubmoduleFiles,
        MenuAction::ShowOnlyStagedFiles,
        MenuAction::ShowOnlyStagedFiles,
        MenuAction::ShowRenameSource,
        MenuAction::Ignore,
        MenuAction::MoveOrRename,
        MenuAction::FixLineEndings,
        MenuAction::FixCaseChange,
        MenuAction::IndexEditor,
        MenuAction::ResetAdvanced,
        MenuAction::UndoLastCommit,
        MenuAction::AddRemote,
        MenuAction::RenameRemote,
        MenuAction::DeleteRemote,
        MenuAction::RunGarbageCollector,
        MenuAction::Discard,
        MenuAction::Remove,
        MenuAction::DeleteFile,
        MenuAction::StashSelection,
        MenuAction::RenameStash,
        MenuAction::DropStash,
        MenuAction::CherryPick,
        MenuAction::Revert,
        MenuAction::RebaseToHead,
        MenuAction::BisectGood,
        MenuAction::BisectBad,
        MenuAction::BisectReset,
        MenuAction::FastForwardMerge,
        MenuAction::ContinueSequence,
        MenuAction::AbortSequence,
        MenuAction::SwitchBranch,
        MenuAction::RenameBranch,
        MenuAction::SetTrackedBranch,
        MenuAction::StopTracking,
        MenuAction::FetchAll,
        MenuAction::Synchronize,
        MenuAction::PushTo,
        MenuAction::PushUpTo,
        MenuAction::FormatPatch,
        MenuAction::ApplyPatch,
        MenuAction::CheckForUpdates,
        MenuAction::Close,
        MenuAction::Exit,
    ];

    for action in actions {
        app.tasks.worker = None;
        app.manager.dialog = None;
        app.handle_menu_action(action, &ctx);
    }

    assert!(app.dialogs.about_dialog);
    assert!(app.workspace.file_filter_open);
    app.tasks.worker = None;
    app.handle_menu_action(MenuAction::CloseRepository, &ctx);
}
