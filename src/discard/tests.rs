use super::*;
use crate::test_support::SYSTEM_GIT;
use crate::{git::CommitContents, test_support::TempRepo};

fn reset_base(repo: &TempRepo, head: &str) {
    repo.git(&["reset", "--hard", head]);
    repo.git(&["clean", "-fdx"]);
}

#[test]
fn batch_and_single_restore_and_delete_preserve_staged_and_unrelated_state() {
    let repo = base();
    let base_head = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();

    // 1. Batch preflight and execution preserve index and unselected files.
    repo.write("file", "staged\n");
    repo.git(&["add", "file"]);
    repo.write("file", "unstaged\n");
    repo.write("new", "new\n");
    repo.write("other", "keep\n");
    let index = repo.git(&["ls-files", "--stage"]);
    let paths = ["file".into(), "new".into()];
    let entries = prepare_many(&SYSTEM_GIT, &repo.0, &paths, false, false).unwrap();
    repo.write("new", "changed\n");
    assert!(execute_many(&SYSTEM_GIT, &repo.0, &entries).is_err());
    assert_eq!(
        std::fs::read_to_string(repo.0.join("file")).unwrap(),
        "unstaged\n"
    );
    let entries = prepare_many(&SYSTEM_GIT, &repo.0, &paths, false, false).unwrap();
    execute_many(&SYSTEM_GIT, &repo.0, &entries).unwrap();
    assert_eq!(
        std::fs::read_to_string(repo.0.join("file")).unwrap(),
        "staged\n"
    );
    assert!(!repo.0.join("new").exists());
    assert_eq!(
        std::fs::read_to_string(repo.0.join("other")).unwrap(),
        "keep\n"
    );
    assert_eq!(repo.git(&["ls-files", "--stage"]), index);

    // 2. Batch restore rechecks contents immediately before writing.
    reset_base(&repo, &base_head);
    repo.write("file", "reviewed\n");
    let entry = prepare(&SYSTEM_GIT, &repo.0, "file").unwrap();
    repo.write("file", "changed after preflight\n");
    assert!(execute_reviewed(&SYSTEM_GIT, &repo.0, &entry, true).is_err());
    assert_eq!(
        std::fs::read_to_string(repo.0.join("file")).unwrap(),
        "changed after preflight\n"
    );

    // 3. Review is read-only and restore preserves staged and unrelated contents.
    reset_base(&repo, &base_head);
    repo.write("file", "staged\n");
    repo.git(&["add", "file"]);
    repo.write("file", "unstaged\n");
    repo.write("other", "other staged\n");
    repo.git(&["add", "other"]);
    repo.write("other", "other unstaged\n");
    repo.write("new", "new contents\n");
    let index = repo.git(&["ls-files", "--stage"]);
    let head = repo.git(&["rev-parse", "HEAD"]);
    let prepared = prepare(&SYSTEM_GIT, &repo.0, "file").unwrap();
    assert_eq!(prepared.action, Action::Restore);
    assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"unstaged\n");
    assert_eq!(repo.git(&["ls-files", "--stage"]), index);
    execute(&SYSTEM_GIT, &repo.0, &prepared).unwrap();
    assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"staged\n");
    assert_eq!(
        std::fs::read(repo.0.join("other")).unwrap(),
        b"other unstaged\n"
    );
    assert_eq!(
        std::fs::read(repo.0.join("new")).unwrap(),
        b"new contents\n"
    );
    assert_eq!(repo.git(&["ls-files", "--stage"]), index);
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), head);
    assert!(prepare(&SYSTEM_GIT, &repo.0, "file")
        .unwrap_err()
        .contains("Unstage"));

    // 4. Deleting one untracked file preserves staged deletion and other files.
    reset_base(&repo, &base_head);
    repo.git(&["rm", "file"]);
    repo.write("file", "recreated untracked\n");
    repo.write("new", "keep new\n");
    let index = repo.git(&["ls-files", "--stage"]);
    let prepared = prepare(&SYSTEM_GIT, &repo.0, "file").unwrap();
    assert_eq!(prepared.action, Action::DeleteUntracked);
    execute(&SYSTEM_GIT, &repo.0, &prepared).unwrap();
    assert!(!repo.0.join("file").exists());
    assert_eq!(repo.git(&["ls-files", "--stage"]), index);
    assert!(repo
        .git(&["diff", "--cached", "--name-status"])
        .starts_with("D\tfile"));
    assert_eq!(std::fs::read(repo.0.join("new")).unwrap(), b"keep new\n");
}

