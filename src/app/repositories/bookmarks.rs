use super::Dialog;
use crate::app::SannyGitApp;
use crate::{git, repository};

fn bookmark_label(name: &str) -> Result<&str, &'static str> {
    let name = name.trim();
    if name.is_empty() || name.len() > 128 || name.chars().any(char::is_control) {
        Err("Enter a name of 1–128 characters without line breaks.")
    } else {
        Ok(name)
    }
}

impl SannyGitApp {
    pub fn add_group(&mut self) {
        let name = self.manager.group_name.trim();
        if name.is_empty()
            || name.len() > 128
            || self
                .manager
                .preferences
                .groups
                .iter()
                .any(|g| g.name == name)
        {
            self.workspace.error = Some("Enter a unique group name (1–128 bytes).".into());
            return;
        }
        self.manager
            .preferences
            .groups
            .push(repository::RepositoryGroup {
                name: name.into(),
                paths: Vec::new(),
            });
        self.manager.preferences.selected_group = Some(name.into());
        self.manager.group_name.clear();
        self.manager.dialog = None;
        self.workspace.error = None;
        self.workspace.status = "Group added".into();
    }

    pub fn open_add_group(&mut self) {
        if self.busy() {
            return;
        }
        self.manager.group_name.clear();
        self.manager.group_rename_from = None;
        self.workspace.error = None;
        self.manager.dialog = Some(Dialog::Group);
    }

    pub fn open_rename_group(&mut self, name: String) {
        if self.busy()
            || !self
                .manager
                .preferences
                .groups
                .iter()
                .any(|group| group.name == name)
        {
            return;
        }
        self.manager.group_name = name.clone();
        self.manager.group_rename_from = Some(name);
        self.workspace.error = None;
        self.manager.dialog = Some(Dialog::RenameGroup);
    }

    pub fn confirm_rename_group(&mut self) {
        if self.busy() || self.manager.dialog != Some(Dialog::RenameGroup) {
            return;
        }
        let Some(from) = self.manager.group_rename_from.clone() else {
            return;
        };
        let name = match bookmark_label(&self.manager.group_name) {
            Ok(name) => name.to_owned(),
            Err(error) => {
                self.workspace.error = Some(error.into());
                return;
            }
        };
        if name != from
            && self
                .manager
                .preferences
                .groups
                .iter()
                .any(|group| group.name == name)
        {
            self.workspace.error = Some("Enter a unique group name (1–128 bytes).".into());
            return;
        }
        if let Some(group) = self
            .manager
            .preferences
            .groups
            .iter_mut()
            .find(|group| group.name == from)
        {
            group.name = name.clone();
        }
        if self.manager.preferences.selected_group.as_deref() == Some(from.as_str()) {
            self.manager.preferences.selected_group = Some(name);
        }
        self.manager.group_name.clear();
        self.manager.group_rename_from = None;
        self.manager.dialog = None;
        self.workspace.error = None;
        self.workspace.status = "Group renamed".into();
    }

    pub fn open_delete_group(&mut self, name: String) {
        if self.busy()
            || !self
                .manager
                .preferences
                .groups
                .iter()
                .any(|group| group.name == name)
        {
            return;
        }
        self.manager.group_rename_from = Some(name);
        self.workspace.error = None;
        self.manager.dialog = Some(Dialog::DeleteGroup);
    }

    pub fn confirm_delete_group(&mut self) {
        if self.busy() || self.manager.dialog != Some(Dialog::DeleteGroup) {
            return;
        }
        let Some(name) = self.manager.group_rename_from.take() else {
            return;
        };
        self.manager
            .preferences
            .groups
            .retain(|group| group.name != name);
        if self.manager.preferences.selected_group.as_deref() == Some(name.as_str()) {
            self.manager.preferences.selected_group = None;
        }
        self.manager.dialog = None;
        self.workspace.error = None;
        self.workspace.status = "Group deleted".into();
    }

    pub fn move_group(&mut self, name: &str, delta: isize) -> bool {
        if self.busy() || delta == 0 {
            return false;
        }
        let groups = &mut self.manager.preferences.groups;
        let Some(from) = groups.iter().position(|group| group.name == name) else {
            return false;
        };
        let Some(dest) = from.checked_add_signed(delta) else {
            return false;
        };
        if dest >= groups.len() || dest == from {
            return false;
        }
        let group = groups.remove(from);
        groups.insert(dest, group);
        self.workspace.error = None;
        self.workspace.status = "Group order updated".into();
        true
    }

