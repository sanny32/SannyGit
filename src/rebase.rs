//! Rebase only after checking the HEAD and branch reviewed in the dialog.
use crate::git;
use crate::git::GitContext;
#[cfg(test)]
use crate::merge;
use std::path::Path;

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
mod tests {
    use super::*;
    use crate::test_support::TempRepo;
    use crate::test_support::SYSTEM_GIT;

    fn fixture() -> (TempRepo, String, String) {
        let repo = TempRepo::new();
        repo.write("base", "base\n");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-m", "base"]);
        repo.git(&["checkout", "-b", "upstream"]);
        repo.write("upstream", "upstream\n");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-m", "upstream"]);
        let target = merge::head(&SYSTEM_GIT, &repo.0).unwrap();
        repo.git(&["checkout", "main"]);
        repo.write("local", "local\n");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-m", "local"]);
        let before = merge::head(&SYSTEM_GIT, &repo.0).unwrap();
        (repo, before, target)
    }

    #[test]
    fn replays_commits_without_updating_other_branches() {
        let (repo, before, target) = fixture();
        repo.git(&["branch", "keep"]);
        repo.git(&["config", "rebase.updateRefs", "true"]);
        repo.git(&["config", "rebase.autoStash", "true"]);
        execute(&SYSTEM_GIT, &repo.0, &before, "main", &target).unwrap();
        assert_ne!(merge::head(&SYSTEM_GIT, &repo.0).unwrap(), before);
        assert_eq!(
            repo.git(&["show", "-s", "--format=%P", "HEAD"]).trim(),
            target
        );
        assert_eq!(repo.git(&["rev-parse", "keep"]).trim(), before);
        assert_eq!(repo.git(&["rev-parse", "upstream"]).trim(), target);
        assert_eq!(
            std::fs::read_to_string(repo.0.join("local")).unwrap(),
            "local\n"
        );
        assert!(git::load(&SYSTEM_GIT, &repo.0).unwrap().changes.is_empty());
    }

    #[test]
    fn rejects_stale_head_changed_branch_invalid_target_and_local_changes() {
        let (repo, before, target) = fixture();
        assert!(execute(&SYSTEM_GIT, &repo.0, &target, "main", &target).is_err());
        assert!(execute(&SYSTEM_GIT, &repo.0, &before, "main", "--all").is_err());
        assert!(execute(&SYSTEM_GIT, &repo.0, &before, "other", &target).is_err());
        repo.write("local", "keep\n");
        assert!(execute(&SYSTEM_GIT, &repo.0, &before, "main", &target).is_err());
        repo.git(&["add", "local"]);
        assert!(execute(&SYSTEM_GIT, &repo.0, &before, "main", &target).is_err());
        assert_eq!(merge::head(&SYSTEM_GIT, &repo.0).unwrap(), before);
        assert_eq!(
            std::fs::read_to_string(repo.0.join("local")).unwrap(),
            "keep\n"
        );
    }

    #[test]
    fn reports_conflicts_blocks_retries_and_allows_external_abort() {
        let (repo, before, target) = fixture();
        repo.git(&["checkout", "upstream"]);
        repo.write("local", "conflicting\n");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-m", "conflict"]);
        let conflicting = merge::head(&SYSTEM_GIT, &repo.0).unwrap();
        repo.git(&["checkout", "main"]);
        let error = execute(&SYSTEM_GIT, &repo.0, &before, "main", &conflicting).unwrap_err();
        assert!(error.contains("Continue or Abort"));
        assert!(git::load(&SYSTEM_GIT, &repo.0)
            .unwrap()
            .changes
            .iter()
            .any(|file| file.kind == crate::models::ChangeKind::Conflicted));
        assert!(execute(&SYSTEM_GIT, &repo.0, &before, "main", &target)
            .unwrap_err()
            .contains("in-progress"));
        repo.git(&["rebase", "--abort"]);
        assert_eq!(merge::head(&SYSTEM_GIT, &repo.0).unwrap(), before);
    }

    #[test]
    fn step_applies_one_queued_commit_and_finishes_on_last_step() {
        let repo = paused_rebase(false);
        assert!(step(&SYSTEM_GIT, &repo.0).unwrap());
        assert_eq!(repo.git(&["log", "-1", "--format=%s"]).trim(), "next");
        assert!(!repo.0.join("last").exists());
        assert_eq!(
            git::load(&SYSTEM_GIT, &repo.0).unwrap().sequencing,
            git::Sequencing::Rebase
        );
        assert!(!step(&SYSTEM_GIT, &repo.0).unwrap());
        assert_eq!(repo.git(&["log", "-1", "--format=%s"]).trim(), "last");
        assert_eq!(repo.git(&["branch", "--show-current"]).trim(), "main");
    }

    #[test]
    fn conflict_during_step_leaves_continue_free_to_finish() {
        let repo = paused_rebase(true);
        assert!(step(&SYSTEM_GIT, &repo.0).is_err());
        assert!(git::load(&SYSTEM_GIT, &repo.0)
            .unwrap()
            .changes
            .iter()
            .any(|file| file.kind == crate::models::ChangeKind::Conflicted));
        repo.write("other", "resolved next conflict\n");
        repo.git(&["add", "other"]);
        continue_rebase(&SYSTEM_GIT, &repo.0).unwrap();
        assert_eq!(repo.git(&["log", "-1", "--format=%s"]).trim(), "last");
        assert_eq!(repo.git(&["branch", "--show-current"]).trim(), "main");
    }

    fn paused_rebase(second_conflict: bool) -> TempRepo {
        let (repo, _, _) = fixture();
        repo.git(&["config", "core.editor", "true"]);
        repo.git(&["checkout", "upstream"]);
        repo.write("local", "conflict\n");
        if second_conflict {
            repo.write("other", "upstream\n");
        }
        repo.git(&["add", "."]);
        repo.git(&["commit", "-m", "upstream conflicts"]);
        let target = merge::head(&SYSTEM_GIT, &repo.0).unwrap();
        repo.git(&["checkout", "main"]);
        repo.write("other", "next\n");
        repo.git(&["add", "other"]);
        repo.git(&["commit", "-m", "next"]);
        repo.write("last", "last\n");
        repo.git(&["add", "last"]);
        repo.git(&["commit", "-m", "last"]);
        let before = merge::head(&SYSTEM_GIT, &repo.0).unwrap();
        assert!(execute(&SYSTEM_GIT, &repo.0, &before, "main", &target).is_err());
        repo.write("local", "resolved first conflict\n");
        repo.git(&["add", "local"]);
        repo
    }

    #[test]
    fn preserves_ignored_files_that_collide_with_the_target() {
        let (repo, before, target) = fixture();
        repo.write(".git/info/exclude", "upstream\n");
        repo.write("upstream", "keep ignored bytes\n");
        assert!(git::load(&SYSTEM_GIT, &repo.0).unwrap().changes.is_empty());
        assert!(execute(&SYSTEM_GIT, &repo.0, &before, "main", &target).is_err());
        assert_eq!(merge::head(&SYSTEM_GIT, &repo.0).unwrap(), before);
        assert_eq!(
            std::fs::read_to_string(repo.0.join("upstream")).unwrap(),
            "keep ignored bytes\n"
        );
        assert!(git::load(&SYSTEM_GIT, &repo.0).unwrap().changes.is_empty());
    }
}
