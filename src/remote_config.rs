//! Local remote configuration and credential-free URL validation.
//! Raw legacy values stay private; only redacted summaries reach rendering code.
use crate::git;
use crate::git::GitContext;
use std::path::Path;

const REMOTE_LIMIT: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remote {
    pub name: String,
    pub fetch_display: String,
    pub push_display: String,
    pub edit_url: String,
    pub edit_push_url: String,
    pub can_edit: bool,
    pub can_rename: bool,
    pub can_remove: bool,
    pub note: String,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub entries: Vec<Remote>,
    local: Vec<(String, String)>,
    effective: Vec<(String, String)>,
}

impl Snapshot {
    pub fn has_standard_branch_fetch(&self, remote: &str) -> bool {
        let standard = format!("refs/heads/*:refs/remotes/{remote}/*");
        matches!(
            values(&self.effective, &format!("remote.{remote}.fetch")).as_slice(),
            [refspec] if refspec.strip_prefix('+').unwrap_or(refspec) == standard
        )
    }

    pub fn fetch_refspecs(&self, remote: &str) -> Vec<String> {
        let mut specs = Vec::new();
        for value in values(&self.effective, &format!("remote.{remote}.fetch")) {
            if value.is_empty() {
                specs.clear();
            } else {
                specs.push(value.to_owned());
            }
        }
        specs
    }
}

#[derive(Clone)]
pub enum Change {
    Add {
        name: String,
        url: String,
        push_url: String,
    },
    Update {
        name: String,
        url: String,
        push_url: String,
    },
    Rename {
        name: String,
        new_name: String,
    },
    Remove {
        name: String,
    },
}

pub fn name_hint(name: &str) -> Option<&'static str> {
    if name.is_empty()
        || name.len() > 256
        || name.starts_with('-')
        || name.starts_with('.')
        || name
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || "~^:?*[\\".contains(c))
        || name.contains("..")
        || name.contains("@{")
        || name.ends_with('/')
    {
        Some("Use a short remote name without whitespace, options or revision expressions")
    } else {
        None
    }
}

pub fn url_hint(value: &str) -> Option<&'static str> {
    if value.is_empty()
        || value.len() > 4096
        || value != value.trim()
        || value.starts_with('-')
        || value.chars().any(char::is_control)
    {
        return Some("Enter a URL or path without leading/trailing whitespace, control characters or options");
    }
    if value.contains("://") {
        let Ok(url) = reqwest::Url::parse(value) else {
            return Some("Enter a valid Git URL");
        };
        if !matches!(url.scheme(), "https" | "http" | "ssh" | "git" | "file") {
            return Some("Use HTTP(S), SSH, Git, file URLs or local paths; transport helpers are not supported");
        }
        if url.password().is_some()
            || (!url.username().is_empty() && url.scheme() != "ssh")
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return Some("Do not embed credentials, query parameters or fragments; use Git credential helpers and SSH configuration");
        }
        if url.host_str().is_some_and(|host| host.starts_with('-')) {
            return Some("Use a valid host name");
        }
        if url.scheme() != "file" && url.host_str().is_none() {
            return Some("The URL needs a host");
        }
        if url.scheme() == "file" && url.host_str().is_some_and(|host| host != "localhost") {
            return Some("Use a local file URL or a native local path");
        }
        return None;
    }
    if value.contains("::") {
        return Some("Git transport helpers are not supported");
    }
    // A native Windows drive is a path, not SCP syntax.
    let drive = value.as_bytes().get(1) == Some(&b':')
        && value
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphabetic);
    if !drive {
        if let Some((authority, path)) = value.split_once(':') {
            if !authority.contains(['/', '\\']) {
                let host = authority.rsplit('@').next().unwrap_or_default();
                if host.starts_with('-')
                    || host.chars().any(|c| ";&|`$<>!".contains(c))
                    || authority.is_empty()
                    || path.is_empty()
                    || path.contains('@')
                    || authority.chars().any(char::is_whitespace)
                    || authority.matches('@').count() > 1
                    || authority.starts_with('@')
                    || authority.ends_with('@')
                {
                    return Some("Enter a valid SCP-style SSH address without passwords");
                }
            }
        }
    }
    None
}

