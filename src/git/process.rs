//! git process implementation.
#[cfg(unix)]
mod reap;
mod runner;

use self::runner::execute_command;
pub(crate) use self::runner::signal_cancel;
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
    run_controlled(git, path, args, git.timeout(), None)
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
    execute(
        git,
        path,
        args,
        input,
        Some(timeout),
        cancel,
        CommandMode::Normal,
    )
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
        Some(git.timeout()),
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

type ProgressLine = Arc<dyn Fn(&str) + Send + Sync>;

/// Run Git until it exits or the caller cancels. Operations that show Cancel
/// use this so a transfer that is still running is not killed after a fixed time.
pub(crate) fn run_without_timeout(
    git: &GitContext,
    path: &Path,
    args: &[&str],
    cancel: Option<&AtomicBool>,
    on_stderr_line: Option<ProgressLine>,
) -> Result<Vec<u8>, String> {
    let mode = match on_stderr_line {
        Some(on_line) => CommandMode::Progress(on_line),
        None => CommandMode::Normal,
    };
    execute(git, path, args, None, None, cancel, mode)
        .map(|output| output.stdout)
        .map_err(|error| error.to_string())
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
        None,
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
    run_checked(git, path, args, input, git.timeout(), None).map_err(|error| error.to_string())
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
            Some(git.timeout()),
            None,
            CommandMode::AlternateIndex(&index),
        )?;
        execute(
            git,
            root,
            &["checkout-index", "--force", "--stdin", "-z"],
            Some(&paths),
            Some(git.timeout()),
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
        Some(git.timeout()),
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
        Some(git.timeout()),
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
    execute(
        git,
        path,
        &command,
        None,
        Some(git.timeout()),
        None,
        CommandMode::Stash,
    )
    .map(|output| output.stdout)
    .map_err(|error| error.to_string())
}

pub(super) enum CommandMode<'a> {
    Normal,
    Diagnostic,
    SyncPush,
    Stash,
    AlternateIndex(&'a Path),
    Progress(ProgressLine),
}

pub(super) fn execute(
    git: &GitContext,
    path: &Path,
    args: &[&str],
    input: Option<&[u8]>,
    timeout: Option<Duration>,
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
    let repo_text = path.to_string_lossy();
    let argv = diagnostics::argv_summary(args);
    let op_context = git.operation.clone().or_else(logging::current_operation);
    match &result {
        Ok(output) => {
            output_log::record(
                repo_text.as_ref(),
                &format!("git {argv}"),
                output_log::OutputOutcome::Ok,
                milliseconds,
                "",
            );
            let mut event = logging::Event::new(Level::Debug, logging::Category::Git, "git.exec")
                .repo(repo_text.as_ref())
                .duration_ms(milliseconds)
                .outcome(logging::Outcome::Ok)
                .field("cmd", operation)
                .field("argv", argv);
            if let Some(ctx) = op_context.as_ref() {
                event = event.context(ctx);
            }
            if let Some(code) = output.status.code() {
                event = event.field("exit", code);
            }
            logging::emit(event);
        }
        Err(error) => {
            output_log::record(
                repo_text.as_ref(),
                &format!("git {argv}"),
                output_log::OutputOutcome::Error,
                milliseconds,
                &error.to_string(),
            );
            let level = match error.kind {
                FailureKind::Start
                | FailureKind::TimedOut
                | FailureKind::OutputLimit
                | FailureKind::Worker => Level::Warn,
                FailureKind::Exit | FailureKind::Cancelled | FailureKind::Io => Level::Debug,
            };
            let outcome = match error.kind {
                FailureKind::Start => logging::Outcome::StartFailed,
                FailureKind::Io => logging::Outcome::IoError,
                FailureKind::Worker => logging::Outcome::WorkerError,
                FailureKind::Exit => logging::Outcome::Err,
                FailureKind::Cancelled => logging::Outcome::Cancelled,
                FailureKind::TimedOut => logging::Outcome::TimedOut,
                FailureKind::OutputLimit => logging::Outcome::OutputLimit,
            };
            let mut event = logging::Event::new(level, logging::Category::Git, "git.exec")
                .repo(repo_text.as_ref())
                .duration_ms(milliseconds)
                .outcome(outcome)
                .field("cmd", operation)
                .field("argv", argv);
            if let Some(ctx) = op_context.as_ref() {
                event = event.context(ctx);
            }
            if let Some(code) = error.exit_code {
                event = event.field("exit", code);
            }
            logging::emit(event);
        }
    }
    result
}

pub(super) fn apply_proxy(command: &mut Command, proxy: &crate::preferences::ProxySettings) {
    use crate::preferences::ProxyMode;
    match proxy.mode {
        ProxyMode::System => {}
        ProxyMode::None => {
            for key in [
                "HTTP_PROXY",
                "http_proxy",
                "HTTPS_PROXY",
                "https_proxy",
                "ALL_PROXY",
                "all_proxy",
            ] {
                command.env_remove(key);
            }
            command.env("GIT_CONFIG_COUNT", "1");
            command.env("GIT_CONFIG_KEY_0", "http.proxy");
            command.env("GIT_CONFIG_VALUE_0", "");
        }
        ProxyMode::Manual => {
            let http = proxy.http_proxy.trim();
            if !http.is_empty() {
                command.env("HTTP_PROXY", http);
                command.env("http_proxy", http);
            }
            let https = proxy.https_proxy.trim();
            if !https.is_empty() {
                command.env("HTTPS_PROXY", https);
                command.env("https_proxy", https);
            }
            let no_proxy = proxy.no_proxy.trim();
            if !no_proxy.is_empty() {
                command.env("NO_PROXY", no_proxy);
                command.env("no_proxy", no_proxy);
            }
        }
    }
}

pub(super) fn command_error(operation: &str) -> String {
    // Provide a generic summary for commands without a recognized failure.
    if operation == "switch" {
        return "Git switch failed. Open Git details for more information if available.".into();
    }
    let reason = if operation == "commit" {
        "Check your Git identity, signing configuration and commit hooks. Refresh before retrying."
    } else if matches!(operation, "merge" | "cherry-pick" | "revert" | "rebase") {
        "Check local changes, repository permissions and Git identity. Refresh before retrying."
    } else if operation == "clone" {
        "Check the URL, destination, network access, credential helpers and SSH configuration. A partial destination may remain."
    } else if matches!(operation, "fetch" | "push") {
        "Check network access, Git credential helpers, SSH configuration and remote permissions. Push may also be rejected because the remote branch advanced, a hook refused it, or the remote is configured as a mirror. Refresh before retrying."
    } else if operation.starts_with("worktree") {
        "Check branch availability, worktree locks, local files and destination permissions. Refresh before retrying."
    } else if operation == "format-patch" {
        "Check that the tag points to a commit and that the selected directory is writable."
    } else if operation == "stash" {
        "Check for conflicts, index/ref locks, file permissions and Git identity. Inspect the working tree and stash list before retrying."
    } else if matches!(operation, "config" | "remote") {
        "Check Git config file permissions and configuration syntax."
    } else if operation == "apply" {
        "Check whether the selected patch still applies and whether the index or working-tree files changed. Refresh before retrying."
    } else if operation == "branch" {
        "Check the branch name, existing refs, ref locks and repository permissions. Refresh before retrying."
    } else if matches!(operation, "add" | "restore" | "update-index") {
        "Check whether the index is locked by another Git operation and verify repository permissions. Refresh before retrying."
    } else {
        "Check the repository path, permissions and ownership settings. Refresh before retrying."
    };
    format!("Git {operation} failed. {reason}")
}
