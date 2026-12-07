use std::{
    collections::HashMap,
    path::{Component, Path},
    sync::atomic::AtomicBool,
    time::Duration,
};

use crate::git::{self, GitContext};

pub(crate) mod changes;
mod management;
pub use management::{add_registered, manage, ManagementAction};

const SUBMODULE_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubmoduleStatus {
    Clean,
    Uninitialized,
    Modified,
    MergeConflict,
}

impl SubmoduleStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Clean => "Clean",
            Self::Uninitialized => "Uninitialized",
            Self::Modified => "Modified",
            Self::MergeConflict => "Conflict",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Submodule {
    pub path: String,
    pub commit: String,
    pub describe: Option<String>,
    pub url: Option<String>,
    pub branch: Option<String>,
    pub status: SubmoduleStatus,
}

impl Submodule {
    pub fn short_commit(&self) -> &str {
        let len = self.commit.len().min(7);
        &self.commit[..len]
    }
}

#[derive(Default)]
struct SubmoduleMetadata {
    url: Option<String>,
    branch: Option<String>,
}

pub fn list(git: &GitContext, root: &Path) -> Result<Vec<Submodule>, String> {
    let gitlinks = gitlink_paths(git, root)?;
    let metadata = read_gitmodules_metadata(git, root);
    let output = git::text(git::run(git, root, &["submodule", "status"])?)?;
    let mut entries = parse_status(&output, &gitlinks)?;
    for entry in &mut entries {
        if let Some(meta) = metadata.get(&entry.path) {
            entry.url = meta.url.clone();
            entry.branch = meta.branch.clone();
        }
        if entry.status != SubmoduleStatus::Uninitialized {
            let child = root.join(validate_relative_path(&entry.path)?);
            let dirty = !git::run(
                git,
                &child,
                &["status", "--porcelain=v1", "-z", "--untracked-files=normal"],
            )?
            .is_empty();
            let detached = git::text(git::run(
                git,
                &child,
                &["rev-parse", "--abbrev-ref", "HEAD"],
            )?)?
            .trim()
                == "HEAD";
            let mut details = entry.describe.take().unwrap_or_default();
            if dirty {
                if !details.is_empty() {
                    details.push_str(", ");
                }
                details.push_str(&crate::i18n::tr_msg("Dirty"));
            }
            if detached {
                if !details.is_empty() {
                    details.push_str(", ");
                }
                details.push_str(&crate::i18n::tr_msg("Detached HEAD"));
            }
            entry.describe = (!details.is_empty()).then_some(details);
        }
    }
    Ok(entries)
}

fn add_with_prefix(
    git: &GitContext,
    root: &Path,
    prefix: &[&str],
    url: &str,
    path: &str,
    branch: Option<&str>,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let url = validate_url(url)?;
    let path = validate_relative_path(path)?;
    let branch = validate_branch(branch)?;

    let mut args = prefix.to_vec();
    args.extend(["submodule", "add"]);
    if let Some(branch) = branch {
        args.push("-b");
        args.push(branch);
    }
    args.push("--");
    args.push(url);
    args.push(&path);
    git::run_controlled(git, root, &args, SUBMODULE_TIMEOUT, Some(cancel)).map(|_| ())
}

pub fn init(git: &GitContext, root: &Path, path: Option<&str>) -> Result<(), String> {
    let validated = path.map(validate_relative_path).transpose()?;
    let mut args = vec!["--literal-pathspecs", "submodule", "init"];
    if let Some(path) = validated.as_deref() {
        args.push("--");
        args.push(path);
    }
    git::run(git, root, &args).map(|_| ())
}

pub fn update(
    git: &GitContext,
    root: &Path,
    path: Option<&str>,
    init: bool,
    recursive: bool,
    cancel: &AtomicBool,
) -> Result<(), String> {
    update_with_prefix(git, root, &[], path, init, recursive, cancel)
}

