use super::{repositories, RepositoryDialog, RepositoryJob, SannyGitApp};

impl SannyGitApp {
    pub fn handle_menu_action(
        &mut self,
        action: crate::menu::MenuAction,
        context: &eframe::egui::Context,
    ) {
        if !self.menu_action_enabled(action) {
            return;
        }
        let operation = self.new_operation_context();
        crate::logging::emit(
            crate::logging::Event::new(
                crate::logging::Level::Info,
                crate::logging::Category::Ui,
                "ui.action",
            )
            .context(&operation)
            .field("action", action.id()),
        );
        let _scope = crate::logging::enter_operation(operation);
        use crate::menu::MenuAction;
        match action {
            MenuAction::NewWindow => self.run_repository_job(RepositoryJob::NewWindow),
            MenuAction::StandardWindow => self.open_standard_window(context),
            MenuAction::MaximizeWindow => {
                context.send_viewport_cmd(eframe::egui::ViewportCommand::Maximized(true))
            }
            MenuAction::MinimizeWindow => {
                context.send_viewport_cmd(eframe::egui::ViewportCommand::Minimized(true))
            }
            MenuAction::FullScreen => {
                let fullscreen =
                    context.input(|input| input.viewport().fullscreen.unwrap_or(false));
                context.send_viewport_cmd(eframe::egui::ViewportCommand::Fullscreen(!fullscreen));
            }
            MenuAction::AddGroup => self.manager.dialog = Some(RepositoryDialog::Group),
            MenuAction::Clone => self.open_clone_wizard(context),
            MenuAction::SearchRepositories => self.manager.dialog = Some(RepositoryDialog::Search),
            MenuAction::SelectObsoleteRepositories => self.open_obsolete_repositories(),
            MenuAction::CloseRepository => self.close_repository(false),
            MenuAction::AddWorktree => {
                self.run_repository_job(RepositoryJob::PrepareAddWorktree);
            }
            MenuAction::RemoveWorktree => {
                self.manager.dialog = Some(RepositoryDialog::Worktrees);
                self.manager.confirm_remove = false;
                self.run_repository_job(RepositoryJob::ListWorktrees);
            }
            MenuAction::PruneWorktrees => {
                self.manager.dialog = Some(RepositoryDialog::Prune);
                self.manager.prune_preview = None;
                self.run_repository_job(RepositoryJob::PreviewPrune);
            }
            MenuAction::Submodules => {
                self.manager.submodule_form = Default::default();
                self.manager.dialog = Some(RepositoryDialog::Submodules);
                self.manager.submodules_loaded = false;
                self.manager.submodules.clear();
                self.manager.selected_submodule = None;
                self.manager.confirm_reset_submodule = false;
                self.run_repository_job(RepositoryJob::ListSubmodules);
            }
            action @ (MenuAction::SubmoduleInitialize
            | MenuAction::SubmoduleSynchronize
            | MenuAction::SubmoduleAdd
            | MenuAction::SubmoduleReset
            | MenuAction::SubmoduleDeactivate
            | MenuAction::SubmoduleDeinit
            | MenuAction::SubmoduleUnregister) => self.open_submodule_form(action),
            MenuAction::SubtreeAdd => {
                self.open_subtree_dialog(repositories::SubtreeDialogKind::Add)
            }
            MenuAction::SubtreeMerge => {
                self.open_subtree_dialog(repositories::SubtreeDialogKind::Merge)
            }
            MenuAction::SubtreePush => {
                self.open_subtree_dialog(repositories::SubtreeDialogKind::Push)
            }
            MenuAction::SubtreeReset => {
                self.open_subtree_dialog(repositories::SubtreeDialogKind::Reset)
            }
            MenuAction::SubtreeSplit => {
                self.open_subtree_dialog(repositories::SubtreeDialogKind::Split)
            }
            MenuAction::LfsInstall => self.open_lfs_install_dialog(),
            MenuAction::LfsTrack => self.open_lfs_track_dialog(),
            MenuAction::LfsLock => self.lock_selected_lfs_files(),
            MenuAction::LfsUnlock => self.unlock_selected_lfs_files(),
            MenuAction::LfsPrune => self.open_lfs_prune_dialog(),
            MenuAction::GitFlow => {
                self.open_git_flow_dialog(repositories::GitFlowDialogKind::Overview)
            }
            MenuAction::GitFlowStartFeature => self.open_git_flow_dialog(
                repositories::GitFlowDialogKind::Start(crate::gitflow::FlowKind::Feature),
            ),
            MenuAction::GitFlowIntegrateDevelop => {
                self.open_git_flow_dialog(repositories::GitFlowDialogKind::IntegrateDevelop)
            }
            MenuAction::GitFlowFinishFeature => self.open_git_flow_dialog(
                repositories::GitFlowDialogKind::Finish(crate::gitflow::FlowKind::Feature),
            ),
            MenuAction::GitFlowStartHotfix => self.open_git_flow_dialog(
                repositories::GitFlowDialogKind::Start(crate::gitflow::FlowKind::Hotfix),
            ),
            MenuAction::GitFlowFinishHotfix => self.open_git_flow_dialog(
                repositories::GitFlowDialogKind::Finish(crate::gitflow::FlowKind::Hotfix),
            ),
            MenuAction::GitFlowStartRelease => self.open_git_flow_dialog(
                repositories::GitFlowDialogKind::Start(crate::gitflow::FlowKind::Release),
            ),
            MenuAction::GitFlowFinishRelease => self.open_git_flow_dialog(
                repositories::GitFlowDialogKind::Finish(crate::gitflow::FlowKind::Release),
            ),
            MenuAction::GitFlowStartSupport => self.open_git_flow_dialog(
                repositories::GitFlowDialogKind::Start(crate::gitflow::FlowKind::Support),
            ),
            MenuAction::GitFlowConfigure => {
                self.open_git_flow_dialog(repositories::GitFlowDialogKind::Configure)
            }
            MenuAction::RepositorySettings => {
                self.manager.dialog = Some(RepositoryDialog::Settings);
                self.manager.settings = None;
                self.run_repository_job(RepositoryJob::LoadSettings);
            }
            MenuAction::EditRepositoryConfig => {
                self.run_repository_job(RepositoryJob::EditConfig { global: false })
            }
            MenuAction::EditUserConfig => {
                self.run_repository_job(RepositoryJob::EditConfig { global: true })
            }
            MenuAction::Open => self.open_add_repository_dialog(),
            MenuAction::FilterFiles => {
                self.workspace.file_filter_open = true;
                let id = super::super::file_selection::changes_filter_id();
                context.memory_mut(|memory| memory.request_focus(id));
                let len = self.workspace.file_filter.chars().count();
                if len > 0 {
                    if let Some(mut state) =
                        eframe::egui::text_edit::TextEditState::load(context, id)
                    {
                        state
                            .cursor
                            .set_char_range(Some(eframe::egui::text::CCursorRange::two(
                                eframe::egui::text::CCursor::new(0),
                                eframe::egui::text::CCursor::new(len),
                            )));
                        state.store(context, id);
                    }
                }
            }
            MenuAction::SelectCommittableFiles => self.select_committable_files(),
            MenuAction::SelectDirectory => {
                if let Some(index) = self.active_selected_change_index() {
                    let visible = self.visible_change_indices();
                    self.select_directory_for(index, &visible);
                }
            }
            MenuAction::SelectRepositoryRoot => {
                let visible = self.visible_change_indices();
                self.select_repository_root_in(self.active_selected_change_index(), &visible);
            }
            MenuAction::CopyName => {
                if let Some(text) = self.selected_change_names_text() {
                    context.copy_text(text);
                }
            }
            MenuAction::CopyPath => {
                if let Some(text) = self.selected_change_paths_text() {
                    context.copy_text(text);
                }
            }
            MenuAction::CopyRelativePath => {
                if let Some(text) = self.selected_change_relative_paths_text() {
                    context.copy_text(text);
                }
            }
            MenuAction::EditCommitMessage => {
                if let Some(hash) = self
                    .selected_history_commit()
                    .map(|commit| commit.hash.clone())
                {
                    self.open_edit_commit_message(context, &hash);
                }
            }
            MenuAction::EditCommitAuthor => {
                if let Some(hash) = self
                    .selected_history_commit()
                    .map(|commit| commit.hash.clone())
                {
                    self.open_edit_commit_author(context, &hash);
                }
            }
            MenuAction::ModifyCommit => {
                if let Some(hash) = self
                    .selected_history_commit()
                    .map(|commit| commit.hash.clone())
                {
                    self.open_modify_or_split(
                        context,
                        super::super::interactive_rebase::ModifyKind::Modify,
                        &hash,
                    );
                }
            }
            MenuAction::SplitCommit => {
                if let Some(hash) = self
                    .selected_history_commit()
                    .map(|commit| commit.hash.clone())
                {
                    self.open_modify_or_split(
                        context,
                        super::super::interactive_rebase::ModifyKind::Split,
                        &hash,
                    );
                }
            }
            MenuAction::SquashCommits => {
                if let Some(hash) = self
                    .selected_history_commit()
                    .map(|commit| commit.hash.clone())
                {
                    self.open_squash(context, &hash);
                }
            }
            MenuAction::RebaseInteractiveFrom => {
                if let Some(hash) = self
                    .selected_history_commit()
                    .map(|commit| commit.hash.clone())
                {
                    self.open_interactive_rebase(context, &hash);
                }
            }
            MenuAction::CopyMessage => {
                if let Some(commit) = self.selected_history_commit() {
                    super::super::copy_to_clipboard(context, commit.message.clone());
                }
            }
            MenuAction::CopyId => {
                if let Some(commit) = self.selected_history_commit() {
                    context.copy_text(commit.hash.clone());
                }
            }
            MenuAction::PreviousChange => self.step_change(-1),
            MenuAction::NextChange => self.step_change(1),
            MenuAction::ReviewPullRequests => self.open_review_board(context),
            MenuAction::ReviewCreatePullRequest | MenuAction::ReviewSync => {
                self.run_review(action, crate::app::review::ReviewDialogHost::Main);
            }
            MenuAction::ReviewConfigure => {
                // The Pull Requests window invokes this on its own viewport.
                let host = if context.viewport_id() == eframe::egui::ViewportId::ROOT {
                    crate::app::review::ReviewDialogHost::Main
                } else {
                    crate::app::review::ReviewDialogHost::ReviewBoard
                };
                self.run_review(action, host);
            }
            MenuAction::Refresh => self.refresh(),
            MenuAction::ClearOutput => crate::git::output_log::clear(),
            MenuAction::ShowToolbar => {
                self.settings.preferences.show_toolbar = !self.settings.preferences.show_toolbar;
            }
            MenuAction::ShowOutputPanel => {
                self.settings.preferences.show_output_panel =
                    !self.settings.preferences.show_output_panel;
            }
            MenuAction::SeparateWorkingTreeAndIndex => {
                let split = &mut self.settings.preferences.separate_working_tree_and_index;
                *split = !*split;
                self.workspace.selection.scope = Default::default();
                self.workspace.clear_diff_selection();
            }
            MenuAction::ShowSubmoduleFiles => {
                self.settings.preferences.show_submodule_files =
                    !self.settings.preferences.show_submodule_files;
                self.update_submodule_files(context);
            }
            MenuAction::ShowSubdirectoryFiles => {
                self.settings.preferences.show_subdirectory_files =
                    !self.settings.preferences.show_subdirectory_files;
                self.sync_visible_change_selection();
            }
            MenuAction::ShowUnversionedFiles => {
                self.settings.preferences.show_unversioned_files =
                    !self.settings.preferences.show_unversioned_files;
                self.sync_visible_change_selection();
            }
            MenuAction::ShowIgnoredFiles => {
                self.set_show_ignored_files(!self.settings.preferences.show_ignored_files);
            }
            MenuAction::ShowUnchangedFiles
            | MenuAction::ShowAssumeUnchangedFiles
            | MenuAction::ShowSkipWorktreeFiles => {
                self.toggle_index_file_visibility(action);
            }
            MenuAction::ShowOnlyStagedFiles => {
                use crate::preferences::ChangesScope;
                self.settings.preferences.changes_scope =
                    if self.settings.preferences.changes_scope == ChangesScope::Staged {
                        ChangesScope::All
                    } else {
                        ChangesScope::Staged
                    };
                self.sync_visible_change_selection();
            }
            MenuAction::ShowRenameSource => {
                self.settings.preferences.show_rename_source =
                    !self.settings.preferences.show_rename_source;
            }
            MenuAction::Stage => self.set_selected_staged(true),
            MenuAction::Unstage => self.set_selected_staged(false),
            MenuAction::Ignore => self.open_ignore_dialog(),
            MenuAction::EditIgnoreFile => self.run_repository_job(RepositoryJob::EditIgnoreFile),
            MenuAction::MoveOrRename => self.open_rename_dialog(),
            MenuAction::FixLineEndings => self.open_line_endings(),
            MenuAction::FixCaseChange => self.open_case_change(),
            MenuAction::IndexEditor => self.open_index_editor(context),
            MenuAction::SetAssumeUnchanged | MenuAction::ClearAssumeUnchanged => {
                self.set_selected_index_flag(
                    crate::git::index_files::IndexFlag::AssumeUnchanged,
                    action == MenuAction::SetAssumeUnchanged,
                );
            }
            MenuAction::SetSkipWorktree | MenuAction::ClearSkipWorktree => {
                self.set_selected_index_flag(
                    crate::git::index_files::IndexFlag::SkipWorktree,
                    action == MenuAction::SetSkipWorktree,
                );
            }
            MenuAction::ResolveConflict | MenuAction::QueryConflictSolver => {
                self.open_selected_conflict(crate::conflict::Action::Edit)
            }
            MenuAction::ResolveOurs => self.open_selected_conflict(crate::conflict::Action::Ours),
            MenuAction::ResolveTheirs => {
                self.open_selected_conflict(crate::conflict::Action::Theirs)
            }
            MenuAction::ResolveRecreate => {
                self.open_selected_conflict(crate::conflict::Action::Recreate)
            }
            MenuAction::Commit => self.create_commit(),
            MenuAction::Reset => self.open_local_reset(false),
            MenuAction::ResetAdvanced => self.open_local_reset(true),
            MenuAction::UndoLastCommit => self.open_undo_last_commit(),
            MenuAction::DeleteBranch => self.open_delete_branch_menu(),
            MenuAction::AddRemote => self.open_remote_manager(),
            MenuAction::RenameRemote => self.open_remote_manager_rename(),
            MenuAction::DeleteRemote | MenuAction::ManageRemotes => {
                self.open_remote_manager_selected()
            }
            MenuAction::CleanWorkingTree => self.open_clean_working_tree(),
            MenuAction::RunGarbageCollector => self.open_garbage_collector(),
            MenuAction::Discard => self.open_discard(),
            MenuAction::Remove => self.open_remove(),
            MenuAction::DeleteFile => self.open_delete_file(),
            MenuAction::StashAll => self.open_save_stash(),
            MenuAction::StashSelection => self.open_stash_selection(),
            MenuAction::ApplyStash => self.open_apply_stash(),
            MenuAction::RenameStash => self.open_rename_stash(),
            MenuAction::DropStash => self.open_drop_stash(),
            MenuAction::Merge => self.open_merge(),
            MenuAction::CherryPick => self.cherry_pick_selected(),
            MenuAction::Revert => self.revert_selected(),
            MenuAction::Rebase => self.open_rebase(),
            MenuAction::RebaseToHead => {
                let selected = self.branches.selected_branch.clone();
                self.open_rebase_to_head((!selected.is_empty()).then_some(selected.as_str()));
            }
            MenuAction::BisectStart => self.open_bisect_start(),
            MenuAction::BisectGood => self.bisect_mark(true),
            MenuAction::BisectBad => self.bisect_mark(false),
            MenuAction::BisectReset => self.bisect_reset(),
            MenuAction::FastForwardMerge => self.open_fast_forward_branch(),
            MenuAction::ContinueSequence => self.continue_sequence(),
            MenuAction::AbortSequence => self.open_abort_merge(),
            MenuAction::CreateBranch => self.branches.branch_dialog_open = true,
            MenuAction::AddTag => self.open_tag_dialog(None),
            MenuAction::SwitchBranch => self.open_checkout_branch_menu(),
            MenuAction::RenameBranch => self.open_rename_branch(),
            MenuAction::SetTrackedBranch => self.open_set_tracked_branch(),
            MenuAction::StopTracking => self.open_stop_tracking(),
            MenuAction::Fetch => self.open_remote(crate::remotes::Operation::Fetch),
            MenuAction::FetchAll => self.run_fetch_all(),
            MenuAction::FetchMore => self.open_remote(crate::remotes::Operation::FetchMore),
            MenuAction::SetDepth => self.open_remote(crate::remotes::Operation::SetDepth),
            MenuAction::Pull => self.open_remote(crate::remotes::Operation::Pull),
            MenuAction::Synchronize => self.open_remote(crate::remotes::Operation::Sync),
            MenuAction::Push => self.open_remote(crate::remotes::Operation::Push),
            MenuAction::PushTo => self.open_push_to(),
            MenuAction::PushUpTo => {
                if let Some(hash) = self.push_up_to_commit() {
                    self.open_push_up_to(hash);
                }
            }
            MenuAction::QueryOpen | MenuAction::ToolsOpenFile => self.open_selected_query_file(),
            MenuAction::OpenInFileManager => self.open_selected_in_file_manager(),
            MenuAction::RevealInFileManager => self.reveal_selected_in_file_manager(),
            MenuAction::OpenInTerminal => self.open_selected_in_terminal(),
            MenuAction::OpenInVsCode => self.open_selected_in_vscode(),
            MenuAction::OpenInGitShell => self.open_selected_in_git_shell(),
            MenuAction::ToolsEdit => self.edit_selected_tool_file(),
            MenuAction::SetExecutableFlag => self.set_selected_executable_flag(true),
            MenuAction::UnsetExecutableFlag => self.set_selected_executable_flag(false),
            MenuAction::FormatPatch => self.open_tools_format_patch(),
            MenuAction::ApplyPatch => self.open_tools_apply_patch(),
            MenuAction::VerifyDatabase => self.run_verify_database(),
            MenuAction::GitVersion => self.run_git_version(),
            MenuAction::GitLfsVersion => self.run_git_lfs_version(),
            MenuAction::GitConfig => self.run_git_config(),
            MenuAction::ShowChanges => self.show_selected_changes(context),
            MenuAction::ReloadHistory => self.open_query_log(context),
            MenuAction::Blame => self.open_blame(context),
            MenuAction::Investigate => self.open_investigate(context),
            MenuAction::Preferences => self.open_settings(),
            MenuAction::Close | MenuAction::Exit => {
                context.send_viewport_cmd(eframe::egui::ViewportCommand::Close)
            }
            MenuAction::CheckForUpdates => self.open_check_for_updates(context),
            MenuAction::About => self.dialogs.about_dialog = true,
        }
        context.request_repaint();
    }
}

#[cfg(test)]
mod tests;
