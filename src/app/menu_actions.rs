mod dispatch;

use super::{repositories, Action, RepositoryDialog, RepositoryJob, SannyGitApp};

impl SannyGitApp {
    pub fn menu_action_enabled(&self, action: crate::menu::MenuAction) -> bool {
        use crate::menu::MenuAction;
        match action {
            MenuAction::SubmoduleInitialize
            | MenuAction::SubmoduleSynchronize
            | MenuAction::SubmoduleAdd => self.menu_action_enabled(MenuAction::Submodules),
            MenuAction::SubtreeAdd => {
                self.menu_action_enabled(MenuAction::Submodules)
                    && self.selected_non_current_branch().is_none()
            }
            MenuAction::SubtreeMerge => {
                self.menu_action_enabled(MenuAction::Submodules)
                    && (self.has_subtrees() || self.selected_non_current_branch().is_some())
            }
            MenuAction::SubtreeSplit | MenuAction::SubtreeReset | MenuAction::SubtreePush => {
                self.menu_action_enabled(MenuAction::Submodules) && self.has_subtrees()
            }
            MenuAction::SubmoduleReset
            | MenuAction::SubmoduleDeactivate
            | MenuAction::SubmoduleDeinit
            | MenuAction::SubmoduleUnregister => {
                self.menu_action_enabled(MenuAction::Submodules)
                    && self.submodule_target().is_some()
            }
            MenuAction::NewWindow
            | MenuAction::AddGroup
            | MenuAction::Clone
            | MenuAction::SearchRepositories
            | MenuAction::SelectObsoleteRepositories
            | MenuAction::EditUserConfig => !self.busy(),
            MenuAction::CloseRepository
            | MenuAction::AddWorktree
            | MenuAction::Submodules
            | MenuAction::GitFlow
            | MenuAction::GitFlowConfigure
            | MenuAction::RepositorySettings
            | MenuAction::EditRepositoryConfig
            | MenuAction::EditIgnoreFile => {
                !self.busy()
                    && self
                        .repository_list
                        .repositories
                        .get(self.repository_list.selected_repository)
                        .is_some()
            }
            MenuAction::LfsInstall => self.lfs_install_blocker().is_none(),
            MenuAction::LfsTrack => self.lfs_track_blocker().is_none(),
            MenuAction::LfsLock => self.lfs_lock_blocker().is_none(),
            MenuAction::LfsUnlock => self.lfs_unlock_blocker().is_none(),
            MenuAction::LfsPrune => self.lfs_prune_blocker().is_none(),
            MenuAction::GitFlowStartFeature => {
                !self.busy()
                    && self
                        .current_gitflow_state()
                        .is_some_and(|state| state.initialized)
            }
            MenuAction::GitFlowIntegrateDevelop => {
                !self.busy()
                    && self
                        .current_gitflow_state()
                        .is_some_and(crate::gitflow::GitFlowState::on_feature_branch)
            }
            MenuAction::GitFlowFinishFeature => {
                !self.busy()
                    && self.current_gitflow_state().is_some_and(|state| {
                        state.initialized && state.has_active(crate::gitflow::FlowKind::Feature)
                    })
            }
            MenuAction::GitFlowStartHotfix
            | MenuAction::GitFlowStartRelease
            | MenuAction::GitFlowStartSupport => {
                !self.busy()
                    && self
                        .current_gitflow_state()
                        .is_some_and(crate::gitflow::GitFlowState::is_full)
            }
            MenuAction::GitFlowFinishHotfix => {
                !self.busy()
                    && self.current_gitflow_state().is_some_and(|state| {
                        state.is_full() && state.has_active(crate::gitflow::FlowKind::Hotfix)
                    })
            }
            MenuAction::GitFlowFinishRelease => {
                !self.busy()
                    && self.current_gitflow_state().is_some_and(|state| {
                        state.is_full() && state.has_active(crate::gitflow::FlowKind::Release)
                    })
            }
            MenuAction::RemoveWorktree | MenuAction::PruneWorktrees => {
                !self.busy()
                    && self.manager.worktree_availability.as_ref().is_some_and(
                        |(path, remove, prune)| {
                            self.repository_list
                                .repositories
                                .get(self.repository_list.selected_repository)
                                .is_some_and(|r| crate::repository::same_path(&r.path, path))
                                && if action == MenuAction::RemoveWorktree {
                                    *remove
                                } else {
                                    *prune
                                }
                        },
                    )
            }
            MenuAction::Open
            | MenuAction::ShowToolbar
            | MenuAction::ShowOutputPanel
            | MenuAction::Preferences
            | MenuAction::MaximizeWindow
            | MenuAction::MinimizeWindow
            | MenuAction::FullScreen
            | MenuAction::Close
            | MenuAction::Exit
            | MenuAction::CheckForUpdates
            | MenuAction::About => true,
            MenuAction::FilterFiles => {
                self.repository_list
                    .repositories
                    .get(self.repository_list.selected_repository)
                    .is_some()
                    || !self.workspace.changes.is_empty()
            }
            MenuAction::SelectCommittableFiles => {
                !self.visible_committable_change_indices().is_empty()
            }
            MenuAction::SelectDirectory => self.can_select_directory(),
            MenuAction::SelectRepositoryRoot => !self.visible_change_indices().is_empty(),
            MenuAction::CopyName | MenuAction::CopyRelativePath => {
                !self.selected_change_indices().is_empty()
            }
            MenuAction::CopyPath => self.selected_change_paths_text().is_some(),
            MenuAction::EditCommitMessage => self
                .selected_history_commit()
                .is_some_and(|commit| self.can_edit_commit_message(&commit.hash)),
            MenuAction::EditCommitAuthor => self
                .selected_history_commit()
                .is_some_and(|commit| self.can_edit_commit_author(&commit.hash)),
            MenuAction::ModifyCommit
            | MenuAction::SplitCommit
            | MenuAction::RebaseInteractiveFrom => self
                .selected_history_commit()
                .is_some_and(|commit| self.can_rewrite_commit(&commit.hash)),
            MenuAction::SquashCommits => self
                .selected_history_commit()
                .is_some_and(|commit| self.can_squash_from(&commit.hash)),
            MenuAction::CopyMessage => self.selected_history_commit().is_some(),
            MenuAction::CopyId => self
                .selected_history_commit()
                .is_some_and(|commit| !commit.hash.is_empty()),
            MenuAction::PreviousChange => self.can_step_change(-1),
            MenuAction::NextChange => self.can_step_change(1),
            MenuAction::ShowSubmoduleFiles => self.current_repo_path().is_some(),
            MenuAction::SeparateWorkingTreeAndIndex
            | MenuAction::ShowSubdirectoryFiles
            | MenuAction::ShowUnversionedFiles
            | MenuAction::ShowOnlyStagedFiles
            | MenuAction::ShowRenameSource => {
                !self.busy()
                    && (self
                        .repository_list
                        .repositories
                        .get(self.repository_list.selected_repository)
                        .is_some()
                        || !self.workspace.changes.is_empty())
            }
            MenuAction::ShowIgnoredFiles
            | MenuAction::ShowUnchangedFiles
            | MenuAction::ShowAssumeUnchangedFiles
            | MenuAction::ShowSkipWorktreeFiles => {
                !self.busy()
                    && self
                        .repository_list
                        .repositories
                        .get(self.repository_list.selected_repository)
                        .is_some()
            }
            MenuAction::QueryOpen | MenuAction::ToolsOpenFile => self.can_query_open(),
            MenuAction::OpenInFileManager => self.can_open_in_file_manager(),
            MenuAction::RevealInFileManager => self.can_reveal_in_file_manager(),
            MenuAction::ClearOutput => !crate::git::output_log::is_empty(),
            MenuAction::OpenInTerminal | MenuAction::OpenInVsCode => self.can_open_in_terminal(),
            MenuAction::OpenInGitShell => self.can_open_in_git_shell(),
            MenuAction::ToolsEdit => self.can_tools_edit(),
            MenuAction::SetExecutableFlag | MenuAction::UnsetExecutableFlag => {
                self.can_set_executable_flag()
            }
            MenuAction::FormatPatch => self.can_format_patch(),
            MenuAction::ApplyPatch => self.can_apply_patch(),
            MenuAction::VerifyDatabase => self.can_verify_database(),
            MenuAction::GitVersion | MenuAction::GitLfsVersion | MenuAction::GitConfig => {
                self.can_run_git_info_tool()
            }
            MenuAction::ShowChanges => self.can_show_changes(),
            MenuAction::Blame => self.can_open_blame(),
            MenuAction::Investigate => self.can_open_investigate(),
            MenuAction::ReviewPullRequests
            | MenuAction::ReviewCreatePullRequest
            | MenuAction::ReviewSync
            | MenuAction::ReviewConfigure => self.review_blocker(action).is_none(),
            MenuAction::StandardWindow => self.can_open_standard_window(),
            MenuAction::Refresh | MenuAction::ReloadHistory => self.allows(Action::Refresh),
            MenuAction::Stage => self.selected_staging_allowed(true),
            MenuAction::Unstage => self.selected_staging_allowed(false),
            MenuAction::Ignore => self.can_ignore_selected_changes(),
            MenuAction::MoveOrRename => self.rename_path_allowed(),
            MenuAction::FixLineEndings => self.can_fix_line_endings(),
            MenuAction::FixCaseChange => self.can_fix_case_change(),
            MenuAction::IndexEditor => self.can_open_index_editor(),
            MenuAction::SetAssumeUnchanged
            | MenuAction::ClearAssumeUnchanged
            | MenuAction::SetSkipWorktree
            | MenuAction::ClearSkipWorktree => self.can_set_selected_index_flag(),
            MenuAction::ResolveConflict | MenuAction::QueryConflictSolver => {
                self.can_open_selected_conflict(crate::conflict::Action::Edit)
            }
            MenuAction::ResolveOurs => {
                self.can_open_selected_conflict(crate::conflict::Action::Ours)
            }
            MenuAction::ResolveTheirs => {
                self.can_open_selected_conflict(crate::conflict::Action::Theirs)
            }
            MenuAction::ResolveRecreate => {
                self.can_open_selected_conflict(crate::conflict::Action::Recreate)
            }
            MenuAction::Commit => self.commit_blocker().is_none(),
            MenuAction::UndoLastCommit => self.can_undo_last_commit(),
            MenuAction::Reset | MenuAction::ResetAdvanced => self.can_reset_local(),
            MenuAction::CreateBranch | MenuAction::AddTag => {
                self.allows(Action::RefsCurrent) && self.branches.branch_head_exists
            }
            MenuAction::SwitchBranch => self.can_checkout_branch_menu(),
            MenuAction::RenameBranch => self.can_rename_branch_menu(),
            MenuAction::DeleteBranch => self.can_delete_branch_menu(),
            MenuAction::SetTrackedBranch => self.can_set_tracked_branch(),
            MenuAction::StopTracking => self.can_stop_tracking(),
            MenuAction::PushTo => self.can_push_to(),
            MenuAction::PushUpTo => self.push_up_to_commit().is_some(),
            MenuAction::AddRemote
            | MenuAction::RenameRemote
            | MenuAction::DeleteRemote
            | MenuAction::ManageRemotes => self.remote_allowed(),
            MenuAction::CleanWorkingTree => self.can_clean_working_tree(),
            MenuAction::RunGarbageCollector => self.can_run_garbage_collector(),
            MenuAction::Discard => self.discard_blocker().is_none(),
            MenuAction::Remove => self.remove_blocker().is_none(),
            MenuAction::DeleteFile => self.delete_file_blocker().is_none(),
            MenuAction::StashAll => self.stash_allowed(),
            MenuAction::StashSelection => self.stash_selection_allowed(),
            MenuAction::ApplyStash => self.can_apply_stash(),
            MenuAction::RenameStash | MenuAction::DropStash => self.can_manage_selected_stash(),
            MenuAction::Merge | MenuAction::Rebase => self.merge_allowed(),
            MenuAction::RebaseToHead => self.can_rebase_to_head(),
            MenuAction::BisectStart => self.can_bisect_start(),
            MenuAction::BisectGood | MenuAction::BisectBad | MenuAction::BisectReset => {
                self.can_bisect_step()
            }
            MenuAction::CherryPick | MenuAction::Revert => {
                self.selected_history_operation_commit().is_some()
            }
            MenuAction::FastForwardMerge => self.can_fast_forward_branch(),
            MenuAction::ContinueSequence => self.sequencer_continue_allowed(),
            MenuAction::AbortSequence => self.abort_merge_allowed(),
            MenuAction::Fetch
            | MenuAction::FetchAll
            | MenuAction::FetchMore
            | MenuAction::SetDepth
            | MenuAction::Pull
            | MenuAction::Synchronize
            | MenuAction::Push => self.remote_allowed(),
        }
    }

