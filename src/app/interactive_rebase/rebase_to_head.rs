use super::super::{operation::OperationKind, SannyGitApp, WorkerResult};
use crate::{git, models::RefKind, rebase};
use std::path::Path;

pub(crate) struct RebaseToHeadDialog {
    pub(crate) root: String,
    pub(crate) head: String,
    pub(crate) branch: String,
    pub(crate) candidates: Vec<String>,
    pub(crate) selected: String,
}

impl SannyGitApp {
    pub(crate) fn rebase_to_head_candidates(&self) -> Vec<String> {
        self.branches
            .entries
            .iter()
            .filter(|entry| {
                entry.kind == RefKind::Local && !entry.current && entry.worktree_path.is_none()
            })
            .map(|entry| entry.name.clone())
            .collect()
    }

    pub(crate) fn can_rebase_to_head(&self) -> bool {
        self.merge_allowed()
            && self.workspace.bisect.is_none()
            && !self.rebase_to_head_candidates().is_empty()
    }

    pub(crate) fn open_rebase_to_head(&mut self, preferred_branch: Option<&str>) {
        if !self.can_rebase_to_head() {
            return;
        }
        let Some(root) = self.current_repo_path().map(str::to_owned) else {
            return;
        };
        let candidates = self.rebase_to_head_candidates();
        if candidates.is_empty() {
            return;
        }
        let selected = preferred_branch
            .and_then(|name| {
                let short = name.strip_prefix("refs/heads/").unwrap_or(name);
                candidates
                    .iter()
                    .find(|item| item.as_str() == short)
                    .cloned()
            })
            .unwrap_or_else(|| candidates[0].clone());
        self.dialogs.rebase_to_head = Some(RebaseToHeadDialog {
            root,
            head: self.branches.head_commit.clone(),
            branch: self.branches.current_branch.clone(),
            candidates,
            selected,
        });
    }

    pub(crate) fn submit_rebase_to_head(&mut self) {
        let Some(dialog) = self.dialogs.rebase_to_head.as_ref() else {
            return;
        };
        if !self.can_rebase_to_head()
            || self.current_repo_path() != Some(&dialog.root)
            || self.branches.head_commit != dialog.head
            || self.branches.current_branch != dialog.branch
            || dialog.selected.is_empty()
        {
            return;
        }
        let (head, branch, source) = (
            dialog.head.clone(),
            dialog.branch.clone(),
            dialog.selected.clone(),
        );
        let Some(launch) = self.begin_operation("Rebasing branch onto HEAD…", false) else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_background_operation(move |git| {
            let root = Path::new(&root);
            let outcome = rebase::execute_to_head(git, root, &head, &branch, &source);
            let kind = if outcome.is_ok() {
                OperationKind::Rebase
            } else {
                OperationKind::RebaseFailed
            };
            WorkerResult::Operation {
                committed: false,
                kind,
                outcome,
                snapshot: git::load(git, root),
            }
        });
        if started {
            self.dialogs.rebase_to_head = None;
        }
        self.finish_operation_launch(launch, started);
    }
}
