//! Ref listing and explicit branch/tag operations, called on background workers.

mod operations;
mod reset_delete;
mod tag_context;
mod undo_last_commit;

#[cfg(test)]
pub(crate) use tag_context::TagHistoryEntry;
pub(crate) use tag_context::{load_tag_suggestion_source, TagSuggestionSource};
pub(crate) use undo_last_commit::{
    preview_undo_last_commit, undo_last_commit, UndoPreview, UndoRetention,
};

pub use self::{
    operations::{
        checkout_commit, checkout_remote, create, local_for_remote, rename, switch, RemoteChoice,
    },
    reset_delete::{
        delete, preview_delete, preview_reset, reset_tag, AdvancedReset, DeletePreview, ResetMode,
        ResetPreview, ResetStrategy,
    },
};
use crate::{
    git::{self, GitContext},
    models::{BranchRef, RefKind, RefSnapshot},
};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const REF_LIMIT: usize = 5_000;

pub fn load(git: &GitContext, root: &Path) -> Result<RefSnapshot, String> {
    let output = git::run(git,
        root,
        &[
            "for-each-ref",
            "--sort=refname",
            "--count=5001",
            "--format=%(refname)%00%(objectname)%00%(upstream)%00%(upstream:remotename)%00%(HEAD)%00%(symref)%00%(upstream:track,nobracket)%00%(creatordate:unix)%00%(if:equals=tag)%(objecttype)%(then)%(contents:subject)%(end)%00",
            "refs/heads/",
            "refs/remotes/",
            "refs/tags/",
        ],
    )?;
    let mut refs = parse(&output)?;
    if let Ok(trees) = crate::repository::worktrees(git, root) {
        mark_other_worktrees(&mut refs, root, &trees);
    }
    let has_head = !git::run(git, root, &["rev-parse", "--revs-only", "HEAD"])?.is_empty();
    let stashes = crate::stash::list(git, root).unwrap_or_default();
    Ok(RefSnapshot {
        refs,
        stashes,
        has_head,
    })
}

pub(crate) use crate::git::is_object_id as is_commit_id;

pub fn read_commit_message(git: &GitContext, root: &Path, oid: &str) -> Result<String, String> {
    if !is_commit_id(oid) {
        return Err("Select a commit before copying its message.".into());
    }
    let output = git::text(
        git::run(
            git,
            root,
            &["log", "-1", "--format=%B", "--end-of-options", oid],
        )
        .map_err(|error| format!("Could not read the commit message.\n{error}"))?,
    )?;
    Ok(output.trim_end_matches(['\r', '\n']).to_owned())
}

pub fn read_tag_message(git: &GitContext, root: &Path, oid: &str) -> Result<String, String> {
    let object = git::run(git, root, &["cat-file", "tag", "--", oid])?;
    let body = object
        .windows(2)
        .position(|window| window == b"\n\n")
        .ok_or("Malformed Git tag object")?
        + 2;
    Ok(String::from_utf8_lossy(&object[body..]).into_owned())
}

pub fn format_tag_patch(
    git: &GitContext,
    root: &Path,
    oid: &str,
    directory: &Path,
) -> Result<PathBuf, String> {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("Cannot prepare the patch export: {error}"))?
        .as_nanos();
    // Generate beside the destination so publishing the complete file can use a single rename.
    let staging = directory.join(format!(".sannygit-patch-{}-{nonce}", std::process::id()));
    let output_directory = staging
        .to_str()
        .ok_or("The selected directory path is not valid UTF-8")?;
    fs::create_dir(&staging).map_err(|error| {
        format!("Cannot create a temporary folder in the selected directory: {error}")
    })?;
    let result = (|| {
        let revision = format!("{oid}^{{commit}}");
        let output = git::text(git::run(
            git,
            root,
            &[
                "format-patch",
                "-1",
                "--no-cover-letter",
                "--no-ext-diff",
                "--output-directory",
                output_directory,
                &revision,
                "--",
            ],
        )?)?;
        let path = output.strip_suffix('\n').unwrap_or(&output);
        let name = Path::new(path).file_name().ok_or(
            "Git did not produce a patch. The tagged commit may be a merge or contain no changes.",
        )?;
        let destination = directory.join(name);
        fs::rename(staging.join(name), &destination)
            .map_err(|error| format!("Cannot save the patch in the selected directory: {error}"))?;
        Ok(destination)
    })();
    let _ = fs::remove_dir_all(&staging);
    result
}

