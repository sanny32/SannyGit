use super::{SannyGitApp, WorkerResult};
use crate::app::operation::OperationKind;
use crate::git::GitContext;
use crate::{
    branches, history, merge,
    models::{BranchRef, History, RefKind},
};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

pub struct Snapshot {
    pub head: String,
    pub branch: String,
    pub refs: Vec<BranchRef>,
    pub history: History,
    pub tag: Option<TagTarget>,
}

pub struct TagTarget {
    pub commit: String,
    pub fast_forward: bool,
    pub already_merged: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Merge,
    Rebase,
}

impl Operation {
    pub fn id(self) -> &'static str {
        match self {
            Self::Merge => "merge",
            Self::Rebase => "rebase",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Merge => "Merge",
            Self::Rebase => "Rebase",
        }
    }

    pub fn branches_id(self) -> &'static str {
        match self {
            Self::Merge => "merge.branches",
            Self::Rebase => "rebase.branches",
        }
    }
}

// Merge and Rebase share the same snapshot-based commit and branch picker.
pub struct Dialog {
    pub operation: Operation,
    pub root: String,
    pub snapshot: Option<Snapshot>,
    pub tag: Option<String>,
    pub fast_forward_only: bool,
    pub selected: Option<String>,
    pub shown: HashSet<String>,
    pub filter: String,
    pub branches_open: bool,
    pub include_tracked: bool,
    pub include_head: bool,
}

impl Dialog {
    pub fn visible(&self) -> HashSet<String> {
        let Some(snapshot) = &self.snapshot else {
            return HashSet::new();
        };
        let parents: HashMap<_, _> = snapshot
            .history
            .commits
            .iter()
            .map(|commit| (commit.hash.as_str(), &commit.parents))
            .collect();
        let mut pending = Vec::new();
        if self.include_head {
            pending.push(snapshot.head.clone());
        }
        for entry in &snapshot.refs {
            if self.shown.contains(&entry.full_name) {
                pending.push(entry.hash.clone());
                if self.include_tracked {
                    if let Some(upstream) = &entry.upstream {
                        if let Some(remote) = snapshot
                            .refs
                            .iter()
                            .find(|other| &other.name == upstream && other.kind == RefKind::Remote)
                        {
                            pending.push(remote.hash.clone());
                        }
                    }
                }
            }
        }
        let mut result = HashSet::new();
        while let Some(hash) = pending.pop() {
            if result.insert(hash.clone()) {
                if let Some(parents) = parents.get(hash.as_str()) {
                    pending.extend(parents.iter().cloned());
                }
            }
        }
        result
    }
}

fn load(
    git: &GitContext,
    root: &Path,
    operation: Operation,
    tag: Option<&str>,
) -> Result<Snapshot, String> {
    let head = merge::head(git, root)?;
    let branch = crate::git::head_branch(git, root)?;
    let refs = branches::load(git, root)?.refs;
    let (tag, history) = if let Some(full_name) = tag {
        let (label, object) = if let Some(reference) = refs.iter().find(|entry| {
            entry.full_name == full_name && matches!(entry.kind, RefKind::Tag | RefKind::Local)
        }) {
            (reference.name.clone(), reference.hash.clone())
        } else if branches::is_commit_id(full_name) {
            (full_name.to_owned(), full_name.to_owned())
        } else {
            return Err(
                "The selected reference no longer exists. Refresh branches and tags.".into(),
            );
        };
        let revision = format!("{object}^{{commit}}");
        let output = crate::git::run(
            git,
            root,
            &["rev-parse", "--verify", "--end-of-options", &revision],
        )
        .map_err(|error| format!("Could not resolve '{label}' to a commit.\n{error}"))?;
        let commit = crate::git::text(output)?.trim().to_owned();
        if branches::is_commit_id(full_name) && !commit.eq_ignore_ascii_case(full_name) {
            return Err("The selected object is not a commit.".into());
        }
        let already_merged = crate::git::is_ancestor(git, root, &commit, &head)?;
        let fast_forward = !already_merged && crate::git::is_ancestor(git, root, &head, &commit)?;
        (
            Some(TagTarget {
                commit,
                fast_forward,
                already_merged,
            }),
            history::prepare(Vec::new(), false),
        )
    } else {
        let page = history::reload(
            git,
            root,
            true,
            history::HISTORY_LIMIT,
            &[],
            &AtomicBool::new(false),
        )?;
        (None, page.history)
    };
    if merge::head(git, root)? != head {
        return Err(format!(
            "HEAD changed while loading. Reopen {}.",
            operation.title()
        ));
    }
    Ok(Snapshot {
        head,
        branch,
        refs,
        history,
        tag,
    })
}

