use super::{conflict::WindowGeometry, tasks::TaskHandle, SannyGitApp};
use crate::{git, models::RefKind};
use eframe::egui::Context;
use std::{collections::BTreeSet, path::Path};

pub(crate) struct StandardWindow {
    pub my_history_only: bool,
    pub filter: String,
    pub user_name: String,
    pub user_email: String,
    pub favorite_branches: BTreeSet<String>,
    pub selected_commit: Option<String>,
    pub initial_window_geometry: Option<WindowGeometry>,
    pub focused: bool,
    pub revealed: bool,
    identity_reader: Option<TaskHandle<(String, String)>>,
}

impl StandardWindow {
    pub(crate) fn matches_me(&self, author: &str, email: &str) -> bool {
        if !self.my_history_only {
            return true;
        }
        if self.user_name.is_empty() && self.user_email.is_empty() {
            return true;
        }
        (!self.user_email.is_empty() && email.eq_ignore_ascii_case(&self.user_email))
            || (!self.user_name.is_empty() && author.eq_ignore_ascii_case(&self.user_name))
    }
}

impl SannyGitApp {
    pub(crate) fn can_open_standard_window(&self) -> bool {
        self.current_repo_path().is_some()
    }

    pub(crate) fn open_standard_window(&mut self, ctx: &Context) {
        let Some(root) = self.current_repo_path().map(str::to_owned) else {
            return;
        };
        let mut defaults = BTreeSet::new();
        for entry in &self.branches.entries {
            if entry.kind == RefKind::Local
                && (entry.current || matches!(entry.name.as_str(), "main" | "master" | "develop"))
            {
                defaults.insert(entry.name.clone());
            }
        }
        let git = git::GitContext::new(self.settings.preferences.git_executable.clone());
        let root_clone = root.clone();
        let identity_reader = TaskHandle::spawn(
            "sannygit-standard-identity",
            Some(ctx.clone()),
            None,
            move |_| {
                let path = Path::new(&root_clone);
                let name = git::run(&git, path, &["config", "user.name"])
                    .ok()
                    .map(|b| String::from_utf8_lossy(&b).trim().to_owned())
                    .unwrap_or_default();
                let email = git::run(&git, path, &["config", "user.email"])
                    .ok()
                    .map(|b| String::from_utf8_lossy(&b).trim().to_owned())
                    .unwrap_or_default();
                (name, email)
            },
        )
        .ok();
        self.dialogs.standard_window = Some(StandardWindow {
            my_history_only: true,
            filter: String::new(),
            user_name: String::new(),
            user_email: String::new(),
            favorite_branches: defaults,
            selected_commit: None,
            initial_window_geometry: None,
            focused: false,
            revealed: false,
            identity_reader,
        });
        ctx.request_repaint();
    }

    pub(crate) fn close_standard_window(&mut self) {
        self.dialogs.standard_window = None;
    }

    pub(crate) fn standard_main_branch(&self) -> Option<String> {
        let current = self.current_branch_name().unwrap_or_default();
        for candidate in ["main", "master", "develop"] {
            if candidate != current
                && self
                    .branches
                    .entries
                    .iter()
                    .any(|b| b.kind == RefKind::Local && b.name == candidate)
            {
                return Some(candidate.to_owned());
            }
        }
        None
    }

    pub(super) fn poll_standard_window(&mut self) {
        let Some(window) = &mut self.dialogs.standard_window else {
            return;
        };
        if let Some(Ok((name, email))) = TaskHandle::poll(&mut window.identity_reader) {
            window.user_name = name;
            window.user_email = email;
        }
    }
}
