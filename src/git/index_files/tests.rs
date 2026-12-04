use super::*;
use crate::test_support::{TempRepo, SYSTEM_GIT};

#[test]
fn reads_index_flags_without_treating_hidden_modifications_as_status_rows() {
    let repo = TempRepo::new();
    for path in ["clean file", "assumed", "sparse", "both"] {
        repo.write(path, "base\n");
    }
    repo.git(&["add", "--all"]);
    repo.git(&["commit", "-m", "base"]);
    repo.git(&["update-index", "--assume-unchanged", "assumed", "both"]);
    repo.git(&["update-index", "--skip-worktree", "sparse", "both"]);
    repo.write("assumed", "local edit\n");
    repo.write("untracked", "new\n");
    let files = index_files(&SYSTEM_GIT, &repo.0).unwrap();
    assert_eq!(files.len(), 4);
    assert_eq!(files["clean file"], IndexFlags::default());
    assert_eq!(
        files["assumed"],
        IndexFlags {
            assume_unchanged: true,
            skip_worktree: false
        }
    );
    assert_eq!(
        files["sparse"],
        IndexFlags {
            assume_unchanged: false,
            skip_worktree: true
        }
    );
    assert_eq!(
        files["both"],
        IndexFlags {
            assume_unchanged: true,
            skip_worktree: true
        }
    );
    let status = crate::git::load(&SYSTEM_GIT, &repo.0).unwrap();
    assert_eq!(status.changes.len(), 1);
    assert_eq!(status.changes[0].path, "untracked");
}

#[test]
fn preserves_path_whitespace_and_deduplicates_index_stages() {
    let files = parse_index_files("M  space\nfile\0M  space\nfile\0s both\0").unwrap();
    assert_eq!(files.len(), 2);
    assert_eq!(files[" space\nfile"], IndexFlags::default());
    assert!(files["both"].assume_unchanged && files["both"].skip_worktree);
    assert!(parse_index_files("broken").is_err());
}

#[test]
fn sets_and_clears_each_flag_on_multiple_paths_without_changing_content() {
    let repo = TempRepo::new();
    let paths = ["first file".to_owned(), "second".to_owned()];
    for path in &paths {
        repo.write(path, "staged\n");
    }
    repo.git(&["add", "--all"]);
    repo.write("first file", "working copy\n");
    let original = repo.git(&["ls-files", "--stage"]);
    let apply = |flag, enabled| set_flag(&SYSTEM_GIT, &repo.0, &paths, flag, enabled).unwrap();
    let flags = || index_files(&SYSTEM_GIT, &repo.0).unwrap();
    apply(IndexFlag::AssumeUnchanged, true);
    apply(IndexFlag::SkipWorktree, true);
    assert!(flags()
        .values()
        .all(|flags| flags.assume_unchanged && flags.skip_worktree));
    apply(IndexFlag::AssumeUnchanged, false);
    assert!(flags()
        .values()
        .all(|flags| !flags.assume_unchanged && flags.skip_worktree));
    apply(IndexFlag::SkipWorktree, false);
    assert!(flags()
        .values()
        .all(|flags| *flags == IndexFlags::default()));
    assert_eq!(repo.git(&["ls-files", "--stage"]), original);
    assert_eq!(
        std::fs::read(repo.0.join("first file")).unwrap(),
        b"working copy\n"
    );
}

#[test]
fn rejects_untracked_members_before_updating_the_index() {
    let repo = TempRepo::new();
    repo.write("tracked", "contents\n");
    repo.git(&["add", "tracked"]);
    repo.write("untracked", "contents\n");
    assert!(set_flag(
        &SYSTEM_GIT,
        &repo.0,
        &["tracked".into(), "untracked".into()],
        IndexFlag::SkipWorktree,
        true,
    )
    .is_err());
    assert_eq!(
        index_files(&SYSTEM_GIT, &repo.0).unwrap()["tracked"],
        IndexFlags::default()
    );
}
