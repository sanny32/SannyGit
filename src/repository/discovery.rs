//! repository discovery implementation.
use super::*;

pub struct SearchResult {
    pub repositories: Vec<Repository>,
    pub limited: bool,
    pub skipped: usize,
}

/// Reads local Git configuration only; never connects to the hosting service.
#[cfg(test)]
pub fn hosting_provider(
    git: &GitContext,
    root: &Path,
) -> Result<Option<crate::clone_source::Provider>, String> {
    hosting_provider_with_servers(git, root, &[])
}

/// Offline repository hosting detection (configured servers, public hosts, and GitLab hostname heuristic).
#[cfg(test)]
pub fn hosting_provider_with_servers(
    git: &GitContext,
    root: &Path,
    servers: &[crate::hosting::HostingServer],
) -> Result<Option<crate::clone_source::Provider>, String> {
    for url in primary_remote_urls(git, root)? {
        if let Some(provider) = crate::hosting::probe::detect_offline(&url, servers) {
            return Ok(Some(provider));
        }
    }
    Ok(None)
}

pub struct HostingDetection {
    pub provider: Option<crate::clone_source::Provider>,
    pub probed_hosts: Vec<(String, crate::hosting::probe::ProbeCacheEntry)>,
}

/// Combined repository hosting detection for icons and recognition:
/// configured servers -> public providers -> offline GitLab hostname heuristic -> cached HTTP probe.
pub fn detect_hosting_with_probe(
    git: &GitContext,
    root: &Path,
    servers: &[crate::hosting::HostingServer],
    probe_cache: &std::collections::HashMap<String, crate::hosting::probe::ProbeCacheEntry>,
) -> Result<HostingDetection, String> {
    let mut probed_hosts = Vec::new();
    for url in primary_remote_urls(git, root)? {
        let (provider, entry) =
            crate::hosting::probe::detect_with_probe(&url, servers, probe_cache);
        if let Some(entry) = entry {
            probed_hosts.push(entry);
        }
        if provider.is_some() {
            return Ok(HostingDetection {
                provider,
                probed_hosts,
            });
        }
    }
    Ok(HostingDetection {
        provider: None,
        probed_hosts,
    })
}

pub(crate) fn hosting_remote_with_servers(
    git: &GitContext,
    root: &Path,
    servers: &[crate::hosting::HostingServer],
) -> Result<Option<(crate::clone_source::Provider, String)>, String> {
    for url in primary_remote_urls(git, root)? {
        if let Some(provider) =
            crate::clone_source::Provider::from_remote_url_with_servers(&url, servers)
        {
            return Ok(Some((provider, url)));
        }
    }
    Ok(None)
}

fn primary_remote_urls(git: &GitContext, root: &Path) -> Result<Vec<String>, String> {
    let names = git::text(git::run(git, root, &["remote"])?)?;
    let mut names: Vec<_> = names.lines().collect();
    names.sort_unstable();
    if names.contains(&"origin") {
        names = vec!["origin"];
    }
    let mut urls = Vec::with_capacity(names.len());
    for name in names {
        if name.is_empty() || name.starts_with('-') || name.chars().any(char::is_control) {
            return Err("Unsupported remote name".into());
        }
        // get-url also applies Git's insteadOf aliases without exposing URLs to the UI.
        let url = git::text(git::run(git, root, &["remote", "get-url", "--", name])?)?;
        urls.push(url.trim().to_owned());
    }
    Ok(urls)
}

pub(super) fn new_destination(path: &Path) -> Result<PathBuf, String> {
    let path = destination_with_existing_parent(path)?;
    if fs::symlink_metadata(&path).is_ok() {
        return Err("Choose a destination that does not exist yet.".into());
    }
    Ok(path)
}

fn destination_with_existing_parent(path: &Path) -> Result<PathBuf, String> {
    let absolute = if path.is_absolute() {
        path.to_owned()
    } else {
        std::env::current_dir()
            .map_err(|e| e.to_string())?
            .join(path)
    };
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
    super::init(git, &path)
}

use super::CloneOptions;

pub fn clone_branches(
    git: &GitContext,
    source: &str,
    disable_ssl_verify: bool,
    trusted_ssl_ca: Option<&(String, String)>,
    cancel: &AtomicBool,
) -> Result<Vec<String>, String> {
    let source = clone_source(source)?;
    let root = std::env::current_dir().map_err(|e| e.to_string())?;
    let ssl_entries = super::git_config::clone_ssl_config_entries(
        git,
        &root,
        &source,
        disable_ssl_verify,
        trusted_ssl_ca,
    );
    let mut args = Vec::with_capacity(8 + ssl_entries.len() * 2);
    for entry in &ssl_entries {
        args.extend(["-c", entry.as_str()]);
    }
    args.extend([
        "ls-remote",
        "--symref",
        "--",
        &source,
        "HEAD",
        "refs/heads/*",
    ]);
    let output = git::run_without_timeout(git, &root, &args, Some(cancel), None)?;
    parse_clone_branches(std::str::from_utf8(&output).map_err(|_| "Non-UTF-8 remote branches")?)
}

