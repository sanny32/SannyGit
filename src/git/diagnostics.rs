//! Bounded Git output for the error dialog. Command arguments and stdin are excluded.
use std::fmt;

pub(crate) mod recovery;
mod switch;

pub(crate) const SWITCH_DETAILS_SEPARATOR: &str = "\n\nGit switch diagnostic:\n";

pub(crate) const DETAILS_SEPARATOR: &str = "\n\nGit diagnostic:\n";
const STDOUT_SEPARATOR: &str = "\n\nstdout:\n";

const DISPLAY_LIMIT: usize = 4_096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FailureKind {
    Start,
    Io,
    Worker,
    Exit,
    Cancelled,
    TimedOut,
    OutputLimit,
}

pub(crate) struct CommandError {
    pub kind: FailureKind,
    pub exit_code: Option<i32>,
    operation: &'static str,
    message: String,
    diagnostic: String,
}

impl CommandError {
    pub fn with_exit_code(mut self, code: Option<i32>) -> Self {
        self.exit_code = code;
        self
    }

    pub fn new(operation: &'static str, kind: FailureKind, message: impl AsRef<str>) -> Self {
        Self {
            kind,
            exit_code: None,
            operation,
            message: redact(message.as_ref()),
            diagnostic: String::new(),
        }
    }

    pub fn exited(operation: &'static str, code: Option<i32>, stderr: &[u8]) -> Self {
        let reason = (operation == "switch" && stderr.len() <= super::OUTPUT_LIMIT)
            .then(|| decode_stderr(stderr))
            .flatten()
            .and_then(|text| switch::reason(&text));
        let diagnostic = display_output(stderr, operation == "add");
        Self {
            kind: FailureKind::Exit,
            exit_code: code,
            operation,
            message: reason.map_or_else(|| super::command_error(operation), str::to_owned),
            diagnostic,
        }
    }
    pub(super) fn with_stdout(mut self, stdout: &[u8]) -> Self {
        let stdout = display_output(stdout, false);
        if !stdout.is_empty() {
            if self.diagnostic.is_empty() {
                self.diagnostic.push_str("stderr: (empty)");
            }
            self.diagnostic.push_str(STDOUT_SEPARATOR);
            self.diagnostic.push_str(&stdout);
        }
        self
    }
}

impl fmt::Debug for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CommandError")
            .field("kind", &self.kind)
            .field("operation", &self.operation)
            .field("exit_code", &self.exit_code)
            .finish()
    }
}

fn display_output(bytes: &[u8], defer_line_ending_warnings: bool) -> String {
    if bytes.len() > super::OUTPUT_LIMIT {
        return "[Git diagnostic hidden: output exceeds the capture limit]".into();
    }
    decode_stderr(bytes).map_or_else(
        || "[Non-UTF-8 Git diagnostic hidden]".into(),
        |text| {
            redact_diagnostic(
                &text.replace("\r\n", "\n").replace('\r', "\n"),
                defer_line_ending_warnings,
            )
        },
    )
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)?;
        if self.kind == FailureKind::Start
            && !self.message.contains("Preferences > Git > Executable")
        {
            write!(
                f,
                "\nCannot start Git. Check Preferences > Git > Executable."
            )?;
        }
        if let Some(code) = self.exit_code {
            write!(f, "\nGit {} exit code: {code}.", self.operation)?;
        } else if self.kind == FailureKind::Exit {
            write!(
                f,
                "\nGit {} terminated without an exit code.",
                self.operation
            )?;
        }
        if self.kind == FailureKind::Exit {
            let separator = if self.operation == "switch" {
                SWITCH_DETAILS_SEPARATOR
            } else {
                DETAILS_SEPARATOR
            };
            let diagnostic = if self.diagnostic.is_empty() {
                "Git produced no output."
            } else {
                self.diagnostic.trim_start_matches('\n')
            };
            write!(f, "{separator}{diagnostic}")?;
        }
        Ok(())
    }
}

impl std::error::Error for CommandError {}

