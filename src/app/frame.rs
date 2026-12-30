use std::{path::PathBuf, sync::atomic::Ordering};

use super::{Action, SannyGitApp};
use crate::{logging, theme::ThemeChoice, ui};

impl eframe::App for SannyGitApp {
    fn clear_color(&self, _visuals: &eframe::egui::Visuals) -> [f32; 4] {
        self.palette().background.to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {
        self.window_ui(ui);
    }

    fn on_exit(
        &mut self,
        #[cfg(any(target_os = "linux", target_os = "windows"))] _gl: Option<&eframe::glow::Context>,
    ) {
        #[cfg(target_os = "linux")]
        crate::native_window::shutdown();
        self.stop_window();
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.save_window(storage);
    }
}

impl SannyGitApp {
    pub(super) fn window_ui(&mut self, ui: &mut eframe::egui::Ui) {
        if self.tasks.index_repaint.is_none() {
            self.tasks.index_repaint = Some(ui.ctx().clone());
        }
        crate::i18n::activate(self.settings.preferences.language);
        self.settings.llm_models.update();
        if self.settings.preferences.follow_system_theme {
            self.settings.theme = ThemeChoice::from_system(ui.ctx(), self.settings.theme);
        }
        if self.settings.applied_interface_style != self.settings.interface_style {
            self.settings.interface_style.apply(ui.ctx());
            crate::render_mode::apply_style(ui.ctx());
            self.settings.applied_interface_style = self.settings.interface_style;
        }
        crate::theme::typography::apply(ui.ctx(), self.settings.preferences.ui_font_size);
        self.settings
            .theme
            .select(ui.ctx(), self.settings.preferences.follow_system_theme);
        ui.set_style(ui.ctx().global_style());
        self.poll_worker();
        self.poll_trust_cert();
        self.poll_conflict_ai();
        self.poll_tag_suggestion();
        self.poll_ai_assistant();
        self.poll_history_search();
        self.refresh_visible_subscription_session(ui.ctx());
        self.poll_refs();
        self.poll_tag_message(ui.ctx());
        self.poll_tag_patch();
        self.poll_view_reads();
        self.finish_startup();
        self.poll_working_tree();
        self.update_submodule_files(ui.ctx());
        self.run_submodule_file_action(ui.ctx());
        self.poll_index_editor(ui.ctx());
        self.poll_blame(ui.ctx());
        self.poll_investigate(ui.ctx());
        self.poll_review_board(ui.ctx());
        self.poll_hosting_connection_test();
        self.poll_standard_window();
        self.maybe_start_auto_update_check(ui.ctx());
        self.poll_updates(ui.ctx());
        self.update_repository_hosting(ui.ctx());
        self.update_repository_branches(ui.ctx());
        self.update_worktree_availability(ui.ctx());
        self.update_gitflow_availability(ui.ctx());
        self.update_lfs_availability(ui.ctx());
        self.update_subtree_availability(ui.ctx());
        let root = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .map(|r| PathBuf::from(&r.path));
        let allow_tracking = !self.busy()
            && !self.branches.pending
            && !self.branches.loading
            && !self.workspace.history.history_pending
            && !self.workspace.history.history_loading
            && self.view_is_current()
            && !self.tracking_blocked_by_dialog();
        let git_context = crate::git::GitContext::from_preferences(&self.settings.preferences);
        let tracking_recovered = self.tracking.update(
            root,
            allow_tracking,
            self.allows(Action::MutateCurrent),
            &git_context,
            ui.ctx(),
        );
        if !self.tracking.recount_pending() {
            if let Some(status) = self.tracking.status.clone() {
                if let Some(path) = self.current_repo_path().map(str::to_owned) {
                    self.inactive_tracking.remember(&path, status);
                }
            }
        }
        let repository_paths: Vec<String> = self
            .repository_list
            .repositories
            .iter()
            .map(|r| r.path.clone())
            .collect();
        let active_path = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .map(|r| r.path.as_str());
        self.inactive_tracking.update(
            &repository_paths,
            active_path,
            self.settings.preferences.auto_fetch_inactive_repositories,
            allow_tracking,
            &git_context,
            ui.ctx(),
        );
        if tracking_recovered {
            if let Some(path) = self.current_repo_path().map(str::to_owned) {
                self.clear_status_degraded(&path);
            }
        }
        if self.tracking.refs_changed {
            self.tracking.refs_changed = false;
            self.queue_refs_reload(true);
            self.branches.current = false;
            if self.workspace.history.history_all_branches {
                self.queue_history_read(true);
            }
        }
        #[cfg(target_os = "macos")]
        {
            let actions = self
                .native_menu
                .as_ref()
                .map_or_else(Vec::new, |menu| menu.take_actions());
            for action in actions {
                if !ui::handle_native_journal_action(ui.ctx(), self, action) {
                    self.handle_menu_action(action, ui.ctx());
                }
            }
        }
        ui::handle_journal_shortcut(ui.ctx(), self);
        #[cfg(not(target_os = "macos"))]
        self.handle_shortcuts(ui.ctx());
        ui::handle_branch_shortcuts(ui.ctx(), self);
        ui::show(ui, self);
        self.load_ref_pending();
        self.load_pending_stashes();
        self.load_selected_diff(ui.ctx());
        self.load_refs();
        self.load_history();
        self.load_commit_preview();
        if self.workspace.tag_log.is_some() {
            self.with_history_window(|app| {
                app.load_history();
                app.load_commit_preview();
            });
        }
        self.check_working_tree(ui.ctx());
        #[cfg(target_os = "macos")]
        {
            let language = self.settings.preferences.language;
            if let Some(menu) = &mut self.native_menu {
                menu.update_language(language);
            }
            if let Some(menu) = &self.native_menu {
                menu.update_enabled(
                    |action| self.menu_action_enabled(action),
                    |action| self.review_blocker(action),
                );
                menu.update_checked(|action| self.menu_action_checked(action, ui.ctx()));
            }
        }
        let repository = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository);
        // Keep the launch-path caption while the initial repository is loading.
        if repository.is_some() || !self.busy() {
            if let Err(error) = crate::branding::sync_main_window_title(ui.ctx(), repository) {
                self.workspace.error = Some(error.to_string());
            }
        }
        #[cfg(target_os = "windows")]
        if let Err(error) = crate::native_window::finish_first_presentation(ui.ctx()) {
            self.workspace.error = Some(error.to_string());
        }
        if let Some(delay) =
            self.next_idle_repaint_after(ui.ctx(), &repository_paths, allow_tracking)
        {
            ui.ctx().request_repaint_after(delay);
        }
    }

