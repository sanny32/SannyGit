use crate::app::tasks::TaskHandle;
use crate::{
    logging::{self, Level},
    tracking::{self, Status},
};
#[cfg(test)]
use std::sync::mpsc;
use std::{
    path::PathBuf,
    sync::{atomic::AtomicBool, Arc},
    time::{Duration, Instant},
};

type Update = (Result<Status, String>, Option<String>, bool);
pub struct Monitor {
    pub status: Option<Status>,
    pub error: Option<String>,
    pub auto_fetch: bool,
    pub checked: bool,
    pub checking: bool,
    pub refs_changed: bool,
    root: Option<PathBuf>,
    receiver: Option<TaskHandle<Update>>,
    cancel: Option<Arc<AtomicBool>>,
    next_read: Instant,
    next_fetch: Instant,
    fast_pending: bool,
    fast_worker: bool,
    /// A refresh or branch change is waiting for a read that replaces `status`.
    /// The visible badge may still show the previous counts until that read finishes.
    recount_pending: bool,
}
impl Default for Monitor {
    fn default() -> Self {
        Self {
            status: None,
            error: None,
            auto_fetch: true,
            checked: false,
            checking: false,
            refs_changed: false,
            root: None,
            receiver: None,
            cancel: None,
            next_read: Instant::now(),
            next_fetch: Instant::now(),
            fast_pending: true,
            fast_worker: false,
            recount_pending: false,
        }
    }
}
impl Monitor {
    pub fn cancel(&mut self) {
        if self.checking {
            self.next_fetch = Instant::now();
            self.next_read = Instant::now();
        }
        if let Some(cancel) = self.cancel.take() {
            crate::git::signal_cancel(&cancel);
        }
        if self.fast_worker {
            self.fast_pending = true;
        }
        self.receiver = None;
        self.fast_worker = false;
        self.checking = false;
    }
    pub fn invalidate(&mut self) {
        self.cancel();
        self.status = None;
        self.next_read = Instant::now();
        self.fast_pending = true;
        self.recount_pending = false;
    }
    /// The open repository changed. Drop this monitor without treating the
    /// repository being left as if its upstream counts were still being recounted.
    pub fn detach_repository(&mut self) {
        self.branch_changed();
        self.recount_pending = false;
    }
    pub(super) fn recount_pending(&self) -> bool {
        self.recount_pending
    }

    pub(super) fn next_wakeup(&self) -> Option<Instant> {
        self.root.is_some().then_some(self.next_read)
    }
    /// Counts read at the end of a commit, push, or sync.
    /// `mark_checked` is set only when the operation talked to the remote.
    pub(super) fn accept_counts(&mut self, status: Status, mark_checked: bool) {
        self.status = Some(status);
        self.recount_pending = false;
        if mark_checked {
            self.checked = true;
            self.error = None;
        }
    }
    /// Refresh the current branch without hiding its last known badge.
    pub fn refresh(&mut self) {
        self.cancel();
        self.next_read = Instant::now();
        self.fast_pending = true;
        self.recount_pending = true;
    }
    pub fn branch_changed(&mut self) {
        self.invalidate();
        self.recount_pending = true;
        self.checked = false;
        self.error = None;
        self.next_fetch = Instant::now();
    }
    pub fn set_auto_fetch(&mut self, enabled: bool) {
        self.cancel();
        self.auto_fetch = enabled;
        self.next_fetch = Instant::now();
        self.next_read = Instant::now();
    }
    pub fn marks(&self) -> Vec<crate::tracking::SyncMark> {
        use crate::tracking::SyncMark;
        let Some(status) = &self.status else {
            return Vec::new();
        };
        let mut marks = status.marks();
        if status.upstream.is_some() && (!self.checked || self.error.is_some()) {
            if marks == [SyncMark::Synced] {
                marks = vec![SyncMark::Unknown];
            } else if !marks.contains(&SyncMark::Unknown) {
                marks.push(SyncMark::Unknown);
            }
        }
        marks
    }

