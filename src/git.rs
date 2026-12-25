//! Git command execution and parsing. Called only by the application's background workers.
use crate::{
    logging::{self, Level},
    models::{ChangeFile, ChangeKind, Repository},
};
use diagnostics::CommandError;
pub(crate) use diagnostics::FailureKind;
pub(crate) type GitError = CommandError;
use std::sync::Arc;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

mod atomic_write;
pub(crate) mod blame;
pub(crate) mod case_change;
pub(crate) mod clean_working_tree;
mod commit;
mod credential_helper;
mod diff;
pub(crate) mod edit_author;
pub(crate) mod edit_message;
pub(crate) mod garbage_collection;
mod helpers;
mod ignore;
pub(crate) mod index_editor;
pub(crate) mod index_files;
pub(crate) mod investigate;
pub(crate) mod line_endings;
pub(crate) mod notes;
pub(crate) mod output_log;
mod process;
mod staging;
mod status;

pub(crate) use atomic_write::atomic_write;
#[cfg(test)]
pub(crate) use helpers::PUSHED_COMMIT;
pub(crate) use helpers::{
    check_published, diff_args, head_branch_name, head_oid, is_object_id, is_published,
    preflight_target, status_args, stopped_on_conflicts, PreflightOptions, UPSTREAM_REF_FORMAT,
};

pub use commit::amend_commit;
pub use commit::amend_message;
pub use commit::commit;
pub use commit::commit_patch;
pub use commit::validate_message;
pub use commit::CommitContents;
pub use commit::CommitPatchOptions;
pub(crate) use credential_helper::run_cli;
pub use diff::diff;
pub use diff::file_diff;
use diff::omit_untracked_patch_content;
use diff::path_excluded;
pub(crate) use diff::{file_diff_preview, limit_diff};
pub(crate) use ignore::ignore_paths;
pub(crate) use ignore::ignore_pattern;
pub(crate) use ignore::valid_ignore_glob;
use process::command_error;
#[cfg(test)]
use process::execute;
pub(crate) use process::find_executable;
#[cfg(test)]
use process::find_executable_in;
pub(crate) use process::is_ancestor;
#[cfg(test)]
use process::push_needs_pull;
pub(crate) use process::refresh_checkout_line_endings;
pub(crate) use process::run;
pub(crate) use process::run_checked;
pub(crate) use process::run_controlled;
pub(crate) use process::run_diagnostic;
pub(crate) use process::run_stash;
pub(crate) use process::run_sync_push;
pub(crate) use process::run_with_input;
pub(crate) use process::run_with_input_controlled;
pub(crate) use process::run_without_timeout;
pub(crate) use process::signal_cancel;
#[cfg(test)]
use process::CommandMode;
pub use staging::ignored_changes;
pub use staging::move_path;
#[cfg(test)]
pub use staging::set_staged;
pub use staging::set_staged_paths;
pub(crate) use staging::unstage_paths;
pub(crate) use status::check_operation;
#[cfg(test)]
use status::detect_sequencing;
pub(crate) use status::head_branch;
pub use status::load;
pub(crate) use status::load_changes;
pub(crate) use status::load_changes_and_sequencing;
pub(crate) use status::load_path_changes;
pub(crate) use status::operation_directory;
pub use status::parse_status;
#[cfg(test)]
use status::path_collisions;
pub(crate) use status::preflight_apply_commit;
pub(crate) use status::require_no_ignored_collisions;
pub(crate) use status::require_no_operation;
pub(crate) use status::require_no_path_collisions;
pub(crate) use status::OperationState;
pub use status::Sequencing;
pub use status::Snapshot;

const OUTPUT_LIMIT: usize = 2 * 1024 * 1024;

const FILE_LIMIT: usize = 5_000;

const TIMEOUT: Duration = Duration::from_secs(15);

pub(crate) mod diagnostics;

mod pipe;

/// A completed command, kept separate from user-facing diagnostics. In Sync
/// mode a reviewed porcelain rejection can have a non-success status.
struct CommandOutput {
    status: ExitStatus,
    stdout: Vec<u8>,
}

impl std::fmt::Debug for CommandOutput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CommandOutput")
            .field("status", &self.status)
            .field("stdout_bytes", &self.stdout.len())
            .finish()
    }
}

#[derive(Clone, Debug)]
pub(crate) struct GitContext {
    executable: String,
    timeout: Duration,
    cancel: Option<Arc<AtomicBool>>,
    operation: Option<logging::OperationContext>,
    proxy: crate::preferences::ProxySettings,
}

impl GitContext {
    pub(crate) fn new(executable: String) -> Self {
        Self {
            timeout: TIMEOUT,
            cancel: None,
            operation: None,
            proxy: crate::preferences::ProxySettings::default(),
            executable: if executable.is_empty() {
                "git".into()
            } else {
                executable
            },
        }
    }

    pub(crate) fn from_preferences(preferences: &crate::preferences::Preferences) -> Self {
        Self::new(preferences.git_executable.clone())
            .with_proxy(preferences.proxy.clone())
            .with_timeout(preferences.git_timeout())
    }

    pub(crate) fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub(crate) fn timeout(&self) -> Duration {
        self.timeout
    }

    pub(crate) fn with_proxy(mut self, proxy: crate::preferences::ProxySettings) -> Self {
        self.proxy = proxy;
        self
    }

    pub(crate) fn proxy(&self) -> &crate::preferences::ProxySettings {
        &self.proxy
    }

    pub(crate) fn with_cancel(mut self, cancel: Arc<AtomicBool>) -> Self {
        self.cancel = Some(cancel);
        self
    }

    pub(crate) fn with_operation(mut self, operation: logging::OperationContext) -> Self {
        self.operation = Some(operation);
        self
    }

    pub(crate) fn executable(&self) -> &str {
        &self.executable
    }
}

pub(crate) fn text(bytes: Vec<u8>) -> Result<String, String> {
    String::from_utf8(bytes).map_err(|_| "Non-UTF-8 Git output is not supported yet".into())
}

#[cfg(test)]
mod tests;
