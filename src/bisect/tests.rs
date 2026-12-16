use super::*;
use crate::test_support::{TempRepo, SYSTEM_GIT};

fn linear_repo() -> (TempRepo, Vec<String>) {
    let repo = TempRepo::new();
    let mut commits = Vec::new();
    for index in 1..=5 {
        repo.write("value.txt", &format!("step {index}\n"));
        repo.git(&["add", "value.txt"]);
        repo.git(&["commit", "-m", &format!("commit {index}")]);
        commits.push(repo.git(&["rev-parse", "HEAD"]).trim().to_owned());
    }
    (repo, commits)
}

#[test]
fn start_mark_and_reset_finds_first_bad_commit() {
    let (repo, commits) = linear_repo();
    // commits[0] (step 1) is good, commits[4] (step 5) is bad; culprit is commits[3] (step 4).
    let summary = start(&SYSTEM_GIT, &repo.0, Some(&commits[4]), Some(&commits[0])).unwrap();
    assert!(
        summary.contains("Bisecting:"),
        "unexpected summary: {summary}"
    );

    let snapshot = git::load(&SYSTEM_GIT, &repo.0).unwrap();
    let state = snapshot.bisect.expect("bisect state should be detected");
    assert_eq!(state.start, "main");
    assert!(state.has_bad);
    assert_eq!(state.good_count, 1);

    let mut found = String::new();
    for _ in 0..5 {
        let content = std::fs::read_to_string(repo.0.join("value.txt")).unwrap();
        let step: usize = content
            .trim()
            .strip_prefix("step ")
            .unwrap()
            .parse()
            .unwrap();
        let result = mark(&SYSTEM_GIT, &repo.0, step < 4).unwrap();
        if super::reports_first_bad_commit(&result) {
            found = result;
            break;
        }
    }
    assert!(
        found.starts_with(&commits[3]),
        "expected culprit {}, got: {found}",
        commits[3]
    );

    reset(&SYSTEM_GIT, &repo.0).unwrap();
    let after = git::load(&SYSTEM_GIT, &repo.0).unwrap();
    assert!(after.bisect.is_none());
    assert_eq!(after.branch, "main");
    assert_eq!(after.head, commits[4]);
}

#[test]
fn first_bad_commit_summary_accepts_plain_and_quoted_git_wording() {
    let hash = "262d23155cbe6b48be77fd7a4b160dbdfd684a7e";
    for line in [
        format!("{hash} is the first bad commit"),
        format!("{hash} is the first 'bad' commit"),
    ] {
        let summary = super::summarize_output(&format!("noise\n{line}\n"), "fallback");
        assert_eq!(summary, line);
        assert!(summary.starts_with(hash));
    }
}

#[test]
fn detects_cli_started_bisect_and_blocks_other_operations() {
    let (repo, commits) = linear_repo();
    repo.git(&["bisect", "start", "HEAD", &commits[0]]);
    let snapshot = git::load(&SYSTEM_GIT, &repo.0).unwrap();
    assert!(snapshot.bisect.is_some());
    let err = git::require_no_operation(&SYSTEM_GIT, &repo.0).unwrap_err();
    assert!(err.contains("bisect"));
    reset(&SYSTEM_GIT, &repo.0).unwrap();
    assert!(git::load(&SYSTEM_GIT, &repo.0).unwrap().bisect.is_none());
}

#[test]
fn rejects_dirty_tree_invalid_revs_and_inactive_mark_or_reset() {
    let (repo, _) = linear_repo();
    assert!(mark(&SYSTEM_GIT, &repo.0, true).is_err());
    assert!(reset(&SYSTEM_GIT, &repo.0).is_err());
    assert!(start(&SYSTEM_GIT, &repo.0, Some("--all"), None).is_err());

    repo.write("value.txt", "dirty\n");
    let err = start(&SYSTEM_GIT, &repo.0, Some("HEAD"), None).unwrap_err();
    assert!(err.contains("local changes"));
}