fn parse(bytes: &[u8]) -> Result<Vec<BranchRef>, String> {
    if !bytes.is_empty() && !bytes.ends_with(b"\n") {
        return Err("Truncated Git ref output".into());
    }
    let mut refs = Vec::new();
    let mut upstream_refs = Vec::new();
    let mut seen = HashSet::new();
    for (index, record) in bytes
        .split(|b| *b == b'\n')
        .filter(|r| !r.is_empty())
        .enumerate()
    {
        if index >= REF_LIMIT {
            return Err("Repository exceeds the 5,000-ref display limit".into());
        }
        let record = record
            .strip_suffix(&[0])
            .ok_or("Malformed Git ref record")?;
        let mut parts = record.splitn(9, |b| *b == 0);
        let fields: Vec<_> = parts
            .by_ref()
            .take(8)
            .map(|s| std::str::from_utf8(s).map_err(|_| "Non-UTF-8 ref names are not supported"))
            .collect::<Result<_, _>>()?;
        if fields.len() != 8 {
            return Err("Malformed Git ref record".into());
        }
        let subject = parts.next().ok_or("Malformed Git ref record")?;
        if subject.contains(&0) {
            return Err("Malformed Git ref record".into());
        }
        if !seen.insert(fields[0]) {
            return Err("Duplicate Git ref record".into());
        }
        if !matches!(fields[1].len(), 40 | 64)
            || !fields[1].bytes().all(|c| c.is_ascii_hexdigit())
            || !matches!(fields[4], "*" | " ")
        {
            return Err("Invalid Git ref metadata".into());
        }
        // Hide symbolic aliases such as origin/HEAD; they are not independent branches.
        if !fields[5].is_empty() {
            continue;
        }
        let (kind, name) = if let Some(name) = fields[0].strip_prefix("refs/heads/") {
            (RefKind::Local, name)
        } else if let Some(name) = fields[0].strip_prefix("refs/remotes/") {
            (RefKind::Remote, name)
        } else if let Some(name) = fields[0].strip_prefix("refs/tags/") {
            (RefKind::Tag, name)
        } else {
            return Err("Unexpected ref namespace".into());
        };
        if name.is_empty() {
            return Err("Empty Git ref name".into());
        }
        let tag_subject = if kind == RefKind::Tag {
            let subject = String::from_utf8_lossy(subject);
            let subject = subject.trim();
            (!subject.is_empty()).then(|| subject.to_owned())
        } else {
            None
        };
        upstream_refs.push((!fields[2].is_empty()).then(|| fields[2].to_owned()));
        let created_unix = parse_unix(fields[7])?;
        refs.push(BranchRef {
            tag_subject,
            created_unix,
            name: name.into(),
            full_name: fields[0].into(),
            hash: fields[1].into(),
            upstream: (!fields[2].is_empty()).then(|| {
                fields[2]
                    .strip_prefix("refs/remotes/")
                    .or_else(|| fields[2].strip_prefix("refs/heads/"))
                    .unwrap_or(fields[2])
                    .to_owned()
            }),
            // `.` means the upstream is a local branch, not a remote one. Without
            // a resolved upstream ref there is nothing to show on the row.
            upstream_remote: (!fields[2].is_empty() && !matches!(fields[3], "" | "."))
                .then(|| fields[3].to_owned()),
            upstream_delta: (!fields[2].is_empty())
                .then(|| parse_delta(fields[6]))
                .flatten(),
            upstream_gone: false,
            worktree_path: None,
            current: fields[4] == "*",
            kind,
        });
    }
    mark_missing_upstreams(&mut refs, upstream_refs);
    Ok(refs)
}

