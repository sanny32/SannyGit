pub(super) mod actions;

use std::{
    path::Path,
    time::{Duration, Instant},
};

use eframe::egui::Context;

use super::{tasks::TaskHandle, Action, SannyGitApp, WorkerResult};
use crate::{
    git::GitContext,
    logging::{self, Category, Event, Level, Outcome},
    models::DiffPreview,
    preferences::ChangesScope,
    submodules::changes::{self, Entry, Key},
};

#[derive(Clone, Copy)]
pub(crate) enum SelectionGroup {
    Directory,
    Repository,
}

struct Read {
    entries: Vec<Entry>,
    preview: Option<Result<DiffPreview, String>>,
}

#[derive(Default)]
pub(crate) struct View {
    root: Option<String>,
    task: Option<TaskHandle<Result<Read, String>>>,
    last_read: Option<Instant>,
    options: (bool, bool),
    error: Option<String>,
    explicit_read: bool,
    index_refresh_pending: bool,
    pub(crate) entries: Vec<Entry>,
    pub(crate) selected: Option<(Key, ChangesScope)>,
    pub(crate) selection_group: Option<SelectionGroup>,
    pub(crate) preview: Option<DiffPreview>,
}

impl View {
    pub(super) fn next_wakeup(&self, focused: bool) -> Option<Instant> {
        // The task wakes the UI on completion, even if it runs past the deadline.
        if self.task.is_some() {
            return None;
        }
        let interval = Duration::from_secs(if focused { 3 } else { 30 });
        self.last_read.map(|last| last + interval)
    }
    fn read_soon(&mut self) {
        self.task = None;
        self.last_read = None;
    }

    fn finish_read(&mut self, error: Option<String>) -> Option<String> {
        let explicit = std::mem::take(&mut self.explicit_read);
        if error.is_some() && self.error != error {
            logging::emit(
                Event::new(
                    Level::Warn,
                    Category::Git,
                    "git.submodule_files_read_failed",
                )
                .repo_opt(self.root.as_deref())
                .outcome(Outcome::Err),
            );
        }
        self.error = error;
        self.error.as_ref().filter(|_| explicit).map(|error| {
            format!(
                "{}\n{error}",
                crate::i18n::tr_msg("Could not read submodule files")
            )
        })
    }
}

impl SannyGitApp {
    pub(crate) fn submodule_staging_allowed(&self, index: usize, stage: bool) -> bool {
        let view = &self.workspace.submodule_changes;
        self.allows(Action::MutateOpen)
            && !view.index_refresh_pending
            && view.root.as_deref() == self.current_repo_path()
            && view.entries.get(index).is_some_and(|entry| {
                self.submodule_file_visible(entry)
                    && entry.change.kind != crate::models::ChangeKind::Conflicted
                    && if stage {
                        entry.change.unstaged
                    } else {
                        entry.change.staged
                    }
            })
    }

    pub(crate) fn stage_submodule_file(&mut self, index: usize, stage: bool) {
        if !self.submodule_staging_allowed(index, stage) {
            return;
        }
        let Some(root) = self.current_repo_path().map(std::path::PathBuf::from) else {
            return;
        };
        let key = self.workspace.submodule_changes.entries[index].key.clone();
        if self.start_background_operation(move |git| WorkerResult::SubmoduleIndex {
            staged: stage,
            outcome: changes::set_staged(git, &root, &key, stage),
        }) {
            self.workspace.error = None;
            self.workspace.status = if stage {
                "Staging submodule file…"
            } else {
                "Unstaging submodule file…"
            }
            .into();
            self.workspace.submodule_changes.index_refresh_pending = true;
            self.refresh_submodule_files();
        }
    }