/// Only known subcommands may be included in an error, never arbitrary argv.
pub(super) fn operation(mut args: &[&str]) -> &'static str {
    while args.first() == Some(&"-c") && args.len() >= 2 {
        args = &args[2..];
    }
    match args.first().copied() {
        Some("add") => "add",
        Some("branch") => "branch",
        Some("apply") => "apply",
        Some("cat-file") => "cat-file",
        Some("check-ref-format") => "check-ref-format",
        Some("check-attr") => "check-attr",
        Some("cherry-pick") => "cherry-pick",
        Some("clean") => "clean",
        Some("checkout") => "checkout",
        Some("clone") => "clone",
        Some("commit") => "commit",
        Some("config") => "config",
        Some("diff") => "diff",
        Some("diff-tree") => "diff-tree",
        Some("fetch") => "fetch",
        Some("for-each-ref") => "for-each-ref",
        Some("format-patch") => "format-patch",
        Some("fsck") => "fsck",
        Some("init") => "init",
        Some("hash-object") => "hash-object",
        Some("lfs") => "lfs",
        Some("log") => "log",
        Some("ls-files") => "ls-files",
        Some("ls-remote") => "ls-remote",
        Some("ls-tree") => "ls-tree",
        Some("merge") => "merge",
        Some("merge-base") => "merge-base",
        Some("push") => "push",
        Some("restore") => "restore",
        Some("rebase") => "rebase",
        Some("remote") => "remote",
        Some("revert") => "revert",
        Some("rev-list") => "rev-list",
        Some("rev-parse") => "rev-parse",
        Some("show") => "show",
        Some("stash") => "stash",
        Some("stripspace") => "stripspace",
        Some("status") => "status",
        Some("switch") => "switch",
        Some("symbolic-ref") => "symbolic-ref",
        Some("tag") => "tag",
        Some("update-index") => "update-index",
        Some("update-ref") => "update-ref",
        Some("--version") => "version",
        Some("worktree") => match args.get(1).copied() {
            Some("list") => "worktree list",
            Some("add") => "worktree add",
            Some("remove") => "worktree remove",
            Some("prune") => "worktree prune",
            _ => "worktree",
        },
        _ => "command",
    }
}

/// Produce a bounded, secret-free summary of a Git invocation for structured logs.
/// Keeps only the known subcommand, safe flags, and positional/path counts.
pub(super) fn argv_summary(mut args: &[&str]) -> String {
    let op = operation(args);
    while args.first() == Some(&"-c") && args.len() >= 2 {
        args = &args[2..];
    }
    let rest = if args.is_empty() { &[] } else { &args[1..] };
    let mut parts = vec![op.to_owned()];
    let mut flags_kept = 0usize;
    let mut extra_flags = 0usize;
    let mut positional = 0usize;
    let mut paths = 0usize;
    let mut after_sep = false;

    for &arg in rest {
        if after_sep {
            paths += 1;
            continue;
        }
        if arg == "--" {
            after_sep = true;
            continue;
        }
        if arg.starts_with('-') && arg.len() > 1 {
            if flags_kept >= 8 {
                extra_flags += 1;
                continue;
            }
            if let Some(summary) = safe_flag_summary(arg) {
                parts.push(summary);
                flags_kept += 1;
            } else {
                extra_flags += 1;
            }
        } else {
            positional += 1;
        }
    }
    if extra_flags > 0 {
        parts.push(format!("+{extra_flags}flags"));
    }
    if positional > 0 {
        parts.push(format!("pos={positional}"));
    }
    if paths > 0 {
        parts.push(format!("paths={paths}"));
    }
    redact_for_log(&parts.join(" "))
}

fn safe_flag_summary(arg: &str) -> Option<String> {
    if let Some((flag, value)) = arg.split_once('=') {
        if !is_safe_flag_name(flag) {
            return None;
        }
        let keep_value = match flag {
            "--porcelain" => matches!(value, "v1" | "v2" | "1" | "2"),
            "--untracked-files" => matches!(value, "all" | "normal" | "no"),
            "--ignored" => matches!(value, "matching" | "traditional" | "no"),
            "--color" => matches!(value, "never" | "false"),
            "--submodule" => matches!(value, "short" | "log" | "diff"),
            "--max-count" | "--unified" | "--depth" | "--deepen" | "--abbrev" => {
                !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit())
            }
            "--diff-filter" => {
                !value.is_empty()
                    && value.len() <= 16
                    && value.bytes().all(|b| b.is_ascii_alphabetic() || b == b'*')
            }
            _ => false,
        };
        return Some(if keep_value {
            format!("{flag}={value}")
        } else {
            format!("{flag}=<redacted>")
        });
    }
    is_safe_flag_name(arg).then(|| arg.to_owned())
}