fn parse_unix(value: &str) -> Result<i64, String> {
    if value.is_empty() {
        return Ok(0);
    }
    value
        .parse()
        .map_err(|_| "Invalid Git ref metadata".to_owned())
}

/// Newest tag first. Equal timestamps keep the later name first, so `2026.09.28-1`
/// stays above `2026.09.28` when both were created in the same second.
pub(crate) fn compare_tags_newest_first(left: &BranchRef, right: &BranchRef) -> std::cmp::Ordering {
    right
        .created_unix
        .cmp(&left.created_unix)
        .then_with(|| right.name.cmp(&left.name))
}

pub(crate) fn tags_newest_first(refs: &[BranchRef]) -> Vec<String> {
    let mut tags: Vec<_> = refs
        .iter()
        .filter(|reference| reference.kind == RefKind::Tag)
        .collect();
    tags.sort_by(|left, right| compare_tags_newest_first(left, right));
    tags.into_iter().map(|tag| tag.name.clone()).collect()
}

fn parse_delta(track: &str) -> Option<(usize, usize)> {
    let mut counts = (0, 0);
    if !track.is_empty() {
        for part in track.split(", ") {
            let (direction, count) = part.split_once(' ')?;
            match direction {
                "ahead" => counts.0 = count.parse().ok()?,
                "behind" => counts.1 = count.parse().ok()?,
                _ => return None,
            }
        }
    }
    Some(counts)
}

/// A configured upstream counts as gone only when its remote already has loaded
/// remote-tracking refs but the tracked one is absent. A remote with no refs at
/// all was probably never fetched, so its upstream state stays unknown.
fn mark_missing_upstreams(refs: &mut [BranchRef], upstream_refs: Vec<Option<String>>) {
    let mut remotes = HashSet::new();
    let mut loaded = HashSet::new();
    for entry in refs.iter().filter(|entry| entry.kind == RefKind::Remote) {
        loaded.insert(entry.full_name.clone());
        if let Some((remote, _)) = entry
            .full_name
            .strip_prefix("refs/remotes/")
            .and_then(|name| name.split_once('/'))
        {
            remotes.insert(remote.to_owned());
        }
    }
    for (entry, upstream) in refs.iter_mut().zip(upstream_refs) {
        let (Some(upstream), Some(remote)) = (upstream, entry.upstream_remote.as_deref()) else {
            continue;
        };
        entry.upstream_gone = remotes.contains(remote) && !loaded.contains(upstream.as_str());
    }
}

fn mark_other_worktrees(
    refs: &mut [BranchRef],
    root: &Path,
    trees: &[crate::repository::Worktree],
) {
    let root_text = root.to_string_lossy();
    let active_canonical = root.canonicalize().ok();
    for entry in refs
        .iter_mut()
        .filter(|entry| entry.kind == RefKind::Local && !entry.current)
    {
        entry.worktree_path = trees
            .iter()
            .find(|tree| {
                !tree.bare
                    && tree.branch.as_deref() == Some(entry.name.as_str())
                    && !crate::repository::same_path(&tree.path, &root_text)
                    && active_canonical.as_ref().is_none_or(|active| {
                        Path::new(&tree.path).canonicalize().ok().as_ref() != Some(active)
                    })
            })
            .map(|tree| tree.path.clone());
    }
}

/// Lightweight UI validation; Git performs its complete validation when an operation is submitted.
pub fn name_hint(name: &str) -> Option<&'static str> {
    if name.is_empty() {
        Some("Enter a branch name")
    } else if name.len() > 1024 {
        Some("Branch name exceeds the 1 KiB limit")
    } else if name == "HEAD"
        || name.starts_with('-')
        || name.starts_with("refs/")
        || name.contains("@{")
        || name.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        Some("Use a short branch name without whitespace, control characters, refs/ or revision expressions")
    } else {
        None
    }
}

