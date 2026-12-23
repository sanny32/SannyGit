use super::{SannyGitApp, WorkerResult};
use crate::app::operation::OperationKind;
use crate::{branches, models::RefKind, remotes};
use std::sync::{atomic::AtomicBool, Arc};

pub struct Dialog {
    pub root: String,
    pub commit: String,
    pub subject: String,
    pub branch_name: String,
    pub upstream: String,
    pub force_with_lease: bool,
    pub preview: Option<remotes::PushUpToPreview>,
    pub error: Option<String>,
}

impl SannyGitApp {
    #[cfg(test)]
    pub(crate) fn set_test_push_up_to(
        &mut self,
        preview: Option<remotes::PushUpToPreview>,
        error: Option<&str>,
        force_with_lease: bool,
    ) {
        self.dialogs.push_up_to = Some(Dialog {
            root: "/repo".into(),
            commit: "aaaaaaa111111111111111111111111111111111".into(),
            subject: "Subject".into(),
            branch_name: "main".into(),
            upstream: "origin/main".into(),
            force_with_lease,
            preview,
            error: error.map(str::to_owned),
        });
    }

    pub fn push_up_to_commit(&self) -> Option<String> {
        if self.busy() || !self.view_is_current() || !self.branches.current {
            return None;
        }
        self.repository_list
            .repositories
            .get(self.repository_list.selected_repository)?;
        self.branches.entries.iter().find(|entry| {
            entry.kind == RefKind::Local && entry.current && entry.upstream.is_some()
        })?;
        let commit = self.selected_history_commit()?;
        branches::is_commit_id(&commit.hash).then(|| commit.hash.clone())
    }

    pub fn open_push_up_to(&mut self, commit: String) {
        if self.busy()
            || !self.view_is_current()
            || !self.branches.current
            || !branches::is_commit_id(&commit)
        {
            return;
        }
        let Some(repository) = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
        else {
            return;
        };
        let Some(branch) = self.branches.entries.iter().find(|entry| {
            entry.kind == RefKind::Local && entry.current && entry.upstream.is_some()
        }) else {
            return;
        };
        let root = repository.path.clone();
        let subject = self
            .workspace
            .history
            .commits
            .iter()
            .find(|entry| entry.hash == commit)
            .map(|entry| entry.subject().to_owned())
            .unwrap_or_else(|| commit.chars().take(12).collect());
        self.dialogs.push_up_to = Some(Dialog {
            root: root.clone(),
            commit: commit.clone(),
            subject,
            branch_name: branch.name.clone(),
            upstream: branch.upstream.clone().unwrap_or_default(),
            force_with_lease: false,
            preview: None,
            error: None,
        });
        if !self.start_worker(move |git| WorkerResult::PushUpToDetails {
            root: root.clone(),
            result: remotes::preview_push_up_to(git, std::path::Path::new(&root), &commit),
        }) {
            self.dialogs.push_up_to = None;
        }
    }

    pub(super) fn apply_push_up_to(
        &mut self,
        root: String,
        result: Result<remotes::PushUpToPreview, String>,
    ) {
        let Some(dialog) = self
            .dialogs
            .push_up_to
            .as_mut()
            .filter(|dialog| crate::repository::same_path(&dialog.root, &root))
        else {
            return;
        };
        match result {
            Ok(preview) if preview.commit.eq_ignore_ascii_case(&dialog.commit) => {
                dialog.branch_name.clone_from(&preview.branch_name);
                dialog.upstream = format!(
                    "{}/{}",
                    preview.remote,
                    preview
                        .destination
                        .strip_prefix("refs/heads/")
                        .unwrap_or(&preview.destination)
                );
                dialog.force_with_lease = false;
                dialog.preview = Some(preview);
                dialog.error = None;
            }
            Ok(_) => {
                dialog.force_with_lease = false;
                dialog.preview = None;
                dialog.error = Some("The selected commit changed. Close and reopen Push.".into());
            }
            Err(error) => {
                dialog.force_with_lease = false;
                dialog.preview = None;
                dialog.error = Some(error);
            }
        }
    }

