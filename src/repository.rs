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

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RepositoryGroup {
    pub name: String,
    pub paths: Vec<String>,
}

/// Repository-list icon saved with the bookmark. Generic repositories are omitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RepositoryIcon {
    #[serde(rename = "github")]
    GitHub,
    #[serde(rename = "gitlab")]
    GitLab,
    #[serde(rename = "bitbucket")]
    Bitbucket,
    #[serde(rename = "azure")]
    AzureDevOps,
}

impl RepositoryIcon {
    pub fn from_provider(provider: crate::clone_source::Provider) -> Option<Self> {
        use crate::clone_source::Provider;
        match provider {
            Provider::Url => None,
            Provider::GitHub | Provider::GitHubEnterprise => Some(Self::GitHub),
            Provider::GitLab | Provider::GitLabSelfHosted => Some(Self::GitLab),
            Provider::Bitbucket | Provider::BitbucketServer => Some(Self::Bitbucket),
            Provider::Azure | Provider::AzureServer => Some(Self::AzureDevOps),
        }
    }

    /// Provider whose list icon matches this saved appearance.
    pub fn provider(self) -> crate::clone_source::Provider {
        use crate::clone_source::Provider;
        match self {
            Self::GitHub => Provider::GitHub,
            Self::GitLab => Provider::GitLab,
            Self::Bitbucket => Provider::Bitbucket,
            Self::AzureDevOps => Provider::Azure,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Preferences {
    pub groups: Vec<RepositoryGroup>,
    pub selected_group: Option<String>,
    #[serde(default)]
    pub pull_defaults: std::collections::BTreeMap<String, PullDefaults>,
    /// Bookmark paths shown with a star. The directory itself is unchanged.
    #[serde(default)]
    pub favorites: Vec<String>,
    /// Display names for bookmarks. Missing paths keep the directory name.
    #[serde(default)]
    pub names: std::collections::BTreeMap<String, String>,
    /// Last known list icon for each bookmark. Loaded before hosting is read from Git.
    #[serde(default)]
    pub icons: std::collections::BTreeMap<String, RepositoryIcon>,
    /// Last known checked-out branch for each bookmark. Loaded on startup so the list does not ask Git.
    #[serde(default)]
    pub branches: std::collections::BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PullDefaults {
    pub remote: String,
    pub update_tags: bool,
    #[serde(default)]
    pub rebase: bool,
}

#[derive(Clone, Debug)]
pub struct Worktree {
    pub path: String,
    pub branch: Option<String>,
    pub main: bool,
    pub locked: bool,
    pub prunable: bool,
    pub bare: bool,
}
#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub name: String,
    pub email: String,
}

pub struct SearchResult {
    pub repositories: Vec<Repository>,
    pub limited: bool,
    pub skipped: usize,
}

/// Compare stored and Git-reported paths without filesystem work on the UI thread.
pub fn same_path(left: &str, right: &str) -> bool {
    #[cfg(target_os = "windows")]
    let (left, right) = (windows_path(left), windows_path(right));
    Path::new(&left) == Path::new(&right)
}

#[cfg(target_os = "windows")]
fn windows_path(path: &str) -> String {
    let path = path.replace('\\', "/");
    if let Some(unc) = path.strip_prefix("//?/UNC/") {
        format!("//{unc}")
    } else {
        path.strip_prefix("//?/").unwrap_or(&path).to_owned()
    }
}

/// Reads local Git configuration only; never connects to the hosting service.
pub fn hosting_provider(
    git: &GitContext,
    root: &Path,
) -> Result<Option<crate::clone_source::Provider>, String> {
    let names = git::text(git::run(git, root, &["remote"])?)?;
    let mut names: Vec<_> = names.lines().collect();
    names.sort_unstable();
    if names.contains(&"origin") {
        names = vec!["origin"];
    }
    for name in names {
        if name.is_empty() || name.starts_with('-') || name.chars().any(char::is_control) {
            return Err("Unsupported remote name".into());
        }
        // get-url also applies Git's insteadOf aliases without exposing URLs to the UI.
        let url = git::text(git::run(git, root, &["remote", "get-url", "--", name])?)?;
        if let Some(provider) = crate::clone_source::Provider::from_remote_url(url.trim()) {
            return Ok(Some(provider));
        }
    }
    Ok(None)
}

fn new_destination(path: &Path) -> Result<PathBuf, String> {
    let absolute = if path.is_absolute() {
        path.to_owned()
    } else {
        std::env::current_dir()
            .map_err(|e| e.to_string())?
            .join(path)
    };
    if fs::symlink_metadata(&absolute).is_ok() {
        return Err("Choose a destination that does not exist yet.".into());
    }
    let parent = absolute
        .parent()
        .ok_or("Destination has no parent directory")?;
    if !parent.is_dir() {
        return Err("The destination's parent directory must already exist.".into());
    }
    Ok(absolute)
}

pub fn init(git: &GitContext, path: &Path) -> Result<git::Snapshot, String> {
    let path = if path.exists() {
        let path = path.canonicalize().map_err(|e| e.to_string())?;
        if !path.is_dir()
            || fs::symlink_metadata(path.join(".git")).is_ok()
            || git::run(git, &path, &["rev-parse", "--show-toplevel"]).is_ok()
        {
            return Err("Choose a directory outside existing Git working trees.".into());
        }
        path
    } else {
        new_destination(path)?
    };
    git::run(
        git,
        path.parent().ok_or("Missing parent")?,
        &[
            "init",
            "--initial-branch=main",
            "--",
            path.to_str().ok_or("Non-UTF-8 destination")?,
        ],
    )?;
    git::load(git, &path)
}

pub fn expand_path(value: &str) -> PathBuf {
    if value == "~" || value.starts_with("~/") {
        if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
            return PathBuf::from(home).join(value.strip_prefix("~/").unwrap_or(""));
        }
    }
    PathBuf::from(value)
}

pub fn add_or_create(git: &GitContext, value: &str) -> Result<git::Snapshot, String> {
    if value.trim().is_empty() {
        return Err("Choose a repository directory.".into());
    }
    let path = expand_path(value);
    if path.exists() {
        let loaded = git::load(git, &path);
        if loaded.is_ok() {
            return loaded;
        }
        if !path.is_dir() || fs::symlink_metadata(path.join(".git")).is_ok() {
            return loaded;
        }
        if fs::read_dir(&path)
            .map_err(|e| e.to_string())?
            .next()
            .is_some()
        {
            return Err("To create a repository, choose an empty directory.".into());
        }
    }
    init(git, &path)
}

#[derive(Clone, Debug)]
pub struct CloneOptions {
    pub include_submodules: bool,
    pub fetch_all: bool,
    pub branch: String,
}
impl Default for CloneOptions {
    fn default() -> Self {
        Self {
            include_submodules: true,
            fetch_all: true,
            branch: String::new(),
        }
    }
}

pub fn clone_branches(
    git: &GitContext,
    source: &str,
    cancel: &AtomicBool,
) -> Result<Vec<String>, String> {
    let source = clone_source(source)?;
    let root = std::env::current_dir().map_err(|e| e.to_string())?;
    let output = git::run_controlled(
        git,
        &root,
        &[
            "ls-remote",
            "--symref",
            "--",
            &source,
            "HEAD",
            "refs/heads/*",
        ],
        Duration::from_secs(120),
        Some(cancel),
    )?;
    parse_clone_branches(std::str::from_utf8(&output).map_err(|_| "Non-UTF-8 remote branches")?)
}

fn parse_clone_branches(output: &str) -> Result<Vec<String>, String> {
    let mut branches = Vec::new();
    let mut default = None;
    for line in output.lines() {
        if let Some(name) = line
            .strip_prefix("ref: refs/heads/")
            .and_then(|s| s.strip_suffix("\tHEAD"))
        {
            default = Some(name.to_owned());
        } else if let Some((oid, name)) = line.split_once("\trefs/heads/") {
            if !matches!(oid.len(), 40 | 64)
                || !oid.bytes().all(|b| b.is_ascii_hexdigit())
                || name.is_empty()
            {
                return Err("Invalid remote branch response".into());
            }
            branches.push(name.to_owned());
            if branches.len() > 5000 {
                return Err("Too many remote branches".into());
            }
        }
    }
    branches.sort();
    branches.dedup();
    if let Some(default) = default {
        if let Some(index) = branches.iter().position(|b| b == &default) {
            branches.swap(0, index);
        }
    }
    Ok(branches)
}

fn clone_source(source: &str) -> Result<String, String> {
    if source.is_empty() || source.starts_with('-') || source.chars().any(char::is_control) {
        return Err("Enter a valid repository URL or local path.".into());
    }
    if source.split_once("::").is_some_and(|(prefix, _)| {
        prefix
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    }) {
        return Err("Unsupported clone transport".into());
    }
    if let Some((scheme, rest)) = source.split_once("://") {
        if !["https", "http", "ssh", "git", "file"].contains(&scheme) {
            return Err("Unsupported clone URL scheme".into());
        }
        let authority = rest.split('/').next().unwrap_or("");
        if let Some((userinfo, _)) = authority.rsplit_once('@') {
            if matches!(scheme, "http" | "https") || userinfo.contains(':') {
                return Err(
                    "Use Git credential helpers or SSH instead of credentials in the URL.".into(),
                );
            }
        }
    }
    let source = if expand_path(source).exists() {
        let path = expand_path(source)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        // A canonical Windows path uses the verbatim prefix, which Git's
        // transport parser does not accept. File URLs also escape spaces.
        reqwest::Url::from_file_path(path)
            .map_err(|_| "Cannot represent the local repository as a file URL")?
            .into()
    } else {
        source.into()
    };
    Ok(source)
}

#[cfg(test)]
pub fn clone_repository(
    git: &GitContext,
    source: &str,
    path: &Path,
    cancel: &AtomicBool,
) -> Result<git::Snapshot, String> {
    clone_with_options(git, source, path, &CloneOptions::default(), cancel)
}

pub fn clone_with_options(
    git: &GitContext,
    source: &str,
    path: &Path,
    options: &CloneOptions,
    cancel: &AtomicBool,
) -> Result<git::Snapshot, String> {
    let source = clone_source(source)?;
    let path = new_destination(path)?;
    let mut args = vec![
        "clone",
        if options.include_submodules {
            "--recurse-submodules"
        } else {
            "--no-recurse-submodules"
        },
    ];
    if !options.fetch_all {
        args.extend(["--single-branch", "--no-tags"]);
    }
    if !options.branch.is_empty() {
        args.extend(["--branch", &options.branch]);
    }
    args.extend(["--", &source, path.to_str().ok_or("Non-UTF-8 destination")?]);
    git::run_controlled(
        git,
        path.parent().ok_or("Missing parent")?,
        &args,
        Duration::from_secs(600),
        Some(cancel),
    )?;
    git::load(git, &path)
}

pub fn search(
    git: &GitContext,
    root: &Path,
    depth: usize,
    cancel: &AtomicBool,
) -> Result<SearchResult, String> {
    let root = root
        .canonicalize()
        .map_err(|e| format!("Cannot search directory: {e}"))?;
    if !root.is_dir() {
        return Err("Choose a directory to search.".into());
    }
    let mut pending = vec![(root, 0)];
    let mut seen = HashSet::new();
    let mut result = SearchResult {
        repositories: Vec::new(),
        limited: false,
        skipped: 0,
    };
    let start = Instant::now();
    let mut visited = 0;
    let mut examined = 0;
    while let Some((path, level)) = pending.pop() {
        if cancel.load(Ordering::Relaxed) {
            return Err("Search cancelled".into());
        }
        if visited >= 20_000
            || examined >= 100_000
            || result.repositories.len() >= 200
            || start.elapsed() > Duration::from_secs(30)
        {
            result.limited = true;
            break;
        }
        visited += 1;
        if path.join(".git").exists() {
            match git::run(git, &path, &["rev-parse", "--show-toplevel"]).and_then(git::text) {
                Ok(root) => {
                    let root = root.trim_end_matches('\n').to_owned();
                    if seen.insert(root.clone()) {
                        result.repositories.push(Repository {
                            name: Path::new(&root)
                                .file_name()
                                .map(|s| s.to_string_lossy().into_owned())
                                .unwrap_or_else(|| root.clone()),
                            path: root,
                        });
                    }
                }
                Err(_) => result.skipped += 1,
            }
        }
        if level >= depth.min(16) {
            result.limited = true;
            continue;
        }
        match fs::read_dir(&path) {
            Ok(entries) => {
                for entry in entries {
                    if cancel.load(Ordering::Relaxed) {
                        return Err("Search cancelled".into());
                    }
                    if examined >= 100_000
                        || visited + pending.len() >= 20_000
                        || start.elapsed() > Duration::from_secs(30)
                    {
                        result.limited = true;
                        break;
                    }
                    examined += 1;
                    match entry {
                        Ok(entry)
                            if entry.file_type().is_ok_and(|t| t.is_dir())
                                && !skip_dir(&entry.file_name().to_string_lossy()) =>
                        {
                            pending.push((entry.path(), level + 1))
                        }
                        Err(_) => result.skipped += 1,
                        _ => {}
                    }
                }
            }
            Err(_) => result.skipped += 1,
        }
    }
    result.repositories.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(result)
}
fn skip_dir(name: &str) -> bool {
    matches!(name, ".git" | "target" | "node_modules")
}

pub fn worktrees(git: &GitContext, root: &Path) -> Result<Vec<Worktree>, String> {
    // -z is available since Git 2.36; paths can contain newlines.
    parse_worktrees(&git::run(
        git,
        root,
        &["worktree", "list", "--porcelain", "-z"],
    )?)
}

pub fn available_worktree_branches(git: &GitContext, root: &Path) -> Result<Vec<String>, String> {
    let trees = worktrees(git, root)?;
    Ok(crate::branches::load(git, root)?
        .refs
        .into_iter()
        .filter(|branch| {
            branch.kind == crate::models::RefKind::Local
                && !trees
                    .iter()
                    .any(|tree| tree.branch.as_deref() == Some(&branch.name))
        })
        .map(|branch| branch.name)
        .collect())
}

pub fn worktree_availability(git: &GitContext, root: &Path) -> Result<(bool, bool), String> {
    let active = root
        .canonicalize()
        .map_err(|error| format!("Cannot resolve active worktree: {error}"))?;
    let removable = worktrees(git, root)?.iter().any(|tree| {
        !tree.main
            && !tree.bare
            && !tree.locked
            && !tree.prunable
            && !same_path(&tree.path, &root.to_string_lossy())
            && Path::new(&tree.path).canonicalize().ok().as_ref() != Some(&active)
    });
    Ok((removable, !prune_preview(git, root)?.trim().is_empty()))
}

fn parse_worktrees(bytes: &[u8]) -> Result<Vec<Worktree>, String> {
    if !bytes.is_empty() && !bytes.ends_with(&[0, 0]) {
        return Err("Truncated worktree output".into());
    }
    let mut result = Vec::new();
    let mut current: Option<Worktree> = None;
    for field in bytes.split(|b| *b == 0) {
        if field.is_empty() {
            if let Some(tree) = current.take() {
                result.push(tree);
            }
            continue;
        }
        let value =
            std::str::from_utf8(field).map_err(|_| "Non-UTF-8 worktree paths are not supported")?;
        if let Some(path) = value.strip_prefix("worktree ") {
            if current.is_some() || path.is_empty() {
                return Err("Malformed worktree output".into());
            }
            current = Some(Worktree {
                path: path.into(),
                branch: None,
                main: result.is_empty(),
                locked: false,
                prunable: false,
                bare: false,
            });
        } else {
            let tree = current.as_mut().ok_or("Missing worktree path")?;
            if let Some(branch) = value.strip_prefix("branch ") {
                tree.branch = Some(branch.trim_start_matches("refs/heads/").into());
            } else if value == "locked" || value.starts_with("locked ") {
                tree.locked = true;
            } else if value == "prunable" || value.starts_with("prunable ") {
                tree.prunable = true;
            } else if value == "bare" {
                tree.bare = true;
            } else if value != "detached" && !value.starts_with("HEAD ") {
                return Err("Unexpected worktree field".into());
            }
        }
        if result.len() >= 500 {
            return Err("Worktree list exceeds the 500-entry limit".into());
        }
    }
    if current.is_some() {
        return Err("Truncated worktree record".into());
    }
    Ok(result)
}

pub fn add_worktree(
    git: &GitContext,
    root: &Path,
    destination: &Path,
    branch: &str,
    new_branch: bool,
    cancel: &AtomicBool,
) -> Result<Vec<Worktree>, String> {
    let path = new_destination(destination)?;
    if let Some(reason) = crate::branches::name_hint(branch) {
        return Err(reason.into());
    }
    git::run(git, root, &["check-ref-format", "--branch", branch])?;
    let refs = crate::branches::load(git, root)?;
    let existing = refs
        .refs
        .iter()
        .any(|r| r.full_name == format!("refs/heads/{branch}"));
    if existing == new_branch {
        return Err(if new_branch {
            "Branch already exists"
        } else {
            "Select an existing local branch"
        }
        .into());
    }
    let path = path.to_str().ok_or("Non-UTF-8 destination")?;
    let args = if new_branch {
        vec!["worktree", "add", "-b", branch, "--", path, "HEAD"]
    } else {
        vec!["worktree", "add", "--", path, branch]
    };
    git::run_controlled(git, root, &args, Duration::from_secs(120), Some(cancel))?;
    worktrees(git, root)
}

pub fn remove_worktree(
    git: &GitContext,
    root: &Path,
    path: &Path,
) -> Result<Vec<Worktree>, String> {
    let trees = worktrees(git, root)?;
    let target = trees
        .iter()
        .find(|t| {
            Path::new(&t.path) == path
                || path.canonicalize().ok().is_some_and(|canonical| {
                    Path::new(&t.path).canonicalize().ok().as_ref() == Some(&canonical)
                })
        })
        .ok_or("Select a registered worktree")?;
    let path = Path::new(&target.path);
    if target.main
        || target.bare
        || target.locked
        || path.canonicalize().ok() == root.canonicalize().ok()
    {
        return Err("The main, active or locked worktree cannot be removed.".into());
    }
    if !git::load(git, path)?.changes.is_empty() {
        return Err("The worktree contains local changes; removal was refused.".into());
    }
    // Include ignored files: Git's normal remove would allow losing those.
    if !git::run(git, path, &["ls-files", "--others", "-z"])?.is_empty() {
        return Err(
            "The worktree contains untracked or ignored files; removal was refused.".into(),
        );
    }
    git::run(
        git,
        root,
        &[
            "worktree",
            "remove",
            "--",
            path.to_str().ok_or("Non-UTF-8 worktree path")?,
        ],
    )?;
    worktrees(git, root)
}

pub fn prune_preview(git: &GitContext, root: &Path) -> Result<String, String> {
    git::text(git::run_diagnostic(
        git,
        root,
        &[
            "worktree",
            "prune",
            "--dry-run",
            "--verbose",
            "--expire=now",
        ],
    )?)
}
pub fn prune(git: &GitContext, root: &Path) -> Result<Vec<Worktree>, String> {
    git::run(git, root, &["worktree", "prune", "--expire=now"])?;
    worktrees(git, root)
}

pub fn settings(git: &GitContext, root: &Path) -> Result<Settings, String> {
    let output = git::text(git::run(
        git,
        root,
        &["config", "--local", "--null", "--list"],
    )?)?;
    let mut settings = Settings::default();
    for item in output.split('\0') {
        if let Some((key, value)) = item.split_once('\n') {
            match key {
                "user.name" => settings.name = value.into(),
                "user.email" => settings.email = value.into(),
                _ => {}
            }
        }
    }
    Ok(settings)
}
pub fn save_settings(git: &GitContext, root: &Path, values: &Settings) -> Result<Settings, String> {
    if [&values.name, &values.email]
        .iter()
        .any(|v| v.len() > 4096 || v.chars().any(char::is_control))
    {
        return Err("Identity values must be single lines up to 4 KiB.".into());
    }
    let existing = git::text(git::run(
        git,
        root,
        &["config", "--local", "--null", "--list"],
    )?)?;
    for (key, value) in [("user.name", &values.name), ("user.email", &values.email)] {
        if value.is_empty() {
            if existing
                .split('\0')
                .any(|item| item.split_once('\n').is_some_and(|(name, _)| name == key))
            {
                git::run(git, root, &["config", "--local", "--unset-all", key])?;
            }
        } else {
            git::run(
                git,
                root,
                &["config", "--local", "--replace-all", key, value],
            )?;
        }
    }
    settings(git, root)
}

pub fn config_path(git: &GitContext, root: &Path) -> Result<PathBuf, String> {
    let common = git::text(git::run(git, root, &["rev-parse", "--git-common-dir"])?)?;
    let common = PathBuf::from(common.trim_end_matches('\n'));
    Ok(if common.is_absolute() {
        common
    } else {
        root.join(common)
    }
    .join("config"))
}
pub fn user_config_path() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("GIT_CONFIG_GLOBAL") {
        return Ok(path.into());
    }
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .ok_or("Cannot find the home directory")?;
    let main = PathBuf::from(home).join(".gitconfig");
    let xdg = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| main.parent().unwrap_or(Path::new(".")).join(".config"))
        .join("git/config");
    Ok(if main.exists() || !xdg.exists() {
        main
    } else {
        xdg
    })
}
pub fn edit_config(path: &Path) -> Result<(), String> {
    let absolute;
    let path = if path.is_absolute() {
        path
    } else {
        absolute = std::env::current_dir()
            .map_err(|e| e.to_string())?
            .join(path);
        &absolute
    };
    if !path.exists() {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| e.to_string())?;
    }
    let path = path.canonicalize().map_err(|e| e.to_string())?;
    #[cfg(target_os = "macos")]
    let command = {
        let mut cmd = Command::new("open");
        cmd.arg("-t");
        cmd
    };
    #[cfg(target_os = "windows")]
    let command = Command::new("notepad.exe");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let command = Command::new("xdg-open");
    run_desktop_command(command, &path, "open the config file in a text editor")
}
pub fn open_file(path: &Path) -> Result<(), String> {
    let path = path
        .canonicalize()
        .map_err(|error| format!("Cannot open file: {error}"))?;
    if !path.is_file() {
        return Err("The working-tree path is not a file".into());
    }
    #[cfg(target_os = "macos")]
    let command = Command::new("open");
    #[cfg(target_os = "windows")]
    let command = Command::new("explorer.exe");
    #[cfg(target_os = "linux")]
    let command = Command::new("xdg-open");
    run_desktop_command(command, &path, "open the file")
}

