//! git process implementation.
use super::*;

/// Find the first executable Git in PATH without launching a process.
pub(crate) fn find_executable() -> Option<PathBuf> {
    find_executable_in(&std::env::var_os("PATH")?, &std::env::current_dir().ok()?)
}

pub(super) fn find_executable_in(
    search_path: &std::ffi::OsStr,
    current_dir: &Path,
) -> Option<PathBuf> {
    let name = if cfg!(windows) { "git.exe" } else { "git" };
    std::env::split_paths(search_path).find_map(|directory| {
        let candidate = current_dir.join(directory).join(name);
        let metadata = candidate.metadata().ok()?;
        if !metadata.is_file() {
            return None;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if metadata.permissions().mode() & 0o111 == 0 {
                return None;
            }
        }
        Some(candidate)
    })
}

pub(crate) fn run(git: &GitContext, path: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    run_controlled(git, path, args, TIMEOUT, None)
}

/// Typed command boundary. Expected exit codes, cancellation and timeouts must
/// be distinguished here rather than inferred from a display diagnostic.
pub(crate) fn run_checked(
    git: &GitContext,
    path: &Path,
    args: &[&str],
    input: Option<&[u8]>,
    timeout: Duration,
    cancel: Option<&AtomicBool>,
) -> Result<Vec<u8>, GitError> {
    execute(git, path, args, input, timeout, cancel, CommandMode::Normal)
        .map(|output| output.stdout)
}

pub(crate) fn is_ancestor(
    git: &GitContext,
    path: &Path,
    ancestor: &str,
    descendant: &str,
) -> Result<bool, String> {
    match execute(
        git,
        path,
        &["merge-base", "--is-ancestor", ancestor, descendant],
        None,
        TIMEOUT,
        None,
        CommandMode::Normal,
    ) {
        Ok(_) => Ok(true),
        Err(error) if error.kind == FailureKind::Exit && error.exit_code == Some(1) => Ok(false),
        Err(error) => Err(error.to_string()),
    }
}

pub(crate) fn run_controlled(
    git: &GitContext,
    path: &Path,
    args: &[&str],
    timeout: Duration,
    cancel: Option<&AtomicBool>,
) -> Result<Vec<u8>, String> {
    run_checked(git, path, args, None, timeout, cancel).map_err(|error| error.to_string())
}

/// Return whether Sync needs to pull after a non-fast-forward push rejection.
/// Other failures retain the normal sanitized errors.
pub(crate) fn run_sync_push(
    git: &GitContext,
    path: &Path,
    args: &[&str],
    cancel: &AtomicBool,
) -> Result<bool, String> {
    execute(
        git,
        path,
        args,
        None,
        Duration::from_secs(600),
        Some(cancel),
        CommandMode::SyncPush,
    )
    .map(|output| push_needs_pull(&output.stdout))
    .map_err(|error| error.to_string())
}

pub(super) fn push_needs_pull(output: &[u8]) -> bool {
    let Ok(output) = std::str::from_utf8(output) else {
        return false;
    };
    let mut statuses = output.lines().filter_map(|line| {
        let mut fields = line.split('\t');
        let flag = fields.next()?;
        let refs = fields.next()?;
        let summary = fields.next()?;
        (flag.len() == 1 && refs.contains(":refs/heads/")).then_some((flag, summary))
    });
    matches!(
        statuses.next(),
        Some((
            "!",
            "[rejected] (fetch first)" | "[rejected] (non-fast-forward)"
        ))
    ) && statuses.next().is_none()
}

pub(crate) fn run_with_input(
    git: &GitContext,
    path: &Path,
    args: &[&str],
    input: Option<&[u8]>,
) -> Result<Vec<u8>, String> {
    run_checked(git, path, args, input, TIMEOUT, None).map_err(|error| error.to_string())
}

