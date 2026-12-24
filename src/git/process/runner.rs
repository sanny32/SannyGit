use super::{apply_proxy, push_needs_pull, CommandMode};
use crate::git::*;
#[expect(
    clippy::too_many_arguments,
    reason = "pass the worker Git context explicitly"
)]
pub(super) fn execute_command(
    git: &GitContext,
    path: &Path,
    args: &[&str],
    input: Option<&[u8]>,
    timeout: Option<Duration>,
    cancel: Option<&AtomicBool>,
    mode: CommandMode<'_>,
    operation: &'static str,
) -> Result<CommandOutput, CommandError> {
    let fail = |kind, message: String| CommandError::new(operation, kind, message);
    if cancel.is_some_and(|flag| flag.load(Ordering::Acquire)) {
        return Err(fail(FailureKind::Cancelled, "Operation cancelled".into()));
    }
    let executable = git.executable();
    let mut command = Command::new(executable);
    // Appended after helpers from Git config. Git calls `store` only once the
    // remote accepts the password, and leaves SSH configuration alone.
    let credential_helper = super::super::credential_helper::config_arguments();
    command
        .current_dir(path)
        .args(["--no-pager", "--no-optional-locks", "-c", "color.ui=false"])
        .args(&credential_helper)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_EDITOR", "true")
        // Inherited GIT_SEQUENCE_EDITOR outranks `-c sequence.editor`. A Windows
        // path in that variable is also broken when Git runs it through a POSIX shell.
        .env_remove("GIT_SEQUENCE_EDITOR")
        .env(
            "GIT_LITERAL_PATHSPECS",
            if matches!(mode, CommandMode::Stash) {
                "0"
            } else {
                "1"
            },
        )
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if matches!(operation, "switch" | "clean")
        || matches!(mode, CommandMode::SyncPush | CommandMode::Progress(_))
    {
        // Keep parsed diagnostics and progress stable across Git locales.
        command.env("LC_ALL", "C");
    }
    if let CommandMode::AlternateIndex(index) = mode {
        command.env("GIT_INDEX_FILE", index);
    }
    apply_proxy(&mut command, git.proxy());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let mut child = command
        .spawn()
        .map_err(|e| fail(FailureKind::Start, format!("Cannot start Git executable \"{executable}\": {e}. Check Preferences > Git > Executable.")))?;
    #[cfg(test)]
    crate::test_support::record_git_command(path);
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| fail(FailureKind::Io, "Cannot read Git output".into()))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| fail(FailureKind::Io, "Cannot read Git errors".into()))?;
    let stdin = child.stdin.take();
    // Kill the child if pipe setup fails before the wait thread owns it.
    // After the hand-off, Drop is a no-op and the waiter reaps the process.
    let mut child = ChildGuard(Some(child));
    let result = (|| {
        let input = input.map(<[u8]>::to_vec);
        let started = Instant::now();
        let deadline = timeout.map(|limit| (started + limit, limit));
        let spawn_error = |error: std::io::Error| {
            fail(
                FailureKind::Worker,
                format!("Cannot start Git pipe worker: {error}"),
            )
        };
        let (wake_tx, wake_rx) = mpsc::channel();
        let (child_tx, child_rx) = mpsc::channel::<Child>();
        // Once Git has been reaped, its PID may belong to another process.
        // Windows skips taskkill after wait and terminates the original handle.
        // Unix asks the waiter to signal the process group before it reaps.
        #[cfg(windows)]
        let parent_exited = Arc::new(AtomicBool::new(false));
        #[cfg(windows)]
        let exited_flag = Arc::clone(&parent_exited);
        #[cfg(unix)]
        let stop_kill = Arc::new(AtomicBool::new(false));
        #[cfg(unix)]
        let waiter_stop = Arc::clone(&stop_kill);
        let wait_tx = wake_tx.clone();
        let mut waiter = JoinGuard(Some(
            thread::Builder::new()
                .name("sannygit-git-wait".into())
                .spawn(move || {
                    let Ok(mut child) = child_rx.recv() else {
                        return;
                    };
                    #[cfg(unix)]
                    let status = {
                        let pid = child.id();
                        super::reap::wait_child(&mut child, pid, &waiter_stop)
                    };
                    #[cfg(not(unix))]
                    let status = child.wait();
                    #[cfg(windows)]
                    if status.is_ok() {
                        exited_flag.store(true, Ordering::Release);
                    }
                    let _ = wait_tx.send(GitWake::Exit(status));
                })
                .map_err(spawn_error)?,
        ));
        // Shadow the sender so it drops before `waiter`. An early return then
        // unblocks the thread before the join, instead of waiting forever.
        let child_tx = child_tx;
        let writer = match (stdin, input) {
            (Some(stdin), Some(bytes)) => {
                let wake = wake_tx.clone();
                Some(
                    pipe::Worker::spawn(stdin, move |pipe, stop| {
                        let result = pipe::write(pipe, &bytes, stop);
                        let _ = wake.send(GitWake::Pipe);
                        result
                    })
                    .map_err(spawn_error)?,
                )
            }
            _ => None,
        };
        fn spawn_capture<P: pipe::Pipe + Read + Send + 'static>(
            pipe: P,
            wake_tx: &mpsc::Sender<GitWake>,
            spawn_error: &impl Fn(std::io::Error) -> CommandError,
        ) -> Result<pipe::Worker<Vec<u8>>, CommandError> {
            let wake = wake_tx.clone();
            pipe::Worker::spawn(pipe, move |pipe, stop| {
                let result = pipe::capture(pipe, stop);
                let _ = wake.send(GitWake::Pipe);
                result
            })
            .map_err(spawn_error)
        }
        let out = spawn_capture(stdout, &wake_tx, &spawn_error)?;
        let err = if let CommandMode::Progress(on_line) = &mode {
            let wake = wake_tx.clone();
            let on_line = Arc::clone(on_line);
            pipe::Worker::spawn(stderr, move |pipe, stop| {
                let result = pipe::capture_lines(pipe, stop, |line| on_line(line));
                let _ = wake.send(GitWake::Pipe);
                result
            })
            .map_err(spawn_error)?
        } else {
            spawn_capture(stderr, &wake_tx, &spawn_error)?
        };
        let required_pipes = 2 + u8::from(writer.is_some());
        let Some(git_child) = child.0.take() else {
            return Err(fail(
                FailureKind::Io,
                "Cannot wait for Git: process is unavailable".into(),
            ));
        };
        #[cfg(windows)]
        let handle = {
            use std::os::windows::io::AsHandle;
            match git_child.as_handle().try_clone_to_owned() {
                Ok(handle) => handle,
                Err(error) => {
                    let mut git_child = git_child;
                    let _ = git_child.kill();
                    let _ = git_child.wait();
                    return Err(fail(
                        FailureKind::Io,
                        format!("Cannot wait for Git: {error}"),
                    ));
                }
            }
        };
        #[cfg(windows)]
        let pid = git_child.id();
        if let Err(mpsc::SendError(mut git_child)) = child_tx.send(git_child) {
            let _ = git_child.kill();
            let _ = git_child.wait();
            return Err(fail(
                FailureKind::Io,
                "Cannot wait for Git: wait thread stopped".into(),
            ));
        }
        let running = RunningGit {
            #[cfg(windows)]
            pid,
            #[cfg(unix)]
            stop: stop_kill,
            #[cfg(windows)]
            parent_exited,
            #[cfg(windows)]
            handle,
        };
        let Some(waiter) = waiter.take() else {
            return Err(fail(
                FailureKind::Io,
                "Cannot wait for Git: wait thread stopped".into(),
            ));
        };
        let status = await_git(
            &wake_rx,
            &wake_tx,
            waiter,
            running,
            deadline,
            cancel,
            required_pipes,
            operation,
        )?;
        // Stop pipe workers on failure before joining: descendants may have
        // escaped process-tree termination or outlived the original Git PID.
        let mut output = out
            .finish()
            .map_err(|_| fail(FailureKind::Worker, "Git output reader failed".into()))?
            .map_err(|error| fail(FailureKind::Io, error))?;
        let errors = err
            .finish()
            .map_err(|_| fail(FailureKind::Worker, "Git error reader failed".into()))?
            .map_err(|error| fail(FailureKind::Io, error))?;
        let written = writer
            .map_or(Ok(Ok(())), pipe::Worker::finish)
            .map_err(|_| fail(FailureKind::Worker, "Git input writer failed".into()))?;
        if !status.success() && !(matches!(mode, CommandMode::SyncPush) && push_needs_pull(&output))
        {
            return Err(
                CommandError::exited(operation, status.code(), &errors).with_stdout(&output)
            );
        }
        written.map_err(|error| fail(FailureKind::Io, error).with_exit_code(status.code()))?;
        if matches!(mode, CommandMode::Diagnostic) {
            output.extend_from_slice(&errors);
        }
        if output.len() > OUTPUT_LIMIT {
            return Err(fail(
                FailureKind::OutputLimit,
                "Git output exceeds the 2 MiB display limit".into(),
            )
            .with_exit_code(status.code()));
        }
        drop(errors);
        Ok(CommandOutput {
            status,
            stdout: output,
        })
    })();
    result
}