pub fn reveal_file(path: &Path) -> Result<(), String> {
    let folder = path.parent().ok_or("The file has no containing folder")?;
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    if path.symlink_metadata().is_ok() {
        // Keep the final path component so that revealing a symlink selects the link.
        let folder = folder
            .canonicalize()
            .map_err(|error| format!("Cannot open containing folder: {error}"))?;
        let name = path.file_name().ok_or("The file has no name")?;
        let path = folder.join(name);
        #[cfg(target_os = "macos")]
        let mut command = Command::new("open");
        #[cfg(target_os = "macos")]
        command.arg("-R");
        #[cfg(target_os = "windows")]
        let mut command = Command::new("explorer.exe");
        #[cfg(target_os = "windows")]
        command.arg("/select,");
        return run_desktop_command(command, &path, "reveal the file");
    }
    reveal(folder)
}

pub fn reveal(path: &Path) -> Result<(), String> {
    let path = path
        .canonicalize()
        .map_err(|error| format!("Cannot open repository folder: {error}"))?;
    if !path.is_dir() {
        return Err("Repository folder does not exist".into());
    }
    #[cfg(target_os = "macos")]
    let command = Command::new("open");
    #[cfg(target_os = "windows")]
    let command = Command::new("explorer.exe");
    #[cfg(target_os = "linux")]
    let command = Command::new("xdg-open");
    run_desktop_command(command, &path, "open the repository folder")
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TerminalCommand {
    program: std::ffi::OsString,
    args: Vec<std::ffi::OsString>,
    current_dir: Option<PathBuf>,
    #[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
    new_console: bool,
}

impl TerminalCommand {
    fn new(program: impl Into<std::ffi::OsString>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            current_dir: None,
            new_console: false,
        }
    }

    fn arg(mut self, value: impl Into<std::ffi::OsString>) -> Self {
        self.args.push(value.into());
        self
    }

    #[cfg(any(not(target_os = "macos"), test))]
    fn current_dir(mut self, dir: &Path) -> Self {
        self.current_dir = Some(dir.to_path_buf());
        self
    }

    #[cfg(any(target_os = "windows", test))]
    fn new_console(mut self) -> Self {
        self.new_console = true;
        self
    }
}

