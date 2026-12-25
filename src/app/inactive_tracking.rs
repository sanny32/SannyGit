use super::SannyGitApp;
use crate::app::tasks::TaskHandle;
use crate::{
    logging::{self, Level},
    tracking::{self, Status},
};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{atomic::AtomicBool, Arc},
    time::{Duration, Instant},
};

pub(crate) const INACTIVE_FETCH_INTERVAL: Duration = Duration::from_secs(120);

struct InactiveUpdate {
    path: String,
    result: Result<Option<Status>, String>,
}

#[derive(Default)]
pub struct InactiveMonitor {
    statuses: HashMap<String, Status>,
    last_checked: HashMap<String, Instant>,
    in_flight: Option<String>,
    receiver: Option<TaskHandle<InactiveUpdate>>,
    cancel: Option<Arc<AtomicBool>>,
}

impl InactiveMonitor {
    pub fn cancel(&mut self) {
        if let Some(cancel) = self.cancel.take() {
            crate::git::signal_cancel(&cancel);
        }
        self.receiver = None;
        self.in_flight = None;
    }

    pub fn set_auto_fetch(&mut self, enabled: bool) {
        if !enabled {
            self.cancel();
            self.statuses.clear();
            self.last_checked.clear();
        }
    }

    pub fn status(&self, path: &str) -> Option<&Status> {
        self.statuses.get(path).or_else(|| {
            self.statuses
                .iter()
                .find(|(stored, _)| crate::repository::same_path(stored, path))
                .map(|(_, status)| status)
        })
    }

    fn drop_path(&mut self, path: &str) {
        self.statuses
            .retain(|stored, _| !crate::repository::same_path(stored, path));
        self.last_checked
            .retain(|stored, _| !crate::repository::same_path(stored, path));
    }

    /// Keep the counts last read while this repository was open.
    pub fn remember(&mut self, path: &str, status: Status) {
        self.drop_path(path);
        self.statuses.insert(path.to_owned(), status);
        self.last_checked.insert(path.to_owned(), Instant::now());
    }

    /// The open repository changed and the cached counts no longer match it.
    pub fn mark_stale(&mut self, path: &str) {
        self.drop_path(path);
        if self
            .in_flight
            .as_deref()
            .is_some_and(|in_flight| crate::repository::same_path(in_flight, path))
        {
            self.cancel();
        }
    }

    pub(super) fn next_wakeup(
        &self,
        repositories: &[String],
        active: Option<&str>,
        auto_fetch: bool,
    ) -> Option<Instant> {
        if !auto_fetch || self.receiver.is_some() {
            return None;
        }
        repositories
            .iter()
            .filter(|path| !active.is_some_and(|a| crate::repository::same_path(a, path)))
            .map(|path| {
                self.last_checked
                    .get(path)
                    .map_or_else(Instant::now, |checked| *checked + INACTIVE_FETCH_INTERVAL)
            })
            .min()
    }

    pub fn update(
        &mut self,
        repositories: &[String],
        active: Option<&str>,
        auto_fetch: bool,
        allow_start: bool,
        git_context: &crate::git::GitContext,
        context: &eframe::egui::Context,
    ) {
        self.statuses.retain(|path, _| {
            repositories
                .iter()
                .any(|repo| crate::repository::same_path(repo, path))
        });
        self.last_checked.retain(|path, _| {
            repositories
                .iter()
                .any(|repo| crate::repository::same_path(repo, path))
        });

        if !auto_fetch {
            self.cancel();
            return;
        }

        if let (Some(in_flight), Some(active_path)) = (self.in_flight.as_deref(), active) {
            if crate::repository::same_path(in_flight, active_path) {
                self.cancel();
            }
        }

        if let Some(receiver) = &self.receiver {
            match receiver.poll_next() {
                Some(Ok(update)) => {
                    self.receiver = None;
                    self.cancel = None;
                    self.in_flight = None;
                    let still_listed = repositories
                        .iter()
                        .any(|repo| crate::repository::same_path(repo, &update.path));
                    if still_listed {
                        match update.result {
                            Ok(Some(status)) => {
                                self.statuses.insert(update.path, status);
                            }
                            Ok(None) => {
                                self.statuses.remove(&update.path);
                            }
                            Err(err) => {
                                logging::emit(
                                    logging::Event::new(
                                        Level::Warn,
                                        logging::Category::Job,
                                        "tracking.inactive_auto_fetch_failed",
                                    )
                                    .repo(&update.path)
                                    .outcome(logging::Outcome::Err)
                                    .detail(err.lines().next().unwrap_or(&err)),
                                );
                                self.statuses.remove(&update.path);
                            }
                        }
                    }
                }
                Some(Err(())) => {
                    self.receiver = None;
                    self.cancel = None;
                    self.in_flight = None;
                }
                None => return,
            }
        }

        if self.receiver.is_some() || !allow_start {
            return;
        }

        let Some(path) = repositories.iter().find(|path| {
            let is_active =
                active.is_some_and(|active_path| crate::repository::same_path(active_path, path));
            if is_active {
                return false;
            }
            self.last_checked
                .get(path.as_str())
                .is_none_or(|checked| checked.elapsed() >= INACTIVE_FETCH_INTERVAL)
        }) else {
            return;
        };

        let path = path.clone();
        self.last_checked.insert(path.clone(), Instant::now());
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let context = context.clone();
        let git_context = git_context.clone();
        let worker_path = path.clone();

        if let Ok(receiver) = TaskHandle::spawn_channel(
            "sannygit-inactive-fetch",
            None,
            Some(cancel.clone()),
            false,
            move |sender, task_cancel| {
                let git_context = git_context.with_cancel(task_cancel);
                let git = &git_context;
                let root = PathBuf::from(&worker_path);
                let result = tracking::read_counts(git, &root).and_then(|status| {
                    if status.upstream.is_none() || status.remote.as_deref() == Some(".") {
                        return Ok(None);
                    }
                    match tracking::fetch_upstream(git, &root, &status, &flag) {
                        Ok(true) => tracking::read_counts(git, &root).map(Some),
                        Ok(false) => Ok(None),
                        Err(err) => Err(err),
                    }
                });
                let _ = sender.send(InactiveUpdate {
                    path: worker_path,
                    result,
                });
                context.request_repaint();
            },
        ) {
            self.cancel = Some(receiver.cancellation());
            self.receiver = Some(receiver);
            self.in_flight = Some(path);
        }
    }
}

