use super::*;
use crate::test_support::{TempRepo, SYSTEM_GIT};

fn two_commits() -> TempRepo {
    let repo = TempRepo::new();
    repo.write("file", "base\n");
    repo.git(&["add", "file"]);
    repo.git(&["commit", "-m", "Base"]);
    repo.write("file", "committed\n");
    repo.git(&["commit", "-am", "Second"]);
    repo
}

#[test]
fn undo_keeps_working_files_and_uses_the_selected_retention() {
    for retention in [UndoRetention::Staged, UndoRetention::Unstaged] {
        let repo = two_commits();
        repo.write("file", "local edit\n");
        repo.write("untracked", "keep me\n");
        let preview = preview_undo_last_commit(&SYSTEM_GIT, &repo.0).unwrap();
        assert_eq!(preview.target, repo.git(&["rev-parse", "HEAD^"]).trim());
        assert!(!preview.has_staged_changes);

        undo_last_commit(&SYSTEM_GIT, &repo.0, &preview, retention).unwrap();

        assert_eq!(repo.git(&["rev-parse", "HEAD"]).trim(), preview.target);
        let index = if retention == UndoRetention::Staged {
            "committed\n"
        } else {
            "base\n"
        };
        assert_eq!(repo.git(&["show", ":file"]), index);
        assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"local edit\n");
        assert_eq!(
            std::fs::read(repo.0.join("untracked")).unwrap(),
            b"keep me\n"
        );
    }
}

#[test]
fn undo_refuses_to_unstage_an_index_that_changed_after_preview() {
    let repo = two_commits();
    let preview = preview_undo_last_commit(&SYSTEM_GIT, &repo.0).unwrap();
    repo.write("file", "index only\n");
    repo.git(&["add", "file"]);
    repo.write("file", "worktree only\n");
    let error =
        undo_last_commit(&SYSTEM_GIT, &repo.0, &preview, UndoRetention::Unstaged).unwrap_err();
    assert!(error.contains("index contains staged changes"), "{error}");
    assert_eq!(repo.git(&["rev-parse", "HEAD"]).trim(), preview.head);
    assert_eq!(repo.git(&["show", ":file"]), "index only\n");

    let preview = preview_undo_last_commit(&SYSTEM_GIT, &repo.0).unwrap();
    assert!(preview.has_staged_changes);
    undo_last_commit(&SYSTEM_GIT, &repo.0, &preview, UndoRetention::Staged).unwrap();
    assert_eq!(repo.git(&["show", ":file"]), "index only\n");
    assert_eq!(
        std::fs::read(repo.0.join("file")).unwrap(),
        b"worktree only\n"
    );
}

#[test]
fn undo_rechecks_head_branch_and_publication() {
    let repo = two_commits();
    let preview = preview_undo_last_commit(&SYSTEM_GIT, &repo.0).unwrap();
    repo.git(&["switch", "-c", "another"]);
    let undo = || undo_last_commit(&SYSTEM_GIT, &repo.0, &preview, UndoRetention::Staged);
    assert!(undo().unwrap_err().contains("branch changed"));
    repo.git(&["switch", &preview.branch]);
    repo.git(&["update-ref", "refs/remotes/origin/other", "HEAD"]);
    assert!(undo().unwrap_err().contains("remote-tracking branch"));
    repo.git(&["update-ref", "-d", "refs/remotes/origin/other"]);
    repo.git(&["commit", "--allow-empty", "-m", "New HEAD"]);
    let head = repo.git(&["rev-parse", "HEAD"]);
    assert!(undo().unwrap_err().contains("HEAD or"));
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), head);
}

#[test]
fn preview_refuses_root_merge_detached_and_sequencing() {
    let repo = two_commits();
    let branch = repo.git(&["branch", "--show-current"]);
    let error = || preview_undo_last_commit(&SYSTEM_GIT, &repo.0).unwrap_err();
    repo.git(&["switch", "--detach"]);
    assert!(error().contains("Check out a local branch"));
    repo.git(&["switch", branch.trim()]);
    repo.git(&["switch", "-c", "root", "HEAD^"]);
    assert!(error().contains("no available parent"));
    repo.git(&["switch", "-c", "topic"]);
    repo.git(&["commit", "--allow-empty", "-m", "Topic"]);
    repo.git(&["switch", branch.trim()]);
    repo.git(&["merge", "--no-ff", "--no-commit", "topic"]);
    assert!(error().contains("in-progress merge"));
    repo.git(&["commit", "--no-edit"]);
    assert!(error().contains("merge commits"));
}