pub fn open_in_terminal(path: &Path) -> Result<(), String> {
    let path = path
        .canonicalize()
        .map_err(|error| format!("Cannot open terminal: {error}"))?;
    if !path.is_dir() {
        return Err("Repository folder does not exist".into());
    }
    let candidates = terminal_commands(&path);
    try_spawn_terminal_candidates(&candidates, spawn_terminal_command)
}

fn terminal_commands(path: &Path) -> Vec<TerminalCommand> {
    #[cfg(target_os = "macos")]
    {
        macos_terminal_commands(path)
    }
    #[cfg(target_os = "windows")]
    {
        windows_terminal_commands(path)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let env_terminal = std::env::var_os("TERMINAL");
        linux_terminal_commands(path, env_terminal.as_deref())
    }
}

#[cfg(any(target_os = "macos", test))]
fn macos_terminal_commands(path: &Path) -> Vec<TerminalCommand> {
    vec![TerminalCommand::new("open")
        .arg("-a")
        .arg("Terminal")
        .arg(path.as_os_str())]
}

#[cfg(any(target_os = "windows", test))]
fn strip_windows_verbatim(path: &Path) -> PathBuf {
    let Some(text) = path.to_str() else {
        return path.to_path_buf();
    };
    if let Some(unc) = text.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{unc}"))
    } else if let Some(stripped) = text.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        path.to_path_buf()
    }
}

