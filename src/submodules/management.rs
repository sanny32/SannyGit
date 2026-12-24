use super::*;

pub fn add_registered(
    git: &GitContext,
    root: &Path,
    source: &str,
    path: &str,
    registered_url: &str,
    local: bool,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let registered_url = validate_url(registered_url)?;
    let path = validate_relative_path(path)?;
    let source = validate_url(source)?;
    if local && !Path::new(source).is_absolute() {
        return Err("Select an absolute local repository path.".into());
    }
    let prefix: &[&str] = if local {
        &["-c", "protocol.file.allow=always"]
    } else {
        &[]
    };
    add_with_prefix(git, root, prefix, source, &path, None, cancel)?;
    if source != registered_url {
        let section = section_for_path(git, root, &path)?;
        git::run(
            git,
            root,
            &[
                "config",
                "--file",
                ".gitmodules",
                &format!("{section}.url"),
                registered_url,
            ],
        )?;
        git::run(git, root, &["add", "--", ".gitmodules"])?;
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManagementAction {
    Synchronize,
    Deinit,
    Unregister,
    Deactivate,
    Activate,
}

pub fn manage(
    git: &GitContext,
    root: &Path,
    path: &str,
    action: ManagementAction,
    recursive: bool,
) -> Result<(), String> {
    let path = validate_relative_path(path)?;
    if !gitlink_paths(git, root)?.contains(&path) {
        return Err("Select a registered submodule.".into());
    }
    let mut args = vec!["--literal-pathspecs", "submodule"];
    match action {
        ManagementAction::Synchronize => {
            args.push("sync");
            if recursive {
                args.push("--recursive");
            }
        }
        ManagementAction::Deinit => args.push("deinit"),
        ManagementAction::Unregister => return unregister(git, root, &path),
        ManagementAction::Deactivate | ManagementAction::Activate => {
            let section = section_for_path(git, root, &path)?;
            return git::run(
                git,
                root,
                &[
                    "config",
                    "--local",
                    &format!("{section}.active"),
                    if action == ManagementAction::Activate {
                        "true"
                    } else {
                        "false"
                    },
                ],
            )
            .map(|_| ());
        }
    }
    args.extend(["--", &path]);
    // Deinit deletes the work tree and can outlast the short local-command budget.
    // The submodule workflow shows Cancel, and the worker context carries that flag.
    if action == ManagementAction::Deinit {
        git::run_without_timeout(git, root, &args, None, None).map(|_| ())
    } else {
        git::run(git, root, &args).map(|_| ())
    }
}

fn section_for_path(git: &GitContext, root: &Path, path: &str) -> Result<String, String> {
    let bytes = git::run(
        git,
        root,
        &["config", "--file", ".gitmodules", "--list", "-z"],
    )?;
    bytes
        .split(|b| *b == 0)
        .find_map(|record| {
            let text = std::str::from_utf8(record).ok()?;
            let (key, value) = text.split_once('\n')?;
            if value != path {
                return None;
            }
            key.strip_suffix(".path")
                .filter(|key| key.starts_with("submodule."))
                .map(str::to_owned)
        })
        .ok_or_else(|| "Submodule metadata is missing.".into())
}

fn unregister(git: &GitContext, root: &Path, path: &str) -> Result<(), String> {
    // Never stage unrelated edits to the shared metadata file.
    let changed = git::run(
        git,
        root,
        &["status", "--porcelain=v1", "--", ".gitmodules"],
    )?;
    if !changed.is_empty() {
        return Err(
            "Commit or discard changes to .gitmodules before unregistering a submodule.".into(),
        );
    }
    let bytes = git::run(
        git,
        root,
        &["config", "--file", ".gitmodules", "--list", "-z"],
    )?;
    let section = bytes
        .split(|b| *b == 0)
        .find_map(|record| {
            let text = std::str::from_utf8(record).ok()?;
            let (key, value) = text.split_once('\n')?;
            (value == path)
                .then(|| key.strip_suffix(".path"))
                .flatten()
                .filter(|key| key.starts_with("submodule."))
                .map(str::to_owned)
        })
        .ok_or("Submodule metadata is missing.")?;
    git::run(
        git,
        root,
        &[
            "--literal-pathspecs",
            "rm",
            "--cached",
            "--dry-run",
            "--",
            path,
        ],
    )?;
    git::run(
        git,
        root,
        &[
            "config",
            "--file",
            ".gitmodules",
            "--remove-section",
            &section,
        ],
    )?;
    git::run(git, root, &["update-index", "--force-remove", "--", path])?;
    git::run(git, root, &["add", "--", ".gitmodules"])?;
    Ok(())
}
