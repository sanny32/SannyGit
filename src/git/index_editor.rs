use super::{run, run_checked, GitContext};
use crate::discard::{file_state, safe_path, Contents};
use std::path::Path;

mod comparison;
pub(crate) use comparison::{Block, Comparison};

pub(crate) enum Version {
    Missing,
    Unsupported,
    Text(Vec<String>),
}

pub(crate) struct Versions {
    pub head: Version,
    pub index: Version,
    pub worktree: Version,
    pub comparison: Comparison,
}

impl Versions {
    pub(crate) fn new(head: Version, index: Version, worktree: Version) -> Self {
        let comparison = Comparison::new([&head, &index, &worktree]);
        Self {
            head,
            index,
            worktree,
            comparison,
        }
    }

    pub(crate) fn sides(&self) -> [&Version; 3] {
        [&self.head, &self.index, &self.worktree]
    }
}

impl Version {
    pub(crate) fn lines(&self) -> &[String] {
        match self {
            Self::Text(lines) => lines,
            Self::Missing | Self::Unsupported => &[],
        }
    }
}

pub(crate) fn read(
    git: &GitContext,
    root: &Path,
    head: &str,
    head_path: &str,
    path: &str,
) -> Result<Versions, String> {
    let target = safe_path(root, path)?;
    let head_version = if head.is_empty() {
        Version::Missing
    } else {
        let listing = run(
            git,
            root,
            &[
                "--literal-pathspecs",
                "ls-tree",
                "-z",
                head,
                "--",
                head_path,
            ],
        )?;
        blob(git, root, &listing, false)?
    };
    let listing = run(
        git,
        root,
        &[
            "--literal-pathspecs",
            "ls-files",
            "--stage",
            "-z",
            "--",
            path,
        ],
    )?;
    let index = blob(git, root, &listing, true)?;
    let worktree = match target.symlink_metadata() {
        Ok(metadata)
            if !metadata.is_file()
                || metadata.file_type().is_symlink()
                || metadata.len() > super::OUTPUT_LIMIT as u64 =>
        {
            Version::Unsupported
        }
        Ok(_) => match file_state(&target)?.contents {
            Contents::File(bytes) => preview(bytes),
            Contents::Missing => Version::Missing,
            Contents::Link(_) | Contents::LargeFile { .. } | Contents::Directory { .. } => {
                Version::Unsupported
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Version::Missing,
        Err(error) => return Err(error.to_string()),
    };
    Ok(Versions::new(head_version, index, worktree))
}

fn blob(git: &GitContext, root: &Path, listing: &[u8], index: bool) -> Result<Version, String> {
    let listing = std::str::from_utf8(listing).map_err(|error| error.to_string())?;
    let mut records = listing.split_terminator('\0');
    let Some(record) = records.next() else {
        return Ok(Version::Missing);
    };
    if records.next().is_some() {
        return Ok(Version::Unsupported);
    }
    let mut fields = record
        .split('\t')
        .next()
        .unwrap_or_default()
        .split_ascii_whitespace();
    if !matches!(fields.next(), Some("100644" | "100755")) {
        return Ok(Version::Unsupported);
    }
    let (kind_or_id, id_or_stage) = (fields.next(), fields.next());
    let id = match (index, kind_or_id, id_or_stage) {
        (true, Some(id), Some("0")) | (false, Some("blob"), Some(id)) => id,
        _ => return Ok(Version::Unsupported),
    };
    match run_checked(
        git,
        root,
        &["cat-file", "blob", id],
        None,
        git.timeout(),
        None,
    ) {
        Ok(bytes) => Ok(preview(bytes)),
        Err(error) if error.kind == super::FailureKind::OutputLimit => Ok(Version::Unsupported),
        Err(error) => Err(error.to_string()),
    }
}

fn preview(bytes: Vec<u8>) -> Version {
    let Ok(text) = String::from_utf8(bytes) else {
        return Version::Unsupported;
    };
    if text.contains('\0')
        || text.lines().count() > 10_000
        || text.lines().any(|line| line.len() > 16_384)
    {
        return Version::Unsupported;
    }
    Version::Text(text.lines().map(str::to_owned).collect())
}

#[cfg(test)]
mod tests;