pub(super) fn parse_clone_branches(output: &str) -> Result<Vec<String>, String> {
    let mut branches = Vec::new();
    let mut default = None;
    for line in output.lines() {
        if let Some(name) = line
            .strip_prefix("ref: refs/heads/")
            .and_then(|s| s.strip_suffix("\tHEAD"))
        {
            default = Some(name.to_owned());
        } else if let Some((oid, name)) = line.split_once("\trefs/heads/") {
            if !git::is_object_id(oid) || name.is_empty() {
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

pub(super) fn clone_source(source: &str) -> Result<String, String> {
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

#[cfg(test)]
pub fn clone_with_options(
    git: &GitContext,
    source: &str,
    path: &Path,
    options: &CloneOptions,
    cancel: &AtomicBool,
) -> Result<git::Snapshot, String> {
    clone_with_options_and_progress(git, source, path, options, cancel, None)
}

pub fn clone_with_options_and_progress(
    git: &GitContext,
    source: &str,
    path: &Path,
    options: &CloneOptions,
    cancel: &AtomicBool,
    on_progress: Option<std::sync::Arc<dyn Fn(super::CloneProgress) + Send + Sync>>,
) -> Result<git::Snapshot, String> {
    let source = clone_source(source)?;
    let path = destination_with_existing_parent(path)?;
    match fs::symlink_metadata(&path) {
        Ok(metadata) if !metadata.is_dir() => {
            return Err("Choose a destination that does not exist yet.".into());
        }
        Ok(_) => {
            let first_entry = fs::read_dir(&path)
                .and_then(|mut entries| entries.next().transpose())
                .map_err(|error| error.to_string())?;
            if first_entry.is_some() {
                return Err("The destination folder is not empty. Choose an empty folder.".into());
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.to_string()),
    }
    let parent = path.parent().ok_or("Missing parent")?;
    let ssl_entries = super::git_config::clone_ssl_config_entries(
        git,
        parent,
        &source,
        options.disable_ssl_verify,
        options.trusted_ssl_ca.as_ref(),
    );
    let mut args = Vec::new();
    for entry in &ssl_entries {
        // Apply to this clone (including recursive submodules) and persist in local config.
        args.extend(["-c", entry.as_str()]);
    }
    args.extend([
        "clone",
        "--progress",
        if options.include_submodules {
            "--recurse-submodules"
        } else {
            "--no-recurse-submodules"
        },
    ]);
    for entry in &ssl_entries {
        args.extend(["--config", entry.as_str()]);
    }
    if !options.fetch_all {
        args.extend(["--single-branch", "--no-tags"]);
    }
    if !options.branch.is_empty() {
        args.extend(["--branch", &options.branch]);
    }
    args.extend(["--", &source, path.to_str().ok_or("Non-UTF-8 destination")?]);
    if let Some(callback) = on_progress.as_ref() {
        let last = std::sync::Mutex::new(None::<super::CloneProgress>);
        let emit = std::sync::Arc::clone(callback);
        let on_line: std::sync::Arc<dyn Fn(&str) + Send + Sync> =
            std::sync::Arc::new(move |line: &str| {
                let Some(progress) = super::parse_clone_progress_line(line) else {
                    return;
                };
                let mut guard = last
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if guard.as_ref() != Some(&progress) {
                    *guard = Some(progress.clone());
                    drop(guard);
                    emit(progress);
                }
            });
        git::run_without_timeout(git, parent, &args, Some(cancel), Some(on_line))?;
        callback(super::CloneProgress::OpeningRepository);
    } else {
        git::run_without_timeout(git, parent, &args, Some(cancel), None)?;
    }
    let mut snapshot = git::load(git, &path)?;
    // The pending row was created with this destination. Keep that spelling
    // when the clone wrote its own .git there.
    if fs::symlink_metadata(path.join(".git")).is_ok() {
        let requested = path.to_string_lossy();
        if snapshot.repository.path != requested {
            if snapshot.resolved_path.is_empty() {
                snapshot.resolved_path = snapshot.repository.path.clone();
            }
            if let Some(name) = path.file_name() {
                let name = name.to_string_lossy();
                if !name.is_empty() {
                    snapshot.repository.name = name.into_owned();
                }
            }
            snapshot.repository.path = requested.into_owned();
        }
    }
    Ok(snapshot)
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