pub(crate) fn refresh_checkout_line_endings(
    git: &GitContext,
    root: &Path,
    target: &str,
) -> Result<(), String> {
    let tracked = run(git, root, &["ls-files", "--stage", "-t", "-z"])?;
    let mut paths = Vec::new();
    for entry in tracked
        .split(|byte| *byte == 0)
        .filter(|entry| !entry.is_empty())
    {
        let tab = entry
            .iter()
            .position(|byte| *byte == b'\t')
            .ok_or("Invalid tracked file metadata while refreshing line endings.")?;
        let (metadata, path) = entry.split_at(tab);
        // H marks ordinary cached entries. Sparse entries, symlinks and submodules
        // do not need line-ending conversion in this worktree.
        if (metadata.starts_with(b"H 100644 ") || metadata.starts_with(b"H 100755 "))
            && metadata.ends_with(b" 0")
        {
            paths.extend_from_slice(&path[1..]);
            paths.push(0);
        }
    }
    if paths.is_empty() {
        return Ok(());
    }
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| format!("Cannot create a temporary checkout index: {error}"))?
        .as_nanos();
    let directory =
        std::env::temp_dir().join(format!("sannygit-reset-{}-{nonce}", std::process::id()));
    std::fs::create_dir(&directory)
        .map_err(|error| format!("Cannot create a temporary checkout index: {error}"))?;
    let index = directory.join("index");
    let result = (|| {
        // A fresh index has no cached file stat information for checkout-index to trust.
        execute(
            git,
            root,
            &[
                "-c",
                "core.splitIndex=false",
                "read-tree",
                "--reset",
                "-i",
                target,
            ],
            None,
            TIMEOUT,
            None,
            CommandMode::AlternateIndex(&index),
        )?;
        execute(
            git,
            root,
            &["checkout-index", "--force", "--stdin", "-z"],
            Some(&paths),
            TIMEOUT,
            None,
            CommandMode::AlternateIndex(&index),
        )?;
        Ok::<(), CommandError>(())
    })();
    let _ = std::fs::remove_file(&index);
    let _ = std::fs::remove_file(directory.join("index.lock"));
    let _ = std::fs::remove_dir(&directory);
    result.map_err(|error| error.to_string())
}

/// Read-only commands with bounded stdin and the same cancellation/timeout handling.
pub(crate) fn run_with_input_controlled(
    git: &GitContext,
    path: &Path,
    args: &[&str],
    input: &[u8],
    cancel: &AtomicBool,
) -> Result<Vec<u8>, String> {
    execute(
        git,
        path,
        args,
        Some(input),
        TIMEOUT,
        Some(cancel),
        CommandMode::Normal,
    )
    .map(|output| output.stdout)
    .map_err(|error| error.to_string())
}

/// Successful diagnostic output for an explicit preview (never error logging).
pub(crate) fn run_diagnostic(
    git: &GitContext,
    path: &Path,
    args: &[&str],
) -> Result<Vec<u8>, String> {
    execute(
        git,
        path,
        args,
        None,
        TIMEOUT,
        None,
        CommandMode::Diagnostic,
    )
    .map(|output| output.stdout)
    .map_err(|error| error.to_string())
}

/// Whole-repository stash operations have no user pathspecs. Git's stash cleanup
/// internally uses :/; inheriting literal pathspecs leaves untracked files behind.
pub(crate) fn run_stash(git: &GitContext, path: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let mut command = vec!["-c", "submodule.recurse=false", "stash"];
    command.extend_from_slice(args);
    execute(git, path, &command, None, TIMEOUT, None, CommandMode::Stash)
        .map(|output| output.stdout)
        .map_err(|error| error.to_string())
}

pub(super) enum CommandMode<'a> {
    Normal,
    Diagnostic,
    SyncPush,
    Stash,
    AlternateIndex(&'a Path),
}

pub(super) fn execute(
    git: &GitContext,
    path: &Path,
    args: &[&str],
    input: Option<&[u8]>,
    timeout: Duration,
    cancel: Option<&AtomicBool>,
    mode: CommandMode<'_>,
) -> Result<CommandOutput, CommandError> {
    let cancel = cancel.or(git.cancel.as_deref());
    let operation = if matches!(mode, CommandMode::Stash) {
        "stash"
    } else {
        diagnostics::operation(args)
    };
    let started = Instant::now();
    let result = execute_command(git, path, args, input, timeout, cancel, mode, operation);
    let milliseconds = started.elapsed().as_millis();
    match &result {
        Ok(output) => logging::record(
            Level::Debug,
            format_args!(
                "Git {operation} finished in {milliseconds} ms (exit code {:?})",
                output.status.code()
            ),
        ),
        Err(error) => logging::record(
            Level::Debug,
            format_args!(
                "Git {operation} failed in {milliseconds} ms ({:?}, exit code {:?})",
                error.kind, error.exit_code
            ),
        ),
    }
    result
}