#[cfg(any(target_os = "windows", test))]
fn windows_terminal_commands(path: &Path) -> Vec<TerminalCommand> {
    let dir = strip_windows_verbatim(path);
    vec![
        TerminalCommand::new("wt.exe")
            .arg("-d")
            .arg(dir.as_os_str())
            .current_dir(&dir),
        TerminalCommand::new("pwsh.exe")
            .current_dir(&dir)
            .new_console(),
        TerminalCommand::new("powershell.exe")
            .current_dir(&dir)
            .new_console(),
        TerminalCommand::new("cmd.exe")
            .current_dir(&dir)
            .new_console(),
    ]
}

#[cfg(any(all(unix, not(target_os = "macos")), test))]
fn flag_with_path(prefix: &str, path: &Path) -> std::ffi::OsString {
    let mut value = std::ffi::OsString::from(prefix);
    value.push(path.as_os_str());
    value
}

#[cfg(any(all(unix, not(target_os = "macos")), test))]
fn linux_terminal_commands(
    path: &Path,
    env_terminal: Option<&std::ffi::OsStr>,
) -> Vec<TerminalCommand> {
    let mut commands = Vec::new();
    if let Some(program) = env_terminal.filter(|value| {
        !value.is_empty() && value.to_str().is_none_or(|text| !text.trim().is_empty())
    }) {
        commands.push(TerminalCommand::new(program).current_dir(path));
    }
    commands.extend([
        TerminalCommand::new("xdg-terminal-exec").current_dir(path),
        TerminalCommand::new("x-terminal-emulator").current_dir(path),
        TerminalCommand::new("gnome-terminal")
            .arg(flag_with_path("--working-directory=", path))
            .current_dir(path),
        TerminalCommand::new("konsole")
            .arg("--workdir")
            .arg(path.as_os_str())
            .current_dir(path),
        TerminalCommand::new("xfce4-terminal")
            .arg(flag_with_path("--working-directory=", path))
            .current_dir(path),
        TerminalCommand::new("alacritty")
            .arg("--working-directory")
            .arg(path.as_os_str())
            .current_dir(path),
        TerminalCommand::new("kitty")
            .arg("--directory")
            .arg(path.as_os_str())
            .current_dir(path),
        TerminalCommand::new("wezterm")
            .arg("start")
            .arg("--cwd")
            .arg(path.as_os_str())
            .current_dir(path),
        TerminalCommand::new("ghostty")
            .arg(flag_with_path("--working-directory=", path))
            .current_dir(path),
        TerminalCommand::new("tilix")
            .arg(flag_with_path("--working-directory=", path))
            .current_dir(path),
        TerminalCommand::new("mate-terminal")
            .arg(flag_with_path("--working-directory=", path))
            .current_dir(path),
        TerminalCommand::new("foot")
            .arg("--working-directory")
            .arg(path.as_os_str())
            .current_dir(path),
        TerminalCommand::new("xterm").current_dir(path),
    ]);
    commands
}