    pub fn badge(&self) -> String {
        crate::tracking::format_marks(&self.marks())
    }
    pub fn description(&self) -> String {
        let mut text = self
            .status
            .as_ref()
            .map(Status::description)
            .unwrap_or_else(|| "Checking upstream status…".into());
        if self.error.is_some() {
            text.push_str("\nCounts use the last fetched refs; retry with Fetch.");
        } else if !self.checked {
            text.push_str("\nRemote not checked yet. Counts use cached refs; use Fetch or enable automatic fetch.");
        }
        if self.checking {
            text.push_str("\nChecking remote…");
        }
        text
    }
    /// Returns whether this call finished a read that did not fail.
    pub fn update(
        &mut self,
        root: Option<PathBuf>,
        allow_start: bool,
        allow_fast: bool,
        git_context: &crate::git::GitContext,
        context: &eframe::egui::Context,
    ) -> bool {
        let mut recovered = false;
        if self.root != root {
            self.invalidate();
            self.root = root;
            self.error = None;
            self.checked = false;
            self.refs_changed = false;
            self.next_fetch = Instant::now();
        }
        if let Some(receiver) = &self.receiver {
            match receiver.poll_next() {
                Some(Ok((result, error, fetched))) => {
                    let read_ok = result.is_ok();
                    let fetch_failed = error.is_some();
                    let fast = self.fast_worker;
                    self.receiver = None;
                    self.cancel = None;
                    self.checking = false;
                    self.fast_worker = false;
                    if fast {
                        // Fill in file counts and optionally fetch after publishing
                        // the inexpensive local counts.
                        self.next_read = Instant::now();
                    }
                    if let Some(err) = error.as_deref() {
                        let repo = self.root.as_ref().map(|p| p.to_string_lossy());
                        logging::emit(
                            logging::Event::new(
                                Level::Warn,
                                logging::Category::Job,
                                "tracking.auto_fetch_failed",
                            )
                            .repo_opt(repo.as_deref())
                            .branch_opt(self.status.as_ref().map(|status| status.branch.as_str()))
                            .outcome(logging::Outcome::Err)
                            .detail(err.lines().next().unwrap_or(err)),
                        );
                        self.error = error;
                    }
                    if fetched {
                        self.refs_changed = true;
                        self.error = None;
                        self.checked = true;
                    }
                    match result {
                        Ok(status) => {
                            if !fetched
                                && self.status.as_ref().is_some_and(|old| {
                                    old.branch != status.branch || old.upstream != status.upstream
                                })
                            {
                                self.checked = false;
                                self.error = None;
                                self.next_fetch = Instant::now();
                                self.next_read = Instant::now();
                            }
                            if status.upstream.is_none() {
                                self.error = None;
                            }
                            self.recount_pending = false;
                            self.status = Some(status);
                        }
                        Err(error) => {
                            self.error = Some(error);
                        }
                    }
                    recovered = read_ok && !fetch_failed;
                }
                Some(Err(())) => {
                    self.receiver = None;
                    self.cancel = None;
                    self.checking = false;
                    self.fast_worker = false;
                    self.error = Some("Remote status worker stopped".into());
                }
                None => {}
            }
        }
        if self.receiver.is_some() || Instant::now() < self.next_read {
            return recovered;
        }
        let fast = self.fast_pending;
        if if fast { !allow_fast } else { !allow_start } {
            return recovered;
        }
        let Some(root) = self.root.clone() else {
            return recovered;
        };
        let fetch = !fast && self.auto_fetch && Instant::now() >= self.next_fetch;
        let focused = context
            .input(|input| input.viewport().focused)
            .unwrap_or(true);
        let software = crate::render_mode::is_software_renderer(context);
        let read_interval = match (focused, software) {
            (true, false) => Duration::from_secs(5),
            (true, true) => Duration::from_secs(15),
            (false, _) => Duration::from_secs(30),
        };
        let previous_status = if fetch || fast || self.error.is_some() || self.recount_pending {
            None
        } else {
            self.status.clone()
        };
        self.next_read = Instant::now() + read_interval;
        if fetch {
            self.next_fetch = Instant::now() + Duration::from_secs(60);
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let context = context.clone();
        let git_context = git_context.clone();
        match TaskHandle::spawn_channel(
            "sannygit-upstream",
            None,
            Some(cancel.clone()),
            false,
            move |sender, task_cancel| {
                let git_context = git_context.with_cancel(task_cancel);
                let git = &git_context;
                let mut error = None;
                let mut fetched = false;
                let result = if fast {
                    tracking::read_counts(git, &root)
                } else {
                    tracking::read(git, &root).and_then(|status| {
                        if fetch {
                            match tracking::fetch_upstream(git, &root, &status, &flag) {
                                Ok(checked) => {
                                    fetched = checked || status.remote.as_deref() == Some(".")
                                }
                                Err(e) => error = Some(e),
                            }
                        }
                        if fetch {
                            tracking::read(git, &root)
                        } else {
                            Ok(status)
                        }
                    })
                };
                let unchanged = !fetched
                    && error.is_none()
                    && previous_status.is_some()
                    && result.as_ref().ok() == previous_status.as_ref();
                let _ = sender.send((result, error, fetched));
                if !unchanged {
                    context.request_repaint();
                }
            },
        ) {
            Ok(receiver) => {
                self.cancel = Some(receiver.cancellation());
                self.receiver = Some(receiver);
                self.checking = fetch;
                self.fast_pending = false;
                self.fast_worker = fast;
            }
            Err(error) => self.error = Some(format!("Cannot check upstream: {error}")),
        }
        recovered
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{GitCommandCount, TempRepo, SYSTEM_GIT};
    fn status() -> Status {
        Status {
            branch: "main".into(),
            upstream: Some("origin/main".into()),
            ahead: Some(0),
            behind: Some(0),
            ..Default::default()
        }
    }
    fn deliver(monitor: &mut Monitor, update: Update) {
        let (sender, receiver) = mpsc::channel();
        sender.send(update).unwrap();
        monitor.receiver = Some(receiver.into());
        monitor.update(
            monitor.root.clone(),
            false,
            false,
            &SYSTEM_GIT,
            &eframe::egui::Context::default(),
        );
    }
    #[test]
    fn failed_remote_check_stays_unknown_until_a_successful_fetch() {
        let mut monitor = Monitor {
            checked: true,
            status: Some(status()),
            ..Default::default()
        };
        deliver(
            &mut monitor,
            (Ok(status()), Some("Network unavailable".into()), false),
        );
        assert_eq!(monitor.badge(), "?");
        deliver(&mut monitor, (Ok(status()), None, false));
        assert_eq!(monitor.badge(), "?");
        assert!(monitor.error.is_some());
        deliver(&mut monitor, (Ok(status()), None, true));
        assert_eq!(monitor.badge(), "✓");
        assert!(monitor.error.is_none());
        monitor.branch_changed();
        assert!(monitor.status.is_none());
        assert!(!monitor.checked);
        assert!(monitor.recount_pending());
        monitor.detach_repository();
        assert!(!monitor.recount_pending());
    }
    #[test]
    fn cancellation_discards_late_results_and_root_switch_clears_status() {
        let mut monitor = Monitor {
            checked: true,
            status: Some(status()),
            ..Default::default()
        };
        let (sender, receiver) = mpsc::channel();
        monitor.receiver = Some(receiver.into());
        monitor.checking = true;
        monitor.next_fetch = Instant::now() + Duration::from_secs(60);
        monitor.cancel();
        assert!(
            monitor.next_fetch <= Instant::now(),
            "Interrupted first fetch must retry without a one-minute delay"
        );
        assert!(sender.send((Ok(status()), None, true)).is_err());
        monitor.update(
            Some(PathBuf::from("/other-repository")),
            false,
            false,
            &SYSTEM_GIT,
            &eframe::egui::Context::default(),
        );
        assert!(monitor.status.is_none());
        assert!(!monitor.checked);
        monitor.set_auto_fetch(false);
        assert!(!monitor.auto_fetch);
    }

    #[test]
    fn refreshing_discards_an_outdated_fast_read_without_clearing_the_badge() {
        let (sender, receiver) = mpsc::channel();
        let mut monitor = Monitor {
            checked: true,
            status: Some(status()),
            receiver: Some(receiver.into()),
            fast_worker: true,
            ..Default::default()
        };
        monitor.refresh();
        assert!(sender.send((Ok(status()), None, false)).is_err());
        assert!(monitor.fast_pending);
        assert_eq!(monitor.badge(), "✓");
    }

    #[test]
    fn paused_callers_do_not_start_fast_or_full_reads() {
        let mut monitor = Monitor {
            root: Some(PathBuf::from("/repo")),
            fast_pending: true,
            next_read: Instant::now(),
            ..Default::default()
        };
        let context = eframe::egui::Context::default();
        monitor.update(
            Some(PathBuf::from("/repo")),
            false,
            false,
            &SYSTEM_GIT,
            &context,
        );
        assert!(monitor.receiver.is_none());
        assert!(
            monitor.fast_pending,
            "a paused caller must leave the fast read pending"
        );
    }

    #[test]
    fn failed_local_read_retains_previous_counts() {
        let mut monitor = Monitor {
            checked: true,
            status: Some(Status {
                ahead: Some(2),
                ..status()
            }),
            fast_worker: true,
            ..Default::default()
        };
        deliver(&mut monitor, (Err("read failed".into()), None, false));
        assert_eq!(
            monitor.status.as_ref().and_then(|status| status.ahead),
            Some(2)
        );
        assert_eq!(monitor.badge(), "↑2 ↓0 ?");
    }

    #[test]
    fn local_counts_refresh_before_fetch_after_commit_and_push() {
        let repo = TempRepo::new();
        repo.git(&["commit", "--allow-empty", "-m", "base"]);
        let origin = repo.0.join("origin.git");
        repo.git(&["init", "--bare", origin.to_str().unwrap()]);
        repo.git(&["remote", "add", "origin", origin.to_str().unwrap()]);
        repo.git(&["push", "--set-upstream", "origin", "main"]);
        let original = tracking::read(&SYSTEM_GIT, &repo.0).unwrap();
        let mut monitor = Monitor {
            root: Some(repo.0.clone()),
            status: Some(original),
            checked: true,
            next_read: Instant::now() + Duration::from_secs(5),
            next_fetch: Instant::now(),
            fast_pending: false,
            ..Default::default()
        };
        let ctx = eframe::egui::Context::default();
        let counter = GitCommandCount::new(&repo.0);
        let refresh_counts = |monitor: &mut Monitor, expected: (u64, u64)| {
            let before = counter.get();
            let badge = monitor.badge();
            monitor.refresh();
            assert_eq!(
                monitor.badge(),
                badge,
                "refresh must retain the previous badge"
            );
            // History and ref loading may still be active; only the fast read is allowed.
            monitor.update(Some(repo.0.clone()), false, true, &SYSTEM_GIT, &ctx);
            assert!(monitor.fast_worker && !monitor.checking);
            let deadline = Instant::now() + Duration::from_secs(10);
            while monitor.receiver.is_some() && Instant::now() < deadline {
                monitor.update(Some(repo.0.clone()), false, false, &SYSTEM_GIT, &ctx);
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(monitor.receiver.is_none(), "local counts did not finish");
            let current = monitor.status.as_ref().unwrap();
            assert_eq!(
                (current.ahead, current.behind),
                (Some(expected.0), Some(expected.1))
            );
            assert_eq!(
                counter.get() - before,
                2,
                "only ref lookup and rev-list should run"
            );
            assert!(
                monitor.next_read <= Instant::now(),
                "full refresh should remain scheduled"
            );
            assert!(
                monitor.next_fetch <= Instant::now(),
                "fast read must not delay auto-fetch"
            );
        };
        repo.git(&["commit", "--allow-empty", "-m", "local"]);
        refresh_counts(&mut monitor, (1, 0));
        assert_eq!(monitor.badge(), "↑1 ↓0");
        repo.git(&["push", "origin", "main"]);
        refresh_counts(&mut monitor, (0, 0));
        assert_eq!(monitor.badge(), "✓");
    }
}
