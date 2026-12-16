use super::{conflict::WindowGeometry, tasks::TaskHandle, SannyGitApp};
use crate::{
    git::{
        self,
        blame::{BlameOptions, BlameResult},
    },
    models::ChangeKind,
};
use eframe::egui::Context;
use std::path::Path;

pub(crate) struct BlameWindow {
    pub root: String,
    pub path: String,
    pub revision: Option<String>,
    pub ignore_whitespace: bool,
    pub detect_moves: bool,
    pub filter: String,
    pub result: Option<BlameResult>,
    pub selected_line: Option<usize>,
    pub back_stack: Vec<(Option<String>, String)>,
    pub forward_stack: Vec<(Option<String>, String)>,
    pub initial_window_geometry: Option<WindowGeometry>,
    pub focused: bool,
    pub revealed: bool,
    pub pending: bool,
    reader: Option<TaskHandle<Result<BlameResult, String>>>,
}

impl BlameWindow {
    pub(crate) fn loading(&self) -> bool {
        self.pending || self.reader.is_some()
    }
}

impl SannyGitApp {
    pub(crate) fn query_tracked_file_target(&self) -> Option<(String, String)> {
        if self.blocks_reads()
            || !self.view_is_current()
            || self.workspace.selection.paths.len() > 1
        {
            return None;
        }
        let repo = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)?;
        if let Some((ref key, _)) = self.workspace.submodule_changes.selected {
            if let Some(entry) = self
                .workspace
                .submodule_changes
                .entries
                .iter()
                .find(|entry| &entry.key == key)
            {
                if !matches!(
                    entry.change.kind,
                    ChangeKind::Untracked | ChangeKind::Ignored
                ) {
                    let sub_root = Path::new(&repo.path)
                        .join(&entry.key.module)
                        .to_string_lossy()
                        .into_owned();
                    return Some((sub_root, entry.change.path.clone()));
                }
                return None;
            }
        }
        if let Some(index) = self.active_selected_change_index() {
            let change = &self.workspace.changes[index];
            if matches!(change.kind, ChangeKind::Untracked | ChangeKind::Ignored) {
                return None;
            }
            return Some((repo.path.clone(), change.path.clone()));
        }
        let path = self.workspace.selection.paths.first()?;
        if self.workspace.index_files.contains_key(path) {
            return Some((repo.path.clone(), path.clone()));
        }
        None
    }

    pub(crate) fn can_open_blame(&self) -> bool {
        self.query_tracked_file_target().is_some()
    }

    pub(crate) fn open_blame(&mut self, ctx: &Context) {
        let Some((root, path)) = self.query_tracked_file_target() else {
            return;
        };
        self.open_blame_for(ctx, root, path, None);
    }

    pub(crate) fn open_blame_for(
        &mut self,
        ctx: &Context,
        root: String,
        path: String,
        revision: Option<String>,
    ) {
        self.close_blame();
        self.dialogs.blame = Some(BlameWindow {
            root,
            path,
            revision,
            ignore_whitespace: false,
            detect_moves: true,
            filter: String::new(),
            result: None,
            selected_line: None,
            back_stack: Vec::new(),
            forward_stack: Vec::new(),
            initial_window_geometry: None,
            focused: false,
            revealed: false,
            pending: true,
            reader: None,
        });
        ctx.request_repaint();
    }

    pub(crate) fn blame_navigate(&mut self, revision: Option<String>, path: String) {
        let Some(window) = &mut self.dialogs.blame else {
            return;
        };
        let current = (window.revision.clone(), window.path.clone());
        window.back_stack.push(current);
        window.forward_stack.clear();
        window.revision = revision;
        window.path = path;
        window.selected_line = None;
        window.reader = None;
        window.pending = true;
    }

    pub(crate) fn blame_back(&mut self) {
        let Some(window) = &mut self.dialogs.blame else {
            return;
        };
        let Some((rev, path)) = window.back_stack.pop() else {
            return;
        };
        window
            .forward_stack
            .push((window.revision.clone(), window.path.clone()));
        window.revision = rev;
        window.path = path;
        window.selected_line = None;
        window.reader = None;
        window.pending = true;
    }

    pub(crate) fn blame_forward(&mut self) {
        let Some(window) = &mut self.dialogs.blame else {
            return;
        };
        let Some((rev, path)) = window.forward_stack.pop() else {
            return;
        };
        window
            .back_stack
            .push((window.revision.clone(), window.path.clone()));
        window.revision = rev;
        window.path = path;
        window.selected_line = None;
        window.reader = None;
        window.pending = true;
    }

    pub(crate) fn blame_reload(&mut self) {
        if let Some(window) = &mut self.dialogs.blame {
            window.reader = None;
            window.pending = true;
        }
    }

    pub(crate) fn close_blame(&mut self) {
        self.dialogs.blame = None;
    }

    pub(super) fn poll_blame(&mut self, ctx: &Context) {
        let can_read = !self.blocks_reads() && self.view_is_current();
        let Some(window) = &mut self.dialogs.blame else {
            return;
        };
        if !can_read {
            return;
        }
        if let Some(result) = TaskHandle::poll(&mut window.reader) {
            match result.and_then(|res| res) {
                Ok(blame) => {
                    window.result = Some(blame);
                    if window.selected_line.is_some_and(|idx| {
                        window.result.as_ref().is_none_or(|r| idx >= r.lines.len())
                    }) {
                        window.selected_line = None;
                    }
                }
                Err(error) => self.report_git_read_error(false, "blame", error),
            }
            return;
        }
        if !window.pending {
            return;
        }
        let root = window.root.clone();
        let path = window.path.clone();
        let options = BlameOptions {
            revision: window.revision.clone(),
            ignore_whitespace: window.ignore_whitespace,
            detect_moves: window.detect_moves,
        };
        let git = git::GitContext::new(self.settings.preferences.git_executable.clone());
        window.pending = false;
        match TaskHandle::spawn("sannygit-blame", Some(ctx.clone()), None, move |cancel| {
            git::blame::run_blame(&git.with_cancel(cancel), Path::new(&root), &path, &options)
        }) {
            Ok(reader) => window.reader = Some(reader),
            Err(error) => self.report_git_read_error(false, "blame", error.to_string()),
        }
    }
}

#[cfg(test)]
mod tests;
