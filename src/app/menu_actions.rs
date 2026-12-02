use super::{repositories, Action, RepositoryDialog, RepositoryJob, SannyGitApp};
use crate::theme::ThemeChoice;

impl SannyGitApp {
    pub fn menu_action_enabled(&self, action: crate::menu::MenuAction) -> bool {
        use crate::menu::MenuAction;
        match action {
            MenuAction::SubmoduleInitialize
            | MenuAction::SubmoduleSynchronize
            | MenuAction::SubmoduleAdd => self.menu_action_enabled(MenuAction::Submodules),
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
            | MenuAction::EditUserConfig => !self.busy(),
            MenuAction::CloseRepository
            | MenuAction::AddWorktree
            | MenuAction::Submodules
            | MenuAction::GitFlow
            | MenuAction::GitFlowConfigure
            | MenuAction::RepositorySettings
            | MenuAction::EditRepositoryConfig => {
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
            | MenuAction::Preferences
            | MenuAction::LightTheme
            | MenuAction::DarkTheme
            | MenuAction::MaximizeWindow
            | MenuAction::MinimizeWindow
            | MenuAction::FullScreen
            | MenuAction::Close
            | MenuAction::Exit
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
            MenuAction::CopyMessage => self.selected_history_commit().is_some(),
            MenuAction::CopyId => self
                .selected_history_commit()
                .is_some_and(|commit| !commit.hash.is_empty()),
            MenuAction::PreviousChange => self.can_step_change(-1),
            MenuAction::NextChange => self.can_step_change(1),
            MenuAction::ShowSubdirectoryFiles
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
            MenuAction::ShowIgnoredFiles => {
                !self.busy()
                    && self
                        .repository_list
                        .repositories
                        .get(self.repository_list.selected_repository)
                        .is_some()
            }
            MenuAction::Refresh | MenuAction::ReloadHistory => self.allows(Action::Refresh),
            MenuAction::Stage => self.selected_staging_allowed(true),
            MenuAction::Unstage => self.selected_staging_allowed(false),
            MenuAction::Commit => self.commit_blocker().is_none(),
            MenuAction::CreateBranch => {
                self.allows(Action::RefsCurrent) && self.branches.branch_head_exists
            }
            MenuAction::SwitchBranch => self.switch_branch_blocker().is_none(),
            MenuAction::RenameBranch => self
                .rename_branch_target_blocker(&self.branches.selected_branch)
                .is_none(),
            MenuAction::DeleteBranch => self.delete_branch_blocker().is_none(),
            MenuAction::PushTag => self.push_tag_blocker().is_none(),
            MenuAction::ManageRemotes => self.remote_allowed(),
            MenuAction::Discard => self.discard_blocker().is_none(),
            MenuAction::Stashes => self.stash_allowed(),
            MenuAction::Merge => self.merge_allowed(),
            MenuAction::Rebase => self.merge_allowed(),
            MenuAction::Fetch | MenuAction::Pull | MenuAction::Push => self.remote_allowed(),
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
            MenuAction::ShowSubdirectoryFiles => {
                Some(self.settings.preferences.show_subdirectory_files)
            }
            MenuAction::ShowUnversionedFiles => {
                Some(self.settings.preferences.show_unversioned_files)
            }
            MenuAction::ShowIgnoredFiles => Some(self.settings.preferences.show_ignored_files),
            MenuAction::ShowOnlyStagedFiles => Some(
                self.settings.preferences.changes_scope == crate::preferences::ChangesScope::Staged,
            ),
            MenuAction::ShowRenameSource => Some(self.settings.preferences.show_rename_source),
            MenuAction::FullScreen => {
                Some(context.input(|input| input.viewport().fullscreen.unwrap_or(false)))
            }
            _ => None,
        }
    }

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
            MenuAction::Open => self.repository_list.open_dialog = true,
            MenuAction::FilterFiles => {
                self.workspace.file_filter_open = true;
                let id = super::file_selection::changes_filter_id();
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
            MenuAction::CopyMessage => {
                if let Some(commit) = self.selected_history_commit() {
                    super::copy_to_clipboard(context, commit.message.clone());
                }
            }
            MenuAction::CopyId => {
                if let Some(commit) = self.selected_history_commit() {
                    context.copy_text(commit.hash.clone());
                }
            }
            MenuAction::PreviousChange => self.step_change(-1),
            MenuAction::NextChange => self.step_change(1),
            MenuAction::Refresh => self.refresh(),
            MenuAction::ShowToolbar => {
                self.settings.preferences.show_toolbar = !self.settings.preferences.show_toolbar;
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
            MenuAction::Commit => self.create_commit(),
            MenuAction::DeleteBranch => self.open_delete_branch(),
            MenuAction::PushTag => self.open_push_tag(),
            MenuAction::ManageRemotes => self.open_remote_manager(),
            MenuAction::Discard => self.open_discard(),
            MenuAction::Stashes => self.open_stashes(),
            MenuAction::Merge => self.open_merge(),
            MenuAction::Rebase => self.open_rebase(),
            MenuAction::CreateBranch => self.branches.branch_dialog_open = true,
            MenuAction::SwitchBranch => self.switch_branch(),
            MenuAction::RenameBranch => self.open_rename_branch(),
            MenuAction::Fetch => self.open_remote(crate::remotes::Operation::Fetch),
            MenuAction::Pull => self.open_remote(crate::remotes::Operation::Pull),
            MenuAction::Push => self.open_remote(crate::remotes::Operation::Push),
            MenuAction::ReloadHistory => self.reload_history(),
            MenuAction::Preferences => self.open_settings(),
            MenuAction::LightTheme => {
                self.settings.preferences.follow_system_theme = false;
                self.settings.theme = ThemeChoice::Light;
            }
            MenuAction::DarkTheme => {
                self.settings.preferences.follow_system_theme = false;
                self.settings.theme = ThemeChoice::Dark;
            }
            MenuAction::Close | MenuAction::Exit => {
                context.send_viewport_cmd(eframe::egui::ViewportCommand::Close)
            }
            MenuAction::About => self.dialogs.about_dialog = true,
        }
        context.request_repaint();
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
                let Some(action) = ShortcutBindings::menu_actions_with_shortcuts().find(|action| {
                    bindings.menu_action(*action).is_some_and(|shortcut| {
                        shortcut.logical_key == *key && modifiers.matches_exact(shortcut.modifiers)
                    })
                }) else {
                    return true;
                };
                if editing
                    && action != MenuAction::FullScreen
                    && !(action == MenuAction::Commit && commit_editor)
                {
                    return true;
                }
                if !repeat && selected.is_none() && self.menu_action_enabled(action) {
                    selected = Some(action);
                }
                false
            });
        });
        if let Some(action) = selected {
            self.handle_menu_action(action, context);
        }
    }
}