    pub fn reorder_group(&mut self, name: &str, target: &str, before: bool) -> bool {
        if self.busy() || name == target {
            return false;
        }
        let groups = &mut self.manager.preferences.groups;
        let Some(from) = groups.iter().position(|group| group.name == name) else {
            return false;
        };
        let Some(target_at) = groups.iter().position(|group| group.name == target) else {
            return false;
        };
        let mut dest = if before { target_at } else { target_at + 1 };
        if from < dest {
            dest -= 1;
        }
        if from == dest {
            return false;
        }
        let group = groups.remove(from);
        groups.insert(dest, group);
        self.workspace.error = None;
        self.workspace.status = "Group order updated".into();
        true
    }

    pub fn toggle_favorite(&mut self, path: &str) {
        if !self
            .repository_list
            .repositories
            .iter()
            .any(|repository| repository::same_path(&repository.path, path))
        {
            return;
        }
        if let Some(index) = self
            .manager
            .preferences
            .favorites
            .iter()
            .position(|favorite| repository::same_path(favorite, path))
        {
            self.manager.preferences.favorites.remove(index);
            self.workspace.status = "Repository unmarked as a favorite".into();
        } else {
            self.manager.preferences.favorites.push(path.to_owned());
            self.workspace.status = "Repository marked as a favorite".into();
        }
    }

    pub fn open_rename_repository(&mut self, path: String) {
        if self.busy() {
            return;
        }
        let Some(repository) = self
            .repository_list
            .repositories
            .iter()
            .find(|repository| repository::same_path(&repository.path, &path))
        else {
            return;
        };
        self.manager.bookmark_name = self
            .manager
            .preferences
            .names
            .get(&path)
            .cloned()
            .unwrap_or_else(|| repository.name.clone());
        self.manager.repository_rename_path = Some(path);
        self.workspace.error = None;
        self.manager.dialog = Some(Dialog::RenameRepository);
    }

    pub fn confirm_rename_repository(&mut self) {
        if self.busy() || self.manager.dialog != Some(Dialog::RenameRepository) {
            return;
        }
        let Some(path) = self.manager.repository_rename_path.clone() else {
            return;
        };
        let name = match bookmark_label(&self.manager.bookmark_name) {
            Ok(name) => name.to_owned(),
            Err(error) => {
                self.workspace.error = Some(error.into());
                return;
            }
        };
        let Some(repository) = self
            .repository_list
            .repositories
            .iter_mut()
            .find(|repository| repository::same_path(&repository.path, &path))
        else {
            return;
        };
        repository.name.clone_from(&name);
        self.manager.preferences.names.insert(path, name);
        self.manager.bookmark_name.clear();
        self.manager.repository_rename_path = None;
        self.manager.dialog = None;
        self.workspace.error = None;
        self.workspace.status = "Repository renamed".into();
    }

    pub(crate) fn apply_bookmark_names(&mut self) {
        for repository in &mut self.repository_list.repositories {
            if let Some(name) = self.manager.preferences.names.get(&repository.path) {
                repository.name.clone_from(name);
            }
        }
    }

    pub fn assign_group(&mut self, path: &str, group: Option<String>) {
        for entry in &mut self.manager.preferences.groups {
            entry.paths.retain(|p| !repository::same_path(p, path));
        }
        if let Some(group) = group {
            if let Some(entry) = self
                .manager
                .preferences
                .groups
                .iter_mut()
                .find(|g| g.name == group)
            {
                entry.paths.push(path.into());
            }
        }
    }

    pub fn add_found_repositories(&mut self) {
        let paths: Vec<_> = self
            .manager
            .found
            .iter()
            .filter(|r| r.2)
            .map(|r| (r.0.clone(), r.1.clone()))
            .collect();
        for (name, path) in paths {
            if !self
                .repository_list
                .repositories
                .iter()
                .any(|r| repository::same_path(&r.path, &path))
            {
                self.repository_list
                    .repositories
                    .push(crate::models::Repository {
                        name,
                        path: path.clone(),
                    });
            }
            self.assign_group(&path, self.manager.preferences.selected_group.clone());
        }
        self.manager.dialog = None;
        self.workspace.error = None;
        self.workspace.status = "Repositories added".into();
    }

