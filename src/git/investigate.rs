use super::{run_controlled, GitContext, TIMEOUT};
use std::path::Path;

const RECORD_SEP: char = '\x1e';
const FIELD_SEP: char = '\x1f';
const GROUP_SEP: char = '\x1d';
const FORMAT_ARG: &str = "--format=format:%x1e%H%x1f%h%x1f%an%x1f%ae%x1f%at%x1f%P%x1f%s%x1f%b%x1d";
const DEFAULT_MAX_COMMITS: usize = 100;
const MAX_COMMITS_CAP: usize = 500;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum InvestigateMode {
    LineRange { start: usize, end: usize },
    Text { query: String },
    Regex { pattern: String },
    Symbol { name: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct InvestigateQuery {
    pub path: String,
    pub revision: Option<String>,
    pub mode: InvestigateMode,
    pub ignore_whitespace: bool,
    pub max_commits: usize,
}

impl InvestigateQuery {
    pub(crate) fn default_for_path(path: String) -> Self {
        Self {
            path,
            revision: None,
            mode: InvestigateMode::LineRange { start: 1, end: 50 },
            ignore_whitespace: false,
            max_commits: DEFAULT_MAX_COMMITS,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct InvestigateEntry {
    pub oid: String,
    pub short_oid: String,
    pub author: String,
    pub author_mail: String,
    pub author_time: i64,
    pub parents: Vec<String>,
    pub subject: String,
    pub body: String,
    pub patch: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct InvestigateResult {
    pub query: InvestigateQuery,
    pub entries: Vec<InvestigateEntry>,
}

pub(crate) fn run_investigate(
    git: &GitContext,
    root: &Path,
    query: &InvestigateQuery,
) -> Result<InvestigateResult, String> {
    if query.path.trim().is_empty() {
        return Err("No file path selected for Investigate.".to_owned());
    }
    let max_commits = query.max_commits.clamp(1, MAX_COMMITS_CAP);
    let max_arg = max_commits.to_string();

    let mut args: Vec<String> = vec![
        "log".to_owned(),
        "--no-notes".to_owned(),
        "--no-ext-diff".to_owned(),
        "--no-color".to_owned(),
        "-n".to_owned(),
        max_arg,
        FORMAT_ARG.to_owned(),
    ];
    if query.ignore_whitespace {
        args.push("-w".to_owned());
    }

    match &query.mode {
        InvestigateMode::LineRange { start, end } => {
            if *start == 0 || *end < *start {
                return Err(
                    "Start line must be at least 1 and end line must be >= start line.".to_owned(),
                );
            }
            if let Some(rev) = query.revision.as_deref().filter(|r| !r.trim().is_empty()) {
                args.push(rev.to_owned());
            }
            args.push("-L".to_owned());
            args.push(format!("{start},{end}:{}", query.path));
        }
        InvestigateMode::Symbol { name } => {
            let trimmed = name.trim();
            if trimmed.is_empty() || trimmed.contains('\n') || trimmed.contains('\r') {
                return Err("Enter a function or symbol name to investigate.".to_owned());
            }
            if let Some(rev) = query.revision.as_deref().filter(|r| !r.trim().is_empty()) {
                args.push(rev.to_owned());
            }
            args.push("-L".to_owned());
            args.push(format!(":{trimmed}:{}", query.path));
        }
        InvestigateMode::Text { query: text } => {
            if text.is_empty() {
                return Err("Enter text to search in file history.".to_owned());
            }
            args.push("-p".to_owned());
            args.push("--follow".to_owned());
            args.push("-S".to_owned());
            args.push(text.clone());
            if let Some(rev) = query.revision.as_deref().filter(|r| !r.trim().is_empty()) {
                args.push(rev.to_owned());
            }
            args.push("--".to_owned());
            args.push(query.path.clone());
        }
        InvestigateMode::Regex { pattern } => {
            if pattern.is_empty() {
                return Err("Enter a regular expression to search in file history.".to_owned());
            }
            args.push("-p".to_owned());
            args.push("--follow".to_owned());
            args.push("-G".to_owned());
            args.push(pattern.clone());
            if let Some(rev) = query.revision.as_deref().filter(|r| !r.trim().is_empty()) {
                args.push(rev.to_owned());
            }
            args.push("--".to_owned());
            args.push(query.path.clone());
        }
    }

    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let output = run_controlled(git, root, &arg_refs, TIMEOUT, None)?;
    let text = String::from_utf8_lossy(&output);
    let entries = parse_investigate_output(&text);
    Ok(InvestigateResult {
        query: query.clone(),
        entries,
    })
}

pub(crate) fn parse_investigate_output(input: &str) -> Vec<InvestigateEntry> {
    let mut entries = Vec::new();
    for record in input.split(RECORD_SEP) {
        if record.trim().is_empty() {
            continue;
        }
        let Some((header, patch_raw)) = record.split_once(GROUP_SEP) else {
            continue;
        };
        let fields: Vec<&str> = header.split(FIELD_SEP).collect();
        if fields.len() < 8 {
            continue;
        }
        let oid = fields[0].trim().to_owned();
        if oid.is_empty() {
            continue;
        }
        let short_oid = fields[1].trim().to_owned();
        let author = fields[2].trim().to_owned();
        let author_mail = fields[3].trim().to_owned();
        let author_time = fields[4].trim().parse::<i64>().unwrap_or(0);
        let parents = fields[5]
            .split_whitespace()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let subject = fields[6].trim().to_owned();
        let body = fields[7].trim().to_owned();
        let patch = patch_raw
            .trim_start_matches(['\r', '\n'])
            .trim_end_matches(['\r', '\n'])
            .to_owned();

        entries.push(InvestigateEntry {
            oid,
            short_oid,
            author,
            author_mail,
            author_time,
            parents,
            subject,
            body,
            patch,
        });
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{TempRepo, SYSTEM_GIT};

    #[test]
    fn parses_structured_investigate_output() {
        let sample = format!(
            "{r}1111111111111111111111111111111111111111{f}1111111{f}Alice{f}alice@example.com{f}1700000100{f}0000000000000000000000000000000000000000{f}Update helper{f}Extra body line{g}\ndiff --git a/a.rs b/a.rs\n@@ -1,1 +1,1 @@\n-old\n+new\n{r}2222222222222222222222222222222222222222{f}2222222{f}Bob{f}bob@example.com{f}1700000000{f}{f}Initial{f}{g}\ndiff --git a/a.rs b/a.rs\n@@ -0,0 +1,1 @@\n+old\n",
            r = RECORD_SEP,
            f = FIELD_SEP,
            g = GROUP_SEP,
        );
        let entries = parse_investigate_output(&sample);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].short_oid, "1111111");
        assert_eq!(entries[0].author, "Alice");
        assert_eq!(entries[0].subject, "Update helper");
        assert_eq!(entries[0].body, "Extra body line");
        assert_eq!(entries[0].parents.len(), 1);
        assert!(entries[0].patch.contains("+new"));
        assert_eq!(entries[1].parents.len(), 0);
        assert!(entries[1].patch.contains("+old"));
    }

    #[test]
    fn runs_real_git_investigate_line_range_and_pickaxe() {
        let repo = TempRepo::new();
        repo.write("sample.rs", "fn alpha() {\n    let x = 1;\n}\n");
        repo.git(&["add", "sample.rs"]);
        repo.git(&["commit", "-m", "Add alpha"]);
        repo.write("sample.rs", "fn alpha() {\n    let x = 2;\n}\n");
        repo.git(&["add", "sample.rs"]);
        repo.git(&["commit", "-m", "Change x to 2"]);
        repo.write(
            "sample.rs",
            "fn alpha() {\n    let x = 2;\n}\n\nfn beta() {}\n",
        );
        repo.git(&["add", "sample.rs"]);
        repo.git(&["commit", "-m", "Add beta"]);

        let range_res = run_investigate(
            &SYSTEM_GIT,
            &repo.0,
            &InvestigateQuery {
                path: "sample.rs".to_owned(),
                revision: None,
                mode: InvestigateMode::LineRange { start: 1, end: 3 },
                ignore_whitespace: false,
                max_commits: 50,
            },
        )
        .expect("line range investigate");
        assert_eq!(range_res.entries.len(), 2);
        assert_eq!(range_res.entries[0].subject, "Change x to 2");
        assert_eq!(range_res.entries[1].subject, "Add alpha");

        let text_res = run_investigate(
            &SYSTEM_GIT,
            &repo.0,
            &InvestigateQuery {
                path: "sample.rs".to_owned(),
                revision: None,
                mode: InvestigateMode::Text {
                    query: "beta".to_owned(),
                },
                ignore_whitespace: false,
                max_commits: 50,
            },
        )
        .expect("text pickaxe investigate");
        assert_eq!(text_res.entries.len(), 1);
        assert_eq!(text_res.entries[0].subject, "Add beta");

        let regex_res = run_investigate(
            &SYSTEM_GIT,
            &repo.0,
            &InvestigateQuery {
                path: "sample.rs".to_owned(),
                revision: None,
                mode: InvestigateMode::Regex {
                    pattern: "let x = [0-9]".to_owned(),
                },
                ignore_whitespace: false,
                max_commits: 50,
            },
        )
        .expect("regex investigate");
        assert_eq!(regex_res.entries.len(), 2);
    }
}