    pub fn submit_push_up_to(&mut self) {
        if !self.allows(super::Action::MutateCurrent) {
            return;
        }
        let Some(dialog) = &self.dialogs.push_up_to else {
            return;
        };
        if !self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
            .is_some_and(|repository| crate::repository::same_path(&repository.path, &dialog.root))
        {
            return;
        }
        let force_with_lease = dialog.force_with_lease;
        let Some(preview) = dialog.preview.clone().filter(|preview| {
            if force_with_lease {
                preview.can_force_push()
            } else {
                preview.fast_forward
            }
        }) else {
            return;
        };
        let Some(launch) = self.begin_operation("Pushing commits…", false) else {
            return;
        };
        let root = launch.root.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        self.manager.cancel = Some(cancel.clone());
        let started = self.start_background_operation(move |git| {
            let outcome = remotes::push_up_to(git, &root, &preview, force_with_lease, &cancel);
            super::worker::counted_operation(
                git,
                &root,
                false,
                OperationKind::CommitsPushed,
                outcome,
                true,
            )
        });
        if started {
            self.dialogs.push_up_to = None;
        }
        self.finish_operation_launch(launch, started);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{TempRepo, SYSTEM_GIT};
    use std::time::{Duration, Instant};

    fn wait(app: &mut SannyGitApp) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while app.busy() {
            app.poll_worker();
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn pushing_up_to_a_commit_stops_at_that_commit() {
        let repo = TempRepo::new();
        let origin = repo.0.join("origin.git");
        repo.git(&[
            "init",
            "--bare",
            "--initial-branch=main",
            origin.to_str().unwrap(),
        ]);
        repo.git(&["remote", "add", "origin", origin.to_str().unwrap()]);
        repo.git(&["commit", "--allow-empty", "-m", "base"]);
        repo.git(&["push", "-u", "origin", "main"]);
        repo.git(&["commit", "--allow-empty", "-m", "middle"]);
        let middle = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
        repo.git(&["commit", "--allow-empty", "-m", "tip"]);
        let tip = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();

        let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
        app.apply_snapshot(crate::git::load(&SYSTEM_GIT, &repo.0).unwrap());
        app.branches.current = true;
        app.branches.entries = crate::branches::load(&SYSTEM_GIT, &repo.0).unwrap().refs;
        app.workspace.history.commits = vec![crate::models::Commit::new(
            "middle",
            String::new(),
            String::new(),
            String::new(),
            middle.clone(),
            Vec::new(),
            0,
        )];
        app.open_push_up_to("abc".into());
        assert!(app.dialogs.push_up_to.is_none() && !app.busy());
        app.open_push_up_to(middle.clone());
        wait(&mut app);
        let Some(dialog) = app.dialogs.push_up_to.as_ref() else {
            panic!("push dialog did not open");
        };
        assert!(dialog.error.is_none(), "{:?}", dialog.error);
        assert_eq!(dialog.subject, "middle");
        let Some(preview) = dialog.preview.as_ref() else {
            panic!("push preview did not load");
        };
        assert!(preview.fast_forward);
        app.submit_push_up_to();
        assert!(app.dialogs.push_up_to.is_none() && app.busy());
        assert_eq!(app.workspace.status, "Pushing commits…");
        wait(&mut app);
        assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
        assert_eq!(app.workspace.status, "Commits pushed");
        assert_eq!(repo.git(&["rev-parse", "HEAD"]).trim(), tip);
        assert_eq!(
            repo.git(&["rev-parse", "refs/remotes/origin/main"]).trim(),
            middle
        );
        assert_eq!(
            crate::git::text(
                crate::git::run(&SYSTEM_GIT, &origin, &["rev-parse", "refs/heads/main"]).unwrap()
            )
            .unwrap()
            .trim(),
            middle
        );

        app.branches.current = true;
        app.branches.entries = crate::branches::load(&SYSTEM_GIT, &repo.0).unwrap().refs;
        app.open_push_up_to(middle.clone());
        wait(&mut app);
        let Some(dialog) = app.dialogs.push_up_to.as_ref() else {
            panic!("push dialog did not open for a contained commit");
        };
        assert!(dialog.error.is_none(), "{:?}", dialog.error);
        assert!(dialog
            .preview
            .as_ref()
            .is_some_and(|preview| preview.already_pushed && !preview.fast_forward));
        app.submit_push_up_to();
        assert!(app.dialogs.push_up_to.is_some() && !app.busy());
    }

    #[test]
    fn push_up_to_requires_force_with_lease_opt_in_for_non_fast_forward() {
        let repo = TempRepo::new();
        let origin = repo.0.join("origin.git");
        repo.git(&[
            "init",
            "--bare",
            "--initial-branch=main",
            origin.to_str().unwrap(),
        ]);
        repo.git(&["remote", "add", "origin", origin.to_str().unwrap()]);
        repo.git(&["commit", "--allow-empty", "-m", "base"]);
        repo.git(&["commit", "--allow-empty", "-m", "published"]);
        let published = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
        repo.git(&["push", "-u", "origin", "main"]);
        repo.git(&["commit", "--amend", "--allow-empty", "-m", "rewritten"]);
        let rewritten = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();

        let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
        app.apply_snapshot(crate::git::load(&SYSTEM_GIT, &repo.0).unwrap());
        app.branches.current = true;
        app.branches.entries = crate::branches::load(&SYSTEM_GIT, &repo.0).unwrap().refs;
        app.workspace.history.commits = vec![crate::models::Commit::new(
            "rewritten",
            String::new(),
            String::new(),
            String::new(),
            rewritten.clone(),
            Vec::new(),
            0,
        )];
        app.open_push_up_to(rewritten.clone());
        wait(&mut app);
        let dialog = app
            .dialogs
            .push_up_to
            .as_ref()
            .expect("push dialog did not open");
        assert!(!dialog.force_with_lease);
        assert!(dialog
            .preview
            .as_ref()
            .is_some_and(|preview| !preview.fast_forward && preview.can_force_push()));

        // Without opt-in, submit refuses to start a push.
        app.submit_push_up_to();
        assert!(app.dialogs.push_up_to.is_some() && !app.busy());
        assert_eq!(
            crate::git::text(
                crate::git::run(&SYSTEM_GIT, &origin, &["rev-parse", "refs/heads/main"]).unwrap()
            )
            .unwrap()
            .trim(),
            published
        );

        // After opting in, submit runs --force-with-lease and updates both remote and tracking ref.
        app.dialogs.push_up_to.as_mut().unwrap().force_with_lease = true;
        app.submit_push_up_to();
        assert!(app.dialogs.push_up_to.is_none() && app.busy());
        wait(&mut app);
        assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
        assert_eq!(app.workspace.status, "Commits pushed");
        assert_eq!(
            crate::git::text(
                crate::git::run(&SYSTEM_GIT, &origin, &["rev-parse", "refs/heads/main"]).unwrap()
            )
            .unwrap()
            .trim(),
            rewritten
        );
        assert_eq!(
            repo.git(&["rev-parse", "refs/remotes/origin/main"]).trim(),
            rewritten
        );
    }
}
