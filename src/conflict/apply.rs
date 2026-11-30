//! conflict apply implementation.
use super::*;

pub fn apply(
    git: &GitContext,
    root: &Path,
    path: &str,
    action: Action,
    review: &Review,
    draft: Option<String>,
) -> Result<(), String> {
    let target = discard::safe_path(root, path)?;
    let index = discard::index_entry(git, root, path)?;
    let current = discard::file_state(&target)?;
    let same_draft = matches!((&current.contents, &draft), (discard::Contents::File(bytes), Some(draft)) if bytes == draft.as_bytes());
    if index != review.index || (current != review.file && !(action == Action::Edit && same_draft))
    {
        return Err(
            "The conflict or working copy changed. Reopen Conflict Solver and review it again."
                .into(),
        );
    }
    match action {
        Action::Edit => {
            if review.text.is_none() {
                return Err("The working copy has no editable text.".into());
            }
            let draft = draft.ok_or("Resolve every conflict block before staging.")?;
            if draft.len() > LIMIT || draft.contains('\0') {
                return Err("The result must be text and at most 2 MiB.".into());
            }
            if !parse(&draft, review.marker_size)?.is_empty() {
                return Err("Remove the remaining conflict markers before staging.".into());
            }
            if !same_draft {
                replace_file(&target, draft.as_bytes())?;
            }
            git::run(git, root, &["add", "--", path])?;
        }
        Action::Ours | Action::Theirs => {
            let (stage, option) = if action == Action::Ours {
                (2, "--ours")
            } else {
                (3, "--theirs")
            };
            if review.stages[stage] {
                git::run(git, root, &["checkout", option, "--", path])?;
                git::run(git, root, &["add", "--", path])?;
            } else {
                git::run(git, root, &["rm", "-f", "--", path])?;
            }
        }
        Action::Recreate => {
            if !review.undo.is_empty()
                && git::run(git, root, &["ls-files", "--resolve-undo", "-z", "--", path])?
                    != review.undo
            {
                return Err("Git's conflict versions changed. Review this file again.".into());
            }
            git::run(git, root, &["checkout", "-m", "--", path])?;
        }
    }
    Ok(())
}

fn replace_file(target: &Path, contents: &[u8]) -> Result<(), String> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let permissions = target
        .symlink_metadata()
        .map_err(|error| format!("Cannot inspect selected file: {error}"))?
        .permissions();
    let temporary = target.with_file_name(format!(
        ".sannygit-conflict-{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|error| format!("Cannot create a temporary file for the resolution: {error}"))?;
    let written = file
        .write_all(contents)
        .and_then(|()| file.set_permissions(permissions));
    drop(file);
    let result = written.and_then(|()| fs::rename(&temporary, target));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result.map_err(|error| format!("Cannot save the resolved file: {error}"))
}
