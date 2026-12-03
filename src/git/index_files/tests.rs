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
