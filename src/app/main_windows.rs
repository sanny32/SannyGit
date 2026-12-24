use std::ffi::OsStr;

use eframe::egui::{self, ViewportCommand, ViewportId};

use super::{conflict::WindowGeometry, SannyGitApp};
use crate::window_size::{self, WindowKind};

pub(crate) struct MainWindows {
    root: SannyGitApp,
    root_closed: bool,
    windows: Vec<MainWindow>,
    next_id: u64,
}

struct MainWindow {
    id: ViewportId,
    number: u64,
    startup_title: String,
    initial_geometry: WindowGeometry,
    revealed: bool,
    app: SannyGitApp,
}

impl MainWindows {
    pub(crate) fn new(root: SannyGitApp) -> Self {
        Self {
            root,
            root_closed: false,
            windows: Vec::new(),
            next_id: 1,
        }
    }

    fn add(&mut self, requests: Vec<(Option<String>, SannyGitApp, WindowGeometry)>) {
        for (path, mut app, initial_geometry) in requests {
            let number = self.next_id;
            let id = ViewportId::from_hash_of(("sannygit.main", number));
            self.next_id += 1;
            let startup_title = match path.as_deref() {
                Some(path) => crate::branding::main_window_title_for_path(Some(OsStr::new(path))),
                None => crate::branding::empty_window_title(self.next_id - 1),
            };
            if let Some(path) = path {
                app.open_repository(path);
            }
            self.windows.push(MainWindow {
                id,
                number,
                startup_title,
                initial_geometry,
                revealed: false,
                app,
            });
        }
    }

    fn sync_pending_clones(&mut self) -> bool {
        let root_clone = (!self.root_closed)
            .then(|| self.root.manager.pending_clone_path.clone())
            .flatten();
        let window_clones: Vec<Option<String>> = self
            .windows
            .iter()
            .map(|window| window.app.manager.pending_clone_path.clone())
            .collect();

        let mut changed = false;
        let root_external: Vec<String> = window_clones.iter().flatten().cloned().collect();
        if self.root.manager.external_pending_clones != root_external {
            self.root.manager.external_pending_clones = root_external;
            changed = true;
        }

        for (index, window) in self.windows.iter_mut().enumerate() {
            let mut external = Vec::new();
            if let Some(path) = &root_clone {
                external.push(path.clone());
            }
            for (other_index, path) in window_clones.iter().enumerate() {
                if other_index != index {
                    if let Some(path) = path {
                        if !external
                            .iter()
                            .any(|existing| crate::repository::same_path(existing, path))
                        {
                            external.push(path.clone());
                        }
                    }
                }
            }
            if window.app.manager.external_pending_clones != external {
                window.app.manager.external_pending_clones = external;
                changed = true;
            }
        }

        changed
    }
}

