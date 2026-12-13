use std::{collections::BTreeSet, path::Path};

use super::{parents, Entry};
use crate::git::{self, GitContext};

pub fn entry_paths(git: &GitContext, root: &Path, entry: &Entry) -> Result<Vec<String>, String> {
    let parents = parents(git, root, entry)?;
    let mut paths = BTreeSet::new();
    for (from, to) in [(&parents[1], &parents[2]), (&parents[2], &entry.oid)] {
        let mut args = git::diff_args();
        args.extend_from_slice(&["--name-only", "-z", "--no-renames", from, to, "--"]);
        let names = git::text(git::run(git, root, &args)?)?;
        paths.extend(names.split_terminator('\0').map(str::to_owned));
    }
    if let Some(untracked) = parents.get(3) {
        let names = git::text(git::run(
            git,
            root,
            &["ls-tree", "-r", "--name-only", "-z", untracked, "--"],
        )?)?;
        paths.extend(names.split_terminator('\0').map(str::to_owned));
    }
    Ok(paths.into_iter().collect())
}
