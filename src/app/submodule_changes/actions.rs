use eframe::egui::Context;
use std::path::PathBuf;

use crate::{
    app::{Action, SannyGitApp, WorkerResult},
    git,
    ui::{self, FileAction},
};

use super::changes;

pub(in crate::app) struct Loaded {
    parent: PathBuf,
    path: String,
    action: FileAction,
    result: Result<Worktree, String>,
}

struct Worktree {
    snapshot: git::Snapshot,
    lfs: Option<crate::lfs::LfsAvailability>,
}

pub(crate) struct Session {
    pub(crate) app: SannyGitApp,
    pending: Option<(String, FileAction)>,
    pub(crate) commit_open: bool,
}

impl Session {
    #[cfg(test)]
    pub(crate) fn for_test(app: SannyGitApp, commit_open: bool) -> Self {
        Self {
            app,
            pending: None,
            commit_open,
        }
    }

    pub(crate) fn has_ui(&self) -> bool {
        self.commit_open
            || self.app.modal_dialog_open()
            || self.app.history_window().commit_details_open
            || self.app.dialogs.index_editor.is_some()
            || self.app.conflict_solver_open()
    }
}

impl SannyGitApp {
    #[cfg(test)]
    pub(crate) fn set_test_submodule_action(&mut self, app: SannyGitApp, commit_open: bool) {
        self.workspace.submodule_action = Some(Box::new(Session::for_test(app, commit_open)));
    }

    pub(crate) fn can_open_submodule_file_action(&self, index: usize) -> bool {
        let view = &self.workspace.submodule_changes;
        self.allows(Action::MutateOpen)
            && self.workspace.submodule_action.is_none()
            && view.root.as_deref() == self.current_repo_path()
            && view
                .entries
                .get(index)
                .is_some_and(|entry| self.submodule_file_visible(entry))
    }

    pub(crate) fn open_submodule_file_action(&mut self, index: usize, action: FileAction) {
        if !self.can_open_submodule_file_action(index) {
            return;
        }
        let Some(parent) = self.current_repo_path().map(PathBuf::from) else {
            return;
        };
        let key = self.workspace.submodule_changes.entries[index].key.clone();
        let show_ignored = self.settings.preferences.show_ignored_files;
        if self.start_background_operation(move |git| {
            let result = (|| {
                let root = changes::registered_root(git, &parent, &key.module)?;
                let mut snapshot = git::load(git, &root)?;
                if PathBuf::from(&snapshot.repository.path)
                    .canonicalize()
                    .ok()
                    .as_ref()
                    != Some(&root)
                {
                    return Err(crate::i18n::tr_msg(
                        "The submodule is no longer available at its registered path.",
                    ));
                }
                if show_ignored {
                    snapshot.changes.extend(git::ignored_changes(git, &root)?);
                }
                if !snapshot
                    .changes
                    .iter()
                    .any(|change| change.path == key.path)
                {
                    return Err(crate::i18n::tr_msg(
                        "The submodule file no longer appears in Changes.",
                    ));
                }
                let needs_lfs = matches!(
                    action,
                    FileAction::LfsTrack
                        | FileAction::LfsLock
                        | FileAction::LfsUnlock
                        | FileAction::LfsPrune
                );
                let lfs = if needs_lfs {
                    Some(crate::lfs::availability(git, &root)?)
                } else {
                    None
                };
                Ok(Worktree { snapshot, lfs })
            })();
            WorkerResult::SubmoduleFile(Box::new(Loaded {
                parent,
                path: key.path,
                action,
                result,
            }))
        }) {
            self.workspace.error = None;
            self.workspace.status = "Loading submodule changes…".into();
        }
    }

    pub(in crate::app) fn finish_submodule_file_action(&mut self, loaded: Loaded) {
        if !self.current_repo_path().is_some_and(|root| {
            crate::repository::same_path(root, &loaded.parent.to_string_lossy())
        }) {
            return;
        }
        match loaded.result {
            Ok(Worktree { snapshot, lfs }) => {
                let root = snapshot.repository.path.clone();
                let mut app = SannyGitApp::with_theme(self.settings.theme);
                app.settings.preferences = self.settings.preferences.clone();
                crate::i18n::activate(app.settings.preferences.language);
                app.settings.interface_style = self.settings.interface_style;
                app.settings.llm_config = self.settings.llm_config.clone();
                app.settings.repository_llm_configs = self.settings.repository_llm_configs.clone();
                app.settings.repository_llm_instructions =
                    self.settings.repository_llm_instructions.clone();
                app.apply_snapshot(snapshot);
                if let Some(lfs) = lfs {
                    app.manager.lfs_availability = Some((root, lfs));
                }
                self.workspace.status = "Ready".into();
                self.workspace.submodule_action = Some(Box::new(Session {
                    app,
                    pending: Some((loaded.path, loaded.action)),
                    commit_open: false,
                }));
            }
            Err(error) => {
                self.workspace.error = Some(error);
                self.workspace.status = "Operation failed".into();
            }
        }
    }

    pub(in crate::app) fn run_submodule_file_action(&mut self, ctx: &Context) {
        let Some(mut session) = self.workspace.submodule_action.take() else {
            return;
        };
        let app = &mut session.app;
        let worker_running = app.busy();
        app.poll_worker();
        app.poll_conflict_ai();
        app.poll_view_reads();
        app.poll_refs();
        app.poll_index_editor(ctx);
        if let Some((path, action)) = session.pending.take() {
            if let Some(index) = app
                .workspace
                .changes
                .iter()
                .position(|change| change.path == path)
            {
                let mut visible = app.visible_change_indices();
                if !visible.contains(&index) {
                    visible.push(index);
                }
                app.select_change(index, false, false, &visible);
                if let Some(reason) = ui::selected_file_action_blocker(app, index, &action) {
                    app.workspace.error = Some(reason);
                } else if action == FileAction::Commit {
                    session.commit_open = true;
                } else {
                    ui::apply_file_action(ctx, app, index, action, &visible);
                }
            } else {
                app.workspace.error = Some(crate::i18n::tr_msg(
                    "The submodule file no longer appears in Changes.",
                ));
            }
        }
        if app.history_window().commit_details_open {
            app.with_history_window(|app| {
                app.load_history();
                app.load_commit_preview();
            });
        }
        app.load_refs();
        app.load_selected_diff(ctx);
        if app.busy() || worker_running {
            self.workspace.status.clone_from(&app.workspace.status);
        }
        if worker_running && !app.busy() {
            use crate::app::operation::OperationKind;
            if [OperationKind::CommitCreated, OperationKind::CommitAmended]
                .iter()
                .any(|kind| app.workspace.status == kind.message())
            {
                session.commit_open = false;
            }
            self.refresh_submodule_files();
            self.workspace.working_tree.read_soon();
        }
        if session.has_ui() || session.app.busy() {
            self.workspace.submodule_action = Some(session);
        }
    }
}