fn is_safe_flag_name(flag: &str) -> bool {
    flag.starts_with('-')
        && flag.len() <= 32
        && flag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

const LOG_SUMMARY_LIMIT: usize = 240;
pub(crate) fn redact_for_log(text: &str) -> String {
    let text = [SWITCH_DETAILS_SEPARATOR, DETAILS_SEPARATOR]
        .into_iter()
        .filter_map(|separator| text.find(separator))
        .min()
        .map_or(text, |index| &text[..index]);
    single_line_bounded(&redact(text))
}

fn single_line_bounded(text: &str) -> String {
    let mut line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.len() > LOG_SUMMARY_LIMIT {
        let mut end = LOG_SUMMARY_LIMIT;
        while !line.is_char_boundary(end) {
            end -= 1;
        }
        line.truncate(end);
        line.push_str("...");
    }
    line
}

fn redact(text: &str) -> String {
    redact_diagnostic(text, false)
}

fn redact_diagnostic(text: &str, defer_line_ending_warnings: bool) -> String {
    // Inspect the complete captured message before truncation. Suppress the
    // whole diagnostic on credential markers, including wrapped/PEM values.
    let compact: String = text
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if [
        "password",
        "passwd",
        "token",
        "secret",
        "authorization",
        "credential",
        "apikey",
        "accesskey",
        "privatekey",
        "bearer",
        "beginrsaprivate",
        "beginopenssh",
        "beginecprivate",
        "sshrsa",
        "sshed25519",
        "ghp",
        "gho",
        "ghu",
        "ghs",
        "githubpat",
        "glpat",
        "akia",
        "eyj",
    ]
    .iter()
    .any(|marker| compact.contains(marker))
        || text.contains("sk-")
    {
        return "[Diagnostic hidden: potentially sensitive data]".into();
    }
    let text = text.replace("\r\n", "\n");
    if text.chars().any(|c| {
        c.is_control() && !matches!(c, '\n' | '\t')
            || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    }) {
        return "[Diagnostic hidden: unsupported control characters]".into();
    }
    let mut display = String::new();
    let mut warnings = String::new();
    for line in text.lines() {
        // On failed adds, keep the error and its path ahead of line-ending
        // warnings so those warnings cannot consume the display budget.
        let display = if defer_line_ending_warnings
            && line.starts_with("warning: in the working copy of ")
            && line.trim_end().ends_with("the next time Git touches it")
        {
            &mut warnings
        } else {
            &mut display
        };
        if !display.is_empty() {
            display.push('\n');
        }
        for word in line.split_whitespace() {
            if !display.is_empty() && !display.ends_with('\n') {
                display.push(' ');
            }
            if word.contains("://") || word.contains('@') && word.contains(':') {
                // Hide the complete address, including malformed URLs and
                // credentials encoded in paths, query strings or fragments.
                display.push_str("[URL hidden]");
            } else {
                display.push_str(word);
            }
        }
    }
    if !warnings.is_empty() {
        if !display.is_empty() {
            display.push('\n');
        }
        display.push_str(&warnings);
    }
    if display.len() > DISPLAY_LIMIT {
        let mut end = DISPLAY_LIMIT;
        while !display.is_char_boundary(end) {
            end -= 1;
        }
        display.truncate(end);
        display.push_str("\n[Diagnostic truncated]");
    }
    display
}

fn decode_stderr(stderr: &[u8]) -> Option<std::borrow::Cow<'_, str>> {
    if let Ok(text) = std::str::from_utf8(stderr) {
        return Some(std::borrow::Cow::Borrowed(text));
    }
    #[cfg(windows)]
    {
        decode_windows_stderr(stderr, CP_ACP).map(std::borrow::Cow::Owned)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(windows)]
const CP_ACP: u32 = 0;

#[cfg(windows)]
const MB_ERR_INVALID_CHARS: u32 = 0x0000_0008;

/// Git for Windows mixes UTF-8 paths/messages with Windows ANSI code-page text
/// from Win32 APIs (such as `LookupAccountSidA` in dubious-ownership errors).
#[cfg(windows)]
fn decode_windows_stderr(stderr: &[u8], code_page: u32) -> Option<String> {
    let mut decoded = String::with_capacity(stderr.len());
    for (index, line) in stderr.split(|&byte| byte == b'\n').enumerate() {
        if index > 0 {
            decoded.push('\n');
        }
        match std::str::from_utf8(line) {
            Ok(text) => decoded.push_str(text),
            Err(_) => decoded.push_str(&decode_windows_code_page(code_page, line)?),
        }
    }
    Some(decoded)
}

#[cfg(windows)]
fn decode_windows_code_page(code_page: u32, bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() {
        return Some(String::new());
    }
    let len = i32::try_from(bytes.len()).ok()?;
    #[link(name = "kernel32")]
    extern "system" {
        fn MultiByteToWideChar(
            code_page: u32,
            flags: u32,
            multi_byte_str: *const u8,
            multi_byte_len: i32,
            wide_char_str: *mut u16,
            wide_char_len: i32,
        ) -> i32;
    }
    // SAFETY: `bytes` is a valid non-empty slice of length `len`; passing a null
    // destination with length 0 queries the required UTF-16 code-unit count.
    let needed = unsafe {
        MultiByteToWideChar(
            code_page,
            MB_ERR_INVALID_CHARS,
            bytes.as_ptr(),
            len,
            std::ptr::null_mut(),
            0,
        )
    };
    let needed_len = usize::try_from(needed).ok().filter(|&n| n > 0)?;
    let mut wide = vec![0u16; needed_len];
    // SAFETY: `wide` has length `needed` UTF-16 code units, matching the buffer
    // size just returned by `MultiByteToWideChar` for the same input slice.
    let written = unsafe {
        MultiByteToWideChar(
            code_page,
            MB_ERR_INVALID_CHARS,
            bytes.as_ptr(),
            len,
            wide.as_mut_ptr(),
            needed,
        )
    };
    let written_len = usize::try_from(written)
        .ok()
        .filter(|&n| n > 0 && n <= wide.len())?;
    wide.truncate(written_len);
    String::from_utf16(&wide).ok()
}

#[cfg(test)]
mod tests;
