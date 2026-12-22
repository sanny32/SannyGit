#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Modified,
    Added,
    Deleted,
    Renamed,
    Untracked,
    Ignored,
    Conflicted,
}

impl ChangeKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::Modified => "M",
            Self::Added => "A",
            Self::Deleted => "D",
            Self::Renamed => "R",
            Self::Untracked => "U",
            Self::Ignored => "I",
            Self::Conflicted => "C",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Modified => "Modified",
            Self::Added => "Added",
            Self::Deleted => "Deleted",
            Self::Renamed => "Renamed",
            Self::Untracked => "Untracked",
            Self::Ignored => "Ignored",
            Self::Conflicted => "Conflicted",
        }
    }
}

#[derive(Clone)]
pub struct Repository {
    pub name: String,
    pub path: String,
}

pub struct ChangeFile {
    pub path: String,
    pub original_path: Option<String>,
    pub kind: ChangeKind,
    pub conflict_status: Option<&'static str>,
    pub staged: bool,
    pub unstaged: bool,
    pub diff: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefKind {
    Local,
    Remote,
    Tag,
}

pub struct BranchRef {
    pub name: String,
    pub full_name: String,
    pub hash: String,
    /// Short upstream ref such as `origin/main`.
    pub upstream: Option<String>,
    /// Remote that hosts the upstream ref; `None` for local or missing upstreams.
    pub upstream_remote: Option<String>,
    /// Commits ahead of and behind the upstream, respectively.
    pub upstream_delta: Option<(usize, usize)>,
    /// The tracked remote branch is no longer present in the loaded remote refs.
    pub upstream_gone: bool,
    /// Path of another worktree where this local branch is checked out.
    pub worktree_path: Option<String>,
    pub tag_subject: Option<String>,
    /// Creation time in Unix seconds. Annotated tags use the tagger time.
    /// Lightweight tags use the tagged commit's time. Zero when Git did not report one.
    pub created_unix: i64,
    pub current: bool,
    pub kind: RefKind,
}

pub struct RefSnapshot {
    pub refs: Vec<BranchRef>,
    pub stashes: Vec<crate::stash::Entry>,
    pub has_head: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CommitRelation {
    #[default]
    Normal,
    Outgoing,
    Incoming,
    Rewritten,
    Recyclable,
}

#[derive(Clone)]
pub struct Commit {
    pub message: String,
    pub author: String,
    pub email: String,
    pub date: String,
    pub hash: String,
    pub parents: Vec<String>,
    pub lane: usize,
    pub relation: CommitRelation,
    /// Lowercased message, author, email and hash. Rebuilt only when those fields change.
    search: [String; 4],
}

impl Commit {
    pub fn new(
        message: impl Into<String>,
        author: impl Into<String>,
        email: impl Into<String>,
        date: impl Into<String>,
        hash: impl Into<String>,
        parents: Vec<String>,
        lane: usize,
    ) -> Self {
        let mut commit = Self {
            message: message.into(),
            author: author.into(),
            email: email.into(),
            date: date.into(),
            hash: hash.into(),
            parents,
            lane,
            relation: CommitRelation::Normal,
            search: [String::new(), String::new(), String::new(), String::new()],
        };
        commit.sync_search();
        commit
    }

    /// Rebuild the cached search text after `message`, `author`, `email` or `hash` changes.
    pub fn sync_search(&mut self) {
        self.search = [
            self.message.to_lowercase(),
            self.author.to_lowercase(),
            self.email.to_lowercase(),
            self.hash.to_lowercase(),
        ];
    }

    pub fn subject(&self) -> &str {
        self.message.lines().next().unwrap_or("(no message)")
    }
    pub fn matches(&self, query: &str) -> bool {
        query.is_empty() || self.search.iter().any(|value| value.contains(query))
    }
}

pub struct HistoryEdge {
    pub child: usize,
    pub parent: usize,
    pub child_lane: usize,
    pub parent_lane: usize,
}

pub struct History {
    pub commits: Vec<Commit>,
    pub edges: Vec<HistoryEdge>,
    pub max_lane: usize,
    pub truncated: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffLineKind {
    Header,
    Hunk,
    Context,
    Added,
    Removed,
}

pub struct DiffLine {
    pub kind: DiffLineKind,
    pub old_line: Option<u32>,
    pub new_line: Option<u32>,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffLineEnding {
    Lf,
    CrLf,
    None,
}

/// Parsed once on the worker, then rendered using only visible rows.
pub struct DiffPreview {
    pub lines: Vec<DiffLine>,
    pub line_endings: Vec<Option<DiffLineEnding>>,
    pub side_by_side: Vec<[Option<usize>; 2]>,
    pub section_split: Option<DiffSectionSplit>,
    pub added: usize,
    pub removed: usize,
    pub max_columns: usize,
}

pub struct DiffSectionSplit {
    pub line: usize,
    pub paired_row: usize,
}

impl DiffPreview {
    pub fn new(patch: &str) -> Self {
        let lines = crate::diff::parse_unified_diff(patch);
        let line_endings = crate::diff::line_endings(patch, &lines);
        let added = lines
            .iter()
            .filter(|l| l.kind == DiffLineKind::Added)
            .count();
        let removed = lines
            .iter()
            .filter(|l| l.kind == DiffLineKind::Removed)
            .count();
        let max_columns = lines
            .iter()
            .map(|l| {
                l.text
                    .chars()
                    .map(|c| {
                        if c == '\t' {
                            4
                        } else if c.is_ascii() {
                            1
                        } else {
                            2
                        }
                    })
                    .sum()
            })
            .max()
            .unwrap_or(0);
        let side_by_side = crate::diff::align_sides(&lines);
        let section_split = crate::diff_edit::index_worktree_boundary(&lines).and_then(|line| {
            let paired_row = side_by_side
                .iter()
                .position(|row| *row == [Some(line); 2])?;
            Some(DiffSectionSplit { line, paired_row })
        });
        Self {
            lines,
            line_endings,
            side_by_side,
            section_split,
            added,
            removed,
            max_columns,
        }
    }
}
