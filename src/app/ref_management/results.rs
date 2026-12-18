use super::{BranchAction, Kind, ResultMessage};
use crate::app::operation::OperationKind;
use crate::app::SannyGitApp;

impl SannyGitApp {
    pub(in crate::app) fn apply_ref_details(&mut self, root: String, result: ResultMessage) {
        let Some(dialog) = self
            .branches
            .ref_dialog
            .as_mut()
            .filter(|dialog| crate::repository::same_path(&dialog.root, &root))
        else {
            return;
        };
        match (&mut dialog.kind, result) {
            (
                Kind::Branch {
                    source,
                    prepared,
                    action,
                },
                ResultMessage::Branch {
                    source: requested,
                    result,
                },
            ) if *source == requested => match result {
                Ok(details) => {
                    match action {
                        BranchAction::Push {
                            force_with_lease, ..
                        } => {
                            *force_with_lease = false;
                        }
                        BranchAction::PushLocal {
                            remote,
                            force_with_lease,
                            ..
                        } => {
                            if !details.destinations.contains(remote) {
                                *remote = details.owner.clone();
                            }
                            *force_with_lease = false;
                        }
                        BranchAction::SetTracking { upstream }
                            if !details.tracking_refs.contains(upstream) =>
                        {
                            upstream.clear();
                        }
                        BranchAction::Delete { also_remote } if !details.can_delete_remote => {
                            *also_remote = false;
                        }
                        _ => {}
                    }
                    *prepared = Some(details);
                }
                Err(error) => dialog.error = Some(error),
            },
            (
                Kind::DeleteTag {
                    source, prepared, ..
                },
                ResultMessage::DeleteTag {
                    source: requested,
                    result,
                },
            ) if *source == requested => match result {
                Ok(details) => *prepared = Some(details),
                Err(error) => dialog.error = Some(error),
            },
            (
                Kind::Delete { source, prepared },
                ResultMessage::Delete {
                    source: requested,
                    result,
                },
            ) if *source == requested => match result {
                Ok(details) => {
                    dialog.status = if details.merged {
                        "Merged into the current HEAD. Working files and the index are kept."
                    } else {
                        "This branch is not fully merged into the current HEAD. Deleting it removes commits that are only on this branch. Working files and the index are kept."
                    }
                    .into();
                    *prepared = Some(details);
                }
                Err(error) => {
                    // The refusal stays on the dialog status line. A modal would
                    // repeat it and come back after OK while this field is set.
                    dialog.status = error;
                    dialog.error = None;
                }
            },
            (
                Kind::Tag {
                    source,
                    names,
                    remote,
                    prepared,
                },
                ResultMessage::Tag {
                    source: requested,
                    names: loaded,
                    remote: selected,
                    result,
                },
            ) if *source == requested => {
                *names = loaded;
                *remote = selected;
                match result {
                    Ok(details) => {
                        *prepared = details;
                        dialog.status = if remote.is_empty() {
                            "No configured remotes. Add one in Remote → Add…."
                        } else {
                            "Only this tag object will be pushed. Existing remote tags are not replaced."
                        }
                        .into();
                    }
                    Err(error) => dialog.error = Some(error),
                }
            }
            (Kind::UndoLastCommit { prepared }, ResultMessage::UndoLastCommit(result)) => {
                match result {
                    Ok(details) => *prepared = Some(details),
                    Err(error) => {
                        dialog.status = "Not available".into();
                        dialog.error = Some(error);
                    }
                }
            }
            (Kind::Remotes(editor), ResultMessage::Remotes(result)) => match result {
                Ok(snapshot) => {
                    let selected = editor.selected.clone().or_else(|| {
                        editor.select_first.then(|| {
                            snapshot
                                .entries
                                .iter()
                                .find(|entry| entry.name == "origin")
                                .or_else(|| snapshot.entries.first())
                                .map(|entry| entry.name.clone())
                        })?
                    });
                    let open_form = editor.open_form.take();
                    editor.snapshot = Some(snapshot);
                    editor.current = true;
                    if !editor.keep_draft {
                        editor.select(selected);
                        if let Some(form) = open_form {
                            let allowed = editor.selected.as_deref().is_some_and(|name| {
                                editor
                                    .snapshot
                                    .as_ref()
                                    .and_then(|snapshot| {
                                        snapshot.entries.iter().find(|entry| entry.name == name)
                                    })
                                    .is_some_and(|entry| match form {
                                        super::RemoteForm::Rename => entry.can_rename,
                                        super::RemoteForm::Remove => entry.can_remove,
                                        super::RemoteForm::Edit => entry.can_edit,
                                        super::RemoteForm::Add => false,
                                    })
                            });
                            if allowed {
                                editor.form = Some(form);
                            }
                        }
                    }
                    editor.keep_draft = false;
                    editor.select_first = false;
                    dialog.status.clear();
                }
                Err(error) => {
                    editor.current = false;
                    dialog.error = Some(error);
                }
            },
            (
                Kind::Reset {
                    source, prepared, ..
                },
                ResultMessage::Reset {
                    source: requested,
                    result,
                },
            ) if *source == requested => match result {
                Ok(details) => *prepared = Some(details),
                Err(error) => dialog.error = Some(error),
            },
            _ => {}
        }
    }

