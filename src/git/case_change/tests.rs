use super::*;
use crate::test_support::{TempRepo, SYSTEM_GIT};

#[test]
fn stages_case_only_rename_and_keeps_staged_and_worktree_edits() {
    let repo = TempRepo::new();
    repo.write("Read Me.txt", "original\n");
    repo.git(&["add", "Read Me.txt"]);
    repo.git(&["commit", "-m", "base"]);
    repo.write("Read Me.txt", "already staged\n");
    repo.git(&["add", "Read Me.txt"]);
    std::fs::rename(repo.0.join("Read Me.txt"), repo.0.join("intermediate")).unwrap();
    std::fs::rename(repo.0.join("intermediate"), repo.0.join("read me.txt")).unwrap();
    repo.write("read me.txt", "local edit\n");
    fix(
        &SYSTEM_GIT,
        &repo.0,
        &["Read Me.txt".into(), "read me.txt".into()],
    )
    .unwrap();
    assert_eq!(repo.git(&["ls-files"]).trim(), "read me.txt");
    assert_eq!(repo.git(&["show", ":read me.txt"]).trim(), "already staged");
    assert_eq!(
        std::fs::read(repo.0.join("read me.txt")).unwrap(),
        b"local edit\n"
    );
}

#[test]
fn stages_multiple_case_only_renames_as_renames() {
    let repo = TempRepo::new();
    for (old, data) in [("First", "one\n"), ("Second", "two\n")] {
        repo.write(old, data);
    }
    repo.git(&["add", "--all"]);
    repo.git(&["commit", "-m", "base"]);
    for (old, new) in [("First", "first"), ("Second", "second")] {
        std::fs::rename(repo.0.join(old), repo.0.join("intermediate")).unwrap();
        std::fs::rename(repo.0.join("intermediate"), repo.0.join(new)).unwrap();
    }
    fix(&SYSTEM_GIT, &repo.0, &["first".into(), "Second".into()]).unwrap();
    let changes = repo.git(&["diff", "--cached", "--name-status", "-M"]);
    assert!(changes.contains("R100\tFirst\tfirst"), "{changes}");
    assert!(changes.contains("R100\tSecond\tsecond"), "{changes}");
}

#[test]
fn flagged_entries_are_left_intact() {
    let repo = TempRepo::new();
    repo.write("File", "content\n");
    repo.git(&["add", "File"]);
    repo.git(&["update-index", "--assume-unchanged", "File"]);
    std::fs::rename(repo.0.join("File"), repo.0.join("intermediate")).unwrap();
    std::fs::rename(repo.0.join("intermediate"), repo.0.join("file")).unwrap();
    assert!(fix(&SYSTEM_GIT, &repo.0, &["File".into()]).is_err());
    assert_eq!(repo.git(&["ls-files", "-v"]).trim(), "h File");
}

#[test]
fn unchanged_spelling_keeps_index_untouched() {
    let repo = TempRepo::new();
    repo.write("File", "content\n");
    repo.git(&["add", "File"]);
    assert!(fix(&SYSTEM_GIT, &repo.0, &["File".into()]).is_err());
    assert_eq!(repo.git(&["ls-files"]).trim(), "File");
}
