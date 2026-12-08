use super::{require_no_operation, run, run_with_input, text, GitContext};
use crate::i18n::tr_msg;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum IndexFlag {
    AssumeUnchanged,
    SkipWorktree,
}

pub(crate) fn set_flag(
    git: &GitContext,
    root: &Path,
    paths: &[String],
    flag: IndexFlag,
    enabled: bool,
) -> Result<(), String> {
    require_no_operation(git, root)?;
    if paths.is_empty() {
        return Err(tr_msg("Select at least one tracked file."));
    }
    let listing = text(run(git, root, &["ls-files", "--stage", "-z"])?)?;
    let tracked: BTreeSet<_> = listing
        .split_terminator('\0')
        .filter_map(|record| {
            let (metadata, path) = record.split_once('\t')?;
            (metadata.ends_with(" 0") && !metadata.starts_with("160000 ")).then_some(path)
        })
        .collect();
    let mut input = Vec::new();
    for path in paths {
        if !tracked.contains(path.as_str()) {
            return Err(format!(
                "{path}: {}",
                tr_msg("Select a tracked file without conflicts.")
            ));
        }
        input.extend_from_slice(path.as_bytes());
        input.push(0);
    }
    let option = match (flag, enabled) {
        (IndexFlag::AssumeUnchanged, true) => "--assume-unchanged",
        (IndexFlag::AssumeUnchanged, false) => "--no-assume-unchanged",
        (IndexFlag::SkipWorktree, true) => "--skip-worktree",
        (IndexFlag::SkipWorktree, false) => "--no-skip-worktree",
    };
    run_with_input(
        git,
        root,
        &["update-index", option, "-z", "--stdin"],
        Some(&input),
    )
    .map(|_| ())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct IndexFlags {
    pub assume_unchanged: bool,
    pub skip_worktree: bool,
}

pub(crate) type IndexFiles = BTreeMap<String, IndexFlags>;

pub(crate) fn index_files(git: &GitContext, root: &Path) -> Result<IndexFiles, String> {
    let output = text(run(git, root, &["ls-files", "--cached", "-v", "-z"])?)?;
    parse_index_files(&output)
}

fn parse_index_files(output: &str) -> Result<IndexFiles, String> {
    let mut files = IndexFiles::new();
    for record in output.split_terminator('\0') {
        let (tag, path) = record
            .split_once(' ')
            .ok_or("Could not read the Git index file list.")?;
        if tag.len() != 1 || !tag.as_bytes()[0].is_ascii_alphabetic() || path.is_empty() {
            return Err("Could not read the Git index file list.".into());
        }
        let flags = files.entry(path.to_owned()).or_default();
        flags.assume_unchanged |= tag.as_bytes()[0].is_ascii_lowercase();
        flags.skip_worktree |= matches!(tag, "S" | "s");
    }
    Ok(files)
}

#[cfg(test)]
mod tests;
