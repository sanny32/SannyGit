use super::*;

#[test]
fn delete_removes_only_a_reviewed_merged_branch_and_preserves_dirty_index_and_files() {
    let repo = committed_repo();
    repo.git(&["branch", "merged"]);
    repo.git(&["branch", "keep"]);
    repo.write("file", "staged\n");
    repo.git(&["add", "file"]);
    repo.write("file", "unstaged\n");
    repo.write("new", "keep new\n");
    let index = repo.git(&["ls-files", "--stage"]);
    let head = repo.git(&["rev-parse", "HEAD"]);
    let preview = preview_delete(&SYSTEM_GIT, &repo.0, "refs/heads/merged").unwrap();
    assert!(repo.git(&["branch", "--list", "merged"]).contains("merged"));
    delete(&SYSTEM_GIT, &repo.0, &preview).unwrap();
    assert!(repo.git(&["branch", "--list", "merged"]).is_empty());
    assert!(repo.git(&["branch", "--list", "keep"]).contains("keep"));
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), head);
    assert_eq!(repo.git(&["ls-files", "--stage"]), index);
    assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"unstaged\n");
    assert_eq!(std::fs::read(repo.0.join("new")).unwrap(), b"keep new\n");
}
#[test]
fn delete_rejects_current_worktree_and_stale_targets_and_removes_an_unmerged_branch() {
    let repo = committed_repo();
    repo.git(&["branch", "other"]);
    assert!(preview_delete(&SYSTEM_GIT, &repo.0, "refs/heads/main")
        .unwrap_err()
        .contains("current"));
    let preview = preview_delete(&SYSTEM_GIT, &repo.0, "refs/heads/other").unwrap();
    repo.git(&["commit", "--allow-empty", "-m", "HEAD advanced"]);
    assert!(delete(&SYSTEM_GIT, &repo.0, &preview)
        .unwrap_err()
        .contains("changed"));
    repo.git(&["switch", "other"]);
    repo.write("file", "unmerged\n");
    repo.git(&["add", "file"]);
    repo.git(&["commit", "-m", "Unique"]);
    repo.git(&["switch", "main"]);
    let unmerged = preview_delete(&SYSTEM_GIT, &repo.0, "refs/heads/other").unwrap();
    assert!(!unmerged.merged);
    delete(&SYSTEM_GIT, &repo.0, &unmerged).unwrap();
    assert!(repo.git(&["branch", "--list", "other"]).is_empty());
    assert!(repo.git(&["branch", "--list", "main"]).contains("main"));
    repo.git(&["branch", "worktree-branch"]);
    let linked = repo.0.join("linked");
    repo.git(&[
        "worktree",
        "add",
        linked.to_str().unwrap(),
        "worktree-branch",
    ]);
    assert!(
        preview_delete(&SYSTEM_GIT, &repo.0, "refs/heads/worktree-branch")
            .unwrap_err()
            .contains("worktree")
    );
    repo.git(&["tag", "tag"]);
    for name in [
        "refs/tags/tag",
        "refs/remotes/origin/main",
        "other",
        "--all",
    ] {
        assert!(preview_delete(&SYSTEM_GIT, &repo.0, name).is_err());
    }
}
#[test]
fn delete_rechecks_tip_worktree_occupancy_and_unfinished_operations_after_review() {
    let repo = committed_repo();
    repo.git(&["commit", "--allow-empty", "-m", "Next"]);
    repo.git(&["branch", "merged", "HEAD^"]);
    let preview = preview_delete(&SYSTEM_GIT, &repo.0, "refs/heads/merged").unwrap();
    repo.git(&["branch", "-f", "merged", "HEAD"]);
    assert!(delete(&SYSTEM_GIT, &repo.0, &preview)
        .unwrap_err()
        .contains("changed"));
    let preview = preview_delete(&SYSTEM_GIT, &repo.0, "refs/heads/merged").unwrap();
    repo.write(".git/MERGE_HEAD", "busy");
    assert!(delete(&SYSTEM_GIT, &repo.0, &preview)
        .unwrap_err()
        .contains("Finish"));
    std::fs::remove_file(repo.0.join(".git/MERGE_HEAD")).unwrap();
    let path = repo.0.join("linked");
    repo.git(&["worktree", "add", path.to_str().unwrap(), "merged"]);
    assert!(delete(&SYSTEM_GIT, &repo.0, &preview)
        .unwrap_err()
        .contains("worktree"));
    assert!(repo.git(&["branch", "--list", "merged"]).contains("merged"));
}
#[test]
fn creates_lightweight_and_annotated_tags_without_touching_dirty_files() {
    let repo = committed_repo();
    repo.write("file", "staged\n");
    repo.git(&["add", "file"]);
    repo.write("file", "unstaged\n");
    repo.write("new", "untracked\n");
    let index = std::fs::read(repo.0.join(".git/index")).unwrap();
    let status = repo.git(&["status", "--porcelain=v1"]);
    let head = repo.git(&["rev-parse", "HEAD"]);
    repo.git(&["config", "tag.gpgSign", "true"]);
    create_tag(&SYSTEM_GIT, &repo.0, "release/версия", " \n", None).unwrap();
    assert_eq!(
        repo.git(&["cat-file", "-t", "refs/tags/release/версия"])
            .trim(),
        "commit"
    );
    repo.git(&["config", "tag.gpgSign", "false"]);
    create_tag(
        &SYSTEM_GIT,
        &repo.0,
        "v1.0",
        "Release\n\nDetails #1\n",
        None,
    )
    .unwrap();
    assert_eq!(
        repo.git(&["cat-file", "-t", "refs/tags/v1.0"]).trim(),
        "tag"
    );
    assert!(repo
        .git(&["cat-file", "-p", "refs/tags/v1.0"])
        .ends_with("Release\n\nDetails #1\n"));
    assert_eq!(repo.git(&["rev-parse", "refs/tags/v1.0^{commit}"]), head);
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), head);
    assert_eq!(repo.git(&["status", "--porcelain=v1"]), status);
    assert_eq!(std::fs::read(repo.0.join(".git/index")).unwrap(), index);
    assert_eq!(
        std::fs::read_to_string(repo.0.join("file")).unwrap(),
        "unstaged\n"
    );
    assert_eq!(
        std::fs::read_to_string(repo.0.join("new")).unwrap(),
        "untracked\n"
    );
    repo.git(&["checkout", "--detach"]);
    create_tag(&SYSTEM_GIT, &repo.0, "detached", "", None).unwrap();
    assert_eq!(repo.git(&["rev-parse", "refs/tags/detached"]), head);
}
#[test]
fn tag_creation_rejects_invalid_names_duplicates_messages_and_unborn_head() {
    let empty = TempRepo::new();
    assert!(create_tag(&SYSTEM_GIT, &empty.0, "v1", "", None)
        .unwrap_err()
        .contains("first commit"));
    let repo = committed_repo();
    create_tag(&SYSTEM_GIT, &repo.0, "v1", "Original", None).unwrap();
    let before = repo.git(&["show-ref"]);
    for name in [
        "",
        "-bad",
        "refs/tags/bad",
        "a..b",
        "a.lock",
        "space name",
        "bad\0name",
        "a@{b",
        "a^b",
        "a//b",
        ".hidden",
        "a.",
        "v1",
    ] {
        assert!(
            create_tag(&SYSTEM_GIT, &repo.0, name, "replacement", None).is_err(),
            "{name:?}"
        );
    }
    assert!(create_tag(&SYSTEM_GIT, &repo.0, "bad-message", "bad\0message", None).is_err());
    assert!(create_tag(
        &SYSTEM_GIT,
        &repo.0,
        "huge",
        &"x".repeat(1024 * 1024 + 1),
        None
    )
    .is_err());
    assert_eq!(repo.git(&["show-ref"]), before);
}

#[test]
fn creates_lightweight_and_annotated_tags_at_the_selected_commit() {
    let repo = TempRepo::new();
    repo.git(&["commit", "--allow-empty", "-m", "Selected"]);
    let selected = repo.git(&["rev-parse", "HEAD"]);
    let selected = selected.trim();
    repo.git(&["commit", "--allow-empty", "-m", "Current"]);

    for (name, message) in [("lightweight", ""), ("annotated", "Release notes")] {
        create_tag(&SYSTEM_GIT, &repo.0, name, message, Some(selected)).unwrap();
        assert_eq!(
            repo.git(&["rev-parse", &format!("{name}^{{commit}}")])
                .trim(),
            selected
        );
    }
    assert!(create_tag(&SYSTEM_GIT, &repo.0, "short", "", Some(&selected[..8])).is_err());
}
