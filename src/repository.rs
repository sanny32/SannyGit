//! Repository lifecycle, discovery, worktrees and configuration. No UI rendering.
use crate::git::GitContext;
use crate::{git, models::Repository};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

mod bookmarks;
mod clone_progress;
mod desktop;
mod discovery;
mod git_config;
mod tools;
mod worktrees;

pub use bookmarks::same_path;
pub use bookmarks::BookmarkPreferences;
pub use bookmarks::PullDefaults;
pub use bookmarks::RepositoryGroup;
pub use bookmarks::RepositoryIcon;
pub use clone_progress::parse_clone_progress_line;
pub use clone_progress::CloneProgress;
pub use desktop::edit_config;
pub use desktop::edit_file;
pub use desktop::ensure_config_file;
#[cfg(test)]
use desktop::flag_with_path;
pub use desktop::is_obsolete;
#[cfg(test)]
use desktop::linux_terminal_commands;
#[cfg(test)]
use desktop::macos_terminal_commands;
pub use desktop::new_repository_window;
pub use desktop::new_window;
pub use desktop::open_file;
pub use desktop::open_in_terminal;
pub use desktop::open_in_vscode;
pub use desktop::reveal;
pub use desktop::reveal_file;
#[cfg(test)]
use desktop::strip_windows_verbatim;
#[cfg(test)]
use desktop::try_spawn_terminal_candidates;
#[cfg(test)]
use desktop::windows_terminal_commands;
pub use discovery::add_or_create;
pub use discovery::clone_branches;
#[cfg(test)]
pub use discovery::clone_repository;
#[cfg(test)]
use discovery::clone_source;
#[cfg(test)]
pub use discovery::clone_with_options;
pub use discovery::clone_with_options_and_progress;
pub use discovery::detect_hosting_with_probe;
pub use discovery::expand_path;
#[cfg(test)]
pub use discovery::hosting_provider;
pub(crate) use discovery::hosting_remote_with_servers;
pub use discovery::init;
use discovery::new_destination;
#[cfg(test)]
use discovery::parse_clone_branches;
pub use discovery::search;
pub use discovery::SearchResult;

#[derive(Clone, Debug)]
pub struct CloneOptions {
    pub include_submodules: bool,
    pub fetch_all: bool,
    pub branch: String,
    pub disable_ssl_verify: bool,
    /// Trusted PEM bundle scoped to a Git HTTPS origin: `(origin, git_config_path)`.
    pub trusted_ssl_ca: Option<(String, String)>,
}

impl Default for CloneOptions {
    fn default() -> Self {
        Self {
            include_submodules: true,
            fetch_all: true,
            branch: String::new(),
            disable_ssl_verify: false,
            trusted_ssl_ca: None,
        }
    }
}
pub use git_config::add_safe_directory;
#[cfg(test)]
use git_config::add_safe_directory_in;
pub use git_config::config_path;
pub use git_config::save_settings;
pub use git_config::settings;
pub use git_config::system_encoding_name;
pub use git_config::trust_ssl_certificate;
pub use git_config::user_config_path;
pub use git_config::PushSubmodules;
pub use git_config::Settings;
pub use tools::apply_patch;
pub use tools::git_config_list;
pub use tools::git_lfs_version;
pub use tools::git_version;
pub use tools::open_in_git_shell;
#[cfg(test)]
use tools::redact_config_output;
pub use tools::set_executable_flag;
pub use tools::verify_database;
#[cfg(test)]
use tools::windows_git_shell_commands;
pub use worktrees::add_worktree;
pub use worktrees::available_worktree_branches;
#[cfg(test)]
use worktrees::parse_worktrees;
pub use worktrees::prune;
pub use worktrees::prune_preview;
pub use worktrees::remove_worktree;
pub use worktrees::worktree_availability;
pub use worktrees::worktrees;
pub use worktrees::Worktree;

#[derive(Clone, Debug, PartialEq, Eq)]
struct TerminalCommand {
    program: std::ffi::OsString,
    args: Vec<std::ffi::OsString>,
    current_dir: Option<PathBuf>,
    #[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
    new_console: bool,
}

/// Format an OS path with consistent platform separators (`\` on Windows, `/` on Unix).
pub fn native_path_string(path: &Path) -> String {
    let text = path.to_string_lossy();
    #[cfg(windows)]
    {
        text.replace('/', "\\")
    }
    #[cfg(not(windows))]
    {
        text.into_owned()
    }
}

/// Join a repository root and Git-relative path using consistent platform separators.
pub fn join_native_path(root: &str, relative: &str) -> String {
    native_path_string(&Path::new(root).join(relative))
}

#[cfg(test)]
mod tests;
