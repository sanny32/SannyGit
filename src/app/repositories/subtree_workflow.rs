use std::{path::Path, sync::atomic::AtomicBool};

use crate::{
    app::{RepositoryDialog, RepositoryJob, SannyGitApp},
    git::GitContext,
    subtree::{self, AddOptions, MergeOptions, PushOptions, ResetOptions, SplitOptions},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SubtreeDialogKind {
    Add,
    Merge,
    Push,
    Reset,
    Split,
}

impl SubtreeDialogKind {
    pub fn title(self) -> &'static str {
        match self {
            Self::Add => "Add Subtree",
            Self::Merge => "Merge Subtree",
            Self::Push => "Push Subtree",
            Self::Reset => "Reset Subtree",
            Self::Split => "Split Subtree",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Add => "Import a repository or commit into a subdirectory as a Git subtree.",
            Self::Merge => "Merge updates from a remote or local ref into an existing subtree.",
            Self::Push => "Split and push subtree history to a remote branch.",
            Self::Reset => "Replace a subtree directory with the tree from a target commit or ref.",
            Self::Split => "Extract subtree history into a standalone commit or local branch.",
        }
    }

    pub fn action_label(self) -> &'static str {
        match self {
            Self::Add => "Add",
            Self::Merge => "Merge",
            Self::Push => "Push",
            Self::Reset => "Reset",
            Self::Split => "Split",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubtreeForm {
    pub kind: SubtreeDialogKind,
    pub prefix: String,
    pub repository: String,
    pub target_ref: String,
    pub branch: String,
    pub source_ref: String,
    pub onto: String,
    pub annotate: String,
    pub message: String,
    pub squash: bool,
    pub rejoin: bool,
    pub ignore_joins: bool,
    pub commit_reset: bool,
}

impl Default for SubtreeForm {
    fn default() -> Self {
        Self {
            kind: SubtreeDialogKind::Add,
            prefix: String::new(),
            repository: String::new(),
            target_ref: String::new(),
            branch: String::new(),
            source_ref: String::new(),
            onto: String::new(),
            annotate: String::new(),
            message: String::new(),
            squash: false,
            rejoin: false,
            ignore_joins: false,
            commit_reset: true,
        }
    }
}

impl SannyGitApp {
    pub fn selected_non_current_branch(&self) -> Option<&crate::models::BranchRef> {
        if self.branches.selected_ref_group.is_some()
            || self.branches.selected_stashes_group
            || self.branches.selected_stash.is_some()
        {
            return None;
        }
        self.branches
            .entries
            .iter()
            .find(|entry| entry.full_name == self.branches.selected_branch && !entry.current)
    }

    fn selected_directory_prefix(&self) -> String {
        let Some(index) = self.selected_change_indices().into_iter().next() else {
            return String::new();
        };
        let Some(change) = self.workspace.changes.get(index) else {
            return String::new();
        };
        let normalized = change.path.replace('\\', "/");
        match normalized.rsplit_once('/') {
            Some((dir, _)) if !dir.is_empty() => dir.to_owned(),
            _ => String::new(),
        }
    }

    pub fn open_subtree_dialog(&mut self, kind: SubtreeDialogKind) {
        let prefix = if kind == SubtreeDialogKind::Add {
            String::new()
        } else {
            self.selected_directory_prefix()
        };
        let repository = self
            .manager
            .subtree_context
            .remotes
            .first()
            .cloned()
            .unwrap_or_default();
        let selected_ref = self
            .selected_non_current_branch()
            .map(|entry| entry.name.clone())
            .unwrap_or_default();
        self.manager.subtree_form = SubtreeForm {
            kind,
            prefix,
            repository: if matches!(kind, SubtreeDialogKind::Push) {
                repository
            } else {
                String::new()
            },
            target_ref: if matches!(kind, SubtreeDialogKind::Merge | SubtreeDialogKind::Reset) {
                selected_ref
            } else {
                String::new()
            },
            rejoin: kind == SubtreeDialogKind::Split,
            ..Default::default()
        };
        self.manager.subtree_loaded = false;
        self.manager.dialog = Some(RepositoryDialog::Subtree(kind));
        self.run_repository_job(RepositoryJob::InspectSubtrees);
    }
}

pub(super) fn execute(
    git: &GitContext,
    root: &Path,
    form: &SubtreeForm,
    cancel: &AtomicBool,
) -> Result<String, String> {
    match form.kind {
        SubtreeDialogKind::Add => subtree::add(
            git,
            root,
            &AddOptions {
                prefix: form.prefix.clone(),
                repository: form.repository.clone(),
                target_ref: form.target_ref.clone(),
                squash: form.squash,
                message: form.message.clone(),
            },
            cancel,
        ),
        SubtreeDialogKind::Merge => subtree::merge(
            git,
            root,
            &MergeOptions {
                prefix: form.prefix.clone(),
                repository: form.repository.clone(),
                target_ref: form.target_ref.clone(),
                squash: form.squash,
                message: form.message.clone(),
            },
            cancel,
        ),
        SubtreeDialogKind::Push => subtree::push(
            git,
            root,
            &PushOptions {
                prefix: form.prefix.clone(),
                repository: form.repository.clone(),
                refspec: form.target_ref.clone(),
                rejoin: form.rejoin,
                ignore_joins: form.ignore_joins,
                annotate: form.annotate.clone(),
            },
            cancel,
        ),
        SubtreeDialogKind::Reset => subtree::reset(
            git,
            root,
            &ResetOptions {
                prefix: form.prefix.clone(),
                repository: form.repository.clone(),
                target_ref: form.target_ref.clone(),
                commit: form.commit_reset,
                message: form.message.clone(),
            },
            cancel,
        ),
        SubtreeDialogKind::Split => subtree::split(
            git,
            root,
            &SplitOptions {
                prefix: form.prefix.clone(),
                branch: form.branch.clone(),
                source_ref: form.source_ref.clone(),
                onto: form.onto.clone(),
                rejoin: form.rejoin,
                ignore_joins: form.ignore_joins,
                annotate: form.annotate.clone(),
                message: form.message.clone(),
            },
            cancel,
        ),
    }
}

#[cfg(test)]
mod tests;
