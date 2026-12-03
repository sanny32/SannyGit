use super::{run, text, GitContext};
use std::{collections::BTreeMap, path::Path};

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
