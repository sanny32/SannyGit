mod actions;
mod dialogs;
mod results;

use super::{SannyGitApp, WorkerResult};
use crate::app::tasks::TaskHandle;
#[cfg(test)]
use crate::git;
use crate::{branches, models::RefKind, remote_config, remotes};

#[derive(Default)]
pub struct RemoteEditor {
    pub snapshot: Option<remote_config::Snapshot>,
    pub current: bool,
    pub selected: Option<String>,
    pub name: String,
    pub url: String,
    pub push_url: String,
    pub confirm_remove: bool,
    pub keep_draft: bool,
    pub select_first: bool,
}

impl RemoteEditor {
    pub fn select(&mut self, name: Option<String>) {
        let entry = name.as_deref().and_then(|name| {
            self.snapshot
                .as_ref()?
                .entries
                .iter()
                .find(|entry| entry.name == name)
        });
        self.name = entry.map(|entry| entry.name.clone()).unwrap_or_default();
        self.url = entry
            .map(|entry| entry.edit_url.clone())
            .unwrap_or_default();
        self.push_url = entry
            .map(|entry| entry.edit_push_url.clone())
            .unwrap_or_default();
        self.selected = name.filter(|_| entry.is_some());
        self.confirm_remove = false;
    }
}

pub enum Kind {
    Branch {
        source: String,
        prepared: Option<remotes::BranchPreview>,
        action: BranchAction,
    },
    Delete {
        source: String,
        prepared: Option<branches::DeletePreview>,
    },
    DeleteTag {
        source: String,
        prepared: Option<remotes::TagDeletePreview>,
        also_remote: bool,
    },
    Tag {
        source: String,
        names: Vec<String>,
        remote: String,
        prepared: Option<remotes::TagPushPreview>,
    },
    AddTagRemote,
    Reset {
        source: String,
        prepared: Option<branches::ResetPreview>,
        choose_changes: bool,
        advanced: Option<branches::AdvancedReset>,
    },
    Remotes(RemoteEditor),
}

#[derive(Clone)]
pub enum BranchAction {
    Delete {
        also_remote: bool,
    },
    Push {
        custom: bool,
        destination: String,
        force_with_lease: bool,
    },
    PushLocal {
        remote: String,
        custom: bool,
        destination: String,
        choose_destination: bool,
        force_with_lease: bool,
    },
    SetTracking {
        upstream: String,
    },
    StopTracking,
}

pub const LOADING_STATUS: &str = "Loading details…";

pub struct Dialog {
    pub root: String,
    pub kind: Kind,
    pub confirmed: bool,
    pub running: bool,
    pub reload_pending: bool,
    pub error: Option<String>,
    pub status: String,
}

pub enum ResultMessage {
    Branch {
        source: String,
        result: Result<remotes::BranchPreview, String>,
    },
    Delete {
        source: String,
        result: Result<branches::DeletePreview, String>,
    },
    DeleteTag {
        source: String,
        result: Result<remotes::TagDeletePreview, String>,
    },
    Tag {
        source: String,
        names: Vec<String>,
        remote: String,
        result: Result<Option<remotes::TagPushPreview>, String>,
    },
    Reset {
        source: String,
        result: Result<branches::ResetPreview, String>,
    },
    Remotes(Result<remote_config::Snapshot, String>),
}

enum LoadRequest {
    Branch(String),
    Delete(String),
    DeleteTag(String),
    Tag(String, String),
    Reset(String),
    Remotes,
}

enum RefAction {
    Branch(remotes::BranchPreview, BranchAction),
    DeleteBranch(branches::DeletePreview),
    DeleteTag(remotes::TagDeletePreview, bool),
    PushTag(remotes::TagPushPreview),
}

pub(crate) struct PendingTagPatch {
    pub(crate) oid: String,
    /// Set on the frame that paints the menu closed. The dialog opens on the
    /// next frame, after that paint has been presented.
    pub(crate) menu_painted_closed: bool,
}

