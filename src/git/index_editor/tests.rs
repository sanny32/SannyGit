use super::*;
use crate::test_support::{TempRepo, SYSTEM_GIT};

fn lines(version: Version) -> Vec<String> {
    let Version::Text(lines) = version else {
        panic!("expected text version")
    };
    lines
}

#[test]
fn reads_head_index_and_worktree_without_changing_the_index() {
    let repo = TempRepo::new();
    let path = "file[1].txt";
    repo.write(path, "head\n");
    repo.git(&["--literal-pathspecs", "add", path]);
    repo.git(&["commit", "-m", "base"]);
    let head = repo.git(&["rev-parse", "HEAD"]);
    repo.write(path, "staged\n");
    repo.git(&["--literal-pathspecs", "add", path]);
    let before = repo.git(&["ls-files", "--stage"]);
    repo.write(path, "worktree\n");

    let versions = read(&SYSTEM_GIT, &repo.0, head.trim(), path, path).unwrap();
    assert_eq!(lines(versions.head), ["head"]);
    assert_eq!(lines(versions.index), ["staged"]);
    assert_eq!(lines(versions.worktree), ["worktree"]);
    assert_eq!(repo.git(&["ls-files", "--stage"]), before);
}

#[test]
fn reads_missing_and_binary_versions_independently() {
    let repo = TempRepo::new();
    std::fs::write(repo.0.join("file"), b"binary\0").unwrap();
    let versions = read(&SYSTEM_GIT, &repo.0, "", "file", "file").unwrap();
    assert!(matches!(versions.head, Version::Missing));
    assert!(matches!(versions.index, Version::Missing));
    assert!(matches!(versions.worktree, Version::Unsupported));
}

#[test]
fn reads_the_old_head_path_for_a_staged_rename() {
    let repo = TempRepo::new();
    repo.write("old", "head\n");
    repo.git(&["add", "old"]);
    repo.git(&["commit", "-m", "base"]);
    let head = repo.git(&["rev-parse", "HEAD"]);
    repo.git(&["mv", "old", "new"]);
    let versions = read(&SYSTEM_GIT, &repo.0, head.trim(), "old", "new").unwrap();
    assert_eq!(lines(versions.head), ["head"]);
    assert_eq!(lines(versions.index), ["head"]);
    assert_eq!(lines(versions.worktree), ["head"]);
}
