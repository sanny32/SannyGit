//! remotes tag actions implementation.
use super::*;

#[derive(Clone, PartialEq, Eq)]
pub struct TagPushPreview {
    pub full_name: String,
    pub oid: String,
    pub remote: String,
    pub endpoint_display: String,
    pub(super) endpoint: String,
    pub(super) config: crate::remote_config::Snapshot,
}

pub fn preview_tag_push(
    git: &GitContext,
    root: &Path,
    full_name: &str,
    remote: &str,
) -> Result<TagPushPreview, String> {
    let refs = branches::load(git, root)?;
    let tag = refs
        .refs
        .iter()
        .find(|entry| entry.kind == RefKind::Tag && entry.full_name == full_name)
        .ok_or("Select an existing tag and reload details.")?;
    if let Some(reason) = branches::tag_hint(&tag.name, "") {
        return Err(reason.into());
    }
    let (endpoint, config) = crate::remote_config::push_endpoint(git, root, remote)?;
    Ok(TagPushPreview {
        full_name: tag.full_name.clone(),
        oid: tag.hash.clone(),
        remote: remote.into(),
        endpoint_display: crate::remote_config::redact_url(&endpoint),
        endpoint,
        config,
    })
}

pub fn create_and_push_tag(
    git: &GitContext,
    root: &Path,
    name: &str,
    message: &str,
    target: Option<&str>,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let state = load(git, root)?;
    let remote = state
        .upstream_or_origin()
        .ok_or("Cannot push the tag. Configure an upstream for the current branch or add a remote named origin.")?;
    let (_, config) = crate::remote_config::push_endpoint(git, root, remote)?;
    branches::create_tag(git, root, name, message, target)?;
    (|| {
        let tag = preview_tag_push(git, root, &format!("refs/tags/{name}"), remote)?;
        if tag.config != config {
            return Err("Remote configuration changed during tag creation.".into());
        }
        push_tag(git, root, &tag, cancel)
    })()
    .map_err(|error| format!("Tag {name} was created locally, but push to {remote} failed. To retry, use Push Selected Tag.\n{error}"))
}

pub fn push_tag(
    git: &GitContext,
    root: &Path,
    expected: &TagPushPreview,
    cancel: &AtomicBool,
) -> Result<(), String> {
    if preview_tag_push(git, root, &expected.full_name, &expected.remote)? != *expected {
        return Err(
            "The tag or remote configuration changed after review. Reload and confirm again."
                .into(),
        );
    }
    git::run_controlled(
        git,
        root,
        &[
            "push",
            "--porcelain",
            "--no-force",
            "--no-mirror",
            "--no-follow-tags",
            "--recurse-submodules=no",
            "--",
            &expected.endpoint,
            &format!("{}:{}", expected.oid, expected.full_name),
        ],
        Duration::from_secs(600),
        Some(cancel),
    )
    .map(|_| ())
}

#[derive(Clone)]
pub struct TagDeletePreview {
    pub(super) full_name: String,
    pub(super) oid: String,
    pub remotes: Vec<String>,
    pub(super) config: crate::remote_config::Snapshot,
}

pub fn preview_tag_delete(
    git: &GitContext,
    root: &Path,
    full_name: &str,
) -> Result<TagDeletePreview, String> {
    let refs = branches::load(git, root)?;
    let tag = refs
        .refs
        .iter()
        .find(|entry| entry.kind == RefKind::Tag && entry.full_name == full_name)
        .ok_or("The selected tag no longer exists. Refresh branches and tags.")?;
    let config = crate::remote_config::load(git, root)?;
    Ok(TagDeletePreview {
        full_name: tag.full_name.clone(),
        oid: tag.hash.clone(),
        remotes: config
            .entries
            .iter()
            .map(|remote| remote.name.clone())
            .collect(),
        config,
    })
}

fn check_tag_delete(
    git: &GitContext,
    root: &Path,
    expected: &TagDeletePreview,
) -> Result<(), String> {
    if !branches::load(git, root)?.refs.iter().any(|tag| {
        tag.kind == RefKind::Tag && tag.full_name == expected.full_name && tag.hash == expected.oid
    }) {
        return Err("The local tag changed after review. Reload details and confirm again.".into());
    }
    Ok(())
}

pub fn delete_tag(
    git: &GitContext,
    root: &Path,
    expected: &TagDeletePreview,
    also_remote: bool,
    cancel: &AtomicBool,
) -> Result<(), String> {
    check_tag_delete(git, root, expected)?;
    let mut removed = 0;
    let result = (|| {
        if also_remote {
            let config = crate::remote_config::load(git, root)?;
            if config != expected.config {
                return Err("The remote configuration changed after review. Reload details and confirm again.".into());
            }
            let mut destinations = Vec::new();
            for remote in &expected.remotes {
                let endpoint = config.push_endpoint(git, root, remote)?;
                let listed = git::text(git::run_controlled(
                    git,
                    root,
                    &["ls-remote", "--refs", "--", &endpoint, &expected.full_name],
                    Duration::from_secs(60),
                    Some(cancel),
                )?)?;
                let advertised = listed
                    .lines()
                    .filter_map(|line| line.split_once('\t'))
                    .find(|(_, reference)| *reference == expected.full_name);
                let Some((oid, _)) = advertised else {
                    continue;
                };
                if oid != expected.oid {
                    return Err(format!(
                        "Remote '{remote}' has a different object for this tag. Its tag was kept."
                    ));
                }
                if !destinations
                    .iter()
                    .any(|(_, existing)| existing == &endpoint)
                {
                    destinations.push((remote, endpoint));
                }
            }
            for (remote, endpoint) in destinations {
                check_tag_delete(git, root, expected)?;
                if crate::remote_config::load(git, root)? != expected.config {
                    return Err("The remote configuration changed after review. Reload details and confirm again.".into());
                }
                git::run_controlled(
                    git,
                    root,
                    &[
                        "push",
                        "--porcelain",
                        "--no-mirror",
                        "--no-follow-tags",
                        "--recurse-submodules=no",
                        &format!("--force-with-lease={}:{}", expected.full_name, expected.oid),
                        "--",
                        &endpoint,
                        &format!(":{}", expected.full_name),
                    ],
                    Duration::from_secs(600),
                    Some(cancel),
                )
                .map_err(|error| {
                    format!("Could not delete the tag from remote '{remote}'.\n{error}")
                })?;
                removed += 1;
            }
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                return Err("Tag deletion cancelled.".into());
            }
        }
        git::run(
            git,
            root,
            &[
                "update-ref",
                "--no-deref",
                "-d",
                &expected.full_name,
                &expected.oid,
            ],
        )
        .map(|_| ())
    })();
    result.map_err(|error| {
        if removed == 0 {
            error
        } else {
            format!("The tag was deleted from {removed} remote destination(s). Local deletion did not complete.\n{error}")
        }
    })
}