fn spawn_terminal_command(candidate: &TerminalCommand) -> std::io::Result<()> {
    let mut command = Command::new(&candidate.program);
    command.args(&candidate.args);
    if let Some(dir) = &candidate.current_dir {
        command.current_dir(dir);
    }
    #[cfg(target_os = "windows")]
    if candidate.new_console {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x00000010); // CREATE_NEW_CONSOLE
    } else {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
    }
    #[cfg(not(target_os = "windows"))]
    {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
    }
    let mut child = command.spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

fn try_spawn_terminal_candidates(
    candidates: &[TerminalCommand],
    mut spawn: impl FnMut(&TerminalCommand) -> std::io::Result<()>,
) -> Result<(), String> {
    for candidate in candidates {
        match spawn(candidate) {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(format!("Cannot open terminal: {error}")),
        }
    }
    Err("Cannot open terminal: no supported terminal emulator was found".into())
}

fn run_desktop_command(mut command: Command, path: &Path, action: &str) -> Result<(), String> {
    let mut child = command
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("Cannot {action}: {error}"))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub fn new_repository_window(path: &Path) -> Result<(), String> {
    let path = path
        .canonicalize()
        .map_err(|error| format!("Cannot open repository: {error}"))?;
    if !path.is_dir() {
        return Err("Repository folder does not exist".into());
    }
    spawn_window(Some(&path))
}

pub fn new_window() -> Result<(), String> {
    spawn_window(None)
}

