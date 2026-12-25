use super::{Menu, MenuAction, MenuItem};

#[cfg(target_os = "macos")]
pub const OPEN_IN_FILE_MANAGER_LABEL_KEY: &str = "tools.open_in_macos";
#[cfg(target_os = "windows")]
pub const OPEN_IN_FILE_MANAGER_LABEL_KEY: &str = "tools.open_in_windows";
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub const OPEN_IN_FILE_MANAGER_LABEL_KEY: &str = "tools.open_in_linux";

#[cfg(target_os = "macos")]
pub const REVEAL_LABEL_KEY: &str = "tools.reveal_macos";
#[cfg(target_os = "windows")]
pub const REVEAL_LABEL_KEY: &str = "tools.reveal_windows";
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub const REVEAL_LABEL_KEY: &str = "tools.reveal_linux";

const fn action(label_key: &'static str, action: MenuAction) -> MenuItem {
    MenuItem {
        label_key,
        action: Some(action),
        children: &[],
        separator: false,
        external: false,
    }
}

const fn external(label_key: &'static str, command: MenuAction) -> MenuItem {
    MenuItem {
        external: true,
        ..action(label_key, command)
    }
}

const fn separator() -> MenuItem {
    MenuItem {
        label_key: "",
        action: None,
        children: &[],
        separator: true,
        external: false,
    }
}

const fn submenu(label_key: &'static str, children: &'static [MenuItem]) -> MenuItem {
    MenuItem {
        label_key,
        action: None,
        children,
        separator: false,
        external: false,
    }
}

