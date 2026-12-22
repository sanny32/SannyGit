use crate::git::GitContext;
use crate::{discard, git};
#[cfg(test)]
use std::fs;
use std::{ops::Range, path::Path};

mod ai;
mod apply;
mod compare;
mod inner_line;
mod parse;

pub use ai::{apply_resolutions, build_request, AiMode, AiRequest, AiResolution};
pub use apply::apply;
use compare::project_conflicts;
pub use compare::take_sides;
#[cfg(test)]
pub use inner_line::inner_line_changes;
pub use inner_line::{InnerLineEdit, WhitespaceMode};
#[cfg(test)]
use parse::combine;
use parse::parse;
pub use parse::prepare;

const LIMIT: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Edit,
    Ours,
    Theirs,
    Recreate,
}

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::Edit => "Conflict Solver",
            Self::Ours => "Take Ours",
            Self::Theirs => "Take Theirs",
            Self::Recreate => "Recreate Conflict",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Edit => "Review and resolve the selected file's conflict blocks.",
            Self::Ours => "Replace the working copy with Git's ours version and stage the result.",
            Self::Theirs => "Replace the working copy with Git's theirs version and stage the result.",
            Self::Recreate => "Replace the working copy with Git's conflict markers and restore unmerged index entries.",
        }
    }
}

#[derive(Clone)]
pub struct Conflict {
    pub span: Range<usize>,
    pub ours: Range<usize>,
    pub base: Option<Range<usize>>,
    pub theirs: Range<usize>,
}

pub struct Review {
    index: Vec<u8>,
    undo: Vec<u8>,
    file: discard::FileState,
    pub stages: [bool; 4],
    marker_size: usize,
    pub text: Option<String>,
    pub versions: [Option<String>; 3],
    pub conflicts: Vec<Conflict>,
    merge_snapshot: Option<String>,
    recovered_conflicts: Vec<Conflict>,
}

pub struct Comparison {
    pub rows: Vec<CompareRow>,
    pub result_row_boundaries: Vec<usize>,
    pub conflict_rows: Vec<Range<usize>>,
    pub conflict_spans: Vec<Range<usize>>,
    pub change_ranges: [Vec<Range<usize>>; 3],
    pub sources: [String; 2],
    pub result: String,
    pub connectors: [Vec<Connector>; 3],
    pub applied_rows: Vec<Range<usize>>,
    pub whitespace: WhitespaceMode,
    original_context: Vec<(Range<usize>, usize)>,
}

#[derive(Clone)]
pub struct BlockEdit {
    pub original: Range<usize>,
    pub replacement: String,
    pub side: usize,
}

pub struct Connector {
    pub rows: Range<usize>,
    pub change: LineChange,
    pub conflict: Option<usize>,
}

pub struct CompareRow {
    pub lines: [Option<CompareLine>; 3],
    pub conflict: Option<usize>,
    pub marker: bool,
    // Each entry compares one Git side to the working tree.
    pub changes: [Option<LineChange>; 2],
    result_offset: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineChange {
    Added,
    Removed,
    Replaced,
}

pub struct CompareLine {
    pub number: usize,
    pub span: Range<usize>,
}

#[cfg(test)]
mod tests;
