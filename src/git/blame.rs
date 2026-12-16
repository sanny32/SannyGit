use super::{run_controlled, GitContext, TIMEOUT};
use std::{collections::BTreeMap, path::Path};

const ZERO_OID: &str = "0000000000000000000000000000000000000000";
const MAX_BLAME_LINES: usize = 50_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BlameOptions {
    pub revision: Option<String>,
    pub ignore_whitespace: bool,
    pub detect_moves: bool,
}

impl Default for BlameOptions {
    fn default() -> Self {
        Self {
            revision: None,
            ignore_whitespace: false,
            detect_moves: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BlameCommit {
    pub oid: String,
    pub author: String,
    pub author_mail: String,
    pub author_time: i64,
    pub summary: String,
    pub previous_oid: Option<String>,
    pub previous_filename: Option<String>,
    pub filename: String,
    pub is_uncommitted: bool,
    pub is_boundary: bool,
}

impl BlameCommit {
    pub(crate) fn short_oid(&self) -> &str {
        if self.is_uncommitted {
            "0000000"
        } else {
            self.oid.get(..7).unwrap_or(&self.oid)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BlameLine {
    pub line_no: usize,
    pub orig_line_no: usize,
    pub oid: String,
    pub content: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BlameResult {
    pub path: String,
    pub revision: Option<String>,
    pub lines: Vec<BlameLine>,
    pub commits: BTreeMap<String, BlameCommit>,
    pub min_time: i64,
    pub max_time: i64,
    pub truncated: bool,
}

pub(crate) fn run_blame(
    git: &GitContext,
    root: &Path,
    path: &str,
    options: &BlameOptions,
) -> Result<BlameResult, String> {
    if path.trim().is_empty() {
        return Err("No file path selected for Blame.".to_owned());
    }
    let mut args: Vec<&str> = vec!["blame", "--porcelain"];
    if options.ignore_whitespace {
        args.push("-w");
    }
    if options.detect_moves {
        args.push("-M");
    }
    if let Some(rev) = options.revision.as_deref() {
        if !rev.trim().is_empty() {
            args.push(rev);
        }
    }
    args.push("--");
    args.push(path);

    let output = run_controlled(git, root, &args, TIMEOUT, None)?;
    let text = String::from_utf8_lossy(&output);
    parse_porcelain(path, options.revision.clone(), &text)
}

pub(crate) fn parse_porcelain(
    path: &str,
    revision: Option<String>,
    input: &str,
) -> Result<BlameResult, String> {
    let mut lines = Vec::new();
    let mut commits: BTreeMap<String, BlameCommit> = BTreeMap::new();
    let mut truncated = false;

    let mut iter = input.split('\n');
    while let Some(header_raw) = iter.next() {
        let header = header_raw.strip_suffix('\r').unwrap_or(header_raw);
        if header.is_empty() {
            continue;
        }
        let mut parts = header.split_whitespace();
        let Some(oid) = parts.next() else {
            continue;
        };
        let Some(orig_str) = parts.next() else {
            continue;
        };
        let Some(final_str) = parts.next() else {
            continue;
        };
        let orig_line_no = orig_str.parse::<usize>().unwrap_or(0);
        let line_no = final_str.parse::<usize>().unwrap_or(0);

        let entry = commits
            .entry(oid.to_owned())
            .or_insert_with(|| BlameCommit {
                oid: oid.to_owned(),
                author: String::new(),
                author_mail: String::new(),
                author_time: 0,
                summary: String::new(),
                previous_oid: None,
                previous_filename: None,
                filename: path.to_owned(),
                is_uncommitted: oid == ZERO_OID,
                is_boundary: false,
            });

        let mut content: Option<String> = None;
        for meta_raw in iter.by_ref() {
            let meta = meta_raw.strip_suffix('\r').unwrap_or(meta_raw);
            if let Some(code) = meta.strip_prefix('\t') {
                content = Some(code.to_owned());
                break;
            }
            if let Some(value) = meta.strip_prefix("author ") {
                entry.author = value.to_owned();
            } else if let Some(value) = meta.strip_prefix("author-mail ") {
                entry.author_mail = value
                    .trim()
                    .trim_start_matches('<')
                    .trim_end_matches('>')
                    .to_owned();
            } else if let Some(value) = meta.strip_prefix("author-time ") {
                if let Ok(ts) = value.trim().parse::<i64>() {
                    entry.author_time = ts;
                }
            } else if let Some(value) = meta.strip_prefix("summary ") {
                entry.summary = value.to_owned();
            } else if let Some(value) = meta.strip_prefix("previous ") {
                if let Some((prev_oid, prev_file)) = value.split_once(' ') {
                    entry.previous_oid = Some(prev_oid.to_owned());
                    entry.previous_filename = Some(unquote_git_path(prev_file));
                }
            } else if let Some(value) = meta.strip_prefix("filename ") {
                entry.filename = unquote_git_path(value);
            } else if meta == "boundary" {
                entry.is_boundary = true;
            }
        }

        if let Some(content) = content {
            if lines.len() >= MAX_BLAME_LINES {
                truncated = true;
                break;
            }
            lines.push(BlameLine {
                line_no,
                orig_line_no,
                oid: oid.to_owned(),
                content,
            });
        }
    }

    let mut min_time = i64::MAX;
    let mut max_time = i64::MIN;
    for commit in commits.values() {
        if !commit.is_uncommitted && commit.author_time > 0 {
            min_time = min_time.min(commit.author_time);
            max_time = max_time.max(commit.author_time);
        }
    }
    if min_time == i64::MAX {
        min_time = 0;
        max_time = 0;
    }

    Ok(BlameResult {
        path: path.to_owned(),
        revision,
        lines,
        commits,
        min_time,
        max_time,
        truncated,
    })
}

fn unquote_git_path(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        let inner = &trimmed[1..trimmed.len() - 1];
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                match chars.next() {
                    Some('t') => out.push('\t'),
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('\\') => out.push('\\'),
                    Some('"') => out.push('"'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => out.push('\\'),
                }
            } else {
                out.push(ch);
            }
        }
        out
    } else {
        trimmed.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{TempRepo, SYSTEM_GIT};

    #[test]
    fn parses_porcelain_with_repeated_commits_and_uncommitted_lines() {
        let sample = "\
aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 1 1 2
author Alice
author-mail <alice@example.com>
author-time 1700000000
author-tz +0000
committer Alice
committer-mail <alice@example.com>
committer-time 1700000000
committer-tz +0000
summary Initial commit
boundary
filename src/lib.rs
\tfn main() {
aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 2 2
\t    println!(\"hi\");
0000000000000000000000000000000000000000 3 3 1
author Not Committed Yet
author-mail <not.committed.yet>
author-time 1700001000
author-tz +0000
committer Not Committed Yet
committer-mail <not.committed.yet>
committer-time 1700001000
committer-tz +0000
summary Version of src/lib.rs from working tree
previous aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa src/lib.rs
filename src/lib.rs
\t}
";
        let result = parse_porcelain("src/lib.rs", None, sample).expect("parse porcelain");
        assert_eq!(result.lines.len(), 3);
        assert_eq!(result.lines[0].line_no, 1);
        assert_eq!(result.lines[0].content, "fn main() {");
        assert_eq!(result.lines[1].line_no, 2);
        assert_eq!(
            result.lines[1].oid,
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        );
        assert_eq!(result.lines[2].content, "}");

        let c1 = &result.commits["aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"];
        assert_eq!(c1.author, "Alice");
        assert_eq!(c1.author_mail, "alice@example.com");
        assert_eq!(c1.summary, "Initial commit");
        assert!(c1.is_boundary);
        assert!(!c1.is_uncommitted);

        let c2 = &result.commits[ZERO_OID];
        assert!(c2.is_uncommitted);
        assert_eq!(
            c2.previous_oid.as_deref(),
            Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
        );
        assert_eq!(c2.previous_filename.as_deref(), Some("src/lib.rs"));
    }

    #[test]
    fn runs_real_git_blame_and_parent_blame() {
        let repo = TempRepo::new();
        repo.write("hello.txt", "line one\nline two\n");
        repo.git(&["add", "hello.txt"]);
        repo.git(&["commit", "-m", "First commit"]);
        let first_oid = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();

        repo.write("hello.txt", "line one\nline two edited\nline three\n");
        repo.git(&["add", "hello.txt"]);
        repo.git(&["commit", "-m", "Second commit"]);

        let result = run_blame(&SYSTEM_GIT, &repo.0, "hello.txt", &BlameOptions::default())
            .expect("blame HEAD");
        assert_eq!(result.lines.len(), 3);
        assert_eq!(result.lines[0].oid, first_oid);
        assert_ne!(result.lines[1].oid, first_oid);
        let second_commit = &result.commits[&result.lines[1].oid];
        assert_eq!(second_commit.summary, "Second commit");
        assert_eq!(
            second_commit.previous_oid.as_deref(),
            Some(first_oid.as_str())
        );

        let parent_result = run_blame(
            &SYSTEM_GIT,
            &repo.0,
            "hello.txt",
            &BlameOptions {
                revision: Some(first_oid.clone()),
                ..Default::default()
            },
        )
        .expect("blame parent");
        assert_eq!(parent_result.lines.len(), 2);
        assert!(parent_result.lines.iter().all(|l| l.oid == first_oid));
    }
}
