//! Rewrite commit objects while leaving the index and working tree untouched.
use super::{
    head_branch_name, head_oid, is_object_id, require_no_operation, run, run_with_input, text,
    validate_message, GitContext,
};
use std::{collections::HashMap, path::Path};

pub(crate) const PUSHED_COMMIT: &str = "This commit has already been pushed. To edit it, enable Allow modifying pushed commits in Preferences → Remote.";

pub(crate) fn check_published(
    git: &GitContext,
    root: &Path,
    target: &str,
    allow_pushed: bool,
) -> Result<(), String> {
    if !is_object_id(target) {
        return Err("Select a valid commit before editing its message.".into());
    }
    if !allow_pushed
        && !run(
            git,
            root,
            &[
                "--no-replace-objects",
                "for-each-ref",
                "--contains",
                target,
                "--count=1",
                "--format=%(refname)",
                "refs/remotes/",
            ],
        )?
        .is_empty()
    {
        return Err(PUSHED_COMMIT.into());
    }
    Ok(())
}

pub(crate) fn execute(
    git: &GitContext,
    root: &Path,
    branch: &str,
    head: &str,
    target: &str,
    message: &str,
    allow_pushed: bool,
) -> Result<(), String> {
    validate_message(message)?;
    if !is_object_id(head) || !is_object_id(target) {
        return Err("Select a valid commit before editing its message.".into());
    }
    require_no_operation(git, root)?;
    if head_branch_name(git, root)?.as_deref() != Some(branch) || head_oid(git, root)? != head {
        return Err("The current branch or HEAD changed. Reopen Edit Message to retry.".into());
    }

    let ancestry = text(run(
        git,
        root,
        &[
            "--no-replace-objects",
            "rev-list",
            "--reverse",
            "--topo-order",
            "--ancestry-path",
            &format!("{target}..{head}"),
        ],
    )?)?;
    if head != target && ancestry.lines().last() != Some(head) {
        return Err("Select a commit reachable from the current branch.".into());
    }

    check_published(git, root, target, allow_pushed)?;
    let mut rewritten = HashMap::new();
    for oid in std::iter::once(target).chain(ancestry.lines()) {
        let object = run(
            git,
            root,
            &["--no-replace-objects", "cat-file", "commit", oid],
        )?;
        let updated = rewrite_object(&object, &rewritten, (oid == target).then_some(message))?;
        let new_oid = text(run_with_input(
            git,
            root,
            &["hash-object", "-t", "commit", "-w", "--stdin"],
            Some(&updated),
        )?)?;
        rewritten.insert(oid.to_owned(), new_oid.trim().to_owned());
    }

    require_no_operation(git, root)?;
    if head_branch_name(git, root)?.as_deref() != Some(branch) {
        return Err("The current branch or HEAD changed. Reopen Edit Message to retry.".into());
    }
    check_published(git, root, target, allow_pushed)?;
    // Target the reviewed branch even if HEAD moves between commands. Git
    // checks the reviewed tip under the ref lock before publishing the rewrite.
    run(
        git,
        root,
        &[
            "update-ref",
            "--no-deref",
            "-m",
            "edit commit message",
            &format!("refs/heads/{branch}"),
            &rewritten[head],
            head,
        ],
    )
    .map(|_| ())
}

fn rewrite_object(
    object: &[u8],
    rewritten: &HashMap<String, String>,
    message: Option<&str>,
) -> Result<Vec<u8>, String> {
    let separator = object
        .windows(2)
        .position(|bytes| bytes == b"\n\n")
        .ok_or("Invalid commit object.")?;
    let mut updated = Vec::with_capacity(object.len());
    let mut skip = false;
    let mut changed_parent = false;
    let mut rewrites_tagged_parent = false;
    for line in object[..separator].split(|byte| *byte == b'\n') {
        if !line.starts_with(b" ") {
            // Signatures certify the original commit bytes. Edited messages
            // use UTF-8, while descendants retain their original encoding.
            skip = line.starts_with(b"gpgsig ")
                || line.starts_with(b"gpgsig-sha256 ")
                || (message.is_some() && line.starts_with(b"encoding "));
            rewrites_tagged_parent |= line
                .strip_prefix(b"mergetag object ")
                .and_then(|oid| std::str::from_utf8(oid).ok())
                .is_some_and(|oid| rewritten.contains_key(oid));
        }
        if skip {
            continue;
        }
        if let Some(replacement) = line
            .strip_prefix(b"parent ")
            .and_then(|oid| std::str::from_utf8(oid).ok())
            .and_then(|oid| rewritten.get(oid))
        {
            updated.extend_from_slice(b"parent ");
            updated.extend_from_slice(replacement.as_bytes());
            changed_parent = true;
        } else {
            updated.extend_from_slice(line);
        }
        updated.push(b'\n');
    }
    if message.is_none() && !changed_parent {
        return Err("The selected history could not be rewritten safely.".into());
    }
    if rewrites_tagged_parent {
        return Err("Editing would rewrite a parent certified by a merge tag.".into());
    }
    updated.push(b'\n');
    if let Some(message) = message {
        updated.extend_from_slice(message.as_bytes());
        if !message.ends_with('\n') {
            updated.push(b'\n');
        }
    } else {
        updated.extend_from_slice(&object[separator + 2..]);
    }
    Ok(updated)
}

#[cfg(test)]
mod tests;