impl SannyGitApp {
    /// Copy the open repository's upstream counts into the background cache,
    /// or drop that cache when a sync has not been reread yet.
    pub(super) fn publish_inactive_repository_status(&mut self, path: &str) {
        if self.tracking.recount_pending() {
            self.inactive_tracking.mark_stale(path);
            return;
        }
        let Some(status) = self.tracking.status.clone() else {
            return;
        };
        if !status.branch.is_empty() {
            self.remember_repository_branch(path, &status.branch);
        }
        self.inactive_tracking.remember(path, status);
    }

    /// Write upstream counts into the open repository and the background cache
    /// before the next frame, instead of waiting for a later reread.
    pub(super) fn install_upstream_counts(&mut self, status: Status, mark_checked: bool) {
        self.tracking.accept_counts(status.clone(), mark_checked);
        let Some(path) = self.current_repo_path().map(str::to_owned) else {
            return;
        };
        if !status.branch.is_empty() {
            self.remember_repository_branch(&path, &status.branch);
        }
        self.inactive_tracking.remember(&path, status);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{TempRepo, SYSTEM_GIT};
    use std::sync::mpsc;

    fn sample_status(ahead: u64, behind: u64) -> Status {
        Status {
            branch: "main".into(),
            upstream: Some("origin/main".into()),
            ahead: Some(ahead),
            behind: Some(behind),
            ..Default::default()
        }
    }

    #[test]
    fn stores_status_on_success_and_clears_on_failure_or_disable() {
        let mut monitor = InactiveMonitor::default();
        let repos = vec!["/repo-a".to_owned(), "/repo-b".to_owned()];
        let ctx = eframe::egui::Context::default();

        let (tx, rx) = mpsc::channel();
        tx.send(InactiveUpdate {
            path: "/repo-b".into(),
            result: Ok(Some(sample_status(1, 2))),
        })
        .unwrap();
        monitor.receiver = Some(rx.into());
        monitor.in_flight = Some("/repo-b".into());
        monitor.update(&repos, Some("/repo-a"), true, false, &SYSTEM_GIT, &ctx);

        let status = monitor.status("/repo-b").expect("status should be stored");
        assert_eq!(tracking::format_marks(&status.marks()), "↑1 ↓2");

        let (tx, rx) = mpsc::channel();
        tx.send(InactiveUpdate {
            path: "/repo-b".into(),
            result: Err("network error".into()),
        })
        .unwrap();
        monitor.receiver = Some(rx.into());
        monitor.in_flight = Some("/repo-b".into());
        monitor.update(&repos, Some("/repo-a"), true, false, &SYSTEM_GIT, &ctx);

        assert!(monitor.status("/repo-b").is_none());

        monitor
            .statuses
            .insert("/repo-b".into(), sample_status(0, 0));
        monitor.set_auto_fetch(false);
        assert!(monitor.status("/repo-b").is_none());
    }

    #[test]
    fn cancels_in_flight_fetch_when_repository_becomes_active() {
        let mut monitor = InactiveMonitor::default();
        let repos = vec!["/repo-a".to_owned(), "/repo-b".to_owned()];
        let ctx = eframe::egui::Context::default();
        let (_tx, rx) = mpsc::channel();
        monitor.receiver = Some(rx.into());
        monitor.in_flight = Some("/repo-b".into());

        monitor.update(&repos, Some("/repo-b"), true, false, &SYSTEM_GIT, &ctx);
        assert!(monitor.receiver.is_none());
        assert!(monitor.in_flight.is_none());
    }

    #[test]
    fn fetches_inactive_repository_in_background() {
        let temp = TempRepo::new();
        let remote = temp.0.join("remote.git");
        let source = temp.0.join("source");
        let client = temp.0.join("client");

        let run = |dir: &std::path::Path, args: &[&str]| {
            crate::git::run(&SYSTEM_GIT, dir, args).unwrap();
        };
        run(
            &temp.0,
            &[
                "init",
                "--bare",
                "--initial-branch=main",
                remote.to_str().unwrap(),
            ],
        );
        run(
            &temp.0,
            &["clone", remote.to_str().unwrap(), source.to_str().unwrap()],
        );
        run(&source, &["config", "user.name", "Test"]);
        run(&source, &["config", "user.email", "test@example.invalid"]);
        std::fs::write(source.join("a.txt"), "base\n").unwrap();
        run(&source, &["add", "a.txt"]);
        run(&source, &["commit", "-m", "base"]);
        run(&source, &["push", "-u", "origin", "main"]);

        run(
            &temp.0,
            &["clone", remote.to_str().unwrap(), client.to_str().unwrap()],
        );
        std::fs::write(source.join("b.txt"), "remote\n").unwrap();
        run(&source, &["add", "b.txt"]);
        run(&source, &["commit", "-m", "remote"]);
        run(&source, &["push", "origin", "main"]);

        let active_path = source.to_string_lossy().into_owned();
        let inactive_path = client.to_string_lossy().into_owned();
        let repos = vec![active_path.clone(), inactive_path.clone()];
        let ctx = eframe::egui::Context::default();
        let mut monitor = InactiveMonitor::default();

        monitor.update(&repos, Some(&active_path), true, true, &SYSTEM_GIT, &ctx);
        assert!(monitor.receiver.is_some());

        let deadline = Instant::now() + Duration::from_secs(10);
        while monitor.receiver.is_some() && Instant::now() < deadline {
            monitor.update(&repos, Some(&active_path), true, false, &SYSTEM_GIT, &ctx);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(monitor.receiver.is_none(), "inactive fetch did not finish");
        let status = monitor
            .status(&inactive_path)
            .expect("inactive repository should have fetched status");
        assert_eq!((status.ahead, status.behind), (Some(0), Some(1)));
        assert_eq!(tracking::format_marks(&status.marks()), "↑0 ↓1");
    }

    #[test]
    fn remember_replaces_cached_counts_and_mark_stale_drops_them() {
        let mut monitor = InactiveMonitor::default();
        monitor.remember("/repo-a", sample_status(0, 4));
        assert_eq!(
            tracking::format_marks(&monitor.status("/repo-a").unwrap().marks()),
            "↑0 ↓4"
        );
        monitor.remember("/repo-a", sample_status(0, 0));
        assert_eq!(
            tracking::format_marks(&monitor.status("/repo-a").unwrap().marks()),
            "✓"
        );
        monitor.mark_stale("/repo-a");
        assert!(monitor.status("/repo-a").is_none());
    }

    #[test]
    fn switching_repositories_keeps_settled_counts_and_drops_a_pending_recount() {
        let first = TempRepo::new();
        let second = TempRepo::new();
        let mut app = crate::app::SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
        app.apply_snapshot(crate::git::load(&SYSTEM_GIT, &first.0).unwrap());
        let path = app.current_repo_path().unwrap().to_owned();
        app.inactive_tracking.remember(&path, sample_status(0, 4));
        app.tracking.status = Some(sample_status(0, 0));
        app.tracking.checked = true;

        app.apply_snapshot(crate::git::load(&SYSTEM_GIT, &second.0).unwrap());

        let kept = app
            .inactive_tracking
            .status(&path)
            .expect("settled counts should remain after switching away");
        assert_eq!(tracking::format_marks(&kept.marks()), "✓");

        app.apply_snapshot(crate::git::load(&SYSTEM_GIT, &first.0).unwrap());
        app.tracking.status = Some(sample_status(0, 4));
        app.tracking.refresh();
        let path = app.current_repo_path().unwrap().to_owned();
        app.apply_snapshot(crate::git::load(&SYSTEM_GIT, &second.0).unwrap());
        assert!(
            app.inactive_tracking.status(&path).is_none(),
            "counts from before the sync recount must not stay on the inactive repository"
        );
    }

    #[test]
    fn synced_counts_replace_the_background_cache_before_switching() {
        let repo = TempRepo::new();
        let mut app = crate::app::SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
        app.apply_snapshot(crate::git::load(&SYSTEM_GIT, &repo.0).unwrap());
        let path = app.current_repo_path().unwrap().to_owned();
        app.inactive_tracking.remember(&path, sample_status(0, 4));
        app.tracking.status = Some(sample_status(0, 4));
        app.tracking.refresh();
        assert!(app.tracking.recount_pending());

        app.install_upstream_counts(sample_status(0, 0), true);

        assert!(!app.tracking.recount_pending());
        assert_eq!(app.tracking.badge(), "✓");
        let cached = app
            .inactive_tracking
            .status(&path)
            .expect("sync should write the background cache immediately");
        assert_eq!(tracking::format_marks(&cached.marks()), "✓");
    }
}
