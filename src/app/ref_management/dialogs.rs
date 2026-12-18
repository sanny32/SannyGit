use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

use super::{BranchAction, Dialog, Kind, LoadRequest, RemoteEditor, ResultMessage, LOADING_STATUS};
use crate::app::operation::OperationKind;
use crate::app::{SannyGitApp, WorkerResult};
use crate::git::GitContext;
use crate::{branches, git, models::RefKind, remote_config, remotes};

fn tag_details(
    git: &GitContext,
    root: &std::path::Path,
    source: String,
    selected: String,
) -> ResultMessage {
    let names = match remote_config::load(git, root) {
        Ok(snapshot) => snapshot
            .entries
            .into_iter()
            .map(|entry| entry.name)
            .collect::<Vec<_>>(),
        Err(error) => {
            return ResultMessage::Tag {
                source,
                names: Vec::new(),
                remote: selected,
                result: Err(error),
            }
        }
    };
    let remote = if names.contains(&selected) {
        selected
    } else {
        names.first().cloned().unwrap_or_default()
    };
    let result = if remote.is_empty() {
        Ok(None)
    } else {
        remotes::preview_tag_push(git, root, &source, &remote).map(Some)
    };
    ResultMessage::Tag {
        source,
        names,
        remote,
        result,
    }
}

impl SannyGitApp {
    pub(in crate::app) fn apply_refs(
        &mut self,
        path: String,
        result: Result<crate::models::RefSnapshot, String>,
    ) {
        if self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .is_some_and(|r| crate::repository::same_path(&r.path, &path))
        {
            let recovered = result.is_ok();
            self.branches.apply(result);
            if recovered {
                self.clear_status_degraded(&path);
            }
        }
    }