fn update_with_prefix(
    git: &GitContext,
    root: &Path,
    prefix: &[&str],
    path: Option<&str>,
    init: bool,
    recursive: bool,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let validated = path.map(validate_relative_path).transpose()?;
    let mut args = prefix.to_vec();
    args.extend(["--literal-pathspecs", "submodule", "update"]);
    if init {
        args.push("--init");
    }
    if recursive {
        args.push("--recursive");
    }
    if let Some(path) = validated.as_deref() {
        args.push("--");
        args.push(path);
    }
    git::run_controlled(git, root, &args, SUBMODULE_TIMEOUT, Some(cancel)).map(|_| ())
}

pub fn reset_gitlink(git: &GitContext, root: &Path, path: &str) -> Result<(), String> {
    let path = validate_relative_path(path)?;
    if !head_has_gitlink(git, root, &path)? {
        return Err("Submodule is not recorded in HEAD and cannot be reset.".into());
    }
    git::run(
        git,
        root,
        &["--literal-pathspecs", "reset", "-q", "HEAD", "--", &path],
    )?;
    let current = list(git, root)?;
    let initialized = current
        .iter()
        .find(|entry| entry.path == path)
        .is_some_and(|entry| entry.status != SubmoduleStatus::Uninitialized);
    if initialized {
        git::run(
            git,
            root,
            &["--literal-pathspecs", "submodule", "update", "--", &path],
        )?;
    }
    Ok(())
}

fn validate_url(url: &str) -> Result<&str, String> {
    let url = url.trim();
    if url.is_empty() {
        return Err("Enter a submodule repository URL.".into());
    }
    if url.starts_with('-') || url.chars().any(char::is_control) {
        return Err("Invalid submodule repository URL.".into());
    }
    Ok(url)
}

fn validate_relative_path(path: &str) -> Result<String, String> {
    let normalized = path.trim().replace('\\', "/");
    let normalized = normalized.trim_end_matches('/');
    if normalized.is_empty()
        || normalized.starts_with('-')
        || normalized.chars().any(char::is_control)
    {
        return Err("Enter a relative path inside the repository.".into());
    }
    let parsed = Path::new(normalized);
    if parsed.is_absolute() {
        return Err("Submodule path must be relative to the repository root.".into());
    }
    let mut parts = Vec::new();
    for component in parsed.components() {
        match component {
            Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
            Component::CurDir
            | Component::ParentDir
            | Component::RootDir
            | Component::Prefix(_) => {
                return Err("Submodule path must stay inside the repository.".into());
            }
        }
    }
    if parts.is_empty() {
        return Err("Enter a relative path inside the repository.".into());
    }
    Ok(parts.join("/"))
}

fn validate_branch(branch: Option<&str>) -> Result<Option<&str>, String> {
    let Some(branch) = branch.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    if branch.starts_with('-') || branch.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("Invalid submodule branch name.".into());
    }
    Ok(Some(branch))
}

fn head_has_gitlink(git: &GitContext, root: &Path, path: &str) -> Result<bool, String> {
    let Ok(bytes) = git::run(git, root, &["ls-tree", "-z", "HEAD", "--", path]) else {
        return Ok(false);
    };
    for record in bytes.split(|&byte| byte == 0) {
        if record.is_empty() {
            continue;
        }
        let Some(tab) = record.iter().position(|&byte| byte == b'\t') else {
            continue;
        };
        let header = &record[..tab];
        let name = &record[tab + 1..];
        if name == path.as_bytes() && header.starts_with(b"160000 ") {
            return Ok(true);
        }
    }
    Ok(false)
}

