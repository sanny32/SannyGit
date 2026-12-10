use super::*;
use crate::test_support::{TempRepo, SYSTEM_GIT};

fn commit(repo: &TempRepo, message: &str) -> String {
    repo.git(&["add", "."]);
    repo.git(&["commit", "--allow-empty", "-m", message]);
    head_oid(&SYSTEM_GIT, &repo.0).unwrap()
}

#[test]
fn rewrites_root_and_descendants_without_changing_files_index_or_other_refs() {
    let repo = TempRepo::new();
    repo.write("tracked", "original\n");
    let target = commit(&repo, "Original");
    repo.write("tracked", "committed\n");
    let head = commit(&repo, "Descendant\n\nBody");
    repo.git(&["branch", "keep"]);
    repo.git(&["tag", "original", &target]);
    repo.write("tracked", "staged\n");
    repo.git(&["add", "tracked"]);
    repo.write("tracked", "unstaged\n");
    repo.write("untracked", "untracked\n");
    let staged = repo.git(&["diff", "--cached"]);
    let unstaged = repo.git(&["diff"]);
    let tree = repo.git(&["rev-parse", "HEAD^{tree}"]);
    let author = repo.git(&["show", "-s", "--format=%an %ae %aI", &target]);

    execute(
        &SYSTEM_GIT,
        &repo.0,
        "main",
        &head,
        &target,
        "New subject\n\n# Body",
        false,
    )
    .unwrap();
    assert_ne!(head_oid(&SYSTEM_GIT, &repo.0).unwrap(), head);
    assert_eq!(
        repo.git(&["show", "-s", "--format=%B", "HEAD"]),
        "Descendant\n\nBody\n\n"
    );
    assert_eq!(
        repo.git(&["show", "-s", "--format=%B", "HEAD^"]),
        "New subject\n\n# Body\n\n"
    );
    assert_eq!(
        repo.git(&["show", "-s", "--format=%an %ae %aI", "HEAD^"]),
        author
    );
    assert_eq!(repo.git(&["rev-parse", "HEAD^{tree}"]), tree);
    assert_eq!(repo.git(&["rev-parse", "keep"]).trim(), head);
    assert_eq!(repo.git(&["rev-parse", "original"]).trim(), target);
    assert_eq!(repo.git(&["diff", "--cached"]), staged);
    assert_eq!(repo.git(&["diff"]), unstaged);
    assert_eq!(
        std::fs::read_to_string(repo.0.join("untracked")).unwrap(),
        "untracked\n"
    );
}

#[test]
fn rewrites_second_parent_history_and_keeps_merge_topology() {
    let repo = TempRepo::new();
    let base = commit(&repo, "Base");
    repo.git(&["checkout", "-b", "side"]);
    let side = commit(&repo, "Side");
    repo.git(&["checkout", "main"]);
    let first = commit(&repo, "First parent");
    repo.git(&["merge", "--no-ff", "-m", "Merge", "side"]);
    let head = head_oid(&SYSTEM_GIT, &repo.0).unwrap();

    execute(
        &SYSTEM_GIT,
        &repo.0,
        "main",
        &head,
        &side,
        "Edited side",
        false,
    )
    .unwrap();
    assert_eq!(repo.git(&["rev-parse", "HEAD^1"]).trim(), first);
    assert_eq!(repo.git(&["rev-parse", "HEAD^2^"]).trim(), base);
    assert_eq!(
        repo.git(&["show", "-s", "--format=%s", "HEAD^2"]).trim(),
        "Edited side"
    );
    assert_eq!(repo.git(&["rev-parse", "side"]).trim(), side);
}

#[test]
fn rejects_stale_branch_unreachable_commit_and_invalid_message() {
    let repo = TempRepo::new();
    let base = commit(&repo, "Base");
    repo.git(&["checkout", "-b", "side"]);
    let side = commit(&repo, "Side");
    repo.git(&["checkout", "main"]);
    let head = commit(&repo, "Head");
    for (branch, expected_head, target, message) in [
        ("main", base.as_str(), base.as_str(), "Edited"),
        ("side", head.as_str(), base.as_str(), "Edited"),
        ("main", head.as_str(), side.as_str(), "Edited"),
        ("main", head.as_str(), head.as_str(), " "),
    ] {
        assert!(execute(
            &SYSTEM_GIT,
            &repo.0,
            branch,
            expected_head,
            target,
            message,
            false
        )
        .is_err());
        assert_eq!(head_oid(&SYSTEM_GIT, &repo.0).unwrap(), head);
    }
    execute(
        &SYSTEM_GIT,
        &repo.0,
        "main",
        &head,
        &head,
        "Edited HEAD",
        false,
    )
    .unwrap();
    assert_eq!(
        repo.git(&["show", "-s", "--format=%s", "HEAD"]).trim(),
        "Edited HEAD"
    );
}
