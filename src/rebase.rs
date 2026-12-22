//! Rebase only after checking the HEAD and branch reviewed in the dialog.
pub(crate) mod interactive;

use crate::git;
use crate::git::GitContext;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RebaseProgress {
    pub branch: String,
    pub onto: String,
    pub step: Option<usize>,
    pub total: Option<usize>,
    pub stopped_commit: Option<String>,
    pub stopped_subject: Option<String>,
}

impl RebaseProgress {
    pub fn banner_label(&self) -> String {
        let mut out = crate::i18n::tr_msg("Rebase in progress");
        if !self.branch.is_empty() {
            out.push_str(": ");
            out.push_str(&self.branch);
        }
        if let (Some(step), Some(total)) = (self.step, self.total) {
            out.push_str(&format!(" ({step}/{total})"));
        }
        if let Some(subject) = self
            .stopped_subject
            .as_deref()
            .filter(|text| !text.is_empty())
        {
            out.push_str(" — ");
            out.push_str(subject);
        }
        out
    }

    pub fn tooltip(&self) -> String {
        let mut lines = Vec::new();
        if !self.branch.is_empty() {
            lines.push(format!("Branch: {}", self.branch));
        }
        if !self.onto.is_empty() {
            let short = &self.onto[..self.onto.len().min(7)];
            lines.push(format!("Onto: {short}"));
        }
        if let (Some(step), Some(total)) = (self.step, self.total) {
            lines.push(format!("Step: {step} of {total}"));
        }
        if let Some(commit) = self.stopped_commit.as_deref() {
            let short = &commit[..commit.len().min(7)];
            lines.push(format!("Stopped at: {short}"));
        }
        if let Some(subject) = self.stopped_subject.as_deref() {
            lines.push(format!("Commit: {subject}"));
        }
        lines.join("\n")
    }
}

pub fn detect_progress(git_dir: &Path) -> Option<RebaseProgress> {
    let dir = ["rebase-merge", "rebase-apply"]
        .into_iter()
        .map(|name| git_dir.join(name))
        .find(|path| path.is_dir())?;
    let read_trimmed = |name: &str| -> Option<String> {
        let text = std::fs::read_to_string(dir.join(name)).ok()?;
        let trimmed = text.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_owned())
    };
    let branch = read_trimmed("head-name")
        .map(|name| name.strip_prefix("refs/heads/").unwrap_or(&name).to_owned())
        .unwrap_or_default();
    let onto = read_trimmed("onto").unwrap_or_default();
    let step = read_trimmed("msgnum")
        .or_else(|| read_trimmed("next"))
        .and_then(|value| value.parse::<usize>().ok());
    let total = read_trimmed("end")
        .or_else(|| read_trimmed("last"))
        .and_then(|value| value.parse::<usize>().ok());
    let stopped_commit = read_trimmed("stopped-sha");
    let stopped_subject = read_trimmed("message")
        .or_else(|| read_trimmed("msg-clean"))
        .and_then(|text| text.lines().next().map(|line| line.trim().to_owned()))
        .filter(|line| !line.is_empty());
    Some(RebaseProgress {
        branch,
        onto,
        step,
        total,
        stopped_commit,
        stopped_subject,
    })
}

pub fn execute(
    git: &GitContext,
    root: &Path,
    expected_head: &str,
    expected_branch: &str,
    target: &str,
) -> Result<(), String> {
    if !git::is_object_id(target) {
        return Err("Select a valid commit before rebasing.".into());
    }
    git::preflight_target(
        git,
        root,
        expected_head,
        expected_branch,
        target,
        git::PreflightOptions {
            allow_untracked: false,
            check_untracked_collisions: false,
            head_changed: "HEAD changed. Close and reopen Rebase before retrying.",
            branch_changed: "The current branch changed. Close and reopen Rebase before retrying.",
            local_changes: "Commit or stash local changes before rebasing.",
        },
    )?;
    // Pin the chosen commit and keep configuration from enabling interactive
    // steps, autostashing, or rewriting other local branches.
    git::run(git, root, &[
        "rebase", "--merge", "--no-autostash", "--no-autosquash",
        "--no-rebase-merges", "--no-update-refs", "--no-fork-point", target,
    ])
    .map(|_| ())
    .map_err(|error| format!("{error}\nIf conflicts occurred, resolve them in the working tree, then use Continue or Abort."))
}