impl SannyGitApp {
    pub fn abort_merge_allowed(&self) -> bool {
        self.workspace.merging && self.allows(super::Action::MutateOpen)
    }

    pub fn open_abort_merge(&mut self) {
        if self.abort_merge_allowed() {
            self.dialogs.abort_merge_dialog = Some(
                self.repository_list.repositories[self.repository_list.selected_repository]
                    .path
                    .clone(),
            );
        }
    }

    pub fn confirm_abort_merge(&mut self) {
        let Some(root) = self.dialogs.abort_merge_dialog.take() else {
            return;
        };
        if !self.abort_merge_allowed()
            || self.repository_list.repositories[self.repository_list.selected_repository].path
                != root
        {
            return;
        }
        let (status, success) = match self.workspace.sequencing {
            crate::git::Sequencing::CherryPick => {
                ("Aborting cherry-pick…", OperationKind::CherryPickAborted)
            }
            crate::git::Sequencing::Revert => ("Aborting revert…", OperationKind::RevertAborted),
            crate::git::Sequencing::Rebase => ("Aborting rebase…", OperationKind::RebaseAborted),
            _ => ("Aborting merge…", OperationKind::MergeAborted),
        };
        let Some(launch) = self.begin_operation(status, false) else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_worker(move |git| {
            let root = Path::new(&root);
            WorkerResult::Operation {
                committed: false,
                kind: success,
                outcome: merge::abort(git, root),
                snapshot: crate::git::load(git, root),
            }
        });
        self.finish_operation_launch(launch, started);
    }

    pub fn merge_allowed(&self) -> bool {
        !self.workspace.merging
            && self.branch_base_blocker().is_none()
            && self.branches.branch_head_exists
    }

    pub fn open_merge(&mut self) {
        self.open_commit_picker(Operation::Merge, None, false);
    }

    pub fn open_merge_tag(&mut self, tag: String) {
        self.open_commit_picker(Operation::Merge, Some(tag), false);
    }

    pub fn open_fast_forward(&mut self, reference: String) {
        self.open_commit_picker(Operation::Merge, Some(reference), true);
    }

    pub fn open_rebase(&mut self) {
        self.open_commit_picker(Operation::Rebase, None, false);
    }

    pub fn open_merge_commit(&mut self, commit: String) {
        if branches::is_commit_id(&commit) {
            self.open_commit_picker(Operation::Merge, Some(commit), false);
        }
    }

    pub fn open_rebase_commit(&mut self, commit: String) {
        if branches::is_commit_id(&commit) {
            self.open_commit_picker(Operation::Rebase, Some(commit), false);
        }
    }

    fn open_commit_picker(
        &mut self,
        operation: Operation,
        tag: Option<String>,
        fast_forward_only: bool,
    ) {
        if !self.merge_allowed() {
            return;
        }
        let root = self.repository_list.repositories[self.repository_list.selected_repository]
            .path
            .clone();
        self.dialogs.merge_dialog = Some(Dialog {
            operation,
            root: root.clone(),
            snapshot: None,
            tag: tag.clone(),
            fast_forward_only,
            selected: None,
            shown: HashSet::new(),
            filter: String::new(),
            branches_open: false,
            include_tracked: true,
            include_head: true,
        });
        if !self.start_worker(move |git| WorkerResult::MergeDetails {
            result: load(git, Path::new(&root), operation, tag.as_deref()),
            root,
        }) {
            self.dialogs.merge_dialog = None;
        }
    }

