use super::{BranchShortcut, ShortcutCommand, PRIMARY_MODIFIERS, REMOTE_MODIFIERS};
use crate::menu::MenuAction;
use eframe::egui::{Key, KeyboardShortcut, Modifiers};

pub fn catalog() -> &'static [ShortcutCommand] {
    use BranchShortcut as B;
    use Key::*;
    use MenuAction::*;

    const CTRL: Modifiers = Modifiers::CTRL;
    const ALT: Modifiers = Modifiers::ALT;
    const NONE: Modifiers = Modifiers::NONE;
    const CTRL_SHIFT: Modifiers = Modifiers::CTRL.plus(Modifiers::SHIFT);
    const ALT_SHIFT: Modifiers = REMOTE_MODIFIERS.plus(Modifiers::SHIFT);
    const PRIMARY_SHIFT: Modifiers = PRIMARY_MODIFIERS.plus(Modifiers::SHIFT);
    #[cfg(target_os = "macos")]
    const EDIT_PRIMARY: Modifiers = Modifiers::COMMAND;
    #[cfg(not(target_os = "macos"))]
    const EDIT_PRIMARY: Modifiers = Modifiers::CTRL;
    const EDIT_PRIMARY_SHIFT: Modifiers = EDIT_PRIMARY.plus(Modifiers::SHIFT);
    const EDIT_PRIMARY_ALT: Modifiers = EDIT_PRIMARY.plus(Modifiers::ALT);
    #[cfg(target_os = "macos")]
    const SELECT_COMMITTABLE_MODS: Modifiers = Modifiers::ALT.plus(Modifiers::COMMAND);
    #[cfg(not(target_os = "macos"))]
    const SELECT_COMMITTABLE_MODS: Modifiers = CTRL_SHIFT;
    #[cfg(target_os = "macos")]
    const COPY_PATH_MODS: Modifiers = Modifiers::CTRL.plus(Modifiers::COMMAND);
    #[cfg(not(target_os = "macos"))]
    const COPY_PATH_MODS: Modifiers = Modifiers::ALT;
    #[cfg(target_os = "macos")]
    const COPY_PATH_KEY: Key = Key::C;
    #[cfg(not(target_os = "macos"))]
    const COPY_PATH_KEY: Key = Key::Insert;
    #[cfg(target_os = "macos")]
    const COPY_RELATIVE_PATH_MODS: Modifiers = Modifiers::SHIFT.plus(Modifiers::COMMAND);
    #[cfg(not(target_os = "macos"))]
    const COPY_RELATIVE_PATH_MODS: Modifiers = Modifiers::ALT.plus(Modifiers::SHIFT);
    #[cfg(target_os = "macos")]
    const COPY_RELATIVE_PATH_KEY: Key = Key::C;
    #[cfg(not(target_os = "macos"))]
    const COPY_RELATIVE_PATH_KEY: Key = Key::Insert;

    #[cfg(target_os = "macos")]
    const FULL_SCREEN_MODS: Modifiers = Modifiers::CTRL.plus(Modifiers::COMMAND);
    #[cfg(not(target_os = "macos"))]
    const FULL_SCREEN_MODS: Modifiers = Modifiers::NONE;
    #[cfg(target_os = "macos")]
    const FULL_SCREEN_KEY: Key = Key::F;
    #[cfg(not(target_os = "macos"))]
    const FULL_SCREEN_KEY: Key = Key::F11;

    const REPO: &str = "shortcut_category.repository";
    const EDIT: &str = "shortcut_category.edit";
    const TOOLS: &str = "shortcut_category.tools";
    const HELP: &str = "shortcut_category.help";
    const VIEW: &str = "shortcut_category.view";
    const WINDOW: &str = "shortcut_category.window";
    const REMOTE: &str = "shortcut_category.remote";
    const LOCAL: &str = "shortcut_category.local";
    const BRANCH: &str = "shortcut_category.branch";
    const REVIEW: &str = "shortcut_category.review";
    const QUERY: &str = "shortcut_category.query";

    const fn menu(
        id: &'static str,
        category_key: &'static str,
        action: MenuAction,
    ) -> ShortcutCommand {
        ShortcutCommand {
            id,
            category_key,
            menu_action: Some(action),
            branch: None,
            default: None,
        }
    }

    const fn menu_key(
        id: &'static str,
        category_key: &'static str,
        action: MenuAction,
        modifiers: Modifiers,
        key: Key,
    ) -> ShortcutCommand {
        ShortcutCommand {
            id,
            category_key,
            menu_action: Some(action),
            branch: None,
            default: Some(KeyboardShortcut::new(modifiers, key)),
        }
    }

    const fn branch(id: &'static str, action: BranchShortcut) -> ShortcutCommand {
        ShortcutCommand {
            id,
            category_key: BRANCH,
            menu_action: None,
            branch: Some(action),
            default: None,
        }
    }

    const fn branch_key(
        id: &'static str,
        action: BranchShortcut,
        modifiers: Modifiers,
        key: Key,
    ) -> ShortcutCommand {
        ShortcutCommand {
            id,
            category_key: BRANCH,
            menu_action: None,
            branch: Some(action),
            default: Some(KeyboardShortcut::new(modifiers, key)),
        }
    }

    const fn menu_branch(
        id: &'static str,
        menu_action: MenuAction,
        branch: BranchShortcut,
    ) -> ShortcutCommand {
        ShortcutCommand {
            id,
            category_key: BRANCH,
            menu_action: Some(menu_action),
            branch: Some(branch),
            default: None,
        }
    }

    const fn menu_branch_key(
        id: &'static str,
        menu_action: MenuAction,
        branch: BranchShortcut,
        modifiers: Modifiers,
        key: Key,
    ) -> ShortcutCommand {
        ShortcutCommand {
            id,
            category_key: BRANCH,
            menu_action: Some(menu_action),
            branch: Some(branch),
            default: Some(KeyboardShortcut::new(modifiers, key)),
        }
    }

    static CATALOG: &[ShortcutCommand] = &[
        #[cfg(target_os = "macos")]
        menu_key(
            "review.create",
            REVIEW,
            ReviewCreatePullRequest,
            CTRL.plus(ALT),
            U,
        ),
        #[cfg(not(target_os = "macos"))]
        menu("review.create", REVIEW, ReviewCreatePullRequest),
        menu_key("review.sync", REVIEW, ReviewSync, Modifiers::SHIFT, F5),
        menu("review.pull_requests", REVIEW, ReviewPullRequests),
        menu("review.configure", REVIEW, ReviewConfigure),
        menu_key("repository.new_window", REPO, NewWindow, CTRL_SHIFT, N),
        menu_key("repository.add_or_create", REPO, Open, CTRL, O),
        menu_key("repository.clone", REPO, Clone, CTRL_SHIFT, O),
        menu("repository.add_group", REPO, AddGroup),
        menu("repository.search", REPO, SearchRepositories),
        menu(
            "repository.select_obsolete",
            REPO,
            SelectObsoleteRepositories,
        ),
        menu_key(
            "repository.close_repository",
            REPO,
            CloseRepository,
            CTRL,
            W,
        ),
        menu("repository.add_worktree", REPO, AddWorktree),
        menu("repository.remove_worktree", REPO, RemoveWorktree),
        menu("repository.prune_worktrees", REPO, PruneWorktrees),
        menu("repository.submodules", REPO, Submodules),
        menu("menu.submodule_initialize", REMOTE, SubmoduleInitialize),
        menu("menu.submodule_synchronize", REMOTE, SubmoduleSynchronize),
        menu("menu.submodule_reset", REMOTE, SubmoduleReset),
        menu("menu.submodule_add", REMOTE, SubmoduleAdd),
        menu("menu.submodule_deactivate", REMOTE, SubmoduleDeactivate),
        menu("menu.submodule_deinit", REMOTE, SubmoduleDeinit),
        menu("menu.submodule_unregister", REMOTE, SubmoduleUnregister),
        menu("menu.subtree_add", REMOTE, SubtreeAdd),
        menu("menu.subtree_merge", REMOTE, SubtreeMerge),
        menu("menu.subtree_push", REMOTE, SubtreePush),
        menu("menu.subtree_reset", REMOTE, SubtreeReset),
        menu("menu.subtree_split", REMOTE, SubtreeSplit),
        menu("repository.edit_config", REPO, EditRepositoryConfig),
        menu("repository.edit_user_config", REPO, EditUserConfig),
        menu_key("repository.settings", REPO, RepositorySettings, ALT, Enter),
        menu_key("repository.close", REPO, Close, CTRL, F4),
        menu_key("repository.exit", REPO, Exit, ALT, X),
        menu_key("edit.filter_files", EDIT, FilterFiles, EDIT_PRIMARY, F),
        menu_key(
            "edit.select_committable_files",
            EDIT,
            SelectCommittableFiles,
            SELECT_COMMITTABLE_MODS,
            A,
        ),
        menu("edit.select_directory", EDIT, SelectDirectory),
        menu("edit.select_repository_root", EDIT, SelectRepositoryRoot),
        menu("edit.copy_name", EDIT, CopyName),
        menu_key(
            "edit.copy_path",
            EDIT,
            CopyPath,
            COPY_PATH_MODS,
            COPY_PATH_KEY,
        ),
        menu_key(
            "edit.copy_relative_path",
            EDIT,
            CopyRelativePath,
            COPY_RELATIVE_PATH_MODS,
            COPY_RELATIVE_PATH_KEY,
        ),
        menu("edit.copy_message", EDIT, CopyMessage),
        menu("edit.copy_id", EDIT, CopyId),
        menu("edit.clear_output", EDIT, ClearOutput),
        menu_key("edit.preferences", EDIT, Preferences, EDIT_PRIMARY, Comma),
        menu("tools.open_file", TOOLS, ToolsOpenFile),
        menu("tools.open_in_file_manager", TOOLS, OpenInFileManager),
        menu("tools.open_in_terminal", TOOLS, OpenInTerminal),
        menu("tools.open_in_vscode", TOOLS, OpenInVsCode),
        menu("tools.reveal", TOOLS, RevealInFileManager),
        menu("tools.edit", TOOLS, ToolsEdit),
        menu("tools.open_in_git_shell", TOOLS, OpenInGitShell),
        menu("tools.set_executable_flag", TOOLS, SetExecutableFlag),
        menu("tools.unset_executable_flag", TOOLS, UnsetExecutableFlag),
        menu("tools.format_patch", TOOLS, FormatPatch),
        menu("tools.apply_patch", TOOLS, ApplyPatch),
        menu("tools.verify_database", TOOLS, VerifyDatabase),
        menu("tools.git_version", TOOLS, GitVersion),
        menu("tools.git_lfs_version", TOOLS, GitLfsVersion),
        menu("tools.git_config", TOOLS, GitConfig),
        menu("help.check_for_updates", HELP, CheckForUpdates),
        menu("help.about", HELP, About),
        menu_key(
            "view.previous_change",
            VIEW,
            PreviousChange,
            Modifiers::SHIFT,
            F6,
        ),
        menu_key("view.next_change", VIEW, NextChange, NONE, F6),
        menu_key("view.refresh", VIEW, Refresh, NONE, F5),
        menu("view.show_toolbar", VIEW, ShowToolbar),
        menu("view.show_output", VIEW, ShowOutputPanel),
        menu_key(
            "view.files_from_subdirectories",
            VIEW,
            ShowSubdirectoryFiles,
            EDIT_PRIMARY,
            Num0,
        ),
        menu_key(
            "view.show_unversioned",
            VIEW,
            ShowUnversionedFiles,
            EDIT_PRIMARY,
            Num2,
        ),
        menu("view.show_unchanged", VIEW, ShowUnchangedFiles),
        menu("view.show_assume_unchanged", VIEW, ShowAssumeUnchangedFiles),
        menu("view.show_skip_worktree", VIEW, ShowSkipWorktreeFiles),
        menu_key(
            "view.show_ignored",
            VIEW,
            ShowIgnoredFiles,
            EDIT_PRIMARY,
            Num3,
        ),
        menu_key(
            "view.show_only_staged",
            VIEW,
            ShowOnlyStagedFiles,
            EDIT_PRIMARY,
            Num6,
        ),
        menu_key(
            "view.show_rename_source",
            VIEW,
            ShowRenameSource,
            EDIT_PRIMARY,
            Num7,
        ),
        menu("view.show_submodule_files", VIEW, ShowSubmoduleFiles),
        menu("view.separate_wt_index", VIEW, SeparateWorkingTreeAndIndex),
        menu("window.standard_window", WINDOW, StandardWindow),
        menu("window.maximize", WINDOW, MaximizeWindow),
        menu("window.minimize", WINDOW, MinimizeWindow),
        menu_key(
            "window.full_screen",
            WINDOW,
            FullScreen,
            FULL_SCREEN_MODS,
            FULL_SCREEN_KEY,
        ),
        menu_key("remote.pull", REMOTE, Pull, REMOTE_MODIFIERS, PageDown),
        menu_key("remote.fetch", REMOTE, Fetch, ALT_SHIFT, PageDown),
        menu("remote.fetch_all", REMOTE, FetchAll),
        menu("remote.fetch_more", REMOTE, FetchMore),
        menu_key("remote.synchronize", REMOTE, Synchronize, EDIT_PRIMARY, Y),
        menu_key("remote.push", REMOTE, Push, REMOTE_MODIFIERS, PageUp),
        menu_key("remote.push_to", REMOTE, PushTo, ALT_SHIFT, PageUp),
        menu("remote.push_up_to", REMOTE, PushUpTo),
        menu("remote.add", REMOTE, AddRemote),
        menu("remote.rename", REMOTE, RenameRemote),
        menu("remote.delete", REMOTE, DeleteRemote),
        menu("remote.set_depth", REMOTE, SetDepth),
        menu("remote.properties", REMOTE, ManageRemotes),
        menu_key("local.stage", LOCAL, Stage, EDIT_PRIMARY, T),
        menu_key("local.unstage", LOCAL, Unstage, EDIT_PRIMARY_SHIFT, T),
        menu_key("local.ignore", LOCAL, Ignore, EDIT_PRIMARY, I),
        menu("local.edit_ignore_file", LOCAL, EditIgnoreFile),
        menu_key("local.move_or_rename", LOCAL, MoveOrRename, NONE, F2),
        menu("local.fix_line_endings", LOCAL, FixLineEndings),
        menu("local.fix_case_change", LOCAL, FixCaseChange),
        menu("local.index_editor", LOCAL, IndexEditor),
        menu("local.set_assume_unchanged", LOCAL, SetAssumeUnchanged),
        menu("local.clear_assume_unchanged", LOCAL, ClearAssumeUnchanged),
        menu("local.set_skip_worktree", LOCAL, SetSkipWorktree),
        menu("local.clear_skip_worktree", LOCAL, ClearSkipWorktree),
        menu_key(
            "local.resolve_conflict",
            LOCAL,
            ResolveConflict,
            EDIT_PRIMARY_SHIFT,
            V,
        ),
        menu("local.resolve_ours", LOCAL, ResolveOurs),
        menu("local.resolve_theirs", LOCAL, ResolveTheirs),
        menu("local.resolve_recreate", LOCAL, ResolveRecreate),
        menu_key("local.commit", LOCAL, Commit, EDIT_PRIMARY, K),
        ShortcutCommand {
            id: "local.use_commit_message",
            category_key: LOCAL,
            menu_action: None,
            branch: None,
            default: Some(KeyboardShortcut::new(EDIT_PRIMARY_SHIFT, K)),
        },
        menu_key("local.reset", LOCAL, Reset, EDIT_PRIMARY, R),
        menu_key(
            "local.reset_advanced",
            LOCAL,
            ResetAdvanced,
            EDIT_PRIMARY_SHIFT,
            R,
        ),
        menu("local.undo_last_commit", LOCAL, UndoLastCommit),
        menu("local.lfs_install", LOCAL, LfsInstall),
        menu("local.lfs_track", LOCAL, LfsTrack),
        menu("local.lfs_lock", LOCAL, LfsLock),
        menu("local.lfs_unlock", LOCAL, LfsUnlock),
        menu("local.lfs_prune", LOCAL, LfsPrune),
        menu("local.clean_working_tree", LOCAL, CleanWorkingTree),
        menu("local.run_gc", LOCAL, RunGarbageCollector),
        menu_key("local.discard", LOCAL, Discard, EDIT_PRIMARY, Z),
        menu_key("local.remove", LOCAL, Remove, EDIT_PRIMARY, Minus),
        menu_key("local.delete", LOCAL, DeleteFile, NONE, Delete),
        menu_key("local.stash_all", LOCAL, StashAll, EDIT_PRIMARY, S),
        menu("local.stash_selection", LOCAL, StashSelection),
        menu_key(
            "local.apply_stash",
            LOCAL,
            ApplyStash,
            EDIT_PRIMARY_SHIFT,
            S,
        ),
        menu_key("local.rename_stash", LOCAL, RenameStash, NONE, F2),
        menu("local.drop_stash", LOCAL, DropStash),
        menu("branch.modify_commit", BRANCH, ModifyCommit),
        menu("branch.split_commit", BRANCH, SplitCommit),
        menu("branch.squash_commits", BRANCH, SquashCommits),
        menu("branch.edit_commit_message", BRANCH, EditCommitMessage),
        menu("branch.edit_commit_author", BRANCH, EditCommitAuthor),
        menu(
            "branch.rebase_interactive_from",
            BRANCH,
            RebaseInteractiveFrom,
        ),
        menu("branch.git_flow", BRANCH, GitFlow),
        menu("branch.git_flow_start_feature", BRANCH, GitFlowStartFeature),
        menu(
            "branch.git_flow_integrate_develop",
            BRANCH,
            GitFlowIntegrateDevelop,
        ),
        menu(
            "branch.git_flow_finish_feature",
            BRANCH,
            GitFlowFinishFeature,
        ),
        menu("branch.git_flow_start_hotfix", BRANCH, GitFlowStartHotfix),
        menu("branch.git_flow_finish_hotfix", BRANCH, GitFlowFinishHotfix),
        menu("branch.git_flow_start_release", BRANCH, GitFlowStartRelease),
        menu(
            "branch.git_flow_finish_release",
            BRANCH,
            GitFlowFinishRelease,
        ),
        menu("branch.git_flow_start_support", BRANCH, GitFlowStartSupport),
        menu("branch.git_flow_configure", BRANCH, GitFlowConfigure),
        menu_branch_key(
            "branch.check_out",
            SwitchBranch,
            B::CheckOut,
            EDIT_PRIMARY,
            G,
        ),
        menu_branch_key("branch.merge", Merge, B::Merge, EDIT_PRIMARY, M),
        menu_key(
            "branch.cherry_pick",
            BRANCH,
            CherryPick,
            EDIT_PRIMARY_SHIFT,
            M,
        ),
        menu_key("branch.revert", BRANCH, Revert, EDIT_PRIMARY_ALT, M),
        menu_branch_key(
            "branch.rebase_head_to",
            Rebase,
            B::RebaseHeadTo,
            EDIT_PRIMARY,
            D,
        ),
        menu_branch("branch.fast_forward", FastForwardMerge, B::FastForward),
        menu("menu.rebase_to_head", BRANCH, RebaseToHead),
        menu("menu.bisect_start", BRANCH, BisectStart),
        menu("menu.bisect_good", BRANCH, BisectGood),
        menu("menu.bisect_bad", BRANCH, BisectBad),
        menu("menu.bisect_reset", BRANCH, BisectReset),
        menu("branch.continue_sequence", BRANCH, ContinueSequence),
        menu("branch.abort_sequence", BRANCH, AbortSequence),
        menu_key("branch.create", BRANCH, CreateBranch, NONE, F7),
        menu_key("branch.add_tag", BRANCH, AddTag, Modifiers::SHIFT, F7),
        menu_branch_key("branch.rename", RenameBranch, B::Rename, NONE, F2),
        menu("branch.delete", BRANCH, DeleteBranch),
        menu_branch("branch.set_tracking", SetTrackedBranch, B::SetTracking),
        menu_branch("branch.stop_tracking", StopTracking, B::StopTracking),
        menu("query.open", QUERY, QueryOpen),
        menu_key("query.show_changes", QUERY, ShowChanges, NONE, F4),
        menu("query.conflict_solver", QUERY, QueryConflictSolver),
        ShortcutCommand {
            id: "query.log",
            category_key: QUERY,
            menu_action: Some(ReloadHistory),
            branch: Some(B::Log),
            default: Some(KeyboardShortcut::new(EDIT_PRIMARY, L)),
        },
        menu("query.blame", QUERY, Blame),
        menu("query.investigate", QUERY, Investigate),
        branch_key("branch.push", B::Push, REMOTE_MODIFIERS, PageUp),
        branch_key("branch.push_to", B::PushTo, ALT_SHIFT, PageUp),
        branch_key("branch.reset", B::Reset, PRIMARY_MODIFIERS, R),
        branch_key("branch.reset_advanced", B::ResetAdvanced, PRIMARY_SHIFT, R),
        branch_key("branch.copy", B::Copy, PRIMARY_MODIFIERS, C),
        branch("branch.copy_message", B::CopyMessage),
        branch("branch.copy_id", B::CopyId),
    ];
    CATALOG
}