pub fn redact_url(value: &str) -> String {
    if value.chars().any(char::is_control) {
        return "[unsupported URL hidden]".into();
    }
    if value.contains("://") {
        let Ok(mut url) = reqwest::Url::parse(value) else {
            return "[unsupported URL hidden]".into();
        };
        if !matches!(url.scheme(), "https" | "http" | "ssh" | "git" | "file") {
            return "[unsupported URL hidden]".into();
        }
        let secret =
            url.password().is_some() || (!url.username().is_empty() && url.scheme() != "ssh");
        if secret {
            let _ = url.set_username("");
            let _ = url.set_password(None);
        }
        let hidden = secret || url.query().is_some() || url.fragment().is_some();
        url.set_query(None);
        url.set_fragment(None);
        return format!(
            "{url}{}",
            if hidden {
                " [credentials/parameters hidden]"
            } else {
                ""
            }
        );
    }
    if url_hint(value).is_some() {
        "[unsupported URL hidden]".into()
    } else {
        value.into()
    }
}

fn records(bytes: &[u8]) -> Result<Vec<(String, String)>, String> {
    if !bytes.is_empty() && !bytes.ends_with(&[0]) {
        return Err("Truncated Git configuration output".into());
    }
    let mut result = Vec::new();
    for record in bytes
        .split(|byte| *byte == 0)
        .filter(|record| !record.is_empty())
    {
        let split = record
            .iter()
            .position(|byte| *byte == b'\n')
            .unwrap_or(record.len());
        let key = std::str::from_utf8(&record[..split])
            .map_err(|_| "Unsupported Git configuration key")?;
        if !(key.starts_with("remote.") || key.starts_with("url.")) {
            continue;
        }
        let value = if split < record.len() {
            &record[split + 1..]
        } else {
            b""
        };
        let value = std::str::from_utf8(value)
            .map_err(|_| "Non-UTF-8 remote configuration is not supported")?;
        result.push((key.into(), value.into()));
    }
    Ok(result)
}

fn remote_records(records: &[(String, String)], name: &str) -> Vec<(String, String)> {
    records
        .iter()
        .filter(|(key, _)| {
            key.strip_prefix("remote.")
                .and_then(|key| key.rsplit_once('.'))
                .is_some_and(|(remote, _)| remote == name)
        })
        .cloned()
        .collect()
}

fn values<'a>(records: &'a [(String, String)], key: &str) -> Vec<&'a str> {
    records
        .iter()
        .filter(|(name, _)| name == key)
        .map(|(_, value)| value.as_str())
        .collect()
}

