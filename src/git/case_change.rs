use super::{require_no_operation, run, run_with_input, text, GitContext};
use crate::{discard::safe_path, i18n::tr_msg};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

struct IndexEntry<'a> {
    path: &'a str,
    regular: bool,
    flagged: bool,
}

pub(crate) fn fix(git: &GitContext, root: &Path, selected: &[String]) -> Result<(), String> {
    require_no_operation(git, root)?;
    let listing = text(run(git, root, &["ls-files", "-v", "--stage", "-z"])?)?;
    let mut index: BTreeMap<String, Vec<IndexEntry<'_>>> = BTreeMap::new();
    for item in listing.split_terminator('\0') {
        let (metadata, path) = item
            .split_once('\t')
            .ok_or_else(|| tr_msg("Could not read the Git index file list."))?;
        let (tag, metadata) = metadata
            .split_once(' ')
            .ok_or_else(|| tr_msg("Could not read the Git index file list."))?;
        let regular = (metadata.starts_with("100644 ") || metadata.starts_with("100755 "))
            && metadata.ends_with(" 0");
        index
            .entry(path.to_lowercase())
            .or_default()
            .push(IndexEntry {
                path,
                regular,
                flagged: tag == "S" || tag.as_bytes().first().is_some_and(u8::is_ascii_lowercase),
            });
    }

    let mut patch = String::new();
    let mut seen = BTreeSet::new();
    for selected_path in selected {
        let Some(entries) = index.get(&selected_path.to_lowercase()) else {
            continue;
        };
        let [IndexEntry {
            path: old,
            regular: true,
            flagged,
        }] = entries.as_slice()
        else {
            return Err(format!(
                "{selected_path}: {}",
                tr_msg("Select an unambiguous regular file in the index.")
            ));
        };
        if Path::new(selected_path).parent() != Path::new(old).parent() || !seen.insert(*old) {
            continue;
        }
        let Some(new) =
            actual_name(root, old).map_err(|error| format!("{selected_path}: {error}"))?
        else {
            continue;
        };
        if *flagged {
            return Err(format!(
                "{selected_path}: {}",
                tr_msg("Clear assume-unchanged or skip-worktree before fixing the file name.")
            ));
        }
        let quote = crate::diff_edit::quote_git_path;
        patch.push_str(&format!(
            "diff --git {} {}\nsimilarity index 100%\nrename from {}\nrename to {}\n",
            quote(&format!("a/{old}")),
            quote(&format!("b/{new}")),
            quote(old),
            quote(&new),
        ));
    }
    if patch.is_empty() {
        return Err(tr_msg("No selected file has a case-only name change."));
    }
    run_with_input(
        git,
        root,
        &["apply", "--cached", "-"],
        Some(patch.as_bytes()),
    )
    .map(|_| ())
}

fn actual_name(root: &Path, old: &str) -> Result<Option<String>, String> {
    let target = safe_path(root, old)?;
    let (parent, name) = old.rsplit_once('/').unwrap_or(("", old));
    let directory = target
        .parent()
        .ok_or_else(|| tr_msg("Select one repository-relative file path."))?;
    let entries = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    let folded = name.to_lowercase();
    let mut found = None;
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let Ok(spelling) = entry.file_name().into_string() else {
            continue;
        };
        if spelling.to_lowercase() != folded {
            continue;
        }
        if found.is_some() {
            return Err(tr_msg(
                "Multiple files differ only by case in this directory.",
            ));
        }
        let file_type = entry.file_type().map_err(|error| error.to_string())?;
        if !file_type.is_file() || file_type.is_symlink() {
            return Err(tr_msg("Select a regular file in the working tree."));
        }
        found = Some(spelling);
    }
    Ok(found.filter(|spelling| spelling != name).map(|spelling| {
        if parent.is_empty() {
            spelling
        } else {
            format!("{parent}/{spelling}")
        }
    }))
}

#[cfg(test)]
mod tests;