pub fn tag_hint(name: &str, message: &str) -> Option<&'static str> {
    if name.is_empty() {
        Some("Enter a tag name")
    } else if name.len() > 1024 {
        Some("Tag name exceeds the 1 KiB limit")
    } else if name.starts_with('-')
        || name.starts_with("refs/")
        || name.contains("..")
        || name.contains("@{")
        || name.ends_with('.')
        || name
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || "~^:?*[\\".contains(c))
        || name
            .split('/')
            .any(|part| part.is_empty() || part.starts_with('.') || part.ends_with(".lock"))
    {
        Some("Use a valid short tag name without whitespace or revision expressions")
    } else if message.len() > 1024 * 1024 || message.contains('\0') {
        Some("Tag message must be at most 1 MiB and contain no NUL characters")
    } else {
        None
    }
}

/// Creates a tag at the selected commit or HEAD, never replacing an existing tag.
pub fn create_tag(
    git: &GitContext,
    root: &Path,
    name: &str,
    message: &str,
    target: Option<&str>,
) -> Result<(), String> {
    create_tag_with_signing(git, root, name, message, target, false, "")
}

/// Creates a lightweight, annotated, or explicitly signed (`-s` / `-u`) tag.
pub fn create_tag_with_signing(
    git: &GitContext,
    root: &Path,
    name: &str,
    message: &str,
    target: Option<&str>,
    sign: bool,
    signing_key: &str,
) -> Result<(), String> {
    if let Some(reason) = tag_hint(name, message) {
        return Err(reason.into());
    }
    let key = signing_key.trim();
    if sign {
        if message.trim().is_empty() {
            return Err("Signed tags require a tag message.".into());
        }
        if key.starts_with('-') || key.contains(['\n', '\r']) {
            return Err("Invalid signing key identifier.".into());
        }
    }
    git::run(
        git,
        root,
        &["check-ref-format", &format!("refs/tags/{name}")],
    )?;
    let refs = load(git, root)?;
    if !refs.has_head {
        return Err("Create the first commit before creating a tag.".into());
    }
    if refs
        .refs
        .iter()
        .any(|r| r.full_name == format!("refs/tags/{name}"))
    {
        return Err("A tag with this name already exists.".into());
    }
    let commit = match target {
        Some(id) if is_commit_id(id) => {
            let resolved = git::text(git::run(
                git,
                root,
                &[
                    "rev-parse",
                    "--verify",
                    "--end-of-options",
                    &format!("{id}^{{commit}}"),
                ],
            )?)?;
            if !resolved.trim().eq_ignore_ascii_case(id) {
                return Err("The selected object is not a commit.".into());
            }
            id.to_owned()
        }
        Some(_) => return Err("Refresh history to load the full commit id".into()),
        None => git::head_oid(git, root)?,
    };
    if sign {
        let args: Vec<&str> = if key.is_empty() {
            vec![
                "tag",
                "--sign",
                "--file=-",
                "--cleanup=whitespace",
                "--",
                name,
                commit.trim(),
            ]
        } else {
            vec![
                "tag",
                "--local-user",
                key,
                "--file=-",
                "--cleanup=whitespace",
                "--",
                name,
                commit.trim(),
            ]
        };
        git::run_with_input(git, root, &args, Some(message.as_bytes()))
    } else if message.trim().is_empty() {
        // Override tag.gpgSign so an empty message always creates a lightweight tag.
        git::run(
            git,
            root,
            &["-c", "tag.gpgSign=false", "tag", "--", name, commit.trim()],
        )
    } else {
        git::run_with_input(
            git,
            root,
            &[
                "tag",
                "--annotate",
                "--file=-",
                "--cleanup=whitespace",
                "--",
                name,
                commit.trim(),
            ],
            Some(message.as_bytes()),
        )
    }
    .map(|_| ())
}

#[cfg(test)]
mod tests;