/// Rebase a selected local branch onto the current HEAD commit.
pub fn execute_to_head(
    git: &GitContext,
    root: &Path,
    expected_head: &str,
    expected_branch: &str,
    source_branch: &str,
) -> Result<(), String> {
    let source_branch = source_branch.trim();
    if source_branch.is_empty() || source_branch.starts_with('-') {
        return Err("Select a valid local branch before rebasing.".into());
    }
    if source_branch == expected_branch {
        return Err("Select a branch other than the current branch.".into());
    }
    let rev = format!("refs/heads/{source_branch}^{{commit}}");
    let source_oid = git::text(git::run(
        git,
        root,
        &["rev-parse", "--verify", "--end-of-options", &rev],
    )?)?
    .trim()
    .to_owned();
    git::preflight_target(
        git,
        root,
        expected_head,
        expected_branch,
        &source_oid,
        git::PreflightOptions {
            allow_untracked: false,
            check_untracked_collisions: false,
            head_changed: "HEAD changed. Close and reopen Rebase To HEAD before retrying.",
            branch_changed:
                "The current branch changed. Close and reopen Rebase To HEAD before retrying.",
            local_changes: "Commit or stash local changes before rebasing.",
        },
    )?;
    git::run(
        git,
        root,
        &[
            "rebase",
            "--merge",
            "--no-autostash",
            "--no-autosquash",
            "--no-rebase-merges",
            "--no-update-refs",
            "--no-fork-point",
            expected_head,
            source_branch,
        ],
    )
    .map(|_| ())
    .map_err(|error| {
        format!(
            "{error}\nIf conflicts occurred, resolve them in the working tree, then use Continue or Abort."
        )
    })
}

pub fn abort(git: &GitContext, root: &Path) -> Result<(), String> {
    git::run(git, root, &["rebase", "--abort"]).map(|_| ())
}

pub fn continue_rebase(git: &GitContext, root: &Path) -> Result<(), String> {
    git::run(git, root, &["rebase", "--continue"]).map(|_| ())
}

/// Resume the active rebase and stop after the next queued commit.
pub fn step(git: &GitContext, root: &Path) -> Result<bool, String> {
    let todo = git::operation_directory(git, root)?.join("rebase-merge/git-rebase-todo");
    let original = std::fs::read(&todo).map_err(|error| {
        format!("Rebase Step requires a readable merge-backend rebase plan: {error}")
    })?;
    let commands = original
        .split_inclusive(|byte| *byte == b'\n')
        .scan(0, |offset, line| {
            *offset += line.len();
            Some((*offset, line.trim_ascii_start()))
        })
        .filter(|(_, line)| !line.is_empty() && !line.starts_with(b"#"))
        .take(2)
        .collect::<Vec<_>>();

    // Git keeps the whitespace on todo lines it has not executed yet. Use a
    // distinguishable break so a failed continue can remove only our pause.
    const PAUSE: &[u8] = b"break \t \t\n";
    if let [(end, first), ..] = commands.as_slice() {
        let command = first.split(|byte| byte.is_ascii_whitespace()).next();
        match command {
            Some(b"pick" | b"p" | b"reword" | b"r") => {}
            Some(b"break" | b"b" | b"edit" | b"e") => {
                return continue_rebase(git, root).map(|()| true);
            }
            _ => {
                return Err(
                    "The next rebase instruction is not a single commit. Use Continue.".into(),
                )
            }
        }
        if commands.len() > 1 {
            if original.windows(PAUSE.len()).any(|line| line == PAUSE) {
                return Err("A rebase step is already scheduled. Use Continue.".into());
            }
            let mut updated = original.clone();
            updated.splice(*end..*end, PAUSE.iter().copied());
            git::atomic_write(&todo, &updated)?;

            if let Err(error) = continue_rebase(git, root) {
                // A failed pick can advance the todo, so restoring the
                // original file would replay an instruction Git already ran.
                let cleanup = (|| {
                    let mut remaining = std::fs::read(&todo).map_err(|error| error.to_string())?;
                    if let Some(offset) = remaining
                        .split_inclusive(|byte| *byte == b'\n')
                        .scan(0, |offset, line| {
                            let start = *offset;
                            *offset += line.len();
                            Some((start, line))
                        })
                        .find_map(|(offset, line)| (line == PAUSE).then_some(offset))
                    {
                        remaining.drain(offset..offset + PAUSE.len());
                        git::atomic_write(&todo, &remaining)?;
                    }
                    Ok::<_, String>(())
                })();
                return Err(match cleanup {
                    Ok(()) => error,
                    Err(cleanup) => {
                        format!("{error}\nCould not remove the scheduled rebase pause: {cleanup}")
                    }
                });
            }
            return Ok(true);
        }
    }
    continue_rebase(git, root)?;
    todo.try_exists().map_err(|error| error.to_string())
}

pub fn skip(git: &GitContext, root: &Path) -> Result<(), String> {
    git::run(git, root, &["rebase", "--skip"]).map(|_| ())
}

#[cfg(test)]
mod tests;
