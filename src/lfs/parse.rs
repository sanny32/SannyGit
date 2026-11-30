use super::{
    LfsLockEntry, LfsObjectState, LfsStatusEntry, LfsTrackRule, LfsTrackedFile,
    GITATTRIBUTES_LIMIT, HOOK_SCAN_LIMIT,
};
use crate::git::{self, GitContext};
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
};
pub(super) fn normalize_repo_path(path: &str) -> String {
    path.trim().replace('\\', "/")
}

pub(super) fn validate_paths(paths: &[String], empty_message: &str) -> Result<Vec<String>, String> {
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

pub(super) fn probe_version(git: &GitContext, root: &Path) -> Option<String> {
    let bytes = git::run(git, root, &["lfs", "version"]).ok()?;
    let text = git::text(bytes).ok()?;
    let line = text.lines().next()?.trim();
    if line.is_empty() {
        None
    } else {
        Some(line.to_owned())
    }
}

pub(super) fn is_repo_lfs_configured(git: &GitContext, root: &Path) -> Result<bool, String> {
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

pub(super) fn list_local_locks(git: &GitContext, root: &Path) -> Vec<LfsLockEntry> {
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

pub(super) fn parse_locks_json(output: &str) -> Vec<LfsLockEntry> {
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

pub(super) fn validate_pattern(pattern: &str) -> Result<&str, String> {
    let pattern = pattern.trim();
    if pattern.is_empty() {
        return Err("Enter a file path or pattern to track with Git LFS.".into());
    }
    if pattern.starts_with('-') || pattern.chars().any(char::is_control) {
        return Err("Invalid Git LFS tracking pattern.".into());
    }
    Ok(pattern)
}

pub(super) fn has_lfs_filter_config(bytes: &[u8]) -> bool {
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

pub(super) fn read_root_gitattributes(root: &Path) -> Vec<LfsTrackRule> {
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

pub(super) fn parse_gitattributes(content: &str, source: &str) -> Vec<LfsTrackRule> {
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

pub(super) fn list_tracked_patterns(
    git: &GitContext,
    root: &Path,
) -> Result<Vec<LfsTrackRule>, String> {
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

pub(super) fn parse_track_json(output: &str) -> Option<Vec<LfsTrackRule>> {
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

pub(super) fn parse_track_output(output: &str) -> Vec<LfsTrackRule> {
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

pub(super) fn parse_status_porcelain(output: &str) -> Vec<LfsStatusEntry> {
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

pub(super) fn parse_ls_files(output: &str) -> Vec<LfsTrackedFile> {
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
