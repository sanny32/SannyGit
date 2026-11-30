//! Git LFS inspection, availability, pattern tracking, locking, and pruning backend. No UI rendering.
use serde::Deserialize;
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::Duration,
};

use crate::git::{self, GitContext};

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
    Ok(LfsAvailability {
        cli_installed,
        repo_configured,
        locked_paths,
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

fn normalize_repo_path(path: &str) -> String {
    path.trim().replace('\\', "/")
}

fn validate_paths(paths: &[String], empty_message: &str) -> Result<Vec<String>, String> {
    if paths.is_empty() {
        return Err(empty_message.into());
    }
    let mut result = Vec::with_capacity(paths.len());
    for raw in paths {
        let path = normalize_repo_path(raw);
        if path.is_empty() || path.chars().any(char::is_control) {
            return Err("Invalid file path for Git LFS operation.".into());
        }
        result.push(path);
    }
    Ok(result)
}

fn probe_version(git: &GitContext, root: &Path) -> Option<String> {
    let bytes = git::run(git, root, &["lfs", "version"]).ok()?;
    let text = git::text(bytes).ok()?;
    let line = text.lines().next()?.trim();
    if line.is_empty() {
        None
    } else {
        Some(line.to_owned())
    }
}

fn is_repo_lfs_configured(git: &GitContext, root: &Path) -> Result<bool, String> {
    if !read_root_gitattributes(root).is_empty() {
        return Ok(true);
    }
    if let Ok(local_config) = git::run(git, root, &["config", "--local", "--null", "--list"]) {
        if has_lfs_filter_config(&local_config) {
            return Ok(true);
        }
    }
    if let Some(common_dir) = resolve_git_dir(git, root, "--git-common-dir") {
        if common_dir.join("lfs").is_dir() {
            return Ok(true);
        }
        if hook_uses_lfs(&common_dir.join("hooks").join("pre-push")) {
            return Ok(true);
        }
    }
    if let Some(git_dir) = resolve_git_dir(git, root, "--git-dir") {
        if git_dir.join("lfs").is_dir() || hook_uses_lfs(&git_dir.join("hooks").join("pre-push")) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn resolve_git_dir(git: &GitContext, root: &Path, flag: &str) -> Option<PathBuf> {
    let bytes = git::run(git, root, &["rev-parse", flag]).ok()?;
    let text = git::text(bytes).ok()?;
    let raw = text.lines().next()?.trim();
    if raw.is_empty() {
        return None;
    }
    let path = PathBuf::from(raw);
    Some(if path.is_absolute() {
        path
    } else {
        root.join(path)
    })
}

fn hook_uses_lfs(path: &Path) -> bool {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return false;
    };
    if !metadata.is_file() || metadata.len() > HOOK_SCAN_LIMIT {
        return false;
    }
    let Ok(content) = fs::read_to_string(path) else {
        return false;
    };
    content.contains("git-lfs") || content.contains("git lfs")
}

fn list_local_locks(git: &GitContext, root: &Path) -> Vec<LfsLockEntry> {
    let Ok(bytes) = git::run(git, root, &["lfs", "locks", "--local", "--json"]) else {
        return Vec::new();
    };
    let Ok(text) = git::text(bytes) else {
        return Vec::new();
    };
    parse_locks_json(&text)
}

#[derive(Deserialize)]
struct RawLockOwner {
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
struct RawLockEntry {
    #[serde(default)]
    id: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    owner: Option<RawLockOwner>,
    #[serde(default)]
    locked_at: String,
}

fn parse_locks_json(output: &str) -> Vec<LfsLockEntry> {
    let trimmed = output.trim();
    if trimmed.is_empty() || trimmed == "null" {
        return Vec::new();
    }
    let Ok(raw) = serde_json::from_str::<Vec<RawLockEntry>>(trimmed) else {
        return Vec::new();
    };
    raw.into_iter()
        .filter_map(|entry| {
            let path = normalize_repo_path(&entry.path);
            if path.is_empty() {
                return None;
            }
            Some(LfsLockEntry {
                id: entry.id,
                path,
                owner: entry.owner.map(|owner| owner.name).unwrap_or_default(),
                locked_at: entry.locked_at,
            })
        })
        .collect()
}

fn validate_pattern(pattern: &str) -> Result<&str, String> {
    let pattern = pattern.trim();
    if pattern.is_empty() {
        return Err("Enter a file path or pattern to track with Git LFS.".into());
    }
    if pattern.starts_with('-') || pattern.chars().any(char::is_control) {
        return Err("Invalid Git LFS tracking pattern.".into());
    }
    Ok(pattern)
}

fn has_lfs_filter_config(bytes: &[u8]) -> bool {
    let mut process = false;
    let mut clean = false;
    let mut smudge = false;
    for record in bytes.split(|&byte| byte == 0) {
        if record.is_empty() {
            continue;
        }
        let Some(split) = record.iter().position(|&byte| byte == b'\n') else {
            continue;
        };
        let Ok(key) = std::str::from_utf8(&record[..split]) else {
            continue;
        };
        let Ok(value) = std::str::from_utf8(&record[split + 1..]) else {
            continue;
        };
        let configured = !value.trim().is_empty();
        match key {
            "filter.lfs.process" => process = configured,
            "filter.lfs.clean" => clean = configured,
            "filter.lfs.smudge" => smudge = configured,
            _ => {}
        }
    }
    process || clean || smudge
}

fn read_root_gitattributes(root: &Path) -> Vec<LfsTrackRule> {
    let path = root.join(".gitattributes");
    let Ok(metadata) = fs::symlink_metadata(&path) else {
        return Vec::new();
    };
    if !metadata.is_file() || metadata.len() > GITATTRIBUTES_LIMIT {
        return Vec::new();
    }
    let Ok(content) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    parse_gitattributes(&content, ".gitattributes")
}

fn parse_gitattributes(content: &str, source: &str) -> Vec<LfsTrackRule> {
    let mut rules = Vec::new();
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((pattern, attrs)) = split_gitattributes_line(line) else {
            continue;
        };
        let mut is_lfs = false;
        let mut lockable = false;
        for token in attrs.split_whitespace() {
            if token == "filter=lfs" {
                is_lfs = true;
            } else if token == "lockable" {
                lockable = true;
            }
        }
        if is_lfs {
            rules.push(LfsTrackRule {
                pattern: pattern.replace("[[:space:]]", " "),
                source: source.to_owned(),
                lockable,
            });
        }
    }
    rules
}

fn split_gitattributes_line(line: &str) -> Option<(String, &str)> {
    if let Some(rest) = line.strip_prefix('"') {
        let mut pattern = String::new();
        let mut escaped = false;
        for (idx, ch) in rest.char_indices() {
            if escaped {
                pattern.push(ch);
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                let attrs = rest[idx + 1..].trim();
                return (!pattern.is_empty() && !attrs.is_empty()).then_some((pattern, attrs));
            } else {
                pattern.push(ch);
            }
        }
        None
    } else {
        let split = line.find(char::is_whitespace)?;
        let pattern = &line[..split];
        let attrs = line[split..].trim();
        (!pattern.is_empty() && !attrs.is_empty()).then_some((pattern.to_owned(), attrs))
    }
}

#[derive(Deserialize)]
struct RawTrackOutput {
    #[serde(default)]
    patterns: Vec<RawTrackRule>,
}

#[derive(Deserialize)]
struct RawTrackRule {
    #[serde(default)]
    pattern: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    lockable: bool,
    #[serde(default)]
    tracked: bool,
}

fn list_tracked_patterns(git: &GitContext, root: &Path) -> Result<Vec<LfsTrackRule>, String> {
    if let Ok(bytes) = git::run(git, root, &["lfs", "track", "--json"]) {
        if let Ok(text) = git::text(bytes) {
            if let Some(rules) = parse_track_json(&text) {
                return Ok(rules);
            }
        }
    }
    let track_output = git::text(git::run(git, root, &["lfs", "track"])?)?;
    Ok(parse_track_output(&track_output))
}

fn parse_track_json(output: &str) -> Option<Vec<LfsTrackRule>> {
    let trimmed = output.trim();
    if trimmed.is_empty() {
        return None;
    }
    let raw = serde_json::from_str::<RawTrackOutput>(trimmed).ok()?;
    let rules = raw
        .patterns
        .into_iter()
        .filter(|entry| entry.tracked || entry.lockable)
        .filter_map(|entry| {
            let pattern = entry.pattern.trim();
            if pattern.is_empty() {
                return None;
            }
            let source = entry.source.trim();
            Some(LfsTrackRule {
                pattern: pattern.to_owned(),
                source: if source.is_empty() {
                    ".gitattributes".to_owned()
                } else {
                    source.to_owned()
                },
                lockable: entry.lockable,
            })
        })
        .collect();
    Some(rules)
}

fn parse_track_output(output: &str) -> Vec<LfsTrackRule> {
    let mut rules = Vec::new();
    let mut in_tracked_section = true;
    for raw_line in output.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with("Listing tracked") {
            in_tracked_section = true;
            continue;
        }
        if trimmed.starts_with("Listing excluded") {
            in_tracked_section = false;
            continue;
        }
        if !in_tracked_section {
            continue;
        }
        if !raw_line.starts_with(' ') && !raw_line.starts_with('\t') {
            continue;
        }
        let (pattern_part, source) = match trimmed.rsplit_once(" (") {
            Some((pattern, rest)) if rest.ends_with(')') => {
                (pattern.trim(), rest.trim_end_matches(')').trim())
            }
            _ => (trimmed, ".gitattributes"),
        };
        let (pattern, lockable) = match pattern_part.strip_suffix(" [lockable]") {
            Some(pattern) => (pattern.trim(), true),
            None => (pattern_part, false),
        };
        if !pattern.is_empty() {
            rules.push(LfsTrackRule {
                pattern: pattern.to_owned(),
                source: source.to_owned(),
                lockable,
            });
        }
    }
    rules
}

fn parse_status_porcelain(output: &str) -> Vec<LfsStatusEntry> {
    let mut entries = Vec::new();
    for raw_line in output.lines() {
        let line = raw_line.trim_end_matches('\r');
        let mut chars = line.chars();
        let Some(index_status) = chars.next() else {
            continue;
        };
        let Some(worktree_status) = chars.next() else {
            continue;
        };
        if chars.next() != Some(' ') {
            continue;
        }
        let path = chars.as_str().trim();
        if path.is_empty() {
            continue;
        }
        entries.push(LfsStatusEntry {
            index_status,
            worktree_status,
            path: path.to_owned(),
        });
    }
    entries
}

fn parse_ls_files(output: &str) -> Vec<LfsTrackedFile> {
    let mut files = Vec::new();
    for raw_line in output.lines() {
        let line = raw_line.trim_end_matches('\r');
        let Some((oid, rest)) = line.split_once(' ') else {
            continue;
        };
        if oid.len() < 7 || !oid.chars().all(|ch| ch.is_ascii_hexdigit()) {
            continue;
        }
        let Some((marker, rest)) = rest.split_once(' ') else {
            continue;
        };
        let state = match marker {
            "*" => LfsObjectState::Present,
            "-" => LfsObjectState::Pointer,
            _ => continue,
        };
        let rest = rest.trim();
        if rest.is_empty() {
            continue;
        }
        let (path, size) = split_trailing_size(rest);
        if path.is_empty() {
            continue;
        }
        files.push(LfsTrackedFile {
            oid: oid.to_owned(),
            path: path.to_owned(),
            state,
            size: size.map(str::to_owned),
        });
    }
    files
}

fn split_trailing_size(value: &str) -> (&str, Option<&str>) {
    let Some((prefix, suffix)) = value.rsplit_once(" (") else {
        return (value, None);
    };
    let Some(inner) = suffix.strip_suffix(')') else {
        return (value, None);
    };
    if is_lfs_human_size(inner) && !prefix.is_empty() {
        (prefix, Some(inner))
    } else {
        (value, None)
    }
}

fn is_lfs_human_size(text: &str) -> bool {
    let Some((number, unit)) = text.split_once(' ') else {
        return false;
    };
    let valid_number = !number.is_empty()
        && number.chars().filter(|&ch| ch == '.').count() <= 1
        && number.chars().all(|ch| ch.is_ascii_digit() || ch == '.');
    let valid_unit = matches!(
        unit,
        "B" | "KB" | "MB" | "GB" | "TB" | "PB" | "KiB" | "MiB" | "GiB" | "TiB" | "PiB"
    );
    valid_number && valid_unit
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{TempRepo, SYSTEM_GIT};

    #[test]
    fn parses_track_output_and_ignores_excluded_section() {
        let output = "\
Listing tracked patterns
    *.psd [lockable] (.gitattributes)
    assets/video/*.mp4 (assets/.gitattributes)
    assets/models/*.fbx [lockable] (assets/.gitattributes)
    spaced file.bin (.gitattributes)
Listing excluded patterns
    assets/small.psd (.gitattributes)
";
        let rules = parse_track_output(output);
        assert_eq!(
            rules,
            vec![
                LfsTrackRule {
                    pattern: "*.psd".into(),
                    source: ".gitattributes".into(),
                    lockable: true,
                },
                LfsTrackRule {
                    pattern: "assets/video/*.mp4".into(),
                    source: "assets/.gitattributes".into(),
                    lockable: false,
                },
                LfsTrackRule {
                    pattern: "assets/models/*.fbx".into(),
                    source: "assets/.gitattributes".into(),
                    lockable: true,
                },
                LfsTrackRule {
                    pattern: "spaced file.bin".into(),
                    source: ".gitattributes".into(),
                    lockable: false,
                },
            ]
        );
    }

    #[test]
    fn parses_track_json_and_ignores_excluded_entries() {
        let json = r#"{
            "patterns": [
                {"pattern": "*.psd", "source": ".gitattributes", "lockable": true, "tracked": true},
                {"pattern": "assets/video/*.mp4", "source": "assets/.gitattributes", "lockable": false, "tracked": true},
                {"pattern": "assets/small.psd", "source": ".gitattributes", "lockable": false, "tracked": false}
            ]
        }"#;
        assert_eq!(
            parse_track_json(json),
            Some(vec![
                LfsTrackRule {
                    pattern: "*.psd".into(),
                    source: ".gitattributes".into(),
                    lockable: true,
                },
                LfsTrackRule {
                    pattern: "assets/video/*.mp4".into(),
                    source: "assets/.gitattributes".into(),
                    lockable: false,
                },
            ])
        );
        assert_eq!(parse_track_json(r#"{"patterns":[]}"#), Some(Vec::new()));
        assert_eq!(parse_track_json(""), None);
        assert_eq!(parse_track_json("not json"), None);
    }

    #[test]
    fn parses_gitattributes_with_lockable_and_spaces() {
        let attrs = "\
# comment
*.txt text
*.psd filter=lfs diff=lfs merge=lfs -text lockable
my[[:space:]]file.bin filter=lfs diff=lfs merge=lfs -text
\"quoted path.dat\" filter=lfs diff=lfs merge=lfs -text
";
        let rules = parse_gitattributes(attrs, ".gitattributes");
        assert_eq!(
            rules,
            vec![
                LfsTrackRule {
                    pattern: "*.psd".into(),
                    source: ".gitattributes".into(),
                    lockable: true,
                },
                LfsTrackRule {
                    pattern: "my file.bin".into(),
                    source: ".gitattributes".into(),
                    lockable: false,
                },
                LfsTrackRule {
                    pattern: "quoted path.dat".into(),
                    source: ".gitattributes".into(),
                    lockable: false,
                },
            ]
        );
    }

    #[test]
    fn parses_status_porcelain_and_ls_files_with_sizes_and_parentheses() {
        let status = "M  assets/hero.psd\n A docs/guide.pdf\nR  old.bin -> new.bin\n?? raw.dat\n";
        assert_eq!(
            parse_status_porcelain(status),
            vec![
                LfsStatusEntry {
                    index_status: 'M',
                    worktree_status: ' ',
                    path: "assets/hero.psd".into(),
                },
                LfsStatusEntry {
                    index_status: ' ',
                    worktree_status: 'A',
                    path: "docs/guide.pdf".into(),
                },
                LfsStatusEntry {
                    index_status: 'R',
                    worktree_status: ' ',
                    path: "old.bin -> new.bin".into(),
                },
                LfsStatusEntry {
                    index_status: '?',
                    worktree_status: '?',
                    path: "raw.dat".into(),
                },
            ]
        );

        let ls = "\
0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef * assets/hero (final).psd (12.5 MB)
fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210 - videos/demo (draft).mp4
";
        assert_eq!(
            parse_ls_files(ls),
            vec![
                LfsTrackedFile {
                    oid: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".into(),
                    path: "assets/hero (final).psd".into(),
                    state: LfsObjectState::Present,
                    size: Some("12.5 MB".into()),
                },
                LfsTrackedFile {
                    oid: "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210".into(),
                    path: "videos/demo (draft).mp4".into(),
                    state: LfsObjectState::Pointer,
                    size: None,
                },
            ]
        );
    }

    #[test]
    fn validates_patterns_and_suggests_extension_glob() {
        assert_eq!(validate_pattern(" *.psd ").unwrap(), "*.psd");
        assert!(validate_pattern("").is_err());
        assert!(validate_pattern("   ").is_err());
        assert!(validate_pattern("--lockable").is_err());
        assert!(validate_pattern("foo\nbar").is_err());

        assert_eq!(suggest_pattern_for_path("assets/models/hero.fbx"), "*.fbx");
        assert_eq!(suggest_pattern_for_path("archive.tar.gz"), "*.gz");
        assert_eq!(suggest_pattern_for_path("Makefile"), "Makefile");
        assert_eq!(suggest_pattern_for_path(".env"), ".env");
        assert_eq!(
            shared_extension_pattern(&["a/one.psd".into(), "b/two.psd".into()]),
            Some("*.psd".into())
        );
        assert_eq!(
            shared_extension_pattern(&["a/one.psd".into(), "b/two.png".into()]),
            None
        );
        assert_eq!(shared_extension_pattern(&[]), None);
    }

    #[test]
    fn parses_local_locks_json() {
        let json = r#"[
            {"id":"101","path":"assets\\hero.psd","owner":{"name":"Alice"},"locked_at":"2026-11-29T10:00:00Z"},
            {"id":"102","path":"docs/manual.pdf"}
        ]"#;
        assert_eq!(
            parse_locks_json(json),
            vec![
                LfsLockEntry {
                    id: "101".into(),
                    path: "assets/hero.psd".into(),
                    owner: "Alice".into(),
                    locked_at: "2026-11-29T10:00:00Z".into(),
                },
                LfsLockEntry {
                    id: "102".into(),
                    path: "docs/manual.pdf".into(),
                    owner: String::new(),
                    locked_at: String::new(),
                },
            ]
        );
        assert!(parse_locks_json("[]").is_empty());
        assert!(parse_locks_json("null").is_empty());
        assert!(parse_locks_json("not json").is_empty());
    }

    #[test]
    fn detects_filter_config_in_null_delimited_output() {
        let configured = b"user.name\nAlice\0filter.lfs.process\ngit-lfs filter-process\0";
        assert!(has_lfs_filter_config(configured));
        let empty = b"user.name\nAlice\0filter.lfs.clean\n\0";
        assert!(!has_lfs_filter_config(empty));
    }

    #[test]
    fn inspect_reads_gitattributes_gracefully_even_without_git_lfs() {
        let repo = TempRepo::new();
        repo.write(
            ".gitattributes",
            "*.psd filter=lfs diff=lfs merge=lfs -text lockable\n",
        );
        repo.git(&["add", ".gitattributes"]);
        repo.git(&["commit", "-m", "add gitattributes"]);

        let overview = inspect(&SYSTEM_GIT, &repo.0).unwrap();
        assert!(overview.repo_configured);
        assert!(overview
            .tracked_patterns
            .iter()
            .any(|rule| rule.pattern == "*.psd" && rule.lockable));
    }

    #[cfg(unix)]
    #[test]
    fn end_to_end_smartgit_lfs_operations_with_git_wrapper() {
        use std::os::unix::fs::PermissionsExt;

        let repo = TempRepo::new();
        repo.write("README.md", "hello\n");
        std::fs::create_dir_all(repo.0.join("assets")).unwrap();
        repo.write("assets/hero.psd", "binary\n");
        repo.git(&["add", "README.md", "assets/hero.psd"]);
        repo.git(&["commit", "-m", "initial"]);

        let real_git = crate::git::find_executable().expect("git in PATH");
        let wrapper_repo = TempRepo::new();
        let wrapper = wrapper_repo.0.join("git-wrapper");
        let log_file = wrapper_repo.0.join("lfs-calls.log");
        let locks_file = wrapper_repo.0.join("locks.txt");
        let script = format!(
            r#"#!/bin/sh
export GIT_CONFIG_GLOBAL=/dev/null
export GIT_CONFIG_SYSTEM=/dev/null
found_lfs=0
while [ "$#" -gt 0 ]; do
    case "$1" in
        --no-pager|--no-optional-locks)
            shift
            ;;
        -c)
            shift 2
            ;;
        lfs)
            found_lfs=1
            shift
            break
            ;;
        *)
            break
            ;;
    esac
done
if [ "$found_lfs" -eq 1 ]; then
    sub="$1"
    shift
    printf '%s %s\n' "$sub" "$*" >> "{log}"
    case "$sub" in
        version)
            echo "git-lfs/3.5.1 (test)"
            exit 0
            ;;
        install)
            "{git}" config --local filter.lfs.process "git-lfs filter-process"
            exit 0
            ;;
        track)
            if [ "$#" -eq 1 ] && [ "$1" = "--json" ]; then
                printf '{{"patterns":['
                if [ -f .gitattributes ]; then
                    first=1
                    while IFS= read -r line; do
                        case "$line" in
                            *"filter=lfs"*)
                                pat=$(printf '%s\n' "$line" | awk '{{print $1}}')
                                lockable=false
                                case "$line" in
                                    *" lockable"*) lockable=true ;;
                                esac
                                if [ "$first" -eq 0 ]; then printf ','; fi
                                first=0
                                printf '{{"pattern":"%s","source":".gitattributes","lockable":%s,"tracked":true}}' "$pat" "$lockable"
                                ;;
                        esac
                    done < .gitattributes
                fi
                printf ']}}\n'
                exit 0
            fi
            if [ "$#" -eq 0 ]; then
                echo "Listing tracked patterns"
                if [ -f .gitattributes ]; then
                    while IFS= read -r line; do
                        case "$line" in
                            *"filter=lfs"*)
                                pat=$(printf '%s\n' "$line" | awk '{{print $1}}')
                                case "$line" in
                                    *" lockable"*)
                                        echo "    $pat [lockable] (.gitattributes)"
                                        ;;
                                    *)
                                        echo "    $pat (.gitattributes)"
                                        ;;
                                esac
                                ;;
                        esac
                    done < .gitattributes
                fi
                echo "Listing excluded patterns"
                exit 0
            fi
            extra=""
            while [ "$#" -gt 0 ]; do
                case "$1" in
                    --lockable)
                        extra=" lockable"
                        shift
                        ;;
                    --)
                        shift
                        break
                        ;;
                    *)
                        break
                        ;;
                esac
            done
            for pat in "$@"; do
                printf '%s filter=lfs diff=lfs merge=lfs -text%s\n' "$pat" "$extra" >> .gitattributes
            done
            exit 0
            ;;
        untrack)
            if [ "$1" = "--" ]; then shift; fi
            if [ -f .gitattributes ]; then
                grep -v -F "$1 filter=lfs" .gitattributes > .gitattributes.tmp || true
                mv .gitattributes.tmp .gitattributes
            fi
            exit 0
            ;;
        lock)
            if [ "$1" = "--" ]; then shift; fi
            printf '%s\n' "$1" >> "{locks}"
            echo "Locked $1"
            exit 0
            ;;
        unlock)
            if [ "$1" = "--force" ]; then shift; fi
            if [ "$1" = "--" ]; then shift; fi
            if [ -f "{locks}" ]; then
                grep -v -F -x "$1" "{locks}" > "{locks}.tmp" || true
                mv "{locks}.tmp" "{locks}"
            fi
            echo "Unlocked $1"
            exit 0
            ;;
        locks)
            if [ -f "{locks}" ] && [ -s "{locks}" ]; then
                printf '['
                first=1
                while IFS= read -r path; do
                    if [ "$first" -eq 0 ]; then printf ','; fi
                    first=0
                    printf '{{"id":"1","path":"%s","owner":{{"name":"Alice"}},"locked_at":"2026-11-29T10:00:00Z"}}' "$path"
                done < "{locks}"
                printf ']\n'
            else
                echo '[]'
            fi
            exit 0
            ;;
        prune)
            case " $* " in
                *" --dry-run "*)
                    echo "4 local objects, 2 retained, done."
                    echo "2 files would be pruned (12.5 MB)"
                    ;;
                *)
                    echo "4 local objects, 2 retained, done."
                    echo "Deleting objects: 100% (2/2), done."
                    ;;
            esac
            exit 0
            ;;
        status)
            echo "M  assets/hero.psd"
            exit 0
            ;;
        ls-files)
            echo "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef * assets/hero.psd (4.2 MB)"
            exit 0
            ;;
    esac
fi
exec "{git}" "$@"
"#,
            git = real_git.display(),
            log = log_file.display(),
            locks = locks_file.display(),
        );
        fs::write(&wrapper, script).unwrap();
        let mut perms = fs::metadata(&wrapper).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&wrapper, perms).unwrap();

        let fake_git = GitContext::new(wrapper.to_string_lossy().into_owned());
        let cancel = AtomicBool::new(false);

        let before_avail = availability(&fake_git, &repo.0).unwrap();
        assert!(before_avail.cli_installed);
        assert!(!before_avail.repo_configured);
        assert!(before_avail.locked_paths.is_empty());

        let before = inspect(&fake_git, &repo.0).unwrap();
        assert!(before.installed);
        assert_eq!(before.version.as_deref(), Some("git-lfs/3.5.1 (test)"));
        assert!(!before.filter_configured);
        assert!(!before.repo_configured);
        assert!(before.tracked_patterns.is_empty());
        assert_eq!(before.status_entries.len(), 1);
        assert_eq!(before.status_entries[0].path, "assets/hero.psd");
        assert_eq!(before.tracked_files.len(), 1);
        assert_eq!(before.tracked_files[0].state, LfsObjectState::Present);
        assert_eq!(before.tracked_files[0].size.as_deref(), Some("4.2 MB"));

        install_local_with_options(
            &fake_git,
            &repo.0,
            InstallOptions {
                force: true,
                skip_smudge: true,
            },
        )
        .unwrap();
        let after_install = availability(&fake_git, &repo.0).unwrap();
        assert!(after_install.repo_configured);

        track_patterns(
            &fake_git,
            &repo.0,
            &["*.psd".into()],
            TrackOptions { lockable: true },
        )
        .unwrap();
        let after_track = inspect(&fake_git, &repo.0).unwrap();
        assert!(after_track.filter_configured);
        assert!(after_track.repo_configured);
        assert_eq!(after_track.tracked_patterns.len(), 1);
        assert_eq!(after_track.tracked_patterns[0].pattern, "*.psd");
        assert!(after_track.tracked_patterns[0].lockable);

        assert_eq!(
            lock_files(&fake_git, &repo.0, &["assets/hero.psd".into()], &cancel).unwrap(),
            1
        );
        let after_lock = availability(&fake_git, &repo.0).unwrap();
        assert!(after_lock.locked_paths.contains("assets/hero.psd"));

        assert_eq!(
            unlock_files(
                &fake_git,
                &repo.0,
                &["assets/hero.psd".into()],
                false,
                &cancel
            )
            .unwrap(),
            1
        );
        let after_unlock = availability(&fake_git, &repo.0).unwrap();
        assert!(!after_unlock.locked_paths.contains("assets/hero.psd"));

        let dry_run = preview_prune(&fake_git, &repo.0, true, &cancel).unwrap();
        assert!(dry_run.contains("2 files would be pruned (12.5 MB)"));

        let pruned = prune(
            &fake_git,
            &repo.0,
            PruneOptions {
                recent: true,
                verify_remote: true,
            },
            &cancel,
        )
        .unwrap();
        assert!(pruned.contains("Deleting objects"));

        untrack(&fake_git, &repo.0, "*.psd").unwrap();
        let after_untrack = inspect(&fake_git, &repo.0).unwrap();
        assert!(after_untrack.tracked_patterns.is_empty());

        let log = fs::read_to_string(&log_file).unwrap();
        assert!(log.contains("install --local --force --skip-smudge"));
        assert!(log.contains("track --lockable -- *.psd"));
        assert!(log.contains("lock -- assets/hero.psd"));
        assert!(log.contains("unlock -- assets/hero.psd"));
        assert!(log.contains("prune --dry-run --recent"));
        assert!(log.contains("prune --recent --verify-remote"));
    }

    #[cfg(unix)]
    #[test]
    fn inspect_falls_back_to_plain_text_track_with_lockable_marker() {
        use std::os::unix::fs::PermissionsExt;

        let repo = TempRepo::new();
        repo.write(
            ".gitattributes",
            "*.psd filter=lfs diff=lfs merge=lfs -text lockable\n",
        );
        repo.git(&["add", ".gitattributes"]);
        repo.git(&["commit", "-m", "add gitattributes"]);

        let real_git = crate::git::find_executable().expect("git in PATH");
        let wrapper_repo = TempRepo::new();
        let wrapper = wrapper_repo.0.join("git-wrapper-legacy-lfs");
        let script = format!(
            r#"#!/bin/sh
export GIT_CONFIG_GLOBAL=/dev/null
export GIT_CONFIG_SYSTEM=/dev/null
found_lfs=0
while [ "$#" -gt 0 ]; do
    case "$1" in
        --no-pager|--no-optional-locks)
            shift
            ;;
        -c)
            shift 2
            ;;
        lfs)
            found_lfs=1
            shift
            break
            ;;
        *)
            break
            ;;
    esac
done
if [ "$found_lfs" -eq 1 ]; then
    sub="$1"
    shift
    case "$sub" in
        version)
            echo "git-lfs/3.0.2 (legacy-test)"
            exit 0
            ;;
        track)
            if [ "$#" -gt 0 ]; then
                echo "Error: unknown flag: $1" >&2
                exit 1
            fi
            echo "Listing tracked patterns"
            echo "    *.psd [lockable] (.gitattributes)"
            echo "    assets/*.bin [lockable] (assets/.gitattributes)"
            echo "Listing excluded patterns"
            exit 0
            ;;
        status|ls-files)
            exit 0
            ;;
        locks)
            echo '[]'
            exit 0
            ;;
    esac
fi
exec "{git}" "$@"
"#,
            git = real_git.display(),
        );
        fs::write(&wrapper, script).unwrap();
        let mut perms = fs::metadata(&wrapper).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&wrapper, perms).unwrap();

        let legacy_git = GitContext::new(wrapper.to_string_lossy().into_owned());
        let overview = inspect(&legacy_git, &repo.0).unwrap();
        assert!(overview.installed);
        assert!(overview.repo_configured);
        assert_eq!(
            overview.tracked_patterns,
            vec![
                LfsTrackRule {
                    pattern: "*.psd".into(),
                    source: ".gitattributes".into(),
                    lockable: true,
                },
                LfsTrackRule {
                    pattern: "assets/*.bin".into(),
                    source: "assets/.gitattributes".into(),
                    lockable: true,
                },
            ]
        );
    }
}