#[expect(
    clippy::too_many_arguments,
    reason = "pass the worker Git context explicitly"
)]
fn execute_command(
    git: &GitContext,
    path: &Path,
    args: &[&str],
    input: Option<&[u8]>,
    timeout: Duration,
    cancel: Option<&AtomicBool>,
    mode: CommandMode<'_>,
    operation: &'static str,
) -> Result<CommandOutput, CommandError> {
    let fail = |kind, message: String| CommandError::new(operation, kind, message);
    if cancel.is_some_and(|flag| flag.load(Ordering::Acquire)) {
        return Err(fail(FailureKind::Cancelled, "Operation cancelled".into()));
    }
    let executable = &git.executable;
    let mut command = Command::new(executable);
    command
        .current_dir(path)
        .args(["--no-pager", "--no-optional-locks", "-c", "color.ui=false"])
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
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
    if matches!(mode, CommandMode::SyncPush) {
        // Porcelain rejection summaries must be stable across Git locales.
        command.env("LC_ALL", "C");
    }
    if let CommandMode::AlternateIndex(index) = mode {
        command.env("GIT_INDEX_FILE", index);
    }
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
        let deadline = started + timeout;
        let spawn_error = |error: std::io::Error| {
            fail(
                FailureKind::Worker,
                format!("Cannot start Git pipe worker: {error}"),
            )
        };
        let (wake_tx, wake_rx) = mpsc::channel();
        let (child_tx, child_rx) = mpsc::channel::<Child>();
        // Once Git has exited, taskkill must not target its PID: the id may
        // already belong to another process. Unix signals the process group.
        #[cfg(windows)]
        let parent_exited = Arc::new(AtomicBool::new(false));
        #[cfg(windows)]
        let exited_flag = Arc::clone(&parent_exited);
        let wait_tx = wake_tx.clone();
        let mut waiter = JoinGuard(Some(
            thread::Builder::new()
                .name("sannygit-git-wait".into())
                .spawn(move || {
                    let Ok(mut child) = child_rx.recv() else {
                        return;
                    };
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
        let err = spawn_capture(stderr, &wake_tx, &spawn_error)?;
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
            pid,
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
            timeout,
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
            return Err(CommandError::exited(operation, status.code(), &errors));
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
    pub(super) pid: u32,
    #[cfg(windows)]
    pub(super) parent_exited: Arc<AtomicBool>,
    #[cfg(windows)]
    pub(super) handle: std::os::windows::io::OwnedHandle,
}

fn stop_git_tree(git: &RunningGit) {
    #[cfg(unix)]
    if let Ok(id) = i32::try_from(git.pid) {
        // SAFETY: this child was started in its own process group. The direct
        // signal matches Child::kill when the group id cannot be targeted.
        unsafe {
            libc::kill(-id, libc::SIGKILL);
            libc::kill(id, libc::SIGKILL);
        }
    }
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
    deadline: Instant,
    timeout: Duration,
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
        let timed_out = Instant::now() >= deadline;
        if cancelled || timed_out || wait_error.is_some() {
            stop_git_tree(&running);
            join(&mut waiter);
            return Err(match wait_error.take() {
                Some(error) => fail(FailureKind::Io, format!("Cannot wait for Git: {error}")),
                None if cancelled => fail(
                    FailureKind::Cancelled,
                    "Operation cancelled; refresh local and remote state before retrying".into(),
                ),
                None => fail(
                    FailureKind::TimedOut,
                    format!(
                        "Git operation timed out after {} seconds",
                        timeout.as_secs()
                    ),
                ),
            });
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(remaining) {
            Ok(wake) => note(wake, &mut status, &mut wait_error, &mut pipes),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                stop_git_tree(&running);
                join(&mut waiter);
                return Err(fail(
                    FailureKind::Io,
                    "Cannot wait for Git: wait thread stopped".into(),
                ));
            }
        }
    }
}

pub(super) fn command_error(operation: &str) -> String {
    // Do not parse localized diagnostics or echo private URLs and hook output.
    let reason = if operation == "commit" {
        "Check your Git identity, signing configuration and commit hooks. Refresh before retrying."
    } else if matches!(operation, "merge" | "cherry-pick" | "revert" | "rebase") {
        "Check local changes, repository permissions and Git identity. Refresh before retrying."
    } else if operation == "clone" {
        "Check the URL, destination, network access, credential helpers and SSH configuration. A partial destination may remain."
    } else if matches!(operation, "fetch" | "push") {
        "Check network access, Git credential helpers, SSH configuration and remote permissions. Push may also be rejected because the remote branch advanced, a hook refused it, or the remote is configured as a mirror. Refresh before retrying."
    } else if operation == "worktree" {
        "Check branch availability, worktree locks, local files and destination permissions. Refresh before retrying."
    } else if operation == "format-patch" {
        "Check that the tag points to a commit and that the selected directory is writable."
    } else if operation == "stash" {
        "Check for conflicts, index/ref locks, file permissions and Git identity. Inspect the working tree and stash list before retrying."
    } else if matches!(operation, "config" | "remote") {
        "Check Git config file permissions and configuration syntax."
    } else if operation == "apply" {
        "Check whether the selected patch still applies and whether the index or working-tree files changed. Refresh before retrying."
    } else if operation == "switch" {
        "Check for a branch used by another worktree, an in-progress Git operation, file conflicts or repository permissions. Refresh before retrying."
    } else if operation == "branch" {
        "Check the branch name, existing refs, ref locks and repository permissions. Refresh before retrying."
    } else if matches!(operation, "add" | "restore" | "update-index") {
        "Check whether the index is locked by another Git operation and verify repository permissions. Refresh before retrying."
    } else {
        "Check the repository path, permissions and ownership settings. Refresh before retrying."
    };
    format!("Git {operation} failed. {reason}")
}
