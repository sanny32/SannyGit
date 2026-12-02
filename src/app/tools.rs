//! Tools menu readiness, dispatch, and output dialog state.
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
};

use super::{Action, RepositoryJob, SannyGitApp};

static NEXT_TOOL_OUTPUT_SESSION: AtomicU64 = AtomicU64::new(1);

fn next_tool_output_session() -> u64 {
    NEXT_TOOL_OUTPUT_SESSION.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Debug)]
pub(crate) struct ToolOutputDialog {
    pub(crate) session_id: u64,
    pub(crate) title_key: &'static str,
    pub(crate) description_key: &'static str,
    pub(crate) status_key: &'static str,
    pub(crate) output: String,
    pub(crate) loading: bool,
    pub(crate) cancel: Option<Arc<AtomicBool>>,
    pub(crate) cancelling: bool,
}

impl ToolOutputDialog {
    pub(crate) fn loading(
        title_key: &'static str,
        description_key: &'static str,
        status_key: &'static str,
        cancel: Option<Arc<AtomicBool>>,
    ) -> Self {
        Self {
            session_id: next_tool_output_session(),
            title_key,
            description_key,
            status_key,
            output: String::new(),
            loading: true,
            cancel,
            cancelling: false,
        }
    }

    pub(crate) fn finished(
        title_key: &'static str,
        description_key: &'static str,
        output: String,
    ) -> Self {
        Self {
            session_id: next_tool_output_session(),
            title_key,
            description_key,
            status_key: "",
            output,
            loading: false,
            cancel: None,
            cancelling: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PendingApplyPatch {
    pub(crate) menu_painted_closed: bool,
}

impl SannyGitApp {
    pub fn can_open_in_git_shell(&self) -> bool {
        self.can_open_in_terminal()
    }

    pub fn open_selected_in_git_shell(&mut self) {
        if let Some(dir) = self.tools_terminal_directory() {
            self.run_repository_job(RepositoryJob::OpenInGitShell(dir));
        }
    }

    pub fn tools_executable_flag_paths(&self) -> Vec<String> {
        if !self.allows(Action::MutateOpen) {
            return Vec::new();
        }
        self.selected_change_indices()
            .into_iter()
            .filter_map(|index| self.workspace.changes.get(index))
            .filter(|change| {
                !matches!(
                    change.kind,
                    crate::models::ChangeKind::Deleted | crate::models::ChangeKind::Untracked
                )
            })
            .map(|change| change.path.clone())
            .collect()
    }

    pub fn can_set_executable_flag(&self) -> bool {
        !self.tools_executable_flag_paths().is_empty()
    }

    pub fn set_selected_executable_flag(&mut self, executable: bool) {
        let paths = self.tools_executable_flag_paths();
        if !paths.is_empty() {
            self.run_repository_job(RepositoryJob::SetExecutableFlag { paths, executable });
        }
    }

    pub fn tools_format_patch_oid(&self) -> Option<String> {
        if !self.allows(Action::Refresh) || self.tag_patch_pending() {
            return None;
        }
        if let Some(commit) = self
            .selected_history_commit()
            .filter(|commit| !commit.hash.is_empty())
        {
            return Some(commit.hash.clone());
        }
        if self.branches.selected_ref_group.is_none()
            && self.branches.selected_stash.is_none()
            && !self.branches.selected_stashes_group
        {
            if let Some(tag) = self.branches.entries.iter().find(|entry| {
                entry.kind == crate::models::RefKind::Tag
                    && entry.full_name == self.branches.selected_branch
                    && !entry.hash.is_empty()
            }) {
                return Some(tag.hash.clone());
            }
        }
        None
    }

    pub fn can_format_patch(&self) -> bool {
        self.tools_format_patch_oid().is_some()
    }

    pub fn open_tools_format_patch(&mut self) {
        if let Some(oid) = self.tools_format_patch_oid() {
            self.branches.pending_tag_patch = Some(super::ref_management::PendingTagPatch {
                oid,
                menu_painted_closed: false,
            });
        }
    }

    pub fn can_apply_patch(&self) -> bool {
        self.allows(Action::MutateOpen)
    }

    pub fn open_tools_apply_patch(&mut self) {
        if self.can_apply_patch() {
            self.dialogs.pending_apply_patch = Some(PendingApplyPatch {
                menu_painted_closed: false,
            });
        }
    }

    pub fn apply_patch_file(&mut self, path: PathBuf) {
        if self.can_apply_patch() {
            self.run_repository_job(RepositoryJob::ApplyPatch(path));
        }
    }

    pub fn can_verify_database(&self) -> bool {
        self.allows(Action::Refresh)
    }

    pub fn run_verify_database(&mut self) {
        if self.can_verify_database() {
            self.run_repository_job(RepositoryJob::VerifyDatabase);
        }
    }

    pub fn can_run_git_info_tool(&self) -> bool {
        !self.blocks_reads()
    }

    pub fn run_git_version(&mut self) {
        if self.can_run_git_info_tool() {
            self.run_repository_job(RepositoryJob::GitVersion);
        }
    }

    pub fn run_git_lfs_version(&mut self) {
        if self.can_run_git_info_tool() {
            self.run_repository_job(RepositoryJob::GitLfsVersion);
        }
    }

    pub fn run_git_config(&mut self) {
        if self.can_run_git_info_tool() {
            self.run_repository_job(RepositoryJob::GitConfig);
        }
    }
}
