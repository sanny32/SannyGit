//! Git LFS inspection, availability, pattern tracking, locking, and pruning backend. No UI rendering.
use std::{collections::HashSet, path::Path, sync::atomic::AtomicBool, time::Duration};

use crate::git::{self, GitContext};

mod parse;

use self::parse::{
    has_lfs_filter_config, is_repo_lfs_configured, list_local_locks, list_tracked_patterns,
    normalize_repo_path, parse_ls_files, parse_status_porcelain, probe_version,
    read_root_gitattributes, validate_paths, validate_pattern,
};
#[cfg(test)]
use self::parse::{parse_gitattributes, parse_locks_json, parse_track_json, parse_track_output};
const GITATTRIBUTES_LIMIT: u64 = 256 * 1024;
const HOOK_SCAN_LIMIT: u64 = 64 * 1024;
const LFS_NETWORK_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LfsTrackRule {
    pub pattern: String,
    pub source: String,
    pub lockable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfsObjectState {
    Present,
    Pointer,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LfsTrackedFile {
    pub oid: String,
    pub path: String,
    pub state: LfsObjectState,
    pub size: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LfsStatusEntry {
    pub index_status: char,
    pub worktree_status: char,
    pub path: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LfsLockEntry {
    pub id: String,
    pub path: String,
    pub owner: String,
    pub locked_at: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LfsAvailability {
    /// Whether the `git-lfs` CLI is available in PATH.
    pub cli_installed: bool,
    /// Whether this repository is configured to use Git LFS locally.
    pub repo_configured: bool,
    /// Paths currently known to be locked locally (`git lfs locks --local`).
    pub locked_paths: HashSet<String>,
    /// Patterns tracked by Git LFS in root `.gitattributes` (e.g. `*.psd`).
    pub tracked_patterns: Vec<String>,
}

impl LfsAvailability {
    pub fn is_tracked(&self, path: &str) -> bool {
        if self.locked_paths.contains(path) {
            return true;
        }
        let file_name = path.rsplit('/').next().unwrap_or(path);
        self.tracked_patterns.iter().any(|pattern| {
            let pat = pattern.trim();
            if pat.is_empty() {
                false
            } else if pat.contains('/') {
                glob_match(pat, path)
            } else {
                glob_match(pat, file_name) || glob_match(pat, path)
            }
        })
    }
}

fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0, 0);
    let (mut star_p, mut star_t) = (None, 0);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_p = Some(pi);
            star_t = ti;
            pi += 1;
        } else if let Some(sp) = star_p {
            pi = sp + 1;
            star_t += 1;
            ti = star_t;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InstallOptions {
    pub force: bool,
    pub skip_smudge: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrackOptions {
    pub lockable: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PruneOptions {
    pub recent: bool,
    pub verify_remote: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LfsOverview {
    pub installed: bool,
    pub version: Option<String>,
    pub filter_configured: bool,
    pub repo_configured: bool,
    pub tracked_patterns: Vec<LfsTrackRule>,
    pub status_entries: Vec<LfsStatusEntry>,
    pub tracked_files: Vec<LfsTrackedFile>,
    pub locks: Vec<LfsLockEntry>,
}

/// Fast, purely local probe used to enable or disable `Local → LFS` actions.
pub fn availability(git: &GitContext, root: &Path) -> Result<LfsAvailability, String> {
    let repo_configured = is_repo_lfs_configured(git, root)?;
    let cli_installed = probe_version(git, root).is_some();
    let locked_paths = if cli_installed && repo_configured {
        list_local_locks(git, root)
            .into_iter()
            .map(|entry| entry.path)
            .collect()
    } else {
        HashSet::new()
    };
    let tracked_patterns = read_root_gitattributes(root)
        .into_iter()
        .map(|rule| rule.pattern)
        .collect();
    Ok(LfsAvailability {
        cli_installed,
        repo_configured,
        locked_paths,
        tracked_patterns,
    })
}

pub fn inspect(git: &GitContext, root: &Path) -> Result<LfsOverview, String> {
    let config = git::run(git, root, &["config", "--null", "--list"])?;
    let filter_configured = has_lfs_filter_config(&config);
    let repo_configured = is_repo_lfs_configured(git, root)?;
    let root_rules = read_root_gitattributes(root);
    let version = probe_version(git, root);
    let Some(version) = version else {
        return Ok(LfsOverview {
            installed: false,
            version: None,
            filter_configured,
            repo_configured,
            tracked_patterns: root_rules,
            status_entries: Vec::new(),
            tracked_files: Vec::new(),
            locks: Vec::new(),
        });
    };

    let mut tracked_patterns = list_tracked_patterns(git, root)?;
    let lockable_root: HashSet<&str> = root_rules
        .iter()
        .filter(|rule| rule.lockable)
        .map(|rule| rule.pattern.as_str())
        .collect();
    for rule in &mut tracked_patterns {
        if rule.source == ".gitattributes" && lockable_root.contains(rule.pattern.as_str()) {
            rule.lockable = true;
        }
    }

    let head_exists = git::run(git, root, &["rev-parse", "--verify", "HEAD^{commit}"]).is_ok();
    let status_entries = match git::run(git, root, &["lfs", "status", "--porcelain"]) {
        Ok(bytes) => parse_status_porcelain(&git::text(bytes)?),
        Err(_) if !head_exists => Vec::new(),
        Err(error) => return Err(error),
    };
    let tracked_files = if head_exists {
        let ls_output = git::text(git::run(
            git,
            root,
            &["lfs", "ls-files", "--long", "--size"],
        )?)?;
        parse_ls_files(&ls_output)
    } else {
        Vec::new()
    };
    let locks = list_local_locks(git, root);

    Ok(LfsOverview {
        installed: true,
        version: Some(version),
        filter_configured,
        repo_configured,
        tracked_patterns,
        status_entries,
        tracked_files,
        locks,
    })
}

pub fn install_local_with_options(
    git: &GitContext,
    root: &Path,
    options: InstallOptions,
) -> Result<(), String> {
    let mut args = vec!["lfs", "install", "--local"];
    if options.force {
        args.push("--force");
    }
    if options.skip_smudge {
        args.push("--skip-smudge");
    }
    git::run(git, root, &args).map(|_| ())
}

pub fn track_patterns(
    git: &GitContext,
    root: &Path,
    patterns: &[String],
    options: TrackOptions,
) -> Result<(), String> {
    if patterns.is_empty() {
        return Err("Enter a file path or pattern to track with Git LFS.".into());
    }
    let validated: Vec<&str> = patterns
        .iter()
        .map(|pattern| validate_pattern(pattern))
        .collect::<Result<_, _>>()?;
    let mut args = vec!["lfs", "track"];
    if options.lockable {
        args.push("--lockable");
    }
    args.push("--");
    args.extend(validated);
    git::run(git, root, &args).map(|_| ())
}

pub fn untrack(git: &GitContext, root: &Path, pattern: &str) -> Result<(), String> {
    let pattern = validate_pattern(pattern)?;
    git::run(git, root, &["lfs", "untrack", "--", pattern]).map(|_| ())
}

pub fn lock_files(
    git: &GitContext,
    root: &Path,
    paths: &[String],
    cancel: &AtomicBool,
) -> Result<usize, String> {
    let validated = validate_paths(paths, "Select at least one file to lock with Git LFS.")?;
    for path in &validated {
        git::run_controlled(
            git,
            root,
            &["lfs", "lock", "--", path.as_str()],
            LFS_NETWORK_TIMEOUT,
            Some(cancel),
        )?;
    }
    Ok(validated.len())
}

pub fn unlock_files(
    git: &GitContext,
    root: &Path,
    paths: &[String],
    force: bool,
    cancel: &AtomicBool,
) -> Result<usize, String> {
    let validated = validate_paths(paths, "Select at least one file to unlock in Git LFS.")?;
    for path in &validated {
        let mut args = vec!["lfs", "unlock"];
        if force {
            args.push("--force");
        }
        args.push("--");
        args.push(path.as_str());
        git::run_controlled(git, root, &args, LFS_NETWORK_TIMEOUT, Some(cancel))?;
    }
    Ok(validated.len())
}

pub fn preview_prune(
    git: &GitContext,
    root: &Path,
    recent: bool,
    cancel: &AtomicBool,
) -> Result<String, String> {
    let mut args = vec!["lfs", "prune", "--dry-run"];
    if recent {
        args.push("--recent");
    }
    let output = git::text(git::run_controlled(
        git,
        root,
        &args,
        LFS_NETWORK_TIMEOUT,
        Some(cancel),
    )?)?;
    Ok(output.trim().to_owned())
}

pub fn prune(
    git: &GitContext,
    root: &Path,
    options: PruneOptions,
    cancel: &AtomicBool,
) -> Result<String, String> {
    let mut args = vec!["lfs", "prune"];
    if options.recent {
        args.push("--recent");
    }
    if options.verify_remote {
        args.push("--verify-remote");
    }
    let output = git::text(git::run_controlled(
        git,
        root,
        &args,
        LFS_NETWORK_TIMEOUT,
        Some(cancel),
    )?)?;
    Ok(output.trim().to_owned())
}

pub fn extension_pattern_for_path(path: &str) -> Option<String> {
    let normalized = normalize_repo_path(path);
    let file_name = Path::new(&normalized)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(normalized.as_str());
    let (stem, ext) = file_name.rsplit_once('.')?;
    if !stem.is_empty() && !ext.is_empty() && !ext.chars().any(char::is_whitespace) {
        Some(format!("*.{ext}"))
    } else {
        None
    }
}

pub fn shared_extension_pattern(paths: &[String]) -> Option<String> {
    let mut iter = paths.iter();
    let first = extension_pattern_for_path(iter.next()?)?;
    if iter.all(|path| extension_pattern_for_path(path).as_deref() == Some(first.as_str())) {
        Some(first)
    } else {
        None
    }
}

pub fn suggest_pattern_for_path(path: &str) -> String {
    extension_pattern_for_path(path).unwrap_or_else(|| normalize_repo_path(path))
}

#[cfg(test)]
mod tests;
