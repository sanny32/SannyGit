//! Recent tags and commits used to propose the next tag.

use crate::git::{self, GitContext};
use std::path::Path;

const TAG_LIMIT: usize = 30;
const COMMIT_LIMIT: usize = 40;
const MESSAGE_CHARS: usize = 800;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TagHistoryEntry {
    pub(crate) name: String,
    pub(crate) created_on: String,
    pub(crate) commit: String,
    pub(crate) message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TagSuggestionSource {
    pub(crate) today: String,
    pub(crate) branch: Option<String>,
    pub(crate) target: String,
    pub(crate) selected_commit: bool,
    pub(crate) tags: Vec<TagHistoryEntry>,
    pub(crate) since_tag: Option<String>,
    pub(crate) commits: Vec<String>,
}

pub(crate) fn load_tag_suggestion_source(
    git: &GitContext,
    root: &Path,
    target: Option<&str>,
) -> Result<TagSuggestionSource, String> {
    let selected_commit = target.is_some();
    let target = resolve_target(git, root, target)?;
    let branch = git::run(git, root, &["branch", "--show-current"])
        .ok()
        .and_then(|bytes| git::text(bytes).ok())
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty());
    let tags = read_recent_tags(git, root)?;
    // A tag already on this commit has an empty range. The message still describes
    // the commits since the previous tag that points at a different commit.
    let mut since_tag = None;
    let mut since_commit = None;
    for tag in &tags {
        if tag.commit.eq_ignore_ascii_case(&target) {
            continue;
        }
        if git::is_ancestor(git, root, &tag.commit, &target)? {
            since_tag = Some(tag.name.clone());
            since_commit = Some(tag.commit.clone());
            break;
        }
    }
    let commits = commits_since(git, root, since_commit.as_deref(), &target)?;
    Ok(TagSuggestionSource {
        today: chrono::Local::now().format("%Y-%m-%d").to_string(),
        branch,
        target,
        selected_commit,
        tags,
        since_tag,
        commits,
    })
}

fn resolve_target(git: &GitContext, root: &Path, target: Option<&str>) -> Result<String, String> {
    let Some(id) = target else {
        return git::head_oid(git, root).map(|oid| oid.trim().to_owned());
    };
    if !git::is_object_id(id) {
        return Err("Refresh history to load the full commit id".into());
    }
    let resolved = git::text(git::run(
        git,
        root,
        &[
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!("{id}^{{commit}}"),
        ],
    )?)?;
    if !resolved.trim().eq_ignore_ascii_case(id) {
        return Err("The selected object is not a commit.".into());
    }
    Ok(id.to_owned())
}

fn read_recent_tags(git: &GitContext, root: &Path) -> Result<Vec<TagHistoryEntry>, String> {
    let output = git::run(
        git,
        root,
        &[
            "for-each-ref",
            "--sort=-creatordate",
            &format!("--count={TAG_LIMIT}"),
            "--format=%(refname:short)%00%(creatordate:unix)%00%(creatordate:short)%00%(*objectname)%00%(objectname)%00%(contents:subject)%00%(contents:body)%00",
            "refs/tags/",
        ],
    )?;
    parse_tag_history(&output)
}

fn commits_since(
    git: &GitContext,
    root: &Path,
    since: Option<&str>,
    target: &str,
) -> Result<Vec<String>, String> {
    let range;
    let revision = if let Some(since) = since {
        range = format!("{since}..{target}");
        range.as_str()
    } else {
        target
    };
    let output = git::text(git::run(
        git,
        root,
        &[
            "log",
            "-n",
            &COMMIT_LIMIT.to_string(),
            "--format=%h %s",
            "--end-of-options",
            revision,
        ],
    )?)?;
    Ok(output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(COMMIT_LIMIT)
        .map(str::to_owned)
        .collect())
}

fn parse_tag_history(bytes: &[u8]) -> Result<Vec<TagHistoryEntry>, String> {
    let text = String::from_utf8(bytes.to_vec())
        .map_err(|_| "Could not read the tag history.".to_owned())?;
    // Git prints one NUL-terminated field sequence per tag and then a newline.
    // The newline stays attached to the next name, so each field is trimmed.
    // name, unix time, short date, peeled commit, object, subject, body.
    let parts: Vec<&str> = text.split('\0').collect();
    let mut tags = Vec::new();
    let mut index = 0;
    while index + 7 <= parts.len() {
        if tags.len() == TAG_LIMIT {
            break;
        }
        let name = parts[index].trim();
        let created_on = parts[index + 2].trim();
        let peeled = parts[index + 3].trim();
        let object = parts[index + 4].trim();
        if name.is_empty() {
            return Err("Could not read the tag history.".into());
        }
        let commit = if git::is_object_id(peeled) {
            peeled
        } else if git::is_object_id(object) {
            object
        } else {
            return Err("Could not read the tag history.".into());
        };
        tags.push(TagHistoryEntry {
            name: name.to_owned(),
            created_on: created_on.to_owned(),
            commit: commit.to_owned(),
            message: limit_chars(
                &join_message(parts[index + 5], parts[index + 6]),
                MESSAGE_CHARS,
            ),
        });
        index += 7;
    }
    if tags.len() < TAG_LIMIT && parts[index..].iter().any(|part| !part.trim().is_empty()) {
        return Err("Could not read the tag history.".into());
    }
    Ok(tags)
}

fn join_message(subject: &str, body: &str) -> String {
    let subject = subject.trim();
    let body = body.trim();
    if subject.is_empty() {
        body.to_owned()
    } else if body.is_empty() {
        subject.to_owned()
    } else {
        format!("{subject}\n\n{body}")
    }
}

fn limit_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut end = text.len();
    for (index, (byte, _)) in text.char_indices().enumerate() {
        if index == max {
            end = byte;
            break;
        }
    }
    let mut shortened = text[..end].trim_end().to_owned();
    shortened.push('…');
    shortened
}

#[cfg(test)]
mod tests {
    use super::*;

    fn history_record(fields: &[&str]) -> String {
        let mut record = fields.join("\u{0}");
        record.push('\u{0}');
        record.push('\n');
        record
    }

    #[test]
    fn parses_annotated_tags_and_lightweight_tags_with_multiline_messages() {
        let peeled = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let tag_object = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let commit = "cccccccccccccccccccccccccccccccccccccccc";
        let raw =
            history_record(&[
                "2026.09.29",
                "1729368000",
                "2026-09-29",
                peeled,
                tag_object,
                "Release",
                "Line one\nLine two",
            ]) + &history_record(&["2026.09.28", "1729281600", "2026-09-28", "", commit, "", ""]);
        let tags = parse_tag_history(raw.as_bytes()).unwrap();
        assert_eq!(tags.len(), 2);
        assert_eq!(tags[0].name, "2026.09.29");
        assert_eq!(tags[0].created_on, "2026-09-29");
        assert_eq!(tags[0].commit, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        assert_eq!(tags[0].message, "Release\n\nLine one\nLine two");
        assert_eq!(tags[1].name, "2026.09.28");
        assert_eq!(tags[1].commit, "cccccccccccccccccccccccccccccccccccccccc");
        assert!(tags[1].message.is_empty());
    }

    #[test]
    fn rejects_a_tag_record_without_a_commit() {
        let raw = history_record(&["name", "", "", "", "not-an-id", "", ""]);
        assert!(parse_tag_history(raw.as_bytes()).is_err());
    }
}
