//! Rewrite commit author metadata while leaving the index and working tree untouched.
use super::{
    check_published, head_branch_name, head_oid, is_object_id, require_no_operation, run,
    run_with_input, text, GitContext,
};
use std::{collections::HashMap, path::Path};

pub(crate) fn validate_author(name: &str, email: &str) -> Result<(String, String), String> {
    let name = name.trim();
    let email = email.trim();
    if name.is_empty() {
        return Err("Enter an author name before saving.".into());
    }
    if email.is_empty() {
        return Err("Enter an author email before saving.".into());
    }
    let bad = |value: &str| {
        value
            .chars()
            .any(|ch| matches!(ch, '\r' | '\n' | '<' | '>'))
    };
    if bad(name) {
        return Err("Author name cannot contain line breaks or '<' / '>'.".into());
    }
    if bad(email) {
        return Err("Author email cannot contain line breaks or '<' / '>'.".into());
    }
    Ok((name.to_owned(), email.to_owned()))
}

pub(crate) fn read_author(
    git: &GitContext,
    root: &Path,
    commit: &str,
) -> Result<(String, String), String> {
    if !is_object_id(commit) {
        return Err("Select a valid commit before editing its author.".into());
    }
    let raw = text(run(
        git,
        root,
        &["show", "-s", "--format=%an%n%ae", commit],
    )?)?;
    let mut lines = raw.lines();
    let name = lines.next().unwrap_or_default().trim().to_owned();
    let email = lines.next().unwrap_or_default().trim().to_owned();
    Ok((name, email))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn execute(
    git: &GitContext,
    root: &Path,
    branch: &str,
    head: &str,
    target: &str,
    name: &str,
    email: &str,
    allow_pushed: bool,
) -> Result<(), String> {
    let (name, email) = validate_author(name, email)?;
    if !is_object_id(head) || !is_object_id(target) {
        return Err("Select a valid commit before editing its author.".into());
    }
    require_no_operation(git, root)?;
    if head_branch_name(git, root)?.as_deref() != Some(branch) || head_oid(git, root)? != head {
        return Err("The current branch or HEAD changed. Reopen Edit Author to retry.".into());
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
        let author = (oid == target).then_some((name.as_str(), email.as_str()));
        let updated = rewrite_object(&object, &rewritten, author)?;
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
        return Err("The current branch or HEAD changed. Reopen Edit Author to retry.".into());
    }
    check_published(git, root, target, allow_pushed)?;
    run(
        git,
        root,
        &[
            "update-ref",
            "--no-deref",
            "-m",
            "edit commit author",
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
    new_author: Option<(&str, &str)>,
) -> Result<Vec<u8>, String> {
    let separator = object
        .windows(2)
        .position(|bytes| bytes == b"\n\n")
        .ok_or("Invalid commit object.")?;
    let mut updated = Vec::with_capacity(object.len() + 64);
    let mut skip = false;
    let mut changed_parent = false;
    let mut changed_author = false;
    let mut rewrites_tagged_parent = false;
    for line in object[..separator].split(|byte| *byte == b'\n') {
        if !line.starts_with(b" ") {
            skip = line.starts_with(b"gpgsig ") || line.starts_with(b"gpgsig-sha256 ");
            rewrites_tagged_parent |= line
                .strip_prefix(b"mergetag object ")
                .and_then(|oid| std::str::from_utf8(oid).ok())
                .is_some_and(|oid| rewritten.contains_key(oid));
        }
        if skip {
            continue;
        }
        if let Some((name, email)) = new_author.filter(|_| line.starts_with(b"author ")) {
            let close = line
                .iter()
                .rposition(|byte| *byte == b'>')
                .ok_or("Invalid author header in commit object.")?;
            let timestamp_suffix = &line[close + 1..];
            updated.extend_from_slice(b"author ");
            updated.extend_from_slice(name.as_bytes());
            updated.extend_from_slice(b" <");
            updated.extend_from_slice(email.as_bytes());
            updated.push(b'>');
            updated.extend_from_slice(timestamp_suffix);
            changed_author = true;
        } else if let Some(replacement) = line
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
    if new_author.is_some() && !changed_author {
        return Err("The selected commit has no valid author header.".into());
    }
    if new_author.is_none() && !changed_parent {
        return Err("The selected history could not be rewritten safely.".into());
    }
    if rewrites_tagged_parent {
        return Err("Editing would rewrite a parent certified by a merge tag.".into());
    }
    updated.push(b'\n');
    updated.extend_from_slice(&object[separator + 2..]);
    Ok(updated)
}

#[cfg(test)]
mod tests;
