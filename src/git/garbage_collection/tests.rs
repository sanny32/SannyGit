use super::*;
use crate::test_support::{TempRepo, SYSTEM_GIT};

#[test]
fn normal_gc_keeps_recent_objects_and_stashes() {
    let repo = TempRepo::new();
    repo.write("tracked", "base");
    repo.git(&["add", "tracked"]);
    repo.git(&["commit", "-m", "base"]);
    repo.write("tracked", "stash contents");
    repo.git(&["stash", "push"]);
    repo.write("unreachable", "recent loose object");
    let oid = repo.git(&["hash-object", "-w", "unreachable"]);

    run(&SYSTEM_GIT, &repo.0, Options::default()).unwrap();

    assert_eq!(repo.git(&["cat-file", "-t", oid.trim()]).trim(), "blob");
    assert!(!repo.git(&["stash", "list"]).trim().is_empty());
}

#[test]
fn explicit_options_remove_recent_objects_and_stash_ref() {
    let repo = TempRepo::new();
    repo.write("tracked", "base");
    repo.git(&["add", "tracked"]);
    repo.git(&["commit", "-m", "base"]);
    repo.write("tracked", "stash contents");
    repo.git(&["stash", "push"]);
    repo.write("unreachable", "recent loose object");
    let oid = repo.git(&["hash-object", "-w", "unreachable"]);
    assert!(!repo.git(&["reflog", "show", "HEAD"]).trim().is_empty());

    run(
        &SYSTEM_GIT,
        &repo.0,
        Options {
            prune_recent: true,
            aggressive: true,
            expire_reflogs: true,
        },
    )
    .unwrap();

    assert!(git_run(&SYSTEM_GIT, &repo.0, &["cat-file", "-t", oid.trim()]).is_err());
    assert!(repo.git(&["for-each-ref", "refs/stash"]).trim().is_empty());
    assert!(repo.git(&["reflog", "show", "HEAD"]).trim().is_empty());
    assert_eq!(repo.git(&["show", "HEAD:tracked"]).trim(), "base");
}