    pub fn delete_branch_blocker(&self) -> Option<&'static str> {
        self.branch_base_blocker().or_else(|| {
            match self.branches.entries.iter().find(|entry| {
                entry.full_name == self.branches.selected_branch && entry.kind == RefKind::Local
            }) {
                None => Some("Select a local branch"),
                Some(entry) if entry.current => Some("The current branch cannot be deleted"),
                Some(entry) if entry.worktree_path.is_some() => {
                    Some("This branch is checked out in another worktree and cannot be deleted.")
                }
                Some(_) => None,
            }
        })
    }

    pub fn push_tag_blocker(&self) -> Option<&'static str> {
        self.branch_base_blocker().or_else(|| {
            (!self.branches.entries.iter().any(|entry| {
                entry.full_name == self.branches.selected_branch && entry.kind == RefKind::Tag
            }))
            .then_some("Select a tag to push")
        })
    }

    pub fn open_delete_branch(&mut self) {
        if self.delete_branch_blocker().is_some() {
            return;
        }
        self.open_ref_dialog(Kind::Delete {
            source: self.branches.selected_branch.clone(),
            prepared: None,
        });
    }

    pub fn open_delete_tag(&mut self) {
        if self.push_tag_blocker().is_none() {
            self.open_ref_dialog(Kind::DeleteTag {
                source: self.branches.selected_branch.clone(),
                prepared: None,
                also_remote: false,
            });
        }
    }

    pub fn open_push_tag(&mut self) {
        if self.push_tag_blocker().is_some() {
            return;
        }
        self.open_tag_push_to(self.branches.selected_branch.clone(), String::new());
    }

    fn open_tag_push_to(&mut self, source: String, remote: String) {
        self.open_ref_dialog(Kind::Tag {
            source,
            names: Vec::new(),
            remote,
            prepared: None,
        });
    }

    pub fn push_selected_tag(&mut self) {
        if self.branch_base_blocker().is_some() {
            return;
        }
        let Some(tag) = self.branches.entries.iter().find(|entry| {
            entry.full_name == self.branches.selected_branch && entry.kind == RefKind::Tag
        }) else {
            return;
        };
        let source = tag.full_name.clone();
        let oid = tag.hash.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        let Some(root) = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .map(|repository| repository.path.clone())
        else {
            return;
        };
        let Some(launch) = self.begin_operation("Pushing tag…", false) else {
            return;
        };
        let restore_view = launch.previous_state;
        self.manager.cancel = Some(cancel);
        let started = self.start_background_operation(move |git| {
            let path = PathBuf::from(&root);
            let outcome = match remotes::load(git, &path) {
                Ok(state) => {
                    let remote = match state.remotes.as_slice() {
                        [only] => Some(only),
                        names => names.iter().find(|name| *name == "origin"),
                    };
                    let Some(remote) = remote else {
                        let preferred_remote = (!state.remotes.is_empty())
                            .then(|| state.upstream_or_origin().unwrap_or_default().to_owned());
                        return WorkerResult::TagPushSelection {
                            root,
                            source,
                            preferred_remote,
                            restore_view,
                        };
                    };
                    remotes::preview_tag_push(git, &path, &source, remote).and_then(|preview| {
                        if preview.oid != oid {
                            return Err(
                                "The selected tag changed. Refresh branches and retry.".into()
                            );
                        }
                        remotes::push_tag(git, &path, &preview, &worker_cancel)
                    })
                }
                Err(error) => Err(error),
            };
            WorkerResult::Operation {
                committed: false,
                kind: OperationKind::TagPushed,
                outcome,
                snapshot: git::load(git, &path),
            }
        });
        self.finish_operation_launch(launch, started);
    }

    pub(in crate::app) fn apply_tag_push_selection(
        &mut self,
        root: String,
        source: String,
        preferred_remote: Option<String>,
        restore_view: bool,
    ) {
        if self
            .manager
            .cancel
            .take()
            .is_some_and(|cancel| cancel.load(Ordering::Relaxed))
        {
            self.workspace.status = "Tag push cancelled".into();
            if restore_view {
                self.set_view_current(true);
            }
            return;
        }
        if !self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .is_some_and(|repo| crate::repository::same_path(&repo.path, &root))
        {
            return;
        }
        if restore_view {
            self.set_view_current(true);
        }
        self.workspace.status = match &preferred_remote {
            Some(_) => "Choose a remote for the tag",
            None => "No configured remotes",
        }
        .into();
        if let Some(remote) = preferred_remote {
            self.open_tag_push_to(source, remote);
        } else {
            self.open_ref_dialog(Kind::AddTagRemote);
        }
    }

    pub fn open_remote_manager(&mut self) {
        self.open_remote_manager_with_options(false, None);
    }

    pub fn open_remote_manager_selected(&mut self) {
        self.open_remote_manager_with_options(true, None);
    }

    pub fn open_remote_manager_rename(&mut self) {
        self.open_remote_manager_with_options(true, Some(super::RemoteForm::Rename));
    }

    /// Open Manage Remotes on `name`. `form` opens Rename, Remove, or Edit once the list loads.
    pub fn open_remote_manager_for(&mut self, name: String, form: Option<super::RemoteForm>) {
        if !self.remote_allowed() || name.is_empty() {
            return;
        }
        self.open_ref_dialog(Kind::Remotes(RemoteEditor {
            selected: Some(name),
            open_form: form,
            select_first: false,
            ..RemoteEditor::default()
        }));
    }

    fn open_remote_manager_with_options(
        &mut self,
        select_first: bool,
        open_form: Option<super::RemoteForm>,
    ) {
        if !self.remote_allowed() {
            return;
        }
        self.open_ref_dialog(Kind::Remotes(RemoteEditor {
            select_first,
            open_form,
            ..RemoteEditor::default()
        }));
    }

    pub fn ref_reset_allowed(&self) -> bool {
        self.branches.branch_head_exists
            && !self.workspace.merging
            && self.branch_base_blocker().is_none()
    }

    pub fn open_undo_last_commit(&mut self) {
        if self.can_undo_last_commit() {
            self.open_ref_dialog(Kind::UndoLastCommit { prepared: None });
        }
    }

    pub fn open_ref_reset(&mut self, source: String) {
        self.open_ref_reset_dialog(source, None);
    }

    pub fn open_advanced_ref_reset(&mut self, source: String) {
        self.open_ref_reset_dialog(
            source,
            Some(branches::AdvancedReset {
                strategy: self.branches.last_reset_strategy,
                fix_line_endings: false,
            }),
        );
    }

    pub fn open_commit_reset(&mut self, source: String) {
        self.open_commit_reset_dialog(source, None);
    }

    pub fn open_advanced_commit_reset(&mut self, source: String) {
        self.open_commit_reset_dialog(
            source,
            Some(branches::AdvancedReset {
                strategy: self.branches.last_reset_strategy,
                fix_line_endings: false,
            }),
        );
    }

    fn open_commit_reset_dialog(
        &mut self,
        source: String,
        advanced: Option<branches::AdvancedReset>,
    ) {
        if self.ref_reset_allowed() && branches::is_commit_id(&source) {
            self.open_reset_dialog(source, advanced);
        }
    }

    fn open_ref_reset_dialog(&mut self, source: String, advanced: Option<branches::AdvancedReset>) {
        if !self.ref_reset_allowed()
            || !self
                .branches
                .entries
                .iter()
                .any(|entry| entry.full_name == source)
        {
            return;
        }
        self.open_reset_dialog(source, advanced);
    }

    fn open_reset_dialog(&mut self, source: String, advanced: Option<branches::AdvancedReset>) {
        self.open_ref_dialog(Kind::Reset {
            source,
            prepared: None,
            choose_changes: false,
            advanced,
        });
    }

    pub fn open_branch_action(&mut self, source: String, action: BranchAction) {
        if self.branch_base_blocker().is_some()
            || !self.branches.entries.iter().any(|entry| {
                entry.full_name == source
                    && match &action {
                        BranchAction::Push { .. } | BranchAction::Delete { .. } => {
                            entry.kind == RefKind::Remote
                        }
                        _ => entry.kind == RefKind::Local,
                    }
            })
        {
            return;
        }
        self.open_ref_dialog(Kind::Branch {
            source,
            prepared: None,
            action,
        });
    }

    fn open_ref_dialog(&mut self, kind: Kind) {
        let reload_pending = !matches!(kind, Kind::AddTagRemote);
        self.branches.ref_dialog = Some(Dialog {
            root: self.repository_list.repositories[self.repository_list.selected_repository]
                .path
                .clone(),
            kind,
            confirmed: false,
            running: false,
            reload_pending,
            error: None,
            status: LOADING_STATUS.into(),
        });
        self.workspace.error = None;
        self.load_ref_pending();
    }

    pub fn reload_ref_dialog(&mut self) {
        if self.busy() {
            return;
        }
        if let Some(dialog) = &mut self.branches.ref_dialog {
            dialog.confirmed = false;
            dialog.error = None;
            dialog.reload_pending = true;
            dialog.status = LOADING_STATUS.into();
            match &mut dialog.kind {
                Kind::Delete { prepared, .. } => *prepared = None,
                Kind::UndoLastCommit { prepared } => *prepared = None,
                Kind::Branch { prepared, .. } => *prepared = None,
                Kind::DeleteTag {
                    prepared,
                    also_remote,
                    ..
                } => {
                    *prepared = None;
                    *also_remote = false;
                }
                Kind::Tag { prepared, .. } => *prepared = None,
                Kind::Reset {
                    prepared,
                    choose_changes,
                    ..
                } => {
                    *prepared = None;
                    *choose_changes = false;
                }
                Kind::AddTagRemote => dialog.reload_pending = false,
                Kind::Remotes(editor) => {
                    editor.current = false;
                    editor.confirm_remove = false;
                    editor.keep_draft = editor.form.is_some();
                }
            }
        }
        self.load_ref_pending();
    }

    pub(in crate::app) fn load_ref_pending(&mut self) {
        if self.busy() {
            return;
        }
        let Some(dialog) = &mut self.branches.ref_dialog else {
            return;
        };
        if !dialog.reload_pending {
            return;
        }
        dialog.reload_pending = false;
        let root = dialog.root.clone();
        let target = match &dialog.kind {
            Kind::Delete { source, .. } => LoadRequest::Delete(source.clone()),
            Kind::Branch { source, .. } => LoadRequest::Branch(source.clone()),
            Kind::DeleteTag { source, .. } => LoadRequest::DeleteTag(source.clone()),
            Kind::Tag { source, remote, .. } => LoadRequest::Tag(source.clone(), remote.clone()),
            Kind::UndoLastCommit { .. } => LoadRequest::UndoLastCommit,
            Kind::Reset { source, .. } => LoadRequest::Reset(source.clone()),
            Kind::AddTagRemote => return,
            Kind::Remotes(_) => LoadRequest::Remotes,
        };
        if !self.start_worker(move |git| {
            let path = PathBuf::from(&root);
            let result = match target {
                LoadRequest::Branch(source) => ResultMessage::Branch {
                    result: remotes::preview_branch(git, &path, &source),
                    source,
                },
                LoadRequest::Delete(source) => ResultMessage::Delete {
                    result: branches::preview_delete(git, &path, &source),
                    source,
                },
                LoadRequest::DeleteTag(source) => ResultMessage::DeleteTag {
                    result: remotes::preview_tag_delete(git, &path, &source),
                    source,
                },
                LoadRequest::Tag(source, remote) => tag_details(git, &path, source, remote),
                LoadRequest::Reset(source) => ResultMessage::Reset {
                    result: branches::preview_reset(git, &path, &source),
                    source,
                },
                LoadRequest::UndoLastCommit => {
                    ResultMessage::UndoLastCommit(branches::preview_undo_last_commit(git, &path))
                }
                LoadRequest::Remotes => ResultMessage::Remotes(remote_config::load(git, &path)),
            };
            WorkerResult::RefDetails {
                root,
                result: Box::new(result),
            }
        }) {
            self.ref_worker_failed();
        }
    }
}