    pub(in crate::app) fn finish_ref_operation(&mut self, success: OperationKind, succeeded: bool) {
        if succeeded
            && matches!(
                success,
                OperationKind::TrackingUpdated | OperationKind::TrackingStopped
            )
        {
            self.tracking.branch_changed();
        }
        if matches!(
            success,
            OperationKind::RemoteBranchPushed
                | OperationKind::RemoteBranchDeleted
                | OperationKind::LocalBranchPushed
                | OperationKind::CommitsPushed
                | OperationKind::TrackingUpdated
                | OperationKind::TrackingStopped
        ) {
            self.manager.cancel = None;
            return;
        }
        if matches!(
            success,
            OperationKind::TagPushed | OperationKind::TagDeleted
        ) {
            self.manager.cancel = None;
        }
        if success == OperationKind::RemoteConfigurationUpdated {
            self.tracking.branch_changed();
            self.invalidate_repository_hosting();
            if succeeded {
                if let Some(dialog) = &self.branches.ref_dialog {
                    if let Kind::Remotes(editor) = &dialog.kind {
                        if editor.form == Some(super::RemoteForm::Rename) {
                            if let Some(old_name) = editor.selected.as_deref() {
                                if let Some(defaults) =
                                    self.manager.preferences.pull_defaults.get_mut(&dialog.root)
                                {
                                    if defaults.remote == old_name {
                                        defaults.remote = editor.name.clone();
                                    }
                                }
                            }
                        }
                    }
                }
                self.branches.ref_dialog = None;
            } else if let Some(dialog) = &mut self.branches.ref_dialog {
                if let Kind::Remotes(editor) = &mut dialog.kind {
                    editor.keep_draft = true;
                }
                dialog.running = false;
                dialog.error = self.workspace.error.clone();
                dialog.reload_pending = true;
            }
        } else if succeeded {
            self.branches.ref_dialog = None;
        } else {
            self.ref_worker_failed();
        }
    }

    pub(in crate::app) fn ref_worker_failed(&mut self) {
        if let Some(dialog) = &mut self.branches.ref_dialog {
            dialog.running = false;
            dialog.confirmed = false;
            dialog.error = self.workspace.error.clone();
            if matches!(dialog.kind, Kind::Delete { .. }) {
                if let Some(error) = dialog.error.clone() {
                    dialog.status = error;
                }
            }
            match &mut dialog.kind {
                Kind::Delete { prepared, .. } => *prepared = None,
                Kind::UndoLastCommit { prepared } => {
                    *prepared = None;
                    dialog.status = "Not available".into();
                }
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
                Kind::AddTagRemote => {}
                Kind::Remotes(editor) => {
                    editor.current = false;
                    editor.confirm_remove = false;
                }
            }
        }
    }
}