fn base() -> TempRepo {
    let repo = TempRepo::new();
    repo.write("file", "base\n");
    repo.write("other", "other base\n");
    git::commit(&SYSTEM_GIT, &repo.0, "Base", CommitContents::All).unwrap();
    repo
}

#[test]
fn restore_handles_renames_moves_missing_binary_and_unborn_index() {
    let repo = base();
    let base_head = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();

    // Staged rename + missing file.
    repo.git(&["mv", "file", "renamed"]);
    repo.write("renamed", "unstaged rename edit\n");
    let index = repo.git(&["ls-files", "--stage"]);
    execute(
        &SYSTEM_GIT,
        &repo.0,
        &prepare(&SYSTEM_GIT, &repo.0, "renamed").unwrap(),
    )
    .unwrap();
    assert!(!repo.0.join("file").exists());
    assert_eq!(std::fs::read(repo.0.join("renamed")).unwrap(), b"base\n");
    assert_eq!(repo.git(&["ls-files", "--stage"]), index);
    std::fs::remove_file(repo.0.join("other")).unwrap();
    execute(
        &SYSTEM_GIT,
        &repo.0,
        &prepare(&SYSTEM_GIT, &repo.0, "other").unwrap(),
    )
    .unwrap();
    assert_eq!(
        std::fs::read(repo.0.join("other")).unwrap(),
        b"other base\n"
    );

    // Unstaged move handled as two independent paths.
    reset_base(&repo, &base_head);
    std::fs::rename(repo.0.join("file"), repo.0.join("moved")).unwrap();
    execute(
        &SYSTEM_GIT,
        &repo.0,
        &prepare(&SYSTEM_GIT, &repo.0, "file").unwrap(),
    )
    .unwrap();
    assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"base\n");
    assert_eq!(std::fs::read(repo.0.join("moved")).unwrap(), b"base\n");
    execute(
        &SYSTEM_GIT,
        &repo.0,
        &prepare(&SYSTEM_GIT, &repo.0, "moved").unwrap(),
    )
    .unwrap();
    assert!(!repo.0.join("moved").exists());
    assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"base\n");

    // Binary contents and literal pathspecs.
    std::fs::write(repo.0.join("file[ab].bin"), [0, 255, 1]).unwrap();
    repo.write("filea.bin", "base\n");
    git::commit(&SYSTEM_GIT, &repo.0, "Binary", CommitContents::All).unwrap();
    std::fs::write(repo.0.join("file[ab].bin"), [0, 255, 2]).unwrap();
    repo.write("filea.bin", "keep changed\n");
    execute(
        &SYSTEM_GIT,
        &repo.0,
        &prepare(&SYSTEM_GIT, &repo.0, "file[ab].bin").unwrap(),
    )
    .unwrap();
    assert_eq!(
        std::fs::read(repo.0.join("file[ab].bin")).unwrap(),
        [0, 255, 1]
    );
    assert_eq!(
        std::fs::read(repo.0.join("filea.bin")).unwrap(),
        b"keep changed\n"
    );

    // Unborn index version.
    let unborn = TempRepo::new();
    unborn.write("new", "staged\n");
    unborn.git(&["add", "new"]);
    unborn.write("new", "unstaged\n");
    execute(
        &SYSTEM_GIT,
        &unborn.0,
        &prepare(&SYSTEM_GIT, &unborn.0, "new").unwrap(),
    )
    .unwrap();
    assert_eq!(std::fs::read(unborn.0.join("new")).unwrap(), b"staged\n");
}

