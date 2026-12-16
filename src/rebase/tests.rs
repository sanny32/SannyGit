use super::*;
use crate::merge;
use crate::test_support::{TempRepo, SYSTEM_GIT};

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
fn rebase_to_head_replays_selected_branch_onto_current_head() {
    let (repo, head, _) = fixture();
    execute_to_head(&SYSTEM_GIT, &repo.0, &head, "main", "upstream").unwrap();
    assert_eq!(repo.git(&["branch", "--show-current"]).trim(), "upstream");
    assert_eq!(
        repo.git(&["show", "-s", "--format=%P", "HEAD"]).trim(),
        head
    );
    assert_eq!(
        std::fs::read_to_string(repo.0.join("upstream")).unwrap(),
        "upstream\n"
    );
    assert_eq!(
        std::fs::read_to_string(repo.0.join("local")).unwrap(),
        "local\n"
    );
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

fn three_commit_repo() -> (TempRepo, Vec<String>) {
    let repo = TempRepo::new();
    let mut hashes = Vec::new();
    for (file, msg) in [("a.txt", "first"), ("b.txt", "second"), ("c.txt", "third")] {
        repo.write(file, &format!("{msg}\n"));
        repo.git(&["add", file]);
        repo.git(&["commit", "-m", msg]);
        hashes.push(merge::head(&SYSTEM_GIT, &repo.0).unwrap());
    }
    (repo, hashes)
}

#[test]
fn interactive_rebase_rewords_drops_and_reorders_commits() {
    let (repo, hashes) = three_commit_repo();
    let mut plan =
        interactive::load_plan(&SYSTEM_GIT, &repo.0, "main", &hashes[2], &hashes[1], true).unwrap();
    assert_eq!(plan.entries.len(), 2);
    plan.entries[0].action = interactive::TodoAction::Reword;
    plan.entries[0].edited_message = "second reworded".into();
    plan.entries[1].action = interactive::TodoAction::Drop;

    let outcome =
        interactive::execute_plan(&SYSTEM_GIT, &repo.0, &hashes[2], "main", &plan, true).unwrap();
    assert_eq!(outcome, interactive::InteractiveOutcome::Completed);
    assert_eq!(
        repo.git(&["log", "-1", "--format=%s"]).trim(),
        "second reworded"
    );
    assert!(!repo.0.join("c.txt").exists());
}

#[test]
fn squash_combines_range_with_custom_message() {
    let (repo, hashes) = three_commit_repo();
    let outcome = interactive::execute_squash(
        &SYSTEM_GIT,
        &repo.0,
        &hashes[2],
        "main",
        &hashes[1],
        "combined b and c",
        true,
    )
    .unwrap();
    assert_eq!(outcome, interactive::InteractiveOutcome::Completed);
    assert_eq!(
        repo.git(&["log", "-1", "--format=%s"]).trim(),
        "combined b and c"
    );
    assert_eq!(
        repo.git(&["log", "--format=%s"])
            .lines()
            .collect::<Vec<_>>(),
        vec!["combined b and c", "first"]
    );
    assert!(repo.0.join("b.txt").exists());
    assert!(repo.0.join("c.txt").exists());
}

#[test]
fn modify_pauses_at_commit_and_continues_cleanly() {
    let (repo, hashes) = three_commit_repo();
    let outcome =
        interactive::execute_modify(&SYSTEM_GIT, &repo.0, &hashes[2], "main", &hashes[1], true)
            .unwrap();
    assert_eq!(outcome, interactive::InteractiveOutcome::Paused);
    assert_eq!(
        git::load(&SYSTEM_GIT, &repo.0).unwrap().sequencing,
        git::Sequencing::Rebase
    );
    assert_eq!(repo.git(&["log", "-1", "--format=%s"]).trim(), "second");

    repo.write("b.txt", "modified second\n");
    repo.git(&["add", "b.txt"]);
    repo.git(&["commit", "--amend", "--no-edit"]);
    continue_rebase(&SYSTEM_GIT, &repo.0).unwrap();

    assert_eq!(repo.git(&["log", "-1", "--format=%s"]).trim(), "third");
    assert_eq!(
        std::fs::read_to_string(repo.0.join("b.txt")).unwrap(),
        "modified second\n"
    );
}

#[test]
fn split_pauses_unstages_commit_and_replays_descendants() {
    let (repo, hashes) = three_commit_repo();
    let outcome =
        interactive::execute_split(&SYSTEM_GIT, &repo.0, &hashes[2], "main", &hashes[1], true)
            .unwrap();
    assert_eq!(outcome, interactive::InteractiveOutcome::Paused);
    let snapshot = git::load(&SYSTEM_GIT, &repo.0).unwrap();
    assert_eq!(snapshot.sequencing, git::Sequencing::Rebase);
    assert!(snapshot.changes.iter().any(|file| file.path == "b.txt"));

    repo.write("b1.txt", "part 1\n");
    repo.git(&["add", "b1.txt"]);
    repo.git(&["commit", "-m", "second part 1"]);
    repo.git(&["add", "b.txt"]);
    repo.git(&["commit", "-m", "second part 2"]);
    continue_rebase(&SYSTEM_GIT, &repo.0).unwrap();

    assert_eq!(
        repo.git(&["log", "--format=%s"])
            .lines()
            .collect::<Vec<_>>(),
        vec!["third", "second part 2", "second part 1", "first"]
    );
}