fn spawn_window(path: Option<&Path>) -> Result<(), String> {
    let mut command = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    command.env_remove("SANNYGIT_OPEN_REPOSITORY");
    if let Some(path) = path {
        command.env("SANNYGIT_OPEN_REPOSITORY", path);
    }
    let mut child = command
        .env("SANNYGIT_SECONDARY_WINDOW", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Cannot open new window: {e}"))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::test_support::SYSTEM_GIT;
    #[test]
    fn hosting_uses_origin_resolves_aliases_and_handles_removed_remotes() {
        use crate::{clone_source::Provider, test_support::TempRepo};
        let repo = TempRepo::new();
        assert_eq!(super::hosting_provider(&SYSTEM_GIT, &repo.0).unwrap(), None);
        repo.git(&["remote", "add", "upstream", "git@gitlab.com:group/repo.git"]);
        assert_eq!(
            super::hosting_provider(&SYSTEM_GIT, &repo.0).unwrap(),
            Some(Provider::GitLab)
        );
        repo.git(&[
            "remote",
            "add",
            "origin",
            "https://github.com/owner/repo.git",
        ]);
        assert_eq!(
            super::hosting_provider(&SYSTEM_GIT, &repo.0).unwrap(),
            Some(Provider::GitHub)
        );
        repo.git(&["config", "url.https://bitbucket.org/.insteadOf", "work:"]);
        repo.git(&["remote", "set-url", "origin", "work:team/repo.git"]);
        assert_eq!(
            super::hosting_provider(&SYSTEM_GIT, &repo.0).unwrap(),
            Some(Provider::Bitbucket)
        );
        repo.git(&["remote", "set-url", "origin", "/local/repository"]);
        assert_eq!(super::hosting_provider(&SYSTEM_GIT, &repo.0).unwrap(), None);
        repo.git(&["remote", "remove", "origin"]);
        repo.git(&["remote", "remove", "upstream"]);
        assert_eq!(super::hosting_provider(&SYSTEM_GIT, &repo.0).unwrap(), None);
        assert!(super::hosting_provider(&SYSTEM_GIT, &repo.0.join("missing")).is_err());
    }

    use super::*;
    use crate::test_support::TempRepo;

    #[cfg(target_os = "windows")]
    #[test]
    fn stored_windows_paths_match_git_paths_without_merging_distinct_repositories() {
        assert!(same_path(r"\\?\C:\Work\repo", "C:/Work/repo"));
        assert!(same_path(
            r"\\?\UNC\server\share\repo",
            "//server/share/repo"
        ));
        assert!(!same_path(r"\\?\C:\Work\repo", "D:/Work/repo"));
        assert!(!same_path(r"\\?\C:\Work\repo", "C:/Work/other"));
    }

    #[test]
    fn local_clone_source_is_an_encoded_file_url() {
        let repo = TempRepo::new();
        let path = repo.0.join("source é with spaces");
        fs::create_dir(&path).unwrap();
        let source = clone_source(path.to_str().unwrap()).unwrap();
        assert!(source.starts_with("file://"));
        assert!(!source.contains(' '));
        assert_eq!(
            reqwest::Url::parse(&source)
                .unwrap()
                .to_file_path()
                .unwrap()
                .canonicalize()
                .unwrap(),
            path.canonicalize().unwrap()
        );
    }

    #[test]
    fn folder_launchers_report_missing_paths_without_launching() {
        let repo = TempRepo::new();
        let missing = repo.0.join("missing folder");
        assert!(reveal(&missing)
            .unwrap_err()
            .contains("Cannot open repository folder"));
        assert!(new_repository_window(&missing)
            .unwrap_err()
            .contains("Cannot open repository"));
        let file = repo.0.join("regular-file");
        fs::write(&file, "text").unwrap();
        assert!(reveal(&file).is_err());
        assert!(new_repository_window(&file).is_err());
    }

    #[test]
    fn init_creates_new_or_existing_directory_without_reinitializing_repositories() {
        let container = TempRepo::new();
        let base = container.0.join("outside");
        fs::create_dir(&base).unwrap();
        // Use a separate parent outside the fixture working tree.
        let outside = std::env::temp_dir().join(format!(
            "sannygit-init-{}",
            container.0.file_name().unwrap().to_string_lossy()
        ));
        fs::create_dir(&outside).unwrap();
        let snapshot = init(&SYSTEM_GIT, &outside.join("new é")).unwrap();
        assert_eq!(snapshot.branch, "main");
        assert!(snapshot.changes.is_empty());
        assert!(init(&SYSTEM_GIT, Path::new(&snapshot.repository.path)).is_err());
        let existing = outside.join("existing");
        fs::create_dir(&existing).unwrap();
        fs::write(existing.join("keep"), "user bytes").unwrap();
        assert_eq!(init(&SYSTEM_GIT, &existing).unwrap().changes.len(), 1);
        assert_eq!(
            fs::read_to_string(existing.join("keep")).unwrap(),
            "user bytes"
        );
        assert!(init(&SYSTEM_GIT, &base).is_err());
        fs::remove_dir_all(outside).unwrap();
    }

    #[test]
    fn clone_uses_local_source_preserves_existing_destinations_and_supports_cancel() {
        let repo = TempRepo::new();
        repo.write("file", "fixture\n");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-m", "fixture"]);
        let destination = repo.0.join("clone é");
        // Git for Windows rejects local clone sources with core.hooksPath set.
        // Fixture writes still disable hooks through command-scoped settings.
        repo.git(&["config", "--local", "--unset", "core.hooksPath"]);
        let cancel = AtomicBool::new(false);
        let snapshot =
            clone_repository(&SYSTEM_GIT, repo.0.to_str().unwrap(), &destination, &cancel).unwrap();
        assert!(snapshot.changes.is_empty());
        assert_eq!(
            fs::read_to_string(destination.join("file"))
                .unwrap()
                .replace("\r\n", "\n"),
            "fixture\n"
        );
        assert!(
            clone_repository(&SYSTEM_GIT, repo.0.to_str().unwrap(), &destination, &cancel).is_err()
        );
        crate::git::signal_cancel(&cancel);
        assert!(clone_repository(
            &SYSTEM_GIT,
            repo.0.to_str().unwrap(),
            &repo.0.join("cancelled"),
            &cancel
        )
        .is_err());
        assert!(!repo.0.join("cancelled").exists());
        for source in [
            "--help",
            "https://token@example.invalid/repo",
            "ssh://git:password@example.invalid/repo",
            "ext::not-supported",
        ] {
            assert!(clone_repository(
                &SYSTEM_GIT,
                source,
                &repo.0.join("invalid"),
                &AtomicBool::new(false)
            )
            .is_err());
            assert!(!repo.0.join("invalid").exists());
        }
    }

    #[test]
    fn add_or_create_preserves_nonempty_directories() {
        let repo = TempRepo::new();
        let empty = repo.0.join("empty");
        fs::create_dir(&empty).unwrap();
        // An empty child of an existing repository opens that repository.
        assert!(add_or_create(&SYSTEM_GIT, empty.to_str().unwrap()).is_ok());
        let outside = std::env::temp_dir().join(format!("sannygit-empty-{}", std::process::id()));
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("keep"), "contents").unwrap();
        assert!(add_or_create(&SYSTEM_GIT, outside.to_str().unwrap()).is_err());
        assert!(!outside.join(".git").exists());
        assert_eq!(
            fs::read_to_string(outside.join("keep")).unwrap(),
            "contents"
        );
        fs::remove_file(outside.join("keep")).unwrap();
        assert!(add_or_create(&SYSTEM_GIT, outside.to_str().unwrap()).is_ok());
        fs::remove_dir_all(outside).unwrap();
    }

    #[test]
    fn clone_selects_branch_and_limits_fetch() {
        let repo = TempRepo::new();
        repo.write("file", "main");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-m", "main"]);
        repo.git(&["branch", "feature"]);
        repo.git(&["tag", "v1"]);
        // Keep the source compatible with Git for Windows clone protection.
        repo.git(&["config", "--local", "--unset", "core.hooksPath"]);
        let cancel = AtomicBool::new(false);
        let branches = clone_branches(&SYSTEM_GIT, repo.0.to_str().unwrap(), &cancel).unwrap();
        assert_eq!(branches.first().map(String::as_str), Some("main"));
        assert!(branches.contains(&"feature".into()));
        let destination = repo.0.join("limited");
        clone_with_options(
            &SYSTEM_GIT,
            repo.0.to_str().unwrap(),
            &destination,
            &CloneOptions {
                branch: "feature".into(),
                include_submodules: false,
                fetch_all: false,
            },
            &cancel,
        )
        .unwrap();
        assert_eq!(
            git::run(&SYSTEM_GIT, &destination, &["branch", "--show-current"]).unwrap(),
            b"feature\n"
        );
        assert!(git::run(&SYSTEM_GIT, &destination, &["tag", "--list"])
            .unwrap()
            .is_empty());
        let refs = git::run(
            &SYSTEM_GIT,
            &destination,
            &["for-each-ref", "--format=%(refname)", "refs/remotes/origin"],
        )
        .unwrap();
        assert!(!String::from_utf8(refs).unwrap().contains("origin/main"));
        assert!(parse_clone_branches("bad\trefs/heads/main").is_err());
    }

    #[test]
    fn search_discovers_worktrees_respects_depth_and_skips_symlinks() {
        let repo = TempRepo::new();
        repo.write("file", "fixture");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-m", "fixture"]);
        let linked = repo.0.join("nested");
        add_worktree(
            &SYSTEM_GIT,
            &repo.0,
            &linked,
            "linked",
            true,
            &AtomicBool::new(false),
        )
        .unwrap();
        let shallow = search(&SYSTEM_GIT, &repo.0, 0, &AtomicBool::new(false)).unwrap();
        assert_eq!(shallow.repositories.len(), 1);
        assert!(shallow.limited);
        let deep = search(&SYSTEM_GIT, &repo.0, 4, &AtomicBool::new(false)).unwrap();
        assert_eq!(deep.repositories.len(), 2);
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&repo.0, repo.0.join("loop")).unwrap();
            assert_eq!(
                search(&SYSTEM_GIT, &repo.0, 4, &AtomicBool::new(false))
                    .unwrap()
                    .repositories
                    .len(),
                2
            );
        }
        assert!(search(&SYSTEM_GIT, &repo.0, 4, &AtomicBool::new(true)).is_err());
    }

    #[test]
    fn worktree_lifecycle_preserves_ignored_dirty_active_and_locked_directories() {
        let repo = TempRepo::new();
        assert_eq!(
            worktree_availability(&SYSTEM_GIT, &repo.0).unwrap(),
            (false, false)
        );
        assert!(available_worktree_branches(&SYSTEM_GIT, &repo.0)
            .unwrap()
            .is_empty());
        repo.write("file", "fixture\n");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-m", "fixture"]);
        let linked = repo.0.join("linked");
        let trees = add_worktree(
            &SYSTEM_GIT,
            &repo.0,
            &linked,
            "feature",
            true,
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(trees.len(), 2);
        assert!(available_worktree_branches(&SYSTEM_GIT, &repo.0)
            .unwrap()
            .is_empty());
        repo.git(&["branch", "available"]);
        repo.git(&["tag", "not-a-branch"]);
        assert_eq!(
            available_worktree_branches(&SYSTEM_GIT, &linked).unwrap(),
            vec!["available"]
        );
        assert!(trees[0].main);
        assert_eq!(
            worktree_availability(&SYSTEM_GIT, &repo.0).unwrap(),
            (true, false)
        );
        assert_eq!(
            worktree_availability(&SYSTEM_GIT, &linked).unwrap(),
            (false, false)
        );
        // Git resolves aliases such as macOS /var -> /private/var and Windows
        // path casing. Availability must still exclude the active worktree.
        let alias = linked.join("..").join("linked");
        assert_eq!(
            worktree_availability(&SYSTEM_GIT, &alias).unwrap(),
            (false, false)
        );
        assert_eq!(
            worktree_availability(&SYSTEM_GIT, &linked.canonicalize().unwrap()).unwrap(),
            (false, false)
        );
        assert!(remove_worktree(&SYSTEM_GIT, &repo.0, &repo.0).is_err());
        assert!(remove_worktree(&SYSTEM_GIT, &linked, &linked).is_err());
        repo.git(&["worktree", "lock", linked.to_str().unwrap()]);
        assert_eq!(
            worktree_availability(&SYSTEM_GIT, &repo.0).unwrap(),
            (false, false)
        );
        assert!(remove_worktree(&SYSTEM_GIT, &repo.0, &linked).is_err());
        repo.git(&["worktree", "unlock", linked.to_str().unwrap()]);
        fs::write(linked.join("file"), "dirty").unwrap();
        assert!(remove_worktree(&SYSTEM_GIT, &repo.0, &linked).is_err());
        repo.git(&["-C", linked.to_str().unwrap(), "restore", "file"]);
        fs::write(repo.0.join(".git/info/exclude"), "ignored\nlinked/\n").unwrap();
        fs::write(linked.join("ignored"), "valuable bytes").unwrap();
        assert!(remove_worktree(&SYSTEM_GIT, &repo.0, &linked).is_err());
        assert_eq!(
            fs::read_to_string(linked.join("ignored")).unwrap(),
            "valuable bytes"
        );
        fs::remove_file(linked.join("ignored")).unwrap();
        assert_eq!(
            remove_worktree(&SYSTEM_GIT, &repo.0, &linked)
                .unwrap()
                .len(),
            1
        );
        assert!(!linked.exists());
        assert_eq!(
            worktree_availability(&SYSTEM_GIT, &repo.0).unwrap(),
            (false, false)
        );
        assert_eq!(
            available_worktree_branches(&SYSTEM_GIT, &repo.0).unwrap(),
            vec!["available", "feature"]
        );
        assert!(crate::branches::load(&SYSTEM_GIT, &repo.0)
            .unwrap()
            .refs
            .iter()
            .any(|r| r.name == "feature"));
    }

    #[test]
    fn prune_previews_metadata_and_preserves_locked_records() {
        let repo = TempRepo::new();
        repo.write("file", "fixture");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-m", "fixture"]);
        let linked = repo.0.join("gone");
        add_worktree(
            &SYSTEM_GIT,
            &repo.0,
            &linked,
            "gone",
            true,
            &AtomicBool::new(false),
        )
        .unwrap();
        repo.git(&["worktree", "lock", linked.to_str().unwrap()]);
        fs::remove_dir_all(&linked).unwrap();
        assert!(prune_preview(&SYSTEM_GIT, &repo.0).unwrap().is_empty());
        assert_eq!(
            worktree_availability(&SYSTEM_GIT, &repo.0).unwrap(),
            (false, false)
        );
        assert_eq!(prune(&SYSTEM_GIT, &repo.0).unwrap().len(), 2);
        repo.git(&["worktree", "unlock", linked.to_str().unwrap()]);
        fs::File::options()
            .write(true)
            .open(repo.0.join(".git/worktrees/gone/gitdir"))
            .unwrap()
            .set_modified(std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1000))
            .unwrap();
        assert!(!prune_preview(&SYSTEM_GIT, &repo.0).unwrap().is_empty());
        assert_eq!(
            worktree_availability(&SYSTEM_GIT, &repo.0).unwrap(),
            (false, true)
        );
        assert_eq!(worktrees(&SYSTEM_GIT, &repo.0).unwrap().len(), 2);
        assert_eq!(prune(&SYSTEM_GIT, &repo.0).unwrap().len(), 1);
        assert_eq!(
            worktree_availability(&SYSTEM_GIT, &repo.0).unwrap(),
            (false, false)
        );
        assert!(repo.0.join("file").exists());
    }

    #[test]
    fn settings_are_local_and_config_path_resolves_common_git_directory() {
        let repo = TempRepo::new();
        let values = Settings {
            name: "Name é".into(),
            email: "person@example.invalid".into(),
        };
        assert_eq!(
            save_settings(&SYSTEM_GIT, &repo.0, &values).unwrap(),
            values
        );
        assert_eq!(settings(&SYSTEM_GIT, &repo.0).unwrap(), values);
        assert!(save_settings(
            &SYSTEM_GIT,
            &repo.0,
            &Settings {
                name: "bad\nname".into(),
                email: String::new()
            }
        )
        .is_err());
        assert_eq!(
            save_settings(&SYSTEM_GIT, &repo.0, &Settings::default()).unwrap(),
            Settings::default()
        );
        repo.git(&["config", "--local", "user.name", ""]);
        save_settings(&SYSTEM_GIT, &repo.0, &Settings::default()).unwrap();
        assert!(!repo
            .git(&["config", "--local", "--name-only", "--list"])
            .lines()
            .any(|key| key == "user.name"));
        assert_eq!(
            config_path(&SYSTEM_GIT, &repo.0)
                .unwrap()
                .canonicalize()
                .unwrap(),
            repo.0.join(".git/config").canonicalize().unwrap()
        );
        repo.write("file", "fixture");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-m", "fixture"]);
        let linked = repo.0.join("linked");
        add_worktree(
            &SYSTEM_GIT,
            &repo.0,
            &linked,
            "linked",
            true,
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(
            config_path(&SYSTEM_GIT, &linked)
                .unwrap()
                .canonicalize()
                .unwrap(),
            repo.0.join(".git/config").canonicalize().unwrap()
        );
    }

    #[test]
    fn parses_worktree_paths_with_newlines_and_rejects_truncation() {
        let trees = parse_worktrees(b"worktree /root\0HEAD abc\0branch refs/heads/main\0\0worktree /with\nnewline\0HEAD def\0detached\0locked reason\0prunable missing\0\0").unwrap();
        assert_eq!(trees[1].path, "/with\nnewline");
        assert!(trees[1].locked && trees[1].prunable);
        assert!(parse_worktrees(b"worktree /truncated\0HEAD abc\0").is_err());
        assert!(parse_worktrees(b"HEAD abc\0\0").is_err());
        assert!(parse_worktrees(b"worktree /bad\xff\0\0").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn timeout_kills_descendants_so_pipe_readers_cannot_hang() {
        let repo = TempRepo::new();
        let start = Instant::now();
        assert!(git::run_controlled(
            &SYSTEM_GIT,
            &repo.0,
            &["-c", "alias.wait=!sleep 30", "wait"],
            Duration::from_millis(100),
            None
        )
        .is_err());
        assert!(start.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn open_in_terminal_rejects_missing_paths_and_files() {
        let repo = TempRepo::new();
        let missing = repo.0.join("does-not-exist");
        let missing_err = open_in_terminal(&missing).unwrap_err();
        assert!(
            missing_err.contains("Cannot open terminal"),
            "{missing_err}"
        );

        let file = repo.0.join("plain.txt");
        std::fs::write(&file, "fixture").unwrap();
        assert_eq!(
            open_in_terminal(&file).unwrap_err(),
            "Repository folder does not exist"
        );
    }

    #[test]
    fn terminal_command_builders_pass_paths_without_shell_interpolation() {
        let tricky = Path::new("/work/my repo's \"$dir\"; echo hi");

        let mac = macos_terminal_commands(tricky);
        assert_eq!(mac.len(), 1);
        assert_eq!(mac[0].program, std::ffi::OsStr::new("open"));
        assert_eq!(
            mac[0].args,
            vec![
                std::ffi::OsString::from("-a"),
                std::ffi::OsString::from("Terminal"),
                tricky.as_os_str().to_os_string(),
            ]
        );
        assert!(!mac[0].new_console);

        let win_drive = windows_terminal_commands(Path::new(r"\\?\C:\Users\Dev\my repo"));
        assert_eq!(win_drive[0].program, std::ffi::OsStr::new("wt.exe"));
        assert_eq!(
            win_drive[0].args,
            vec![
                std::ffi::OsString::from("-d"),
                std::ffi::OsString::from(r"C:\Users\Dev\my repo"),
            ]
        );
        assert_eq!(
            win_drive[0].current_dir.as_deref(),
            Some(Path::new(r"C:\Users\Dev\my repo"))
        );
        assert!(!win_drive[0].new_console);
        assert_eq!(
            win_drive[1..]
                .iter()
                .map(|c| c.program.to_string_lossy().into_owned())
                .collect::<Vec<_>>(),
            vec!["pwsh.exe", "powershell.exe", "cmd.exe"]
        );
        assert!(win_drive[1..].iter().all(|c| c.new_console
            && c.args.is_empty()
            && c.current_dir.as_deref() == Some(Path::new(r"C:\Users\Dev\my repo"))));

        assert_eq!(
            strip_windows_verbatim(Path::new(r"\\?\UNC\server\share\repo")),
            PathBuf::from(r"\\server\share\repo")
        );

        let linux_with_env = linux_terminal_commands(tricky, Some(std::ffi::OsStr::new("kitty")));
        assert_eq!(linux_with_env[0].program, std::ffi::OsStr::new("kitty"));
        assert_eq!(linux_with_env[0].current_dir.as_deref(), Some(tricky));
        assert!(linux_with_env[0].args.is_empty());

        let linux_blank_env = linux_terminal_commands(tricky, Some(std::ffi::OsStr::new("   ")));
        assert_eq!(
            linux_blank_env[0].program,
            std::ffi::OsStr::new("xdg-terminal-exec")
        );
        let gnome = linux_blank_env
            .iter()
            .find(|c| c.program == std::ffi::OsStr::new("gnome-terminal"))
            .unwrap();
        assert_eq!(
            gnome.args,
            vec![flag_with_path("--working-directory=", tricky)]
        );
        let konsole = linux_blank_env
            .iter()
            .find(|c| c.program == std::ffi::OsStr::new("konsole"))
            .unwrap();
        assert_eq!(
            konsole.args,
            vec![
                std::ffi::OsString::from("--workdir"),
                tricky.as_os_str().to_os_string(),
            ]
        );
    }

    #[test]
    fn terminal_candidate_launcher_falls_back_on_not_found_and_stops_on_other_errors() {
        let candidates = vec![
            TerminalCommand::new("first"),
            TerminalCommand::new("second"),
            TerminalCommand::new("third"),
        ];

        let mut tried = Vec::new();
        try_spawn_terminal_candidates(&candidates, |candidate| {
            tried.push(candidate.program.to_string_lossy().into_owned());
            if candidate.program == std::ffi::OsStr::new("second") {
                Ok(())
            } else {
                Err(std::io::Error::new(std::io::ErrorKind::NotFound, "missing"))
            }
        })
        .unwrap();
        assert_eq!(tried, vec!["first", "second"]);

        let mut stopped = Vec::new();
        let perm_err = try_spawn_terminal_candidates(&candidates, |candidate| {
            stopped.push(candidate.program.to_string_lossy().into_owned());
            if candidate.program == std::ffi::OsStr::new("first") {
                Err(std::io::Error::new(std::io::ErrorKind::NotFound, "missing"))
            } else {
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "denied",
                ))
            }
        })
        .unwrap_err();
        assert_eq!(stopped, vec!["first", "second"]);
        assert!(perm_err.contains("Cannot open terminal"), "{perm_err}");
        assert!(perm_err.contains("denied"), "{perm_err}");

        let all_missing = try_spawn_terminal_candidates(&candidates, |_| {
            Err(std::io::Error::new(std::io::ErrorKind::NotFound, "missing"))
        })
        .unwrap_err();
        assert_eq!(
            all_missing,
            "Cannot open terminal: no supported terminal emulator was found"
        );
    }
}