enum GitWake {
    Exit(std::io::Result<ExitStatus>),
    Pipe,
    Cancel,
}

struct CancelWaiter {
    pub(super) key: usize,
    pub(super) id: u64,
    pub(super) sender: mpsc::Sender<GitWake>,
}

static CANCEL_WAITERS: std::sync::Mutex<Vec<CancelWaiter>> = std::sync::Mutex::new(Vec::new());

static CANCEL_WAITER_ID: AtomicU64 = AtomicU64::new(1);

struct CancelWatch {
    pub(super) id: u64,
}

impl Drop for CancelWatch {
    fn drop(&mut self) {
        CANCEL_WAITERS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .retain(|waiter| waiter.id != self.id);
    }
}

fn watch_cancel(flag: &AtomicBool, sender: mpsc::Sender<GitWake>) -> CancelWatch {
    let id = CANCEL_WAITER_ID.fetch_add(1, Ordering::Relaxed);
    CANCEL_WAITERS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push(CancelWaiter {
            key: std::ptr::from_ref(flag) as usize,
            id,
            sender,
        });
    CancelWatch { id }
}

/// Mark a Git operation canceled and wake any command waiting on this flag.
pub(crate) fn signal_cancel(flag: &AtomicBool) {
    flag.store(true, Ordering::Release);
    let key = std::ptr::from_ref(flag) as usize;
    let senders: Vec<_> = CANCEL_WAITERS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .filter(|waiter| waiter.key == key)
        .map(|waiter| waiter.sender.clone())
        .collect();
    for sender in senders {
        let _ = sender.send(GitWake::Cancel);
    }
}