    pub fn request_remove_repository(&mut self, path: String) {
        if self.busy()
            || !self
                .repository_list
                .repositories
                .iter()
                .any(|r| repository::same_path(&r.path, &path))
        {
            return;
        }
        self.manager.repository_to_remove = Some(path);
        self.manager.dialog = Some(Dialog::RemoveRepository);
    }

    pub fn confirm_remove_repository(&mut self) {
        if self.busy() || self.manager.dialog != Some(Dialog::RemoveRepository) {
            return;
        }
        let Some(path) = self.manager.repository_to_remove.take() else {
            return;
        };
        self.manager.dialog = None;
        self.remove_listed_repository(&path);
    }

    pub(super) fn remove_listed_repository(&mut self, path: &str) {
        let Some(index) = self
            .repository_list
            .repositories
            .iter()
            .position(|r| repository::same_path(&r.path, path))
        else {
            return;
        };
        if self.repository_list.selected_repository == index {
            self.close_repository(true);
        } else if self.repository_list.selected_repository != usize::MAX
            && self.repository_list.selected_repository > index
        {
            self.repository_list.selected_repository -= 1;
        }
        self.repository_list.repositories.remove(index);
        self.clear_status_degraded(path);
        self.assign_group(path, None);
        self.manager
            .preferences
            .favorites
            .retain(|favorite| !repository::same_path(favorite, path));
        self.manager.preferences.names.remove(path);
        self.workspace.commit.commit_drafts.remove(path);
        self.manager.hosting.remove(path);
        self.manager.hosting_checked.remove(path);
        self.manager.repository_branches.remove(path);
        self.manager.repository_branch_generation.remove(path);
        self.manager.repository_branches_checked.remove(path);
        self.manager.preferences.branches.remove(path);
        self.manager.preferences.icons.remove(path);
        if self.manager.highlighted_repository.as_deref() == Some(path) {
            self.manager.highlighted_repository = None;
        }
        self.workspace.status = "Repository removed from the list".into();
    }

    pub fn close_repository(&mut self, discard_draft: bool) {
        if self.busy() {
            return;
        }
        if !discard_draft
            && ((!self.workspace.commit.message.is_empty()
                && self.workspace.commit.merge_default_message.as_ref()
                    != Some(&self.workspace.commit.message))
                || self
                    .workspace
                    .commit
                    .amend_draft
                    .as_ref()
                    .is_some_and(|draft| !draft.is_empty()))
        {
            self.manager.dialog = Some(Dialog::CloseRepository);
            return;
        }
        let closing = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .map(|repository| repository.path.clone());
        if let Some(path) = closing {
            self.publish_inactive_repository_status(&path);
            self.workspace.commit.commit_drafts.remove(&path);
        }
        self.workspace.commit.amend = false;
        self.workspace.commit.amend_head = None;
        self.workspace.commit.amend_draft = None;
        self.repository_list.open_dialog = false;
        self.repository_list.selected_repository = usize::MAX;
        self.close_tag_log();
        self.invalidate_view_reads();
        self.tracking.invalidate();
        self.workspace.selection.active = usize::MAX;
        self.diff_closed = false;
        self.workspace.selection.paths.clear();
        self.workspace.selection.anchor = None;
        self.branches.current_branch.clear();
        self.workspace.changes.clear();
        self.reset_for_repository_change();
        self.workspace.history.history_loading = false;
        self.workspace.history.history_pending = false;
        self.workspace.history.history_error = None;
        self.branches.current = false;
        self.branches.worker = None;
        self.branches.loading = false;
        self.branches.pending = false;
        self.branches.error = None;
        self.workspace.loaded_diff = None;
        self.workspace.diff_preview = None;
        self.set_view_current(false);
        self.workspace.commit.message.clear();
        self.workspace.commit.merge_default_message = None;
        self.workspace.merging = false;
        self.workspace.sequencing = git::Sequencing::None;
        self.workspace.bisect = None;
        self.rebase_progress = None;
        self.history_search.clear();
        self.workspace.bisect_message = None;
        self.workspace.error = None;
        self.workspace.status = "Ready".into();
    }
}
