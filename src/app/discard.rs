use super::{SannyGitApp, WorkerResult};
use crate::app::operation::OperationKind;
use crate::git::GitContext;
use crate::{discard as backend, git, models::ChangeKind};
use std::path::PathBuf;

pub struct Dialog {
    pub root: String,
    pub path: String,
    pub action: backend::Action,
    pub prepared: Option<backend::Prepared>,
    pub paths: Vec<String>,
    pub additional: Vec<backend::Prepared>,
    pub confirmed: bool,
    pub running: bool,
    pub error: Option<String>,
}

impl SannyGitApp {
    pub fn discard_blocker(&self) -> Option<&'static str> {
        self.file_action_blocker(false)
    }

    pub fn remove_blocker(&self) -> Option<&'static str> {
        self.file_action_blocker(true)
    }

    fn file_action_blocker(&self, remove: bool) -> Option<&'static str> {
        if self.busy() {
            Some("Wait for the current operation to finish")
        } else if self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .is_none()
        {
            Some("Open a repository first")
        } else if !self.view_is_current() {
            Some("Refresh the repository before discarding changes")
        } else if self.selected_change_indices().is_empty() {
            Some("Select changed files first")
        } else {
            for index in self.selected_change_indices() {
                let change = &self.workspace.changes[index];
                if remove && matches!(change.kind, ChangeKind::Untracked | ChangeKind::Ignored) {
                    return Some("Select tracked files to remove");
                }
                if change.kind == ChangeKind::Conflicted && !self.workspace.merging {
                    return Some("Resolve conflicts outside SannyGit");
                }
                if !remove && self.workspace.merging && change.original_path.is_some() {
                    return Some(
                        "Review both paths of a merge rename before restoring them with Git",
                    );
                }
                if !remove
                    && !self.workspace.merging
                    && !change.unstaged
                    && !matches!(change.kind, ChangeKind::Untracked | ChangeKind::Ignored)
                {
                    return Some("Only staged changes remain in a selected file; use Unstage separately before discarding");
                }
            }
            None
        }
    }

    pub fn open_discard(&mut self) {
        self.open_file_action(false);
    }

    pub fn open_remove(&mut self) {
        self.open_file_action(true);
    }

    fn open_file_action(&mut self, remove: bool) {
        if self.file_action_blocker(remove).is_some() {
            return;
        }
        let selected = self.selected_change_indices();
        let change = &self.workspace.changes[selected[0]];
        self.dialogs.discard_dialog = Some(Dialog {
            root: self.repository_list.repositories[self.repository_list.selected_repository]
                .path
                .clone(),
            path: change.path.clone(),
            action: if remove {
                backend::Action::Remove
            } else if self.workspace.merging
                && (change.staged || change.kind == ChangeKind::Conflicted)
            {
                backend::Action::RestoreHead
            } else if matches!(change.kind, ChangeKind::Untracked | ChangeKind::Ignored) {
                backend::Action::DeleteUntracked
            } else {
                backend::Action::Restore
            },
            prepared: None,
            paths: self
                .selected_change_indices()
                .iter()
                .map(|&i| self.workspace.changes[i].path.clone())
                .collect(),
            additional: Vec::new(),
            confirmed: false,
            running: false,
            error: None,
        });
        self.reload_discard();
    }

    pub fn reload_discard(&mut self) {
        if self.busy() {
            return;
        }
        let Some(dialog) = &mut self.dialogs.discard_dialog else {
            return;
        };
        dialog.prepared = None;
        dialog.additional.clear();
        dialog.confirmed = false;
        dialog.error = None;
        let root = dialog.root.clone();
        let path = dialog.path.clone();
        let merging = self.workspace.merging;
        let remove = dialog.action == backend::Action::Remove;
        let prepare = move |git: &GitContext, root: &PathBuf, path: &str| {
            if merging || remove {
                backend::prepare_action(git, root, path, remove, merging)
            } else {
                backend::prepare(git, root, path)
            }
        };
        if dialog.paths.len() > 1 {
            let paths = dialog.paths.clone();
            self.start_worker(move |git| WorkerResult::DiscardBatchPrepared {
                result: backend::prepare_many(
                    git,
                    std::path::Path::new(&root),
                    &paths,
                    remove,
                    merging,
                ),
                root,
                paths,
            });
            return;
        }
        if !self.start_worker(move |git| WorkerResult::DiscardPrepared {
            result: prepare(git, &PathBuf::from(&root), &path),
            root,
            path,
        }) {
            if let Some(dialog) = &mut self.dialogs.discard_dialog {
                dialog.error = self.workspace.error.clone();
            }
        }
    }

    pub fn confirm_discard(&mut self) {
        if !self.allows(super::Action::MutateCurrent) {
            return;
        }
        let Some(dialog) = &mut self.dialogs.discard_dialog else {
            return;
        };
        if !dialog.confirmed || dialog.running || dialog.prepared.is_none() {
            return;
        }
        if !self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .is_some_and(|repo| crate::repository::same_path(&repo.path, &dialog.root))
        {
            return;
        }
        let Some(prepared) = dialog.prepared.clone() else {
            return;
        };
        if prepared.action != dialog.action || prepared.path != dialog.path {
            return;
        }
        let root = PathBuf::from(&dialog.root);
        let mut entries = vec![prepared.clone()];
        entries.extend(dialog.additional.clone());
        if dialog.paths.len() > 1
            && entries
                .iter()
                .map(|entry| &entry.path)
                .ne(dialog.paths.iter())
        {
            return;
        }
        dialog.running = true;
        dialog.error = None;
        let Some(launch) = self.begin_operation("Discard operation in progress…", false) else {
            return;
        };
        if !self.start_background_operation(move |git| WorkerResult::Operation {
            committed: false,
            kind: if prepared.action == backend::Action::Remove {
                OperationKind::FilesRemoved
            } else if entries.len() > 1 {
                OperationKind::FilesDiscarded
            } else {
                match prepared.action {
                    backend::Action::Restore => OperationKind::FileRestored,
                    backend::Action::DeleteUntracked => OperationKind::UntrackedDeleted,
                    backend::Action::RestoreHead => OperationKind::MergeChangesDiscarded,
                    backend::Action::Remove => OperationKind::FilesRemoved,
                }
            },
            outcome: backend::execute_many(git, &root, &entries),
            snapshot: git::load(git, &root),
        }) {
            self.finish_discard(false);
            self.finish_operation_launch(launch, false);
        }
    }

    pub(super) fn apply_discard_prepared(
        &mut self,
        root: String,
        path: String,
        result: Result<backend::Prepared, String>,
    ) {
        let Some(dialog) = self.dialogs.discard_dialog.as_mut().filter(|dialog| {
            crate::repository::same_path(&dialog.root, &root) && dialog.path == path
        }) else {
            return;
        };
        match result {
            Ok(prepared) if prepared.action == dialog.action => dialog.prepared = Some(prepared),
            Ok(_) => dialog.error = Some("The file's tracking state changed. Cancel and reopen Discard to review the correct action.".into()),
            Err(error) => dialog.error = Some(error),
        }
    }

    pub(super) fn apply_discard_batch(
        &mut self,
        root: String,
        paths: Vec<String>,
        result: Result<Vec<backend::Prepared>, String>,
    ) {
        let Some(dialog) = self.dialogs.discard_dialog.as_mut().filter(|dialog| {
            crate::repository::same_path(&dialog.root, &root) && dialog.paths == paths
        }) else {
            return;
        };
        match result {
            Ok(mut entries)
                if entries.iter().map(|entry| &entry.path).eq(paths.iter())
                    && !entries.is_empty() =>
            {
                let first = entries.remove(0);
                if first.action != dialog.action {
                    dialog.error =
                        Some("Tracking state changed. Cancel and reopen Discard.".into());
                    return;
                }
                dialog.prepared = Some(first);
                dialog.additional = entries;
            }
            Ok(_) => {
                dialog.error = Some("Selected files changed. Cancel and reopen Discard.".into())
            }
            Err(error) => dialog.error = Some(error),
        }
    }

    pub(super) fn finish_discard(&mut self, succeeded: bool) {
        if succeeded {
            self.dialogs.discard_dialog = None;
        } else if let Some(dialog) = &mut self.dialogs.discard_dialog {
            dialog.running = false;
            dialog.prepared = None;
            dialog.additional.clear();
            dialog.confirmed = false;
            dialog.error = self.workspace.error.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::SYSTEM_GIT;
    use crate::{test_support::TempRepo, theme::ThemeChoice};
    use std::time::{Duration, Instant};

    fn wait(app: &mut SannyGitApp) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while app.busy() {
            assert!(Instant::now() < deadline);
            app.poll_worker();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn opened() -> (TempRepo, SannyGitApp) {
        let repo = TempRepo::new();
        repo.write("file", "base\n");
        git::commit(&SYSTEM_GIT, &repo.0, "Base", git::CommitContents::All).unwrap();
        repo.write("file", "staged\n");
        repo.git(&["add", "file"]);
        repo.write("file", "unstaged\n");
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
        app.workspace.commit.message = "Keep commit draft".into();
        (repo, app)
    }

    #[test]
    fn group_discard_reviews_all_paths_and_requires_one_explicit_confirmation() {
        let (repo, mut app) = opened();
        repo.write("new", "remove\n");
        repo.write("other", "keep\n");
        app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
        app.workspace.selection.paths = ["file".into(), "new".into()].into_iter().collect();
        let index = repo.git(&["ls-files", "--stage"]);
        app.open_discard();
        wait(&mut app);
        let dialog = app.dialogs.discard_dialog.as_ref().unwrap();
        assert_eq!(dialog.paths, vec!["file", "new"]);
        assert!(dialog.prepared.is_some());
        assert_eq!(dialog.additional.len(), 1);
        app.confirm_discard();
        assert!(!app.busy());
        assert!(repo.0.join("new").exists());
        app.dialogs.discard_dialog.as_mut().unwrap().confirmed = true;
        app.confirm_discard();
        wait(&mut app);
        assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
        assert!(app.dialogs.discard_dialog.is_none());
        assert_eq!(
            std::fs::read_to_string(repo.0.join("file")).unwrap(),
            "staged\n"
        );
        assert!(!repo.0.join("new").exists());
        assert_eq!(
            std::fs::read_to_string(repo.0.join("other")).unwrap(),
            "keep\n"
        );
        assert_eq!(repo.git(&["ls-files", "--stage"]), index);
        assert_eq!(app.workspace.commit.message, "Keep commit draft");
    }

    #[test]
    fn cancellation_and_unchecked_confirmation_cannot_modify_the_file_or_index() {
        let (repo, mut app) = opened();
        let index = repo.git(&["ls-files", "--stage"]);
        app.open_discard();
        app.dialogs.discard_dialog = None;
        wait(&mut app);
        assert!(app.dialogs.discard_dialog.is_none());
        assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"unstaged\n");
        app.open_discard();
        wait(&mut app);
        app.confirm_discard();
        assert!(!app.busy());
        assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"unstaged\n");
        assert_eq!(repo.git(&["ls-files", "--stage"]), index);
        app.dialogs.discard_dialog.as_mut().unwrap().confirmed = true;
        app.confirm_discard();
        wait(&mut app);
        assert!(app.workspace.error.is_none());
        assert!(app.dialogs.discard_dialog.is_none());
        assert_eq!(app.workspace.status, "File restored from index");
        assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"staged\n");
        assert_eq!(repo.git(&["ls-files", "--stage"]), index);
        assert_eq!(app.workspace.commit.message, "Keep commit draft");
    }

    #[test]
    fn stale_review_keeps_new_work_and_resets_confirmation_until_reload() {
        let (repo, mut app) = opened();
        app.open_discard();
        wait(&mut app);
        repo.write("file", "external new work\n");
        app.dialogs.discard_dialog.as_mut().unwrap().confirmed = true;
        app.confirm_discard();
        wait(&mut app);
        assert!(app
            .workspace
            .error
            .as_deref()
            .unwrap()
            .contains("changed after review"));
        let dialog = app.dialogs.discard_dialog.as_ref().unwrap();
        assert!(!dialog.confirmed && !dialog.running && dialog.prepared.is_none());
        assert_eq!(
            std::fs::read(repo.0.join("file")).unwrap(),
            b"external new work\n"
        );
        app.confirm_discard();
        assert!(!app.busy());
        app.reload_discard();
        wait(&mut app);
        assert!(!app.dialogs.discard_dialog.as_ref().unwrap().confirmed);
        app.dialogs.discard_dialog.as_mut().unwrap().confirmed = true;
        app.confirm_discard();
        wait(&mut app);
        assert!(app.workspace.error.is_none());
        assert!(app.dialogs.discard_dialog.is_none());
        assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"staged\n");
    }

    #[test]
    fn staged_only_changes_require_a_separate_unstage_action() {
        let (repo, mut app) = opened();
        repo.git(&["add", "file"]);
        app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
        assert!(app.discard_blocker().unwrap().contains("Unstage"));
        app.open_discard();
        assert!(app.dialogs.discard_dialog.is_none());
        app.set_staged(0, false);
        wait(&mut app);
        assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"unstaged\n");
        assert!(app.discard_blocker().is_none());
        app.open_discard();
        wait(&mut app);
        app.dialogs.discard_dialog.as_mut().unwrap().confirmed = true;
        app.confirm_discard();
        wait(&mut app);
        assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"base\n");
        assert!(repo.git(&["diff", "--cached", "--name-only"]).is_empty());
        assert_eq!(app.workspace.commit.message, "Keep commit draft");
    }

    #[test]
    fn an_untracked_file_staged_after_review_is_not_deleted() {
        let repo = TempRepo::new();
        repo.write("new", "keep new\n");
        let mut app = SannyGitApp::with_theme(ThemeChoice::Dark);
        app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
        app.open_discard();
        wait(&mut app);
        assert_eq!(
            app.dialogs.discard_dialog.as_ref().unwrap().action,
            backend::Action::DeleteUntracked
        );
        repo.git(&["add", "new"]);
        app.dialogs.discard_dialog.as_mut().unwrap().confirmed = true;
        app.confirm_discard();
        wait(&mut app);
        assert!(app.workspace.error.is_some());
        assert_eq!(std::fs::read(repo.0.join("new")).unwrap(), b"keep new\n");
        assert_eq!(repo.git(&["show", ":new"]), "keep new\n");
        assert!(!app.dialogs.discard_dialog.as_ref().unwrap().confirmed);
    }

    #[test]
    fn repository_changes_and_late_reviews_cannot_target_another_file() {
        let (repo, mut app) = opened();
        app.open_discard();
        wait(&mut app);
        let prepared = app
            .dialogs
            .discard_dialog
            .as_ref()
            .unwrap()
            .prepared
            .clone()
            .unwrap();
        app.apply_discard_prepared(
            "/another-repository".into(),
            "file".into(),
            Err("Late error".into()),
        );
        assert!(app.dialogs.discard_dialog.as_ref().unwrap().error.is_none());
        app.dialogs.discard_dialog.as_mut().unwrap().confirmed = true;
        app.repository_list.selected_repository = usize::MAX;
        app.confirm_discard();
        assert!(!app.busy());
        assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"unstaged\n");
        let root = app.dialogs.discard_dialog.as_ref().unwrap().root.clone();
        app.dialogs.discard_dialog = None;
        app.apply_discard_prepared(root, "file".into(), Ok(prepared));
        assert!(app.dialogs.discard_dialog.is_none());
    }
    #[test]
    fn disconnected_worker_resets_the_dialog_without_changing_files() {
        let (repo, mut app) = opened();
        app.open_discard();
        wait(&mut app);
        let dialog = app.dialogs.discard_dialog.as_mut().unwrap();
        dialog.confirmed = true;
        dialog.running = true;
        app.set_view_current(false);
        let (sender, receiver) = std::sync::mpsc::channel();
        app.tasks.worker = Some(receiver.into());
        drop(sender);
        app.poll_worker();
        assert!(!app.busy());
        let dialog = app.dialogs.discard_dialog.as_ref().unwrap();
        assert!(!dialog.running && !dialog.confirmed && dialog.prepared.is_none());
        assert!(dialog
            .error
            .as_deref()
            .unwrap()
            .contains("stopped unexpectedly"));
        assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"unstaged\n");
        assert_eq!(repo.git(&["show", ":file"]), "staged\n");
    }
}
