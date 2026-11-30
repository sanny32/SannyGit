use std::{
    collections::HashMap,
    path::{Component, Path},
    sync::atomic::AtomicBool,
    time::Duration,
};

use crate::git::{self, GitContext};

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
    }
    Ok(entries)
}

pub fn add(
    git: &GitContext,
    root: &Path,
    url: &str,
    path: &str,
    branch: Option<&str>,
    cancel: &AtomicBool,
) -> Result<(), String> {
    add_with_prefix(git, root, &[], url, path, branch, cancel)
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
    let mut args = vec!["submodule", "init"];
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
    args.extend(["submodule", "update"]);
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
    git::run(git, root, &["reset", "-q", "HEAD", "--", &path])?;
    let current = list(git, root)?;
    let initialized = current
        .iter()
        .find(|entry| entry.path == path)
        .is_some_and(|entry| entry.status != SubmoduleStatus::Uninitialized);
    if initialized {
        git::run(git, root, &["submodule", "update", "--", &path])?;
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
mod tests {
    use super::*;
    use crate::test_support::TempRepo;

    #[test]
    fn parses_submodule_status_lines_including_spaces_and_descriptions() {
        let known = vec![
            "libs/core".to_owned(),
            "third party/my (lib)".to_owned(),
            "vendor/uninit".to_owned(),
            "vendor/conflict".to_owned(),
        ];
        let output = concat!(
            " 0123456789abcdef0123456789abcdef01234567 libs/core (v1.2.0)\n",
            "+fedcba9876543210fedcba9876543210fedcba98 third party/my (lib) (heads/main)\n",
            "-1111111111111111111111111111111111111111 vendor/uninit\n",
            "U2222222222222222222222222222222222222222 vendor/conflict\n",
        );
        let parsed = parse_status(output, &known).unwrap();
        assert_eq!(parsed.len(), 4);
        assert_eq!(parsed[0].status, SubmoduleStatus::Clean);
        assert_eq!(parsed[0].path, "libs/core");
        assert_eq!(parsed[0].describe.as_deref(), Some("v1.2.0"));
        assert_eq!(parsed[0].short_commit(), "0123456");

        assert_eq!(parsed[1].status, SubmoduleStatus::Modified);
        assert_eq!(parsed[1].path, "third party/my (lib)");
        assert_eq!(parsed[1].describe.as_deref(), Some("heads/main"));

        assert_eq!(parsed[2].status, SubmoduleStatus::Uninitialized);
        assert_eq!(parsed[2].path, "vendor/uninit");
        assert_eq!(parsed[2].describe, None);

        assert_eq!(parsed[3].status, SubmoduleStatus::MergeConflict);
        assert_eq!(parsed[3].path, "vendor/conflict");
    }

    #[test]
    fn validates_submodule_add_inputs_against_option_injection_and_traversal() {
        assert!(validate_url("").is_err());
        assert!(validate_url("--upload-pack=evil").is_err());
        assert!(validate_url("https://example.com/repo.git").is_ok());

        assert!(validate_relative_path("").is_err());
        assert!(validate_relative_path("../escape").is_err());
        assert!(validate_relative_path("/abs/path").is_err());
        assert!(validate_relative_path("-flag").is_err());
        assert_eq!(validate_relative_path(r"libs\dep\").unwrap(), "libs/dep");

        assert!(validate_branch(Some("--bad")).is_err());
        assert!(validate_branch(Some("bad branch")).is_err());
        assert_eq!(validate_branch(Some("  ")).unwrap(), None);
        assert_eq!(validate_branch(Some("main")).unwrap(), Some("main"));
    }

    #[test]
    fn adds_initializes_updates_and_resets_submodule_gitlink_in_temp_repo() {
        let upstream = TempRepo::new();
        upstream.write("lib.txt", "v1\n");
        upstream.git(&["add", "lib.txt"]);
        upstream.git(&["commit", "-m", "v1"]);
        let v1 = upstream.git(&["rev-parse", "HEAD"]).trim().to_owned();
        upstream.write("lib.txt", "v2\n");
        upstream.git(&["commit", "-am", "v2"]);
        let v2 = upstream.git(&["rev-parse", "HEAD"]).trim().to_owned();
        upstream.git(&["checkout", "-q", &v1]);

        let superproject = TempRepo::new();
        superproject.write("README.md", "super\n");
        superproject.git(&["add", "README.md"]);
        superproject.git(&["commit", "-m", "init"]);

        let git = GitContext::new(String::new());
        let cancel = AtomicBool::new(false);
        let upstream_url = upstream.0.to_string_lossy().replace('\\', "/");
        let allow_file = ["-c", "protocol.file.allow=always"];

        add_with_prefix(
            &git,
            &superproject.0,
            &allow_file,
            &upstream_url,
            "libs/dep",
            None,
            &cancel,
        )
        .unwrap();
        superproject.git(&["commit", "-m", "add submodule"]);

        let entries = list(&git, &superproject.0).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path, "libs/dep");
        assert_eq!(entries[0].commit, v1);
        assert_eq!(entries[0].status, SubmoduleStatus::Clean);
        assert_eq!(entries[0].url.as_deref(), Some(upstream_url.as_str()));

        // Clone without recursing into submodules so we can test Uninitialized -> init -> update.
        let clone_parent = TempRepo::new();
        let clone_dir = clone_parent.0.join("cloned");
        git::run(
            &git,
            &clone_parent.0,
            &[
                "clone",
                "--no-recurse-submodules",
                superproject.0.to_str().unwrap(),
                clone_dir.to_str().unwrap(),
            ],
        )
        .unwrap();

        let uninit_entries = list(&git, &clone_dir).unwrap();
        assert_eq!(uninit_entries.len(), 1);
        assert_eq!(uninit_entries[0].status, SubmoduleStatus::Uninitialized);

        init(&git, &clone_dir, Some("libs/dep")).unwrap();
        update_with_prefix(
            &git,
            &clone_dir,
            &allow_file,
            Some("libs/dep"),
            false,
            false,
            &cancel,
        )
        .unwrap();
        let updated_entries = list(&git, &clone_dir).unwrap();
        assert_eq!(updated_entries[0].status, SubmoduleStatus::Clean);
        assert_eq!(updated_entries[0].commit, v1);

        // Move submodule checkout to v2 and stage the gitlink change in the superproject.
        let sub_dir = clone_dir.join("libs/dep");
        git::run(&git, &sub_dir, &["fetch", "origin"]).unwrap();
        git::run(&git, &sub_dir, &["checkout", "-q", &v2]).unwrap();
        git::run(&git, &clone_dir, &["add", "libs/dep"]).unwrap();

        // Discard must keep refusing submodules.
        let discard_error = crate::discard::prepare(&git, &clone_dir, "libs/dep").unwrap_err();
        assert!(
            discard_error.contains("submodule"),
            "expected discard to refuse submodule, got: {discard_error}"
        );

        let modified = list(&git, &clone_dir).unwrap();
        assert_eq!(modified[0].commit, v2);

        // Reset gitlink back to HEAD (v1) and verify both index and submodule checkout match v1.
        reset_gitlink(&git, &clone_dir, "libs/dep").unwrap();
        let after_reset = list(&git, &clone_dir).unwrap();
        assert_eq!(after_reset[0].status, SubmoduleStatus::Clean);
        assert_eq!(after_reset[0].commit, v1);
        let sub_head = git::text(git::run(&git, &sub_dir, &["rev-parse", "HEAD"]).unwrap())
            .unwrap()
            .trim()
            .to_owned();
        assert_eq!(sub_head, v1);
    }
}
