use super::{conflict::WindowGeometry, tasks::TaskHandle, SannyGitApp};
use crate::git::{self, index_editor::Versions};
use eframe::egui::Context;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Layout {
    HeadIndex,
    #[default]
    ThreeWay,
    IndexWorktree,
}

impl Layout {
    pub(crate) fn columns(self) -> &'static [usize] {
        match self {
            Self::HeadIndex => &[0, 1],
            Self::ThreeWay => &[0, 1, 2],
            Self::IndexWorktree => &[1, 2],
        }
    }

    pub(crate) fn shows_pair(self, pair: usize) -> bool {
        match self {
            Self::HeadIndex => pair == 0,
            Self::ThreeWay => true,
            Self::IndexWorktree => pair == 1,
        }
    }
}

pub(crate) struct Editor {
    pub path: String,
    pub versions: Option<Versions>,
    pub changes: bool,
    pub layout: Layout,
    pub selected_block: Option<usize>,
    pub reveal_selected: bool,
    pub scroll_y: f32,
    pub initial_window_geometry: Option<WindowGeometry>,
    pub reviewing_discard: bool,
    pub focused: bool,
    pub revealed: bool,
    pub pending: bool,
    owner_root: String,
    root: String,
    automatic_read: bool,
    reader: Option<TaskHandle<Result<Versions, String>>>,
}

impl Editor {
    pub(crate) fn loading(&self) -> bool {
        self.pending || self.reader.is_some()
    }
}

impl SannyGitApp {
    fn index_editor_target(&self) -> Option<&str> {
        if self.blocks_reads()
            || !self.view_is_current()
            || self.workspace.selection.paths.len() > 1
        {
            return None;
        }
        self.repository_list
            .repositories
            .get(self.repository_list.selected_repository)?;
        if let Some(index) = self.active_selected_change_index() {
            return Some(&self.workspace.changes[index].path);
        }
        let path = self.workspace.selection.paths.first()?;
        self.workspace
            .index_files
            .contains_key(path)
            .then_some(path.as_str())
    }

    pub(crate) fn can_open_index_editor(&self) -> bool {
        self.index_editor_target().is_some()
    }

    pub(crate) fn open_index_editor(&mut self, ctx: &Context) {
        let Some(path) = self.index_editor_target().map(str::to_owned) else {
            return;
        };
        let root = self.repository_list.repositories[self.repository_list.selected_repository]
            .path
            .clone();
        self.open_editor_window(ctx, root.clone(), root, path, false, Layout::default());
    }

    pub(crate) fn open_changes_editor(&mut self, ctx: &Context, index: usize) {
        if self.blocks_reads() {
            return;
        }
        let Some(repo) = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
        else {
            return;
        };
        let Some(change) = self.workspace.changes.get(index) else {
            return;
        };
        let layout = if change.staged && !change.unstaged {
            Layout::HeadIndex
        } else {
            Layout::IndexWorktree
        };
        let root = repo.path.clone();
        let path = change.path.clone();
        self.open_editor_window(ctx, root.clone(), root, path, true, layout);
    }

    pub(crate) fn open_submodule_changes_editor(&mut self, ctx: &Context, index: usize) {
        if self.blocks_reads() {
            return;
        }
        let Some(repo) = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
        else {
            return;
        };
        let Some(entry) = self.workspace.submodule_changes.entries.get(index) else {
            return;
        };
        let layout = if entry.change.staged && !entry.change.unstaged {
            Layout::HeadIndex
        } else {
            Layout::IndexWorktree
        };
        let owner_root = repo.path.clone();
        let sub_root = Path::new(&owner_root)
            .join(&entry.key.module)
            .to_string_lossy()
            .into_owned();
        let path = entry.key.path.clone();
        self.open_editor_window(ctx, owner_root, sub_root, path, false, layout);
    }

    fn open_editor_window(
        &mut self,
        ctx: &Context,
        owner_root: String,
        root: String,
        path: String,
        changes: bool,
        layout: Layout,
    ) {
        let was_open = self.dialogs.index_editor.is_some();
        self.close_index_editor();
        self.dialogs.index_editor = Some(Editor {
            path,
            owner_root,
            root,
            versions: None,
            changes,
            layout,
            selected_block: None,
            reveal_selected: false,
            scroll_y: 0.0,
            initial_window_geometry: None,
            reviewing_discard: false,
            focused: false,
            revealed: false,
            pending: true,
            automatic_read: false,
            reader: None,
        });
        if was_open && !ctx.embed_viewports() {
            ctx.send_viewport_cmd_to(
                crate::branding::dialog_viewport(ctx, "sannygit.index_editor"),
                eframe::egui::ViewportCommand::Focus,
            );
        }
        ctx.request_repaint();
    }

    pub(crate) fn close_index_editor(&mut self) {
        if self
            .dialogs
            .index_editor
            .take()
            .is_some_and(|editor| editor.reviewing_discard)
        {
            self.dialogs.diff_discard = None;
        }
    }

    pub(crate) fn refresh_index_editor(&mut self) {
        self.queue_index_editor_read(false);
    }

    pub(super) fn queue_index_editor_read(&mut self, automatic: bool) {
        if let Some(editor) = &mut self.dialogs.index_editor {
            editor.automatic_read = automatic && (!editor.loading() || editor.automatic_read);
            editor.reader = None;
            editor.pending = true;
        }
    }

    pub(super) fn poll_index_editor(&mut self, ctx: &Context) {
        let can_read = !self.blocks_reads() && self.view_is_current();
        let Some(editor) = &mut self.dialogs.index_editor else {
            return;
        };
        if !self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .is_some_and(|repo| crate::repository::same_path(&repo.path, &editor.owner_root))
        {
            self.close_index_editor();
            return;
        }
        if !can_read {
            return;
        }
        let automatic = editor.automatic_read;
        if let Some(result) = TaskHandle::poll(&mut editor.reader) {
            match result.and_then(|result| result) {
                Ok(versions) => {
                    editor.versions = Some(versions);
                    editor.selected_block = None;
                }
                Err(error) => self.report_git_read_error(automatic, "index editor", error),
            }
            return;
        }
        if !editor.pending {
            return;
        }
        let root = editor.root.clone();
        let path = editor.path.clone();
        let head = self.branches.head_commit.clone();
        let head_path = self
            .workspace
            .changes
            .iter()
            .find(|change| change.path == path && change.staged)
            .and_then(|change| change.original_path.clone())
            .unwrap_or_else(|| path.clone());
        let git = git::GitContext::new(self.settings.preferences.git_executable.clone());
        editor.pending = false;
        match TaskHandle::spawn(
            "sannygit-index-editor",
            Some(ctx.clone()),
            None,
            move |cancel| {
                git::index_editor::read(
                    &git.with_cancel(cancel),
                    Path::new(&root),
                    &head,
                    &head_path,
                    &path,
                )
            },
        ) {
            Ok(reader) => editor.reader = Some(reader),
            Err(error) => self.report_git_read_error(automatic, "index editor", error.to_string()),
        }
    }
}

#[cfg(test)]
mod tests;
