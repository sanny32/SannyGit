use super::BranchAction;
use crate::app::SannyGitApp;
use crate::{branches, models::RefKind};

impl SannyGitApp {
    fn selected_branch_entry(&self) -> Option<&crate::models::BranchRef> {
        if self.branches.selected_ref_group.is_some()
            || self.branches.selected_stashes_group
            || self.branches.selected_stash.is_some()
        {
            return None;
        }
        self.branches
            .entries
            .iter()
            .find(|entry| entry.full_name == self.branches.selected_branch)
    }

    fn push_to_target(&self) -> Option<(RefKind, String)> {
        if self.branch_base_blocker().is_some() {
            return None;
        }
        if let Some(entry) = self.selected_branch_entry() {
            return Some((entry.kind, entry.full_name.clone()));
        }
        self.branches
            .entries
            .iter()
            .find(|entry| entry.kind == RefKind::Local && entry.current)
            .map(|entry| (entry.kind, entry.full_name.clone()))
    }

    pub fn can_push_to(&self) -> bool {
        self.push_to_target().is_some()
    }

    /// Pull and Push To from a remote node act on the checked-out local branch.
    pub fn current_branch_remote_ready(&self) -> bool {
        self.remote_allowed()
            && self.branch_base_blocker().is_none()
            && self
                .branches
                .entries
                .iter()
                .any(|entry| entry.kind == crate::models::RefKind::Local && entry.current)
    }

    pub fn open_push_to(&mut self) {
        match self.push_to_target() {
            Some((RefKind::Local, target)) => self.open_branch_action(
                target,
                BranchAction::PushLocal {
                    remote: String::new(),
                    custom: false,
                    destination: String::new(),
                    choose_destination: true,
                    force_with_lease: false,
                },
            ),
            Some((RefKind::Remote, target)) => self.open_branch_action(
                target,
                BranchAction::Push {
                    custom: false,
                    destination: String::new(),
                    force_with_lease: false,
                },
            ),
            Some((RefKind::Tag, _)) => self.open_push_tag(),
            None => {}
        }
    }

    fn local_reset_target(&self) -> Option<(bool, String)> {
        if !self.ref_reset_allowed() {
            return None;
        }
        if let Some(commit) = self.selected_history_commit() {
            if branches::is_commit_id(&commit.hash) {
                return Some((false, commit.hash.clone()));
            }
        }
        if let Some(entry) = self.selected_branch_entry() {
            return Some((true, entry.full_name.clone()));
        }
        branches::is_commit_id(&self.branches.head_commit)
            .then(|| (false, self.branches.head_commit.clone()))
    }

    pub fn can_reset_local(&self) -> bool {
        self.local_reset_target().is_some()
    }

    pub fn open_local_reset(&mut self, advanced: bool) {
        match (self.local_reset_target(), advanced) {
            (Some((true, target)), false) => self.open_ref_reset(target),
            (Some((true, target)), true) => self.open_advanced_ref_reset(target),
            (Some((false, target)), false) => self.open_commit_reset(target),
            (Some((false, target)), true) => self.open_advanced_commit_reset(target),
            (None, _) => {}
        }
    }

    pub fn can_checkout_branch_menu(&self) -> bool {
        (self.selected_branch_entry().is_some() && self.switch_branch_blocker().is_none())
            || self.selected_history_checkout_commit().is_some()
    }

    pub fn open_checkout_branch_menu(&mut self) {
        if self.selected_branch_entry().is_some() && self.switch_branch_blocker().is_none() {
            self.switch_branch();
        } else if let Some(commit) = self.selected_history_checkout_commit() {
            self.checkout_commit(commit);
        }
    }

    fn fast_forward_branch_target(&self) -> Option<String> {
        if !self.merge_allowed() {
            return None;
        }
        let entry = self.selected_branch_entry()?;
        (entry.kind == RefKind::Local && !entry.current).then(|| entry.full_name.clone())
    }

    pub fn can_fast_forward_branch(&self) -> bool {
        self.fast_forward_branch_target().is_some()
    }

    pub fn open_fast_forward_branch(&mut self) {
        if let Some(target) = self.fast_forward_branch_target() {
            self.open_fast_forward(target);
        }
    }

    pub fn can_rename_branch_menu(&self) -> bool {
        self.selected_branch_entry().is_some()
            && self
                .rename_branch_target_blocker(&self.branches.selected_branch)
                .is_none()
    }

    fn deletable_branch_menu_target(&self) -> Option<(RefKind, String)> {
        if self.branch_base_blocker().is_some() {
            return None;
        }
        let entry = self.selected_branch_entry()?;
        let allowed = match entry.kind {
            RefKind::Local => !entry.current && entry.worktree_path.is_none(),
            RefKind::Remote | RefKind::Tag => true,
        };
        allowed.then(|| (entry.kind, entry.full_name.clone()))
    }

    pub fn can_delete_branch_menu(&self) -> bool {
        self.deletable_branch_menu_target().is_some()
    }

    pub fn open_delete_branch_menu(&mut self) {
        match self.deletable_branch_menu_target() {
            Some((RefKind::Local, _)) => self.open_delete_branch(),
            Some((RefKind::Remote, target)) => {
                self.open_branch_action(target, BranchAction::Delete { also_remote: false })
            }
            Some((RefKind::Tag, _)) => self.open_delete_tag(),
            None => {}
        }
    }

    fn set_tracked_branch_target(&self) -> Option<String> {
        if self.branch_base_blocker().is_some()
            || !self
                .branches
                .entries
                .iter()
                .any(|entry| entry.kind == RefKind::Remote)
        {
            return None;
        }
        let entry = self.selected_branch_entry()?;
        (entry.kind == RefKind::Local).then(|| entry.full_name.clone())
    }

    pub fn can_set_tracked_branch(&self) -> bool {
        self.set_tracked_branch_target().is_some()
    }

    pub fn open_set_tracked_branch(&mut self) {
        if let Some(target) = self.set_tracked_branch_target() {
            self.open_branch_action(
                target,
                BranchAction::SetTracking {
                    upstream: String::new(),
                },
            );
        }
    }

    fn stop_tracking_target(&self) -> Option<String> {
        if self.branch_base_blocker().is_some() {
            return None;
        }
        let entry = self.selected_branch_entry()?;
        (entry.kind == RefKind::Local && entry.upstream.is_some()).then(|| entry.full_name.clone())
    }

    pub fn can_stop_tracking(&self) -> bool {
        self.stop_tracking_target().is_some()
    }

    pub fn open_stop_tracking(&mut self) {
        if let Some(target) = self.stop_tracking_target() {
            self.open_branch_action(target, BranchAction::StopTracking);
        }
    }
}