    pub(super) fn apply_merge_details(&mut self, root: String, result: Result<Snapshot, String>) {
        let Some(dialog) = self
            .dialogs
            .merge_dialog
            .as_mut()
            .filter(|dialog| crate::repository::same_path(&dialog.root, &root))
        else {
            return;
        };
        match result {
            Ok(snapshot) if snapshot.tag.is_some() => {
                dialog.snapshot = Some(snapshot);
            }
            Ok(snapshot) => {
                dialog.shown = snapshot
                    .refs
                    .iter()
                    .filter(|entry| {
                        entry.kind != RefKind::Tag
                            && (dialog.operation == Operation::Merge
                                || entry.full_name == self.branches.selected_branch)
                    })
                    .map(|entry| entry.full_name.clone())
                    .collect();
                if dialog.operation == Operation::Rebase && dialog.shown.is_empty() {
                    dialog.shown.extend(
                        snapshot
                            .refs
                            .iter()
                            .filter(|entry| entry.current)
                            .map(|entry| entry.full_name.clone()),
                    );
                }
                dialog.selected = snapshot
                    .refs
                    .iter()
                    .find(|entry| {
                        entry.full_name == self.branches.selected_branch
                            && entry.hash != snapshot.head
                            && entry.kind != RefKind::Tag
                            && snapshot
                                .history
                                .commits
                                .iter()
                                .any(|commit| commit.hash == entry.hash)
                    })
                    .map(|entry| entry.hash.clone());
                dialog.snapshot = Some(snapshot);
                if dialog.operation == Operation::Merge && dialog.selected.is_none() {
                    let visible = dialog.visible();
                    dialog.selected = dialog.snapshot.as_ref().and_then(|snapshot| {
                        snapshot
                            .history
                            .commits
                            .iter()
                            .find(|commit| visible.contains(&commit.hash))
                            .map(|commit| commit.hash.clone())
                    });
                }
            }
            Err(error) => self.workspace.error = Some(error),
        }
    }

    pub fn submit_merge(&mut self, mode: merge::Mode) {
        self.submit_commit_operation(Some(mode));
    }

    pub fn submit_rebase(&mut self) {
        self.submit_commit_operation(None);
    }

    fn submit_commit_operation(&mut self, mode: Option<merge::Mode>) {
        if self.busy() {
            return;
        }
        let Some(dialog) = &self.dialogs.merge_dialog else {
            return;
        };
        if !matches!(
            (dialog.operation, mode),
            (Operation::Merge, Some(_)) | (Operation::Rebase, None)
        ) {
            return;
        }
        let Some(snapshot) = &dialog.snapshot else {
            return;
        };
        let fast_forward_only = dialog.fast_forward_only;
        // A chosen commit is already confirmed. Close that form when Git starts
        // and leave progress in the status bar. The branch picker stays open so
        // a refused rebase can keep its selection.
        let close_when_started = fast_forward_only
            || matches!(
                mode,
                Some(merge::Mode::FastForward) | Some(merge::Mode::Squash)
            )
            || (dialog.operation == Operation::Rebase && dialog.tag.is_some());
        if fast_forward_only && mode != Some(merge::Mode::FastForward) {
            return;
        }
        let target = if let Some(tag) = &snapshot.tag {
            let allowed = match mode {
                Some(merge::Mode::FastForward) => !tag.already_merged && tag.fast_forward,
                Some(_) => !tag.already_merged,
                None => dialog.operation == Operation::Rebase && tag.commit != snapshot.head,
            };
            allowed.then_some(&tag.commit)
        } else {
            dialog.selected.as_ref().filter(|target| {
                *target != &snapshot.head
                    && snapshot
                        .history
                        .commits
                        .iter()
                        .any(|commit| &commit.hash == *target)
            })
        };
        let Some(target) = target else {
            return;
        };
        let job_root = PathBuf::from(&dialog.root);
        let head = snapshot.head.clone();
        let branch = snapshot.branch.clone();
        let target = target.clone();
        let preferred_ref = self.branches.selected_branch.clone();
        let operation = dialog.operation;
        let Some(launch) = self.begin_operation(
            if operation == Operation::Rebase {
                "Rebasing…"
            } else {
                "Merging…"
            },
            false,
        ) else {
            return;
        };
        let started = self.start_background_operation(move |git| {
            let root = job_root.as_path();
            let result = match mode {
                Some(mode) => {
                    merge::execute(git, root, &head, &branch, &target, &preferred_ref, mode)
                }
                None => crate::rebase::execute(git, root, &head, &branch, &target).map(|()| false),
            };
            let snapshot = crate::git::load(git, root);
            let success = match (mode, &result) {
                (None, _) => OperationKind::Rebase,
                (_, Ok(true)) => OperationKind::MergeConflicted,
                (Some(merge::Mode::WorkingTree), _)
                    if snapshot.as_ref().is_ok_and(|s| s.merging) =>
                {
                    OperationKind::MergeReady
                }
                (Some(merge::Mode::Squash), Ok(_)) => OperationKind::SquashMerge,
                (Some(merge::Mode::FastForward), Ok(_)) => OperationKind::FastForwardMerge,
                _ => OperationKind::Merge,
            };
            WorkerResult::Operation {
                committed: false,
                kind: success,
                outcome: result.map(|_| ()),
                snapshot,
            }
        });
        if started && close_when_started {
            self.dialogs.merge_dialog = None;
        }
        self.finish_operation_launch(launch, started);
    }
}

#[cfg(test)]
mod tests;