    pub fn menu_action_checked(
        &self,
        action: crate::menu::MenuAction,
        context: &eframe::egui::Context,
    ) -> Option<bool> {
        use crate::menu::MenuAction;
        match action {
            MenuAction::ShowToolbar => Some(self.settings.preferences.show_toolbar),
            MenuAction::ShowOutputPanel => Some(self.settings.preferences.show_output_panel),
            MenuAction::ShowSubmoduleFiles => Some(self.settings.preferences.show_submodule_files),
            MenuAction::ShowSubdirectoryFiles => {
                Some(self.settings.preferences.show_subdirectory_files)
            }
            MenuAction::ShowUnversionedFiles => {
                Some(self.settings.preferences.show_unversioned_files)
            }
            MenuAction::ShowIgnoredFiles => Some(self.settings.preferences.show_ignored_files),
            MenuAction::ShowUnchangedFiles => Some(self.settings.preferences.show_unchanged_files),
            MenuAction::ShowAssumeUnchangedFiles => {
                Some(self.settings.preferences.show_assume_unchanged_files)
            }
            MenuAction::ShowSkipWorktreeFiles => {
                Some(self.settings.preferences.show_skip_worktree_files)
            }
            MenuAction::ShowOnlyStagedFiles => Some(
                self.settings.preferences.changes_scope == crate::preferences::ChangesScope::Staged,
            ),
            MenuAction::SeparateWorkingTreeAndIndex => {
                Some(self.settings.preferences.separate_working_tree_and_index)
            }
            MenuAction::ShowRenameSource => Some(self.settings.preferences.show_rename_source),
            MenuAction::FullScreen => {
                Some(context.input(|input| input.viewport().fullscreen.unwrap_or(false)))
            }
            _ => None,
        }
    }