pub fn load(git: &GitContext, root: &Path) -> Result<Snapshot, String> {
    let local = records(&git::run(
        git,
        root,
        &["config", "--local", "--no-includes", "--null", "--list"],
    )?)?;
    let effective = records(&git::run(git, root, &["config", "--null", "--list"])?)?;
    let mut names: Vec<_> = effective
        .iter()
        .filter_map(|(key, _)| {
            key.strip_prefix("remote.")?
                .rsplit_once('.')
                .map(|(name, _)| name.to_owned())
        })
        .collect();
    names.sort();
    names.dedup();
    if names.len() > REMOTE_LIMIT {
        return Err("Remote list exceeds the 100-entry limit".into());
    }
    let mut entries = Vec::new();
    for name in names {
        if name_hint(&name).is_some() {
            return Err(
                "Unsupported remote name; edit Git configuration outside this dialog.".into(),
            );
        }
        let owned = remote_records(&local, &name) == remote_records(&effective, &name);
        let fetch = values(&effective, &format!("remote.{name}.url"));
        let push = values(&effective, &format!("remote.{name}.pushurl"));
        let specs = values(&effective, &format!("remote.{name}.fetch"));
        let default_spec = format!("+refs/heads/*:refs/remotes/{name}/*");
        let safe_remove = specs.iter().all(|spec| *spec == default_spec);
        let can_edit = owned && fetch.len() == 1 && push.len() <= 1;
        let can_rename = owned;
        let can_remove = owned && safe_remove;
        let note = if !owned {
            "Remote uses inherited, included or worktree-specific settings; edit its source file."
        } else if fetch.len() != 1 || push.len() > 1 {
            "Multiple or missing URLs: edit the Git configuration to simplify them before using this editor."
        } else if fetch.iter().chain(&push).any(|url| url_hint(url).is_some()) {
            "Existing URL has credentials or unsupported syntax; enter new credential-free URLs to replace it."
        } else if !safe_remove {
            "Custom fetch destinations: removal is disabled to protect other refs."
        } else {
            "Empty push URL uses the fetch URL. Removal also removes cached remote-tracking refs and local upstream settings."
        };
        entries.push(Remote {
            name: name.clone(),
            fetch_display: fetch
                .iter()
                .map(|url| redact_url(url))
                .collect::<Vec<_>>()
                .join("; "),
            push_display: if push.is_empty() {
                "Same as fetch".into()
            } else {
                push.iter()
                    .map(|url| redact_url(url))
                    .collect::<Vec<_>>()
                    .join("; ")
            },
            edit_url: fetch
                .first()
                .filter(|url| url_hint(url).is_none())
                .map(|url| (*url).to_owned())
                .unwrap_or_default(),
            edit_push_url: push
                .first()
                .filter(|url| url_hint(url).is_none())
                .map(|url| (*url).to_owned())
                .unwrap_or_default(),
            can_edit,
            can_rename,
            can_remove,
            note: note.into(),
        });
    }
    Ok(Snapshot {
        entries,
        local,
        effective,
    })
}

pub fn change(
    git: &GitContext,
    root: &Path,
    expected: &Snapshot,
    change: &Change,
) -> Result<(), String> {
    if load(git, root)? != *expected {
        return Err(
            "Remote configuration changed after loading. Reload before editing or removing it."
                .into(),
        );
    }
    let (name, urls) = match change {
        Change::Add {
            name,
            url,
            push_url,
        }
        | Change::Update {
            name,
            url,
            push_url,
        } => (name, Some((url, push_url))),
        Change::Rename { name, .. } | Change::Remove { name } => (name, None),
    };
    if let Some(reason) = name_hint(name) {
        return Err(reason.into());
    }
    git::run(
        git,
        root,
        &[
            "check-ref-format",
            &format!("refs/remotes/{name}/validation"),
        ],
    )?;
    if let Some((url, push)) = urls {
        if let Some(reason) =
            url_hint(url).or_else(|| (!push.is_empty()).then(|| url_hint(push)).flatten())
        {
            return Err(reason.into());
        }
    }
    let existing = expected.entries.iter().find(|entry| entry.name == *name);
    match change {
        Change::Add { url, push_url, .. } => {
            if existing.is_some() {
                return Err("A remote with this name already exists.".into());
            }
            git::run(git, root, &["remote", "add", "--", name, url])?;
            if !push_url.is_empty() {
                git::run(git, root, &["config", "--local", "--replace-all", &format!("remote.{name}.pushurl"), push_url])
                    .map_err(|_| "Remote added, but its push URL could not be set. Reload and inspect its configuration before retrying.".to_owned())?;
            }
        }
        Change::Update { url, push_url, .. } => {
            if !existing.is_some_and(|entry| entry.can_edit) {
                return Err(
                    "This remote cannot be edited safely here. Use Edit Git Config.".into(),
                );
            }
            git::run(git, root, &["remote", "set-url", "--", name, url])?;
            if !push_url.is_empty() {
                git::run(git, root, &["config", "--local", "--replace-all", &format!("remote.{name}.pushurl"), push_url])
                    .map_err(|_| "Fetch URL updated, but push URL update failed. Reload and inspect the remote before retrying.".to_owned())?;
            } else if !values(&expected.local, &format!("remote.{name}.pushurl")).is_empty() {
                git::run(git, root, &["config", "--local", "--unset-all", &format!("remote.{name}.pushurl")])
                    .map_err(|_| "Fetch URL updated, but the old push URL could not be removed. Reload before retrying.".to_owned())?;
            }
        }
        Change::Rename { new_name, .. } => {
            if !existing.is_some_and(|entry| entry.can_rename) {
                return Err(
                    "This remote cannot be renamed safely here. Use Edit Git Config.".into(),
                );
            }
            if let Some(reason) = name_hint(new_name) {
                return Err(reason.into());
            }
            if new_name == name {
                return Err("Enter a different remote name.".into());
            }
            git::run(
                git,
                root,
                &[
                    "check-ref-format",
                    &format!("refs/remotes/{new_name}/validation"),
                ],
            )?;
            if expected.entries.iter().any(|entry| entry.name == *new_name) {
                return Err("A remote with this name already exists.".into());
            }
            git::run(git, root, &["remote", "rename", "--", name, new_name])?;
        }
        Change::Remove { .. } => {
            if !existing.is_some_and(|entry| entry.can_remove) {
                return Err("Remote removal is disabled for inherited settings or custom fetch destinations.".into());
            }
            git::run(git, root, &["remote", "remove", "--", name])?;
        }
    }
    Ok(())
}