fn gitlink_paths(git: &GitContext, root: &Path) -> Result<Vec<String>, String> {
    let bytes = git::run(git, root, &["ls-files", "--stage", "-z"])?;
    let mut paths = Vec::new();
    for record in bytes.split(|&byte| byte == 0) {
        if record.is_empty() {
            continue;
        }
        let Some(tab) = record.iter().position(|&byte| byte == b'\t') else {
            continue;
        };
        if !record[..tab].starts_with(b"160000 ") {
            continue;
        }
        if let Ok(path) = std::str::from_utf8(&record[tab + 1..]) {
            if !paths.iter().any(|existing| existing == path) {
                paths.push(path.to_owned());
            }
        }
    }
    Ok(paths)
}

fn read_gitmodules_metadata(git: &GitContext, root: &Path) -> HashMap<String, SubmoduleMetadata> {
    let mut by_path = HashMap::new();
    if !root.join(".gitmodules").is_file() {
        return by_path;
    }
    let Ok(bytes) = git::run(
        git,
        root,
        &["config", "--file", ".gitmodules", "--list", "-z"],
    ) else {
        return by_path;
    };
    let mut by_name: HashMap<String, (Option<String>, SubmoduleMetadata)> = HashMap::new();
    for record in bytes.split(|&byte| byte == 0) {
        if record.is_empty() {
            continue;
        }
        let Ok(entry) = std::str::from_utf8(record) else {
            continue;
        };
        let Some((key, value)) = entry.split_once('\n') else {
            continue;
        };
        let Some(rest) = key.strip_prefix("submodule.") else {
            continue;
        };
        let Some((name, field)) = rest.rsplit_once('.') else {
            continue;
        };
        let slot = by_name.entry(name.to_owned()).or_default();
        match field {
            "path" => slot.0 = Some(value.to_owned()),
            "url" => slot.1.url = Some(value.to_owned()),
            "branch" => slot.1.branch = Some(value.to_owned()),
            _ => {}
        }
    }
    for (_, (path, meta)) in by_name {
        if let Some(path) = path {
            by_path.insert(path, meta);
        }
    }
    by_path
}

fn parse_status(output: &str, known_paths: &[String]) -> Result<Vec<Submodule>, String> {
    let mut entries = Vec::new();
    for line in output.lines() {
        if line.is_empty() {
            continue;
        }
        entries.push(parse_status_line(line, known_paths)?);
    }
    Ok(entries)
}

fn parse_status_line(line: &str, known_paths: &[String]) -> Result<Submodule, String> {
    let mut chars = line.chars();
    let prefix = chars.next().ok_or("Empty submodule status line")?;
    let status = match prefix {
        ' ' => SubmoduleStatus::Clean,
        '-' => SubmoduleStatus::Uninitialized,
        '+' => SubmoduleStatus::Modified,
        'U' => SubmoduleStatus::MergeConflict,
        _ => return Err(format!("Unknown submodule status prefix: {prefix}")),
    };
    let remainder = chars.as_str();
    let (commit, rest) = remainder
        .split_once(' ')
        .ok_or("Malformed submodule status line")?;
    if commit.len() < 7 || !commit.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("Invalid submodule commit hash".into());
    }
    let (path, describe) = split_path_and_describe(rest, known_paths);
    if path.is_empty() {
        return Err("Missing submodule path".into());
    }
    Ok(Submodule {
        path: path.to_owned(),
        commit: commit.to_owned(),
        describe: describe.map(str::to_owned),
        url: None,
        branch: None,
        status,
    })
}

fn split_path_and_describe<'a>(
    rest: &'a str,
    known_paths: &[String],
) -> (&'a str, Option<&'a str>) {
    for candidate in known_paths {
        if rest == candidate {
            return (rest, None);
        }
        if let Some(tail) = rest.strip_prefix(candidate.as_str()) {
            if let Some(inner) = tail.strip_prefix(" (").and_then(|s| s.strip_suffix(')')) {
                return (&rest[..candidate.len()], Some(inner));
            }
        }
    }
    if let Some(without_close) = rest.strip_suffix(')') {
        if let Some((path, describe)) = without_close.rsplit_once(" (") {
            return (path, Some(describe));
        }
    }
    (rest, None)
}

#[cfg(test)]
mod tests;