impl eframe::App for MainWindows {
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        self.root.clear_color(visuals)
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.sync_pending_clones();
        if !self.root_closed {
            self.root.window_ui(ui);
            let geometry = window_size::mirrored_geometry(
                ui.ctx(),
                &self.root.settings.window_sizes,
                WindowKind::MainWindow,
                crate::DEFAULT_WINDOW_SIZE,
                crate::MIN_WINDOW_SIZE,
                window_size::NEW_WINDOW_OFFSET,
            );
            let requests = self.root.take_window_requests(geometry);
            self.add(requests);
            if ui.input(|input| input.viewport().close_requested()) && !self.windows.is_empty() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                self.root_closed = true;
                self.root.stop_window();
            }
        }

        let mut requests = Vec::new();
        let drafts = &mut self.root.workspace.commit.commit_drafts;
        let root_window_sizes = &mut self.root.settings.window_sizes;
        self.windows.retain_mut(|window| {
            let mut builder = egui::ViewportBuilder::default()
                .with_title(&window.startup_title)
                .with_inner_size(window.initial_geometry.inner_size)
                .with_maximized(window.initial_geometry.maximized)
                .with_min_inner_size(crate::MIN_WINDOW_SIZE)
                .with_clamp_size_to_monitor_size(true)
                .with_taskbar(true);
            if let Some(position) = window.initial_geometry.outer_position {
                builder = builder.with_position(position);
            }
            ctx.show_viewport_immediate(window.id, builder, |ui, _| {
                if ui.input(|input| input.viewport().close_requested()) {
                    crate::theme::paint_native_background(ui, window.app.palette());
                    if window.revealed {
                        window_size::record(
                            ui.ctx(),
                            root_window_sizes,
                            WindowKind::MainWindow,
                            crate::MIN_WINDOW_SIZE,
                        );
                    }
                    window.app.copy_current_draft_to(drafts);
                    window.app.stop_window();
                    return false;
                }
                window.app.tasks.index_repaint = Some(ui.ctx().clone());
                ui.ctx().data_mut(|data| {
                    let id = crate::branding::empty_title_id(window.id);
                    if data.get_temp::<String>(id).is_none() {
                        data.insert_temp(id, crate::branding::empty_window_title(window.number));
                    }
                });
                window.app.window_ui(ui);
                if window.revealed {
                    window_size::record(
                        ui.ctx(),
                        root_window_sizes,
                        WindowKind::MainWindow,
                        crate::MIN_WINDOW_SIZE,
                    );
                } else {
                    window.revealed = true;
                }
                let geometry = window_size::mirrored_geometry(
                    ui.ctx(),
                    root_window_sizes,
                    WindowKind::MainWindow,
                    crate::DEFAULT_WINDOW_SIZE,
                    crate::MIN_WINDOW_SIZE,
                    window_size::NEW_WINDOW_OFFSET,
                );
                requests.extend(window.app.take_window_requests(geometry));
                true
            })
        });
        if !requests.is_empty() {
            self.add(requests);
            ctx.request_repaint();
        }
        if self.sync_pending_clones() {
            ctx.request_repaint();
        }
        if self.root_closed {
            if self.windows.is_empty() {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            } else {
                ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
            }
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let drafts = &mut self.root.workspace.commit.commit_drafts;
        for window in &mut self.windows {
            window.app.copy_current_draft_to(drafts);
        }
        self.root.save_window(storage);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.root.stop_window();
        for window in &mut self.windows {
            window.app.stop_window();
        }
    }
}

impl SannyGitApp {
    fn copy_current_draft_to(
        &mut self,
        drafts: &mut std::collections::BTreeMap<String, super::PersistedCommitDraft>,
    ) {
        self.remember_commit_draft();
        if let Some(path) = self.current_repo_path() {
            match self.workspace.commit.commit_drafts.get(path) {
                Some(draft) => {
                    drafts.insert(path.to_owned(), draft.clone());
                }
                None => {
                    drafts.remove(path);
                }
            }
        }
    }

    fn take_window_requests(
        &mut self,
        geometry: WindowGeometry,
    ) -> Vec<(Option<String>, Self, WindowGeometry)> {
        std::mem::take(&mut self.window_requests)
            .into_iter()
            .map(|path| {
                let mut app = Self::with_theme(self.settings.theme);
                app.settings.preferences = self.settings.preferences.clone();
                app.settings.interface_style = self.settings.interface_style;
                app.settings.llm_config = self.settings.llm_config.clone();
                app.settings.llm_models = self.settings.llm_models.clone();
                app.settings.skip_push_confirmation = self.settings.skip_push_confirmation;
                app.settings.window_sizes = self.settings.window_sizes.clone();
                app.settings.repository_llm_configs = self.settings.repository_llm_configs.clone();
                app.settings.repository_llm_instructions =
                    self.settings.repository_llm_instructions.clone();
                app.repository_list.repositories = self.repository_list.repositories.clone();
                app.manager.preferences = self.manager.preferences.clone();
                app.manager.external_pending_clones = self.pending_clone_paths();
                app.tracking.auto_fetch = self.tracking.auto_fetch;
                app.branches.last_reset_strategy = self.branches.last_reset_strategy;
                app.dialogs.welcome_pending = app.settings.preferences.show_welcome;
                app.workspace.commit.commit_drafts = self.workspace.commit.commit_drafts.clone();
                app.prefill_clone_parent();
                app.restore_repository_icons();
                app.restore_repository_branches();
                (path, app, geometry)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
