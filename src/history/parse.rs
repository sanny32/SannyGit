use crate::git::{self, is_object_id as valid_hash, GitContext};
use crate::models::{Commit, History, HistoryEdge};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    path::Path,
};
pub(super) fn parse(bytes: &[u8]) -> Result<Vec<Commit>, String> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    let bytes = bytes
        .strip_suffix(&[0])
        .ok_or("Truncated Git history output")?;
    let fields: Vec<_> = bytes.split(|b| *b == 0).collect();
    if !fields.len().is_multiple_of(6) {
        return Err("Malformed Git history record".into());
    }
    let mut seen = HashSet::new();
    fields
        .as_chunks::<6>()
        .0
        .iter()
        .map(|record| {
            let values: Vec<_> = record
                .iter()
                .map(|field| {
                    std::str::from_utf8(field)
                        .map_err(|_| "Non-UTF-8 history output is not supported".to_owned())
                })
                .collect::<Result<_, _>>()?;
            let hash = values[0];
            let parents: Vec<String> = values[1].split_whitespace().map(str::to_owned).collect();
            if !valid_hash(hash) || parents.iter().any(|p| !valid_hash(p)) || !seen.insert(hash) {
                return Err("Invalid or duplicate commit ID in Git history".into());
            }
            Ok(Commit::new(
                values[5].trim_end_matches('\n'),
                values[2],
                values[3],
                values[4],
                hash,
                parents,
                0,
            ))
        })
        .collect()
}

pub fn prepare(mut commits: Vec<Commit>, truncated: bool) -> History {
    let mut lanes = HashMap::new();
    let mut vacant = BTreeSet::new();
    let mut lane_count = 0;
    let mut max_lane = 0;
    for commit in &mut commits {
        let lane = lanes
            .remove(&commit.hash)
            .unwrap_or_else(|| vacant_lane(&mut vacant, &mut lane_count));
        commit.lane = lane;
        max_lane = max_lane.max(lane);
        vacant.insert(lane);
        for (index, parent) in commit.parents.iter().enumerate() {
            if lanes.contains_key(parent) {
                continue;
            }
            let next = if index == 0 && vacant.remove(&lane) {
                lane
            } else {
                vacant_lane(&mut vacant, &mut lane_count)
            };
            lanes.insert(parent.clone(), next);
        }
    }
    let positions: HashMap<_, _> = commits
        .iter()
        .enumerate()
        .map(|(i, c)| (c.hash.as_str(), i))
        .collect();
    let mut edges = Vec::new();
    for (child, commit) in commits.iter().enumerate() {
        for hash in &commit.parents {
            if let Some(&parent) = positions.get(hash.as_str()) {
                edges.push(HistoryEdge {
                    child,
                    parent,
                    child_lane: commit.lane,
                    parent_lane: commits[parent].lane,
                });
            }
        }
    }
    History {
        commits,
        edges,
        max_lane,
        truncated,
    }
}

fn vacant_lane(vacant: &mut BTreeSet<usize>, lane_count: &mut usize) -> usize {
    vacant.pop_first().unwrap_or_else(|| {
        let lane = *lane_count;
        *lane_count += 1;
        lane
    })
}

/// One entry in a bounded, NUL-delimited commit file list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitFile {
    pub status: String,
    pub path: String,
    pub original_path: Option<String>,
}

pub fn files(
    git: &GitContext,
    root: &Path,
    hash: &str,
    first_parent: Option<&str>,
) -> Result<Vec<CommitFile>, String> {
    let mut args = commit_diff_args(hash, first_parent)?;
    args.extend(["--name-status", "-z", "--find-renames", "--"]);
    parse_files(&git::run(git, root, &args)?)
}

pub(super) fn parse_files(bytes: &[u8]) -> Result<Vec<CommitFile>, String> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    if bytes.last() != Some(&0) {
        return Err("Truncated commit file list".into());
    }
    let fields =
        std::str::from_utf8(bytes).map_err(|_| "Non-UTF-8 file names are not supported yet")?;
    let mut fields = fields[..fields.len() - 1].split('\0');
    let mut files = Vec::new();
    while let Some(status) = fields.next() {
        let rename = status.starts_with('R');
        if !(matches!(status, "A" | "D" | "M" | "T")
            || rename && status[1..].parse::<u8>().is_ok_and(|score| score <= 100))
        {
            return Err("Malformed commit file status".into());
        }
        let source = fields
            .next()
            .filter(|p| !p.is_empty())
            .ok_or("Missing commit file path")?;
        let (path, original_path) = if rename {
            (
                fields
                    .next()
                    .filter(|p| !p.is_empty())
                    .ok_or("Missing renamed file path")?,
                Some(source.to_owned()),
            )
        } else {
            (source, None)
        };
        files.push(CommitFile {
            status: status.to_owned(),
            path: path.to_owned(),
            original_path,
        });
        if files.len() > 5_000 {
            return Err("Commit exceeds the 5,000 file display limit".into());
        }
    }
    Ok(files)
}

fn commit_diff_args<'a>(
    hash: &'a str,
    first_parent: Option<&'a str>,
) -> Result<Vec<&'a str>, String> {
    if !valid_hash(hash) || first_parent.is_some_and(|p| !valid_hash(p)) {
        return Err("Invalid commit ID".into());
    }
    let mut args = vec![
        "diff-tree",
        "--no-commit-id",
        "-r",
        "--no-ext-diff",
        "--no-textconv",
        "--no-color",
    ];
    if let Some(parent) = first_parent {
        args.extend([parent, hash]);
    } else {
        args.extend(["--root", hash]);
    }
    Ok(args)
}

pub fn file_patch(
    git: &GitContext,
    root: &Path,
    hash: &str,
    first_parent: Option<&str>,
    file: &CommitFile,
) -> Result<String, String> {
    let mut args = commit_diff_args(hash, first_parent)?;
    args.extend(["-p", "--find-renames", "--"]);
    if let Some(source) = &file.original_path {
        args.push(source);
    }
    args.push(&file.path);
    let output = git::text(git::run(git, root, &args)?)?;
    git::limit_diff(if output.is_empty() {
        "This file has no text changes against the first parent.".into()
    } else {
        output
    })
}

#[cfg(test)]
pub fn patch(
    git: &GitContext,
    root: &Path,
    hash: &str,
    first_parent: Option<&str>,
) -> Result<String, String> {
    let mut args = commit_diff_args(hash, first_parent)?;
    args.extend(["-p", "--find-renames", "--"]);
    let output = git::text(git::run(git, root, &args)?)?;
    git::limit_diff(if output.is_empty() {
        "This commit has no text changes against its first parent.".into()
    } else {
        output
    })
}