pub const MENUS: &[Menu] = &[
    Menu {
        title_key: "menu_title.repository",
        items: &[
            action("repository.new_window", MenuAction::NewWindow),
            action("repository.add_or_create", MenuAction::Open),
            action("repository.add_group", MenuAction::AddGroup),
            action("repository.clone", MenuAction::Clone),
            action("repository.search", MenuAction::SearchRepositories),
            action(
                "repository.select_obsolete",
                MenuAction::SelectObsoleteRepositories,
            ),
            action("repository.close_repository", MenuAction::CloseRepository),
            separator(),
            action("repository.add_worktree", MenuAction::AddWorktree),
            action("repository.remove_worktree", MenuAction::RemoveWorktree),
            action("repository.prune_worktrees", MenuAction::PruneWorktrees),
            separator(),
            action("repository.settings", MenuAction::RepositorySettings),
            submenu(
                "menu.edit_git_config",
                &[
                    action("menu.repository_config", MenuAction::EditRepositoryConfig),
                    action("menu.user_config", MenuAction::EditUserConfig),
                ],
            ),
            separator(),
            action("repository.close", MenuAction::Close),
            action("repository.exit", MenuAction::Exit),
        ],
    },
    Menu {
        title_key: "menu_title.edit",
        items: &[
            action("edit.filter_files", MenuAction::FilterFiles),
            separator(),
            action(
                "edit.select_committable_files",
                MenuAction::SelectCommittableFiles,
            ),
            action("edit.select_directory", MenuAction::SelectDirectory),
            action(
                "edit.select_repository_root",
                MenuAction::SelectRepositoryRoot,
            ),
            separator(),
            action("edit.copy_name", MenuAction::CopyName),
            action("edit.copy_path", MenuAction::CopyPath),
            action("edit.copy_relative_path", MenuAction::CopyRelativePath),
            separator(),
            action("edit.copy_message", MenuAction::CopyMessage),
            action("edit.copy_id", MenuAction::CopyId),
            separator(),
            action("edit.clear_output", MenuAction::ClearOutput),
            separator(),
            action("edit.preferences", MenuAction::Preferences),
        ],
    },
    Menu {
        title_key: "menu_title.view",
        items: &[
            action("view.previous_change", MenuAction::PreviousChange),
            action("view.next_change", MenuAction::NextChange),
            separator(),
            action("view.refresh", MenuAction::Refresh),
            action("view.show_toolbar", MenuAction::ShowToolbar),
            action("view.show_output", MenuAction::ShowOutputPanel),
            separator(),
            action(
                "view.separate_wt_index",
                MenuAction::SeparateWorkingTreeAndIndex,
            ),
            action(
                "view.files_from_subdirectories",
                MenuAction::ShowSubdirectoryFiles,
            ),
            separator(),
            action("view.show_unchanged", MenuAction::ShowUnchangedFiles),
            action("view.show_unversioned", MenuAction::ShowUnversionedFiles),
            action("view.show_ignored", MenuAction::ShowIgnoredFiles),
            action(
                "view.show_assume_unchanged",
                MenuAction::ShowAssumeUnchangedFiles,
            ),
            action("view.show_skip_worktree", MenuAction::ShowSkipWorktreeFiles),
            action("view.show_only_staged", MenuAction::ShowOnlyStagedFiles),
            action("view.show_rename_source", MenuAction::ShowRenameSource),
            action("view.show_submodule_files", MenuAction::ShowSubmoduleFiles),
            separator(),
            action("view.enter_full_screen", MenuAction::FullScreen),
        ],
    },
    Menu {
        title_key: "menu_title.remote",
        items: &[
            action("remote.pull", MenuAction::Pull),
            action("remote.fetch", MenuAction::Fetch),
            action("remote.fetch_all", MenuAction::FetchAll),
            action("remote.fetch_more", MenuAction::FetchMore),
            separator(),
            action("remote.synchronize", MenuAction::Synchronize),
            separator(),
            action("remote.push", MenuAction::Push),
            action("remote.push_to", MenuAction::PushTo),
            action("remote.push_up_to", MenuAction::PushUpTo),
            separator(),
            action("remote.add", MenuAction::AddRemote),
            action("remote.rename", MenuAction::RenameRemote),
            action("remote.delete", MenuAction::DeleteRemote),
            separator(),
            submenu(
                "menu.submodule",
                &[
                    action("menu.submodule_initialize", MenuAction::SubmoduleInitialize),
                    action(
                        "menu.submodule_synchronize",
                        MenuAction::SubmoduleSynchronize,
                    ),
                    action("menu.submodule_reset", MenuAction::SubmoduleReset),
                    separator(),
                    action("menu.submodule_add", MenuAction::SubmoduleAdd),
                    separator(),
                    action("menu.submodule_deactivate", MenuAction::SubmoduleDeactivate),
                    action("menu.submodule_deinit", MenuAction::SubmoduleDeinit),
                    action("menu.submodule_unregister", MenuAction::SubmoduleUnregister),
                    separator(),
                    action("repository.submodules", MenuAction::Submodules),
                ],
            ),
            submenu(
                "menu.subtree",
                &[
                    action("menu.subtree_add", MenuAction::SubtreeAdd),
                    separator(),
                    action("menu.subtree_merge", MenuAction::SubtreeMerge),
                    action("menu.subtree_split", MenuAction::SubtreeSplit),
                    action("menu.subtree_reset", MenuAction::SubtreeReset),
                    separator(),
                    action("menu.subtree_push", MenuAction::SubtreePush),
                ],
            ),
            separator(),
            action("remote.set_depth", MenuAction::SetDepth),
            action("remote.properties", MenuAction::ManageRemotes),
        ],
    },
    Menu {
        title_key: "menu_title.local",
        items: &[
            action("local.fix_line_endings", MenuAction::FixLineEndings),
            action("local.stage", MenuAction::Stage),
            action("local.unstage", MenuAction::Unstage),
            action("local.index_editor", MenuAction::IndexEditor),
            separator(),
            action("local.ignore", MenuAction::Ignore),
            action("local.edit_ignore_file", MenuAction::EditIgnoreFile),
            action("local.move_or_rename", MenuAction::MoveOrRename),
            submenu(
                "menu.resolve",
                &[
                    action("menu.resolve_conflict", MenuAction::ResolveConflict),
                    separator(),
                    action("menu.resolve_ours", MenuAction::ResolveOurs),
                    action("menu.resolve_theirs", MenuAction::ResolveTheirs),
                    action("menu.resolve_recreate", MenuAction::ResolveRecreate),
                ],
            ),
            separator(),
            submenu(
                "local.assume_unchanged",
                &[
                    action("local.set_assume_unchanged", MenuAction::SetAssumeUnchanged),
                    action(
                        "local.clear_assume_unchanged",
                        MenuAction::ClearAssumeUnchanged,
                    ),
                ],
            ),
            submenu(
                "local.skip_worktree",
                &[
                    action("local.set_skip_worktree", MenuAction::SetSkipWorktree),
                    action("local.clear_skip_worktree", MenuAction::ClearSkipWorktree),
                ],
            ),
            action("local.fix_case_change", MenuAction::FixCaseChange),
            separator(),
            action("local.commit", MenuAction::Commit),
            separator(),
            action("local.reset", MenuAction::Reset),
            action("local.reset_advanced", MenuAction::ResetAdvanced),
            action("local.undo_last_commit", MenuAction::UndoLastCommit),
            separator(),
            submenu(
                "menu.lfs",
                &[
                    action("menu.lfs_install", MenuAction::LfsInstall),
                    action("menu.lfs_track", MenuAction::LfsTrack),
                    separator(),
                    action("menu.lfs_lock", MenuAction::LfsLock),
                    action("menu.lfs_unlock", MenuAction::LfsUnlock),
                    separator(),
                    action("menu.lfs_prune", MenuAction::LfsPrune),
                ],
            ),
            separator(),
            action("local.discard", MenuAction::Discard),
            action("local.remove", MenuAction::Remove),
            action("local.delete", MenuAction::DeleteFile),
            action("local.clean_working_tree", MenuAction::CleanWorkingTree),
            separator(),
            action("local.stash_all", MenuAction::StashAll),
            action("local.stash_selection", MenuAction::StashSelection),
            action("local.apply_stash", MenuAction::ApplyStash),
            action("local.rename_stash", MenuAction::RenameStash),
            action("local.drop_stash", MenuAction::DropStash),
            separator(),
            action("local.run_gc", MenuAction::RunGarbageCollector),
        ],
    },
    Menu {
        title_key: "menu_title.branch",
        items: &[
            submenu(
                "menu.git_flow",
                &[
                    action("branch.git_flow", MenuAction::GitFlow),
                    separator(),
                    action(
                        "branch.git_flow_start_feature",
                        MenuAction::GitFlowStartFeature,
                    ),
                    action(
                        "branch.git_flow_integrate_develop",
                        MenuAction::GitFlowIntegrateDevelop,
                    ),
                    action(
                        "branch.git_flow_finish_feature",
                        MenuAction::GitFlowFinishFeature,
                    ),
                    separator(),
                    action(
                        "branch.git_flow_start_hotfix",
                        MenuAction::GitFlowStartHotfix,
                    ),
                    action(
                        "branch.git_flow_finish_hotfix",
                        MenuAction::GitFlowFinishHotfix,
                    ),
                    separator(),
                    action(
                        "branch.git_flow_start_release",
                        MenuAction::GitFlowStartRelease,
                    ),
                    action(
                        "branch.git_flow_finish_release",
                        MenuAction::GitFlowFinishRelease,
                    ),
                    separator(),
                    action(
                        "branch.git_flow_start_support",
                        MenuAction::GitFlowStartSupport,
                    ),
                    separator(),
                    action("branch.git_flow_configure", MenuAction::GitFlowConfigure),
                ],
            ),
            action("branch.check_out", MenuAction::SwitchBranch),
            separator(),
            action("branch.merge", MenuAction::Merge),
            action("branch.cherry_pick", MenuAction::CherryPick),
            action("branch.revert", MenuAction::Revert),
            submenu(
                "menu.rebase",
                &[
                    action("branch.rebase_head_to", MenuAction::Rebase),
                    action("menu.rebase_to_head", MenuAction::RebaseToHead),
                ],
            ),
            submenu(
                "menu.bisect",
                &[
                    action("menu.bisect_start", MenuAction::BisectStart),
                    action("menu.bisect_good", MenuAction::BisectGood),
                    action("menu.bisect_bad", MenuAction::BisectBad),
                    separator(),
                    action("menu.bisect_reset", MenuAction::BisectReset),
                ],
            ),
            action("branch.fast_forward", MenuAction::FastForwardMerge),
            action("branch.continue_sequence", MenuAction::ContinueSequence),
            action("branch.abort_sequence", MenuAction::AbortSequence),
            separator(),
            action("branch.create", MenuAction::CreateBranch),
            action("branch.add_tag", MenuAction::AddTag),
            action("branch.rename", MenuAction::RenameBranch),
            action("branch.delete", MenuAction::DeleteBranch),
            separator(),
            action("branch.modify_commit", MenuAction::ModifyCommit),
            action("branch.split_commit", MenuAction::SplitCommit),
            action("branch.squash_commits", MenuAction::SquashCommits),
            action("branch.edit_commit_message", MenuAction::EditCommitMessage),
            action("branch.edit_commit_author", MenuAction::EditCommitAuthor),
            action(
                "branch.rebase_interactive_from",
                MenuAction::RebaseInteractiveFrom,
            ),
            separator(),
            action("branch.set_tracking", MenuAction::SetTrackedBranch),
            action("branch.stop_tracking", MenuAction::StopTracking),
        ],
    },
    Menu {
        title_key: "menu_title.query",
        items: &[
            action("query.open", MenuAction::QueryOpen),
            action("query.show_changes", MenuAction::ShowChanges),
            action("query.conflict_solver", MenuAction::QueryConflictSolver),
            separator(),
            action("query.log", MenuAction::ReloadHistory),
            action("query.blame", MenuAction::Blame),
            action("query.investigate", MenuAction::Investigate),
        ],
    },
    Menu {
        title_key: "menu_title.tools",
        items: &[
            action("tools.open_file", MenuAction::ToolsOpenFile),
            action(
                OPEN_IN_FILE_MANAGER_LABEL_KEY,
                MenuAction::OpenInFileManager,
            ),
            action("tools.open_in_terminal", MenuAction::OpenInTerminal),
            action("tools.open_in_vscode", MenuAction::OpenInVsCode),
            action(REVEAL_LABEL_KEY, MenuAction::RevealInFileManager),
            action("tools.edit", MenuAction::ToolsEdit),
            action("tools.open_in_git_shell", MenuAction::OpenInGitShell),
            action("tools.set_executable_flag", MenuAction::SetExecutableFlag),
            action(
                "tools.unset_executable_flag",
                MenuAction::UnsetExecutableFlag,
            ),
            action("tools.format_patch", MenuAction::FormatPatch),
            action("tools.apply_patch", MenuAction::ApplyPatch),
            action("tools.verify_database", MenuAction::VerifyDatabase),
            action("tools.fast_forward_merge", MenuAction::FastForwardMerge),
            action("tools.git_version", MenuAction::GitVersion),
            action("tools.git_lfs_version", MenuAction::GitLfsVersion),
            action("tools.git_config", MenuAction::GitConfig),
        ],
    },
    Menu {
        title_key: "menu_title.review",
        items: &[
            action("review.pull_requests", MenuAction::ReviewPullRequests),
            external("review.create", MenuAction::ReviewCreatePullRequest),
            separator(),
            action("review.sync", MenuAction::ReviewSync),
            separator(),
            action("review.configure", MenuAction::ReviewConfigure),
        ],
    },
    Menu {
        title_key: "menu_title.window",
        items: &[
            action("repository.new_window", MenuAction::NewWindow),
            action("window.standard_window", MenuAction::StandardWindow),
            separator(),
            action("window.maximize", MenuAction::MaximizeWindow),
            action("window.minimize", MenuAction::MinimizeWindow),
            action("window.full_screen", MenuAction::FullScreen),
        ],
    },
    Menu {
        title_key: "menu_title.help",
        items: &[
            action("help.check_for_updates", MenuAction::CheckForUpdates),
            separator(),
            action("help.about", MenuAction::About),
        ],
    },
];
