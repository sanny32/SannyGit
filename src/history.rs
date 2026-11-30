//! Bounded history reads and graph preparation, executed by background workers.
mod parse;
mod query;

#[cfg(test)]
pub use self::parse::patch;
pub use self::parse::{file_patch, files, prepare, CommitFile};
#[cfg(test)]
use self::parse::{parse, parse_files};
#[cfg(test)]
use self::query::first_with_limits;
pub(crate) use self::query::ref_identity;
use self::query::{first_with_limits as run_first_with_limits, read_to};
use crate::git::{self, is_object_id as valid_hash, GitContext};
use crate::models::{Commit, History};
use std::{path::Path, sync::atomic::AtomicBool};

pub const PAGE_SIZE: usize = 500;
pub const HISTORY_LIMIT: usize = 10_000;
const REF_LIMIT: usize = 5_000;
#[derive(Clone, PartialEq, Eq)]
struct Basis {
    head: String,
    refs: Vec<u8>,
    shallow: Vec<u8>,
    grafts: Vec<u8>,
}

#[derive(Clone)]
pub struct Cursor {
    basis: Basis,
    all_branches: bool,
    tag: Option<String>,
    tag_commit: Option<String>,
    ids: Vec<String>,
    next: usize,
    capped: bool,
    page_size: usize,
}

impl Cursor {
    pub(crate) fn head(&self) -> &str {
        &self.basis.head
    }

    pub fn has_more(&self) -> bool {
        self.next < self.ids.len()
    }
    pub fn loaded(&self) -> usize {
        self.next
    }
    pub fn all_branches(&self) -> bool {
        self.all_branches
    }
    pub fn tag_commit(&self) -> Option<&str> {
        self.tag_commit.as_deref()
    }
    pub fn at_limit(&self) -> bool {
        self.capped && !self.has_more()
    }
    pub(crate) fn listed_refs(&self) -> &[u8] {
        &self.basis.refs
    }
}

pub struct Page {
    pub history: History,
    pub cursor: Cursor,
}

pub fn reload(
    git: &GitContext,
    root: &Path,
    all: bool,
    requested: usize,
    keep: &[String],
    cancel: &AtomicBool,
) -> Result<Page, String> {
    run_first_with_limits(
        git,
        root,
        Scope::Branches(all),
        requested,
        keep,
        PAGE_SIZE,
        HISTORY_LIMIT,
        cancel,
    )
}

pub fn reload_tag(
    git: &GitContext,
    root: &Path,
    tag: &str,
    requested: usize,
    keep: &[String],
    cancel: &AtomicBool,
) -> Result<Page, String> {
    run_first_with_limits(
        git,
        root,
        Scope::Tag(tag),
        requested,
        keep,
        PAGE_SIZE,
        HISTORY_LIMIT,
        cancel,
    )
}

pub fn reload_file(
    git: &GitContext,
    root: &Path,
    file: &str,
    requested: usize,
    keep: &[String],
    cancel: &AtomicBool,
) -> Result<Page, String> {
    if file.is_empty() {
        return Err("Select a file path before opening its history.".into());
    }
    run_first_with_limits(
        git,
        root,
        Scope::File(file),
        requested,
        keep,
        PAGE_SIZE,
        HISTORY_LIMIT,
        cancel,
    )
}

/// Unified diff between two commits (changes to move from `from` to `to`).
pub fn compare_commits(
    git: &GitContext,
    root: &Path,
    from: &str,
    to: &str,
) -> Result<String, String> {
    if !valid_hash(from) || !valid_hash(to) {
        return Err("Invalid commit ID".into());
    }
    let mut args: Vec<&str> = git::diff_args();
    args.extend(["-p", "--find-renames", from, to]);
    let output = git::text(git::run(git, root, &args)?)?;
    git::limit_diff(if output.is_empty() {
        "No differences between the selected commits.".into()
    } else {
        output
    })
}

#[derive(Clone, Copy)]
enum Scope<'a> {
    Branches(bool),
    Tag(&'a str),
    File(&'a str),
}

pub fn more(
    git: &GitContext,
    root: &Path,
    cursor: &Cursor,
    previous: Vec<Commit>,
    cancel: &AtomicBool,
) -> Result<Page, String> {
    if !cursor.has_more() {
        return Err("No additional history is available within the safety limit".into());
    }
    if previous.len() != cursor.next
        || !previous
            .iter()
            .zip(&cursor.ids)
            .all(|(commit, id)| commit.hash == *id)
    {
        return Err(
            "Loaded history no longer matches its snapshot. Reload before retrying.".into(),
        );
    }
    let end = (cursor.next + cursor.page_size).min(cursor.ids.len());
    read_to(git, root, cursor.clone(), previous, end, cancel)
}

#[cfg(test)]
pub fn load(git: &GitContext, root: &Path, all: bool) -> Result<History, String> {
    reload(git, root, all, PAGE_SIZE, &[], &AtomicBool::new(false)).map(|page| page.history)
}

#[cfg(test)]
fn load_limited(git: &GitContext, root: &Path, all: bool, limit: usize) -> Result<History, String> {
    run_first_with_limits(
        git,
        root,
        Scope::Branches(all),
        limit,
        &[],
        limit,
        HISTORY_LIMIT,
        &AtomicBool::new(false),
    )
    .map(|page| page.history)
}

#[cfg(test)]
mod tests;