    pub(super) fn finish_submodule_index(&mut self, staged: bool, outcome: Result<(), String>) {
        self.refresh_submodule_files();
        self.workspace.working_tree.read_soon();
        match outcome {
            Ok(()) => {
                self.workspace.status = if staged {
                    "Submodule file staged"
                } else {
                    "Submodule file unstaged"
                }
                .into();
            }
            Err(error) => {
                self.workspace.status = "Operation failed".into();
                self.workspace.error = Some(error);
            }
        }
    }

    pub(crate) fn submodule_file_visible(&self, entry: &Entry) -> bool {
        self.settings.preferences.show_submodule_files
            && (self.settings.preferences.show_ignored_files
                || entry.change.kind != crate::models::ChangeKind::Ignored)
            && self.change_matches_display_path(&entry.change, &entry.display_path)
    }

    pub(crate) fn sync_submodule_file_selection(&mut self) {
        let view = &self.workspace.submodule_changes;
        let Some((key, side)) = &view.selected else {
            return;
        };
        let Some(entry) = view
            .entries
            .iter()
            .find(|entry| &entry.key == key)
            .filter(|entry| self.submodule_file_visible(entry))
        else {
            self.clear_submodule_file_selection();
            return;
        };
        let prefs = &self.settings.preferences;
        let scope = match (
            prefs.separate_working_tree_and_index,
            prefs.changes_scope,
            *side,
        ) {
            (false, _, _) => ChangesScope::All,
            (true, ChangesScope::All, ChangesScope::Staged) if !entry.change.staged => {
                ChangesScope::Unstaged
            }
            (true, ChangesScope::All, ChangesScope::Unstaged)
                if !entry.change.unstaged && entry.change.staged =>
            {
                ChangesScope::Staged
            }
            (true, ChangesScope::All, ChangesScope::All) => {
                if !entry.change.staged || entry.change.unstaged {
                    ChangesScope::Unstaged
                } else {
                    ChangesScope::Staged
                }
            }
            (true, ChangesScope::All, current) => current,
            (true, filter, _) => filter,
        };
        if scope != *side {
            self.workspace.submodule_changes.selected = Some((key.clone(), scope));
        }
    }

    pub(crate) fn select_submodule_group(
        &mut self,
        index: usize,
        scope: ChangesScope,
        directory_only: bool,
        ctx: &Context,
    ) {
        self.select_submodule_file(index, scope, ctx);
        self.workspace.submodule_changes.selection_group = Some(if directory_only {
            SelectionGroup::Directory
        } else {
            SelectionGroup::Repository
        });
    }

    pub(crate) fn submodule_row_selected(&self, entry: &Entry, scope: ChangesScope) -> bool {
        let view = &self.workspace.submodule_changes;
        view.selected.as_ref().is_some_and(|(key, selected_scope)| {
            if key.module != entry.key.module || *selected_scope != scope {
                return false;
            }
            match view.selection_group {
                None => key == &entry.key,
                Some(SelectionGroup::Repository) => true,
                Some(SelectionGroup::Directory) => Path::new(&key.path)
                    .parent()
                    .is_some_and(|directory| Path::new(&entry.key.path).starts_with(directory)),
            }
        })
    }

    pub(crate) fn show_submodule_changes(
        &mut self,
        index: usize,
        scope: ChangesScope,
        ctx: &Context,
    ) {
        if self.blocks_reads()
            || self
                .workspace
                .submodule_changes
                .entries
                .get(index)
                .is_none()
        {
            return;
        }
        self.select_submodule_file(index, scope, ctx);
        let view = &mut self.workspace.submodule_changes;
        view.explicit_read = true;
        view.read_soon();
        self.open_submodule_changes_editor(ctx, index);
    }