pub struct BranchState {
    pub entries: Vec<crate::models::BranchRef>,
    pub current: bool,
    pub loading: bool,
    pub error: Option<String>,
    pub(super) pending: bool,
    pub(super) worker: Option<TaskHandle<WorkerResult>>,
    pub(super) tag_message_reader: Option<TaskHandle<Result<String, String>>>,
    pub(super) commit_message_reader: Option<TaskHandle<Result<String, String>>>,
    pub(super) tag_patch_reader: Option<TaskHandle<Result<std::path::PathBuf, String>>>,
    /// Directory chooser for Format Patch. The flag becomes true after one
    /// frame has been painted with the context menu closed, so the menu is
    /// gone on every platform before the native dialog takes focus.
    pub(crate) pending_tag_patch: Option<PendingTagPatch>,
    pub branch_head_exists: bool,
    pub branch_dialog_open: bool,
    pub rename_branch_dialog: Option<super::RenameBranchDialog>,
    pub tag_dialog_open: bool,
    pub(super) last_reset_strategy: crate::branches::ResetStrategy,
    pub remote_checkout: Option<super::RemoteCheckoutDialog>,
    pub worktree_checkout: Option<super::WorktreeCheckoutDialog>,
    pub ref_dialog: Option<Dialog>,
    pub create_from_commit: Option<String>,
    pub new_branch_name: String,
    pub new_tag_name: String,
    pub new_tag_message: String,
    pub switch_to_new_branch: bool,
    pub selected_branch: String,
    pub selected_ref_group: Option<crate::models::RefKind>,
    pub stashes: Vec<crate::stash::Entry>,
    pub selected_stash: Option<usize>,
    pub selected_stashes_group: bool,
    pub current_branch: String,
    /// Full HEAD commit id. Empty when the branch has no commits yet.
    pub(crate) head_commit: String,
}

impl Default for BranchState {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            current: false,
            loading: false,
            error: None,
            pending: false,
            worker: None,
            tag_message_reader: None,
            commit_message_reader: None,
            tag_patch_reader: None,
            pending_tag_patch: None,
            branch_head_exists: false,
            branch_dialog_open: false,
            rename_branch_dialog: None,
            tag_dialog_open: false,
            last_reset_strategy: Default::default(),
            remote_checkout: None,
            worktree_checkout: None,
            ref_dialog: None,
            create_from_commit: None,
            new_branch_name: String::new(),
            new_tag_name: String::new(),
            new_tag_message: String::new(),
            switch_to_new_branch: true,
            selected_branch: String::new(),
            selected_ref_group: None,
            stashes: Vec::new(),
            selected_stash: None,
            selected_stashes_group: false,
            current_branch: String::new(),
            head_commit: String::new(),
        }
    }
}

impl BranchState {
    pub(crate) fn sync_stashes(&mut self, stashes: Vec<crate::stash::Entry>) {
        let previous = self
            .selected_stash
            .and_then(|index| self.stashes.get(index))
            .cloned();
        self.stashes = stashes;
        self.selected_stash =
            previous.and_then(|entry| self.stashes.iter().position(|item| *item == entry));
        if self.stashes.is_empty() {
            self.selected_stashes_group = false;
        }
    }

    pub(crate) fn clear_stash_selection(&mut self) {
        self.selected_stash = None;
        self.selected_stashes_group = false;
    }

    fn apply(&mut self, result: Result<crate::models::RefSnapshot, String>) {
        self.loading = false;
        match result {
            Ok(snapshot) => {
                self.entries = snapshot.refs;
                self.sync_stashes(snapshot.stashes);
                self.branch_head_exists = snapshot.has_head;
                self.current = true;
                self.error = None;
                if self.selected_ref_group.is_some_and(|kind| {
                    kind != crate::models::RefKind::Tag
                        && !self.entries.iter().any(|r| r.kind == kind)
                }) {
                    self.selected_ref_group = None;
                }
                if self.selected_ref_group.is_none()
                    && !self.selected_stashes_group
                    && self.selected_stash.is_none()
                    && !self
                        .entries
                        .iter()
                        .any(|r| r.full_name == self.selected_branch)
                {
                    self.selected_branch = self
                        .entries
                        .iter()
                        .find(|r| r.current)
                        .map(|r| r.full_name.clone())
                        .unwrap_or_default();
                }
            }
            Err(error) => {
                self.current = false;
                self.error = Some(error);
            }
        }
    }
}

impl SannyGitApp {
    fn push_to_target(&self) -> Option<(RefKind, String)> {
        if self.branch_base_blocker().is_some() {
            return None;
        }
        if self.branches.selected_ref_group.is_none()
            && !self.branches.selected_stashes_group
            && self.branches.selected_stash.is_none()
        {
            if let Some(entry) = self
                .branches
                .entries
                .iter()
                .find(|entry| entry.full_name == self.branches.selected_branch)
            {
                return Some((entry.kind, entry.full_name.clone()));
            }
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
        if self.branches.selected_ref_group.is_none()
            && !self.branches.selected_stashes_group
            && self.branches.selected_stash.is_none()
        {
            if let Some(entry) = self
                .branches
                .entries
                .iter()
                .find(|entry| entry.full_name == self.branches.selected_branch)
            {
                return Some((true, entry.full_name.clone()));
            }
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
}

#[cfg(test)]
mod tests;