    pub(super) fn next_idle_repaint_after(
        &self,
        ctx: &eframe::egui::Context,
        repository_paths: &[String],
        allow_tracking: bool,
    ) -> Option<std::time::Duration> {
        let now = std::time::Instant::now();
        let focused = ctx.input(|input| input.viewport().focused).unwrap_or(true);
        let mut earliest: Option<std::time::Instant> = None;
        let mut consider = |instant: std::time::Instant| {
            earliest = Some(match earliest {
                Some(current) => current.min(instant),
                None => instant,
            });
        };
        let active_path = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .map(|r| r.path.as_str());
        if active_path.is_some() && !self.blocks_reads() {
            if let Some(next) = self
                .workspace
                .working_tree
                .next_read(self.view_is_current())
            {
                consider(next);
            }
            if let Some(next) = self.workspace.submodule_changes.next_wakeup(focused) {
                consider(next);
            }
        }
        if allow_tracking {
            if let Some(next) = self.tracking.next_wakeup() {
                consider(next);
            }
            if let Some(next) = self.inactive_tracking.next_wakeup(
                repository_paths,
                active_path,
                self.settings.preferences.auto_fetch_inactive_repositories,
            ) {
                consider(next);
            }
        }
        if let Some(next) = self.next_repository_branches_wakeup(focused) {
            consider(next);
        }
        earliest.map(|instant| {
            instant
                .saturating_duration_since(now)
                .max(std::time::Duration::from_millis(250))
        })
    }

    pub(super) fn stop_window(&mut self) {
        self.close_tag_log();
        if let Some(cancel) = &self.workspace.commit.generation_cancel {
            cancel.store(true, Ordering::Relaxed);
        }
        if let Some(worker) = self.tasks.conflict_ai_worker.take() {
            worker.cancel();
        }
        if self.branches.suggesting_tag {
            self.cancel_tag_suggestion();
        }
        if let Some(cancel) = &self.workspace.history.history_session.cancel {
            crate::git::signal_cancel(cancel);
        }
        self.tracking.cancel();
        self.inactive_tracking.cancel();
        if let Some(cancel) = &self.manager.cancel {
            crate::git::signal_cancel(cancel);
            if let Some(receiver) = &self.tasks.worker {
                let _ = receiver.recv_timeout(std::time::Duration::from_secs(3));
            }
        }
    }

    pub(super) fn save_window(&mut self, storage: &mut dyn eframe::Storage) {
        #[cfg(target_os = "windows")]
        if let Some(ctx) = &self.tasks.index_repaint {
            crate::native_window::save_placement(ctx, storage);
        }
        if self.settings.persistence_load_failed {
            return;
        }
        self.remember_commit_draft();
        self.settings.llm_models.update();
        if let Err(error) = crate::persistence::save(self, storage) {
            logging::emit(
                logging::Event::new(
                    logging::Level::Error,
                    logging::Category::Persistence,
                    "persistence.save_failed",
                )
                .outcome(logging::Outcome::Err)
                .detail(&error),
            );
            if !self.workspace.error_dialogs.pending.contains(&error) {
                self.workspace.error_dialogs.pending.push_back(error);
            }
            if let Some(ctx) = &self.tasks.index_repaint {
                ctx.request_repaint();
            }
        }
    }
}

impl SannyGitApp {
    pub(crate) fn persistable_state(&self) -> crate::persistence::Loaded {
        let paths: Vec<String> = self
            .repository_list
            .repositories
            .iter()
            .map(|repo| repo.path.clone())
            .collect();
        let active = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .map(|repo| repo.path.clone());
        crate::persistence::Loaded {
            preferences: self.settings.preferences.clone(),
            saved_theme: Some(self.settings.theme),
            interface_style: self.settings.interface_style,
            skip_push_confirmation: self.settings.skip_push_confirmation,
            auto_fetch: self.tracking.auto_fetch,
            reset_strategy: self.branches.last_reset_strategy,
            llm_config: self.settings.llm_config.clone(),
            repository_llm_configs: self.settings.repository_llm_configs.clone(),
            repository_llm_instructions: self.settings.repository_llm_instructions.clone(),
            llm_models: self.settings.llm_models.clone(),
            llm_usage: self.settings.llm_usage.clone(),
            repository_paths: paths,
            repository_preferences: self.manager.preferences.clone(),
            active_repository: active,
            commit_drafts: self.workspace.commit.commit_drafts.clone(),
            window_sizes: self.settings.window_sizes.clone(),
        }
    }
}

#[cfg(test)]
mod tests;