    pub(crate) fn select_submodule_file(
        &mut self,
        index: usize,
        scope: ChangesScope,
        ctx: &Context,
    ) {
        let view = &mut self.workspace.submodule_changes;
        let Some(entry) = view.entries.get(index) else {
            return;
        };
        let selection = (entry.key.clone(), scope);
        view.selection_group = None;
        if view.selected.as_ref() != Some(&selection) {
            let same_file = view
                .selected
                .as_ref()
                .is_some_and(|(key, _)| key == &selection.0);
            view.selected = Some(selection);
            if !same_file {
                view.preview = None;
                view.explicit_read = true;
                view.read_soon();
            }
        }
        self.workspace.selection = Default::default();
        self.workspace.clear_diff_selection();
        ctx.request_repaint();
    }

    pub(crate) fn clear_submodule_file_selection(&mut self) {
        let view = &mut self.workspace.submodule_changes;
        view.selection_group = None;
        if view.selected.take().is_some() {
            view.preview = None;
            view.explicit_read = false;
            view.read_soon();
        }
    }

    pub(super) fn request_submodule_refresh(&mut self) {
        self.workspace.submodule_changes.explicit_read = true;
        self.refresh_submodule_files();
    }

    pub(super) fn refresh_submodule_files(&mut self) {
        self.workspace.submodule_changes.read_soon();
    }

    pub(super) fn update_submodule_files(&mut self, ctx: &Context) {
        let root = self
            .settings
            .preferences
            .show_submodule_files
            .then(|| self.current_repo_path().map(str::to_owned))
            .flatten();
        let blocked = self.blocks_reads();
        let options = (
            self.settings.preferences.show_ignored_files,
            self.settings.preferences.diff_ignore_whitespace,
        );
        let view = &mut self.workspace.submodule_changes;
        if view.root != root {
            *view = View {
                explicit_read: view.root.is_none() && view.explicit_read,
                root,
                ..View::default()
            };
        }
        if view.root.is_none() {
            return;
        }
        if view.selected.is_some() {
            self.workspace.selection = Default::default();
        }
        if blocked {
            if view.task.is_some() {
                view.read_soon();
            }
            return;
        }
        if view.options != options {
            view.options = options;
            view.read_soon();
        }
        if let Some(result) = TaskHandle::poll(&mut view.task) {
            view.index_refresh_pending = false;
            let result = result.and_then(|result| result);
            let error = match result {
                Ok(read) => {
                    view.entries = read.entries;
                    if let Some((key, _)) = &view.selected {
                        if !view.entries.iter().any(|entry| &entry.key == key) {
                            view.selected = None;
                            view.preview = None;
                        }
                    }
                    match read.preview {
                        Some(Ok(preview)) => {
                            view.preview = Some(preview);
                            None
                        }
                        Some(Err(error)) => Some(error),
                        None => None,
                    }
                }
                Err(error) => Some(error),
            };
            if let Some(error) = view.finish_read(error) {
                self.workspace.error = Some(error);
            }
            ctx.request_repaint();
        }
        let focused = ctx.input(|input| input.viewport().focused.unwrap_or(true));
        if view.task.is_some()
            || view
                .next_wakeup(focused)
                .is_some_and(|next| Instant::now() < next)
        {
            return;
        }
        let Some(root) = view.root.clone() else {
            return;
        };
        let selected = view.selected.as_ref().map(|(key, _)| key.clone());
        let git = GitContext::from_preferences(&self.settings.preferences);
        view.last_read = Some(Instant::now());
        match TaskHandle::spawn(
            "sannygit-submodule-files",
            Some(ctx.clone()),
            None,
            move |cancel| {
                let git = git.with_cancel(cancel);
                let root = Path::new(&root);
                let entries = changes::read(&git, root, options.0)?;
                let preview = selected.and_then(|key| {
                    entries
                        .iter()
                        .find(|entry| entry.key == key)
                        .map(|entry| changes::diff(&git, root, entry, options.1))
                });
                Ok(Read { entries, preview })
            },
        ) {
            Ok(task) => view.task = Some(task),
            Err(error) => {
                view.index_refresh_pending = false;
                if let Some(error) = view.finish_read(Some(error.to_string())) {
                    self.workspace.error = Some(error);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