#[test]
fn review_rejects_post_review_changes_markers_unsafe_paths_and_large_files() {
    let repo = base();
    let base_head = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();

    for change in ["contents", "index", "head", "directory", "tracking"] {
        reset_base(&repo, &base_head);
        repo.write("file", "reviewed\n");
        if change == "tracking" {
            repo.write("untracked", "reviewed\n");
        }
        let path = if change == "tracking" {
            "untracked"
        } else {
            "file"
        };
        let prepared = prepare(&SYSTEM_GIT, &repo.0, path).unwrap();
        match change {
            "contents" => repo.write("file", "new work\n"),
            "index" => {
                repo.git(&["add", "file"]);
            }
            "head" => {
                repo.git(&["commit", "--allow-empty", "-m", "External"]);
            }
            "directory" => {
                std::fs::remove_file(repo.0.join("file")).unwrap();
                std::fs::create_dir(repo.0.join("file")).unwrap();
                repo.write("file/child", "keep child\n");
            }
            _ => {
                repo.git(&["add", "untracked"]);
            }
        }
        let index = repo.git(&["ls-files", "--stage"]);
        let status = repo.git(&["status", "--porcelain"]);
        assert!(
            execute(&SYSTEM_GIT, &repo.0, &prepared).is_err(),
            "Failed to reject {change}"
        );
        assert_eq!(repo.git(&["ls-files", "--stage"]), index);
        assert_eq!(repo.git(&["status", "--porcelain"]), status);
        if change == "contents" {
            assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"new work\n");
        }
        if change == "directory" {
            assert_eq!(
                std::fs::read(repo.0.join("file/child")).unwrap(),
                b"keep child\n"
            );
        }
    }

    // Operation markers, unsafe paths, and oversized files.
    reset_base(&repo, &base_head);
    repo.write("file", "keep modified\n");
    for path in ["", "../file", ".git/../file", "/file", "file/child"] {
        assert!(prepare(&SYSTEM_GIT, &repo.0, path).is_err());
    }
    for marker in [
        "MERGE_HEAD",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
        "rebase-merge",
        "rebase-apply",
        "sequencer",
    ] {
        let prepared = prepare(&SYSTEM_GIT, &repo.0, "file").unwrap();
        repo.write(&format!(".git/{marker}"), "busy");
        assert!(execute(&SYSTEM_GIT, &repo.0, &prepared)
            .unwrap_err()
            .contains("Finish"));
        std::fs::remove_file(repo.0.join(".git").join(marker)).unwrap();
    }
    std::fs::write(repo.0.join("large"), vec![0u8; 3 * 1024 * 1024]).unwrap();
    let large_prepared = prepare(&SYSTEM_GIT, &repo.0, "large").unwrap();
    execute(&SYSTEM_GIT, &repo.0, &large_prepared).unwrap();
    assert!(!repo.0.join("large").exists());
    assert_eq!(
        std::fs::read(repo.0.join("file")).unwrap(),
        b"keep modified\n"
    );
}

#[cfg(unix)]
#[test]
fn symbolic_link_restore_and_deletion_never_touch_link_targets() {
    use std::os::unix::fs::symlink;
    let repo = base();
    let outside = TempRepo::new();
    outside.write("first", "first target\n");
    outside.write("second", "second target\n");
    symlink(outside.0.join("first"), repo.0.join("link")).unwrap();
    git::commit(&SYSTEM_GIT, &repo.0, "Link", CommitContents::All).unwrap();
    std::fs::remove_file(repo.0.join("link")).unwrap();
    symlink(outside.0.join("second"), repo.0.join("link")).unwrap();
    execute(
        &SYSTEM_GIT,
        &repo.0,
        &prepare(&SYSTEM_GIT, &repo.0, "link").unwrap(),
    )
    .unwrap();
    assert_eq!(
        std::fs::read_link(repo.0.join("link")).unwrap(),
        outside.0.join("first")
    );
    std::fs::remove_file(repo.0.join("file")).unwrap();
    symlink(outside.0.join("second"), repo.0.join("file")).unwrap();
    execute(
        &SYSTEM_GIT,
        &repo.0,
        &prepare(&SYSTEM_GIT, &repo.0, "file").unwrap(),
    )
    .unwrap();
    assert!(!repo
        .0
        .join("file")
        .symlink_metadata()
        .unwrap()
        .file_type()
        .is_symlink());
    assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"base\n");
    symlink(&outside.0, repo.0.join("directory-link")).unwrap();
    execute(
        &SYSTEM_GIT,
        &repo.0,
        &prepare(&SYSTEM_GIT, &repo.0, "directory-link").unwrap(),
    )
    .unwrap();
    assert!(repo.0.join("directory-link").symlink_metadata().is_err());
    assert_eq!(
        std::fs::read(outside.0.join("first")).unwrap(),
        b"first target\n"
    );
    assert_eq!(
        std::fs::read(outside.0.join("second")).unwrap(),
        b"second target\n"
    );
}

#[cfg(unix)]
#[test]
fn a_parent_directory_replaced_by_a_link_blocks_deletion() {
    use std::os::unix::fs::symlink;
    let repo = base();
    let outside = TempRepo::new();
    outside.write("file", "outside\n");
    std::fs::create_dir(repo.0.join("dir")).unwrap();
    repo.write("dir/file", "reviewed\n");
    let prepared = prepare(&SYSTEM_GIT, &repo.0, "dir/file").unwrap();
    std::fs::remove_file(repo.0.join("dir/file")).unwrap();
    std::fs::remove_dir(repo.0.join("dir")).unwrap();
    symlink(&outside.0, repo.0.join("dir")).unwrap();
    assert!(execute(&SYSTEM_GIT, &repo.0, &prepared)
        .unwrap_err()
        .contains("parent path"));
    assert_eq!(std::fs::read(outside.0.join("file")).unwrap(), b"outside\n");
}