    #[cfg(not(target_os = "macos"))]
    pub(super) fn handle_shortcuts(&mut self, context: &eframe::egui::Context) {
        use crate::menu::MenuAction;
        use crate::shortcuts::ShortcutBindings;
        use eframe::egui::Event;

        if self.modal_dialog_open()
            || self.history_window().commit_details_open
            || context.memory(|memory| memory.top_modal_layer().is_some())
            || eframe::egui::Popup::is_any_open(context)
        {
            return;
        }
        let editing = context.text_edit_focused();
        let commit_editor = context
            .memory(|memory| memory.focused() == Some(eframe::egui::Id::unique("commit.message")));
        let mut selected = None;
        context.input_mut(|input| {
            input.events.retain(|event| {
                let Event::Key {
                    key,
                    modifiers,
                    pressed: true,
                    repeat,
                    ..
                } = event
                else {
                    return true;
                };
                let bindings: &ShortcutBindings = &self.settings.preferences.shortcuts;
                if !editing && crate::ui::branch_shortcut_handles(self, *key, *modifiers) {
                    return true;
                }
                let matching: Vec<_> = ShortcutBindings::menu_actions_with_shortcuts()
                    .filter(|action| {
                        bindings.menu_action(*action).is_some_and(|shortcut| {
                            shortcut.logical_key == *key
                                && modifiers.matches_exact(shortcut.modifiers)
                        })
                    })
                    .collect();
                if matching.is_empty() {
                    return true;
                }
                let allowed_while_editing = |action: MenuAction| {
                    action == MenuAction::FullScreen
                        || (action == MenuAction::Commit && commit_editor)
                };
                if editing && !matching.iter().any(|&action| allowed_while_editing(action)) {
                    return true;
                }
                if !repeat && selected.is_none() {
                    selected = matching.into_iter().find(|&action| {
                        (!editing || allowed_while_editing(action))
                            && self.menu_action_enabled(action)
                    });
                }
                false
            });
        });
        if let Some(action) = selected {
            self.handle_menu_action(action, context);
        }
    }
}