struct ChildGuard(Option<Child>);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

struct JoinGuard(Option<thread::JoinHandle<()>>);

impl JoinGuard {
    pub(super) fn take(&mut self) -> Option<thread::JoinHandle<()>> {
        self.0.take()
    }
}

impl Drop for JoinGuard {
    fn drop(&mut self) {
        if let Some(handle) = self.0.take() {
            let _ = handle.join();
        }
    }
}

struct RunningGit {
    #[cfg(windows)]
    pub(super) pid: u32,
    #[cfg(unix)]
    pub(super) stop: Arc<AtomicBool>,
    #[cfg(windows)]
    pub(super) parent_exited: Arc<AtomicBool>,
    #[cfg(windows)]
    pub(super) handle: std::os::windows::io::OwnedHandle,
}

fn stop_git_tree(git: &RunningGit) {
    #[cfg(unix)]
    git.stop.store(true, Ordering::Release);
    #[cfg(windows)]
    {
        if !git.parent_exited.load(Ordering::Acquire) {
            // An exited PID may already have been reused. Its pipes are
            // canceled by the workers without targeting that PID.
            use std::os::windows::process::CommandExt;
            let _ = Command::new("taskkill")
                .args(["/PID", &git.pid.to_string(), "/T", "/F"])
                .creation_flags(0x08000000) // CREATE_NO_WINDOW
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        use std::os::windows::io::AsRawHandle;
        #[link(name = "kernel32")]
        extern "system" {
            fn TerminateProcess(process: *mut std::ffi::c_void, exit_code: u32) -> i32;
        }
        // SAFETY: the handle was duplicated from this child and stays open
        // until the wait returns. It names the original process, not a reused PID.
        unsafe {
            TerminateProcess(git.handle.as_raw_handle(), 1);
        }
    }
}

/// Block until Git has exited and every pipe worker has reported completion.
///
/// Process exit, pipe completion and cancellation all arrive on `rx`.
#[expect(
    clippy::too_many_arguments,
    reason = "the wait, process, deadline and cancellation stay explicit at the call"
)]
fn await_git(
    rx: &mpsc::Receiver<GitWake>,
    wake_tx: &mpsc::Sender<GitWake>,
    waiter: thread::JoinHandle<()>,
    running: RunningGit,
    deadline: Option<(Instant, Duration)>,
    cancel: Option<&AtomicBool>,
    required_pipes: u8,
    operation: &'static str,
) -> Result<ExitStatus, CommandError> {
    let fail = |kind, message: String| CommandError::new(operation, kind, message);
    let mut waiter = JoinGuard(Some(waiter));
    // Register before reading the flag so a cancel stored during registration
    // is still visible, and a later store wakes this wait immediately.
    let _watch = cancel.map(|flag| watch_cancel(flag, wake_tx.clone()));
    let mut status = None;
    let mut wait_error = None;
    let mut pipes = 0u8;
    let note = |wake: GitWake,
                status: &mut Option<ExitStatus>,
                wait_error: &mut Option<std::io::Error>,
                pipes: &mut u8| {
        match wake {
            GitWake::Exit(Ok(exit)) => *status = Some(exit),
            GitWake::Exit(Err(error)) => *wait_error = Some(error),
            GitWake::Pipe => *pipes = pipes.saturating_add(1),
            GitWake::Cancel => {}
        }
    };
    let join = |waiter: &mut JoinGuard| {
        if let Some(handle) = waiter.take() {
            let _ = handle.join();
        }
    };
    loop {
        while let Ok(wake) = rx.try_recv() {
            note(wake, &mut status, &mut wait_error, &mut pipes);
        }
        if pipes >= required_pipes {
            if let Some(exit) = status.take() {
                join(&mut waiter);
                return Ok(exit);
            }
        }
        let cancelled = cancel.is_some_and(|flag| flag.load(Ordering::Acquire));
        let timed_out = deadline.is_some_and(|(deadline, _)| Instant::now() >= deadline);
        if cancelled || timed_out || wait_error.is_some() {
            stop_git_tree(&running);
            join(&mut waiter);
            return Err(match wait_error.take() {
                Some(error) => fail(FailureKind::Io, format!("Cannot wait for Git: {error}")),
                None if cancelled => fail(
                    FailureKind::Cancelled,
                    "Operation cancelled; refresh local and remote state before retrying".into(),
                ),
                None if let Some((_, timeout)) = deadline => fail(
                    FailureKind::TimedOut,
                    format!(
                        "Git operation timed out after {} seconds",
                        timeout.as_secs()
                    ),
                ),
                None => fail(
                    FailureKind::Io,
                    "Cannot wait for Git: missing timeout".into(),
                ),
            });
        }
        let mut disconnected = || {
            stop_git_tree(&running);
            join(&mut waiter);
            Err(fail(
                FailureKind::Io,
                "Cannot wait for Git: wait thread stopped".into(),
            ))
        };
        match deadline {
            Some((deadline, _)) => {
                let remaining = deadline.saturating_duration_since(Instant::now());
                match rx.recv_timeout(remaining) {
                    Ok(wake) => note(wake, &mut status, &mut wait_error, &mut pipes),
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => return disconnected(),
                }
            }
            None => match rx.recv() {
                Ok(wake) => note(wake, &mut status, &mut wait_error, &mut pipes),
                Err(mpsc::RecvError) => return disconnected(),
            },
        }
    }
}