impl Snapshot {
    /// Resolve one push URL from this snapshot. Callers that already compared
    /// the snapshot skip a second full config read.
    pub fn push_endpoint(
        &self,
        git: &GitContext,
        root: &Path,
        name: &str,
    ) -> Result<String, String> {
        if !self.entries.iter().any(|entry| entry.name == name) {
            return Err("Choose a configured remote.".into());
        }
        if !values(&self.effective, &format!("remote.{name}.vcs")).is_empty() {
            return Err("Custom remote helpers are not supported for reviewed pushes.".into());
        }
        let output = git::text(git::run(
            git,
            root,
            &["remote", "get-url", "--push", "--all", "--", name],
        )?)?;
        let urls: Vec<_> = output
            .strip_suffix('\n')
            .unwrap_or(&output)
            .split('\n')
            .collect();
        if urls.len() != 1 {
            return Err(
                "Push requires exactly one push URL; multiple destinations are not supported."
                    .into(),
            );
        }
        let url = urls[0];
        if url_hint(url).is_some() {
            return Err("Push URL contains credentials or unsupported syntax. Use Git credential helpers and a supported URL before pushing.".into());
        }
        let drive = url.as_bytes().get(1) == Some(&b':')
            && url.as_bytes().first().is_some_and(u8::is_ascii_alphabetic);
        let scp = !drive
            && url
                .split_once(':')
                .is_some_and(|(authority, _)| !authority.contains(['/', '\\']));
        if url.contains("://") || scp {
            Ok(url.to_owned())
        } else {
            let path = root.join(url);
            reqwest::Url::from_file_path(path)
                .map(|url| url.to_string())
                .map_err(|_| "Cannot convert the local push path to a file URL".to_owned())
        }
    }
}

/// Resolve one actual push endpoint; reject fan-out and unsafe/custom transports.
pub fn push_endpoint(
    git: &GitContext,
    root: &Path,
    name: &str,
) -> Result<(String, Snapshot), String> {
    let snapshot = load(git, root)?;
    let endpoint = snapshot.push_endpoint(git, root, name)?;
    Ok((endpoint, snapshot))
}

#[cfg(test)]
mod tests;
