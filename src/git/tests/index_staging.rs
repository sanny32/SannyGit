use super::*;

#[test]
fn staging_committing_and_amending_preserve_index_and_parents() {
    stage_and_unstage_preserve_worktree_before_and_after_first_commit();
    commit_includes_tracked_unstaged_changes_and_new_files();
    amend_replaces_root_and_allows_message_only_changes();
    amend_includes_all_changes_and_preserves_parents();
    amend_rejects_stale_head_invalid_message_and_in_progress_operations_before_staging();
}

#[test]
fn staging_renames_deletions_ignored_and_worktree_operations() {
    unfinished_operations_preserve_index_worktree_and_head_in_linked_worktrees();
    stages_deletion_and_unstages_both_sides_of_rename();
    ignored_directories_are_one_row_and_can_be_staged();
    scoped_staging_rejects_a_rename_source_and_checks_literal_ignored_paths();
}

#[test]
fn commit_rejects_empty_locks_hooks_and_invalid_repos() {
    refuses_empty_commit_and_reports_index_lock_without_touching_worktree();
    #[cfg(unix)]
    commit_respects_rejecting_hook_and_keeps_index();
    rejects_non_repository_and_bare_repository();
}

fn stage_and_unstage_preserve_worktree_before_and_after_first_commit() {
    let repo = TempRepo::new();
    let path = "[x] é.txt";
    repo.write(path, "new\n");
    repo.write("x é.txt", "unrelated\n");
    set_staged(&SYSTEM_GIT, &repo.0, path, true).unwrap();
    let snapshot = load(&SYSTEM_GIT, &repo.0).unwrap();
    assert!(
        snapshot
            .changes
            .iter()
            .find(|c| c.path == path)
            .unwrap()
            .staged
    );
    assert!(
        !snapshot
            .changes
            .iter()
            .find(|c| c.path == "x é.txt")
            .unwrap()
            .staged
    );
    repo.write(path, "new and unstaged\n");
    set_staged(&SYSTEM_GIT, &repo.0, path, false).unwrap();
    assert!(load(&SYSTEM_GIT, &repo.0)
        .unwrap()
        .changes
        .iter()
        .all(|c| !c.staged));
    assert_eq!(
        std::fs::read_to_string(repo.0.join(path)).unwrap(),
        "new and unstaged\n"
    );
    set_staged(&SYSTEM_GIT, &repo.0, path, true).unwrap();
    commit(&SYSTEM_GIT, &repo.0, "First commit", CommitContents::All).unwrap();
    repo.write(path, "index version\n");
    set_staged(&SYSTEM_GIT, &repo.0, path, true).unwrap();
    repo.write(path, "working version\n");
    let snapshot = load(&SYSTEM_GIT, &repo.0).unwrap();
    let mixed = snapshot.changes.iter().find(|c| c.path == path).unwrap();
    assert!(mixed.staged && mixed.unstaged);
    set_staged(&SYSTEM_GIT, &repo.0, path, false).unwrap();
    assert_eq!(
        std::fs::read_to_string(repo.0.join(path)).unwrap(),
        "working version\n"
    );
    assert!(
        !load(&SYSTEM_GIT, &repo.0)
            .unwrap()
            .changes
            .iter()
            .find(|c| c.path == path)
            .unwrap()
            .staged
    );
}
fn commit_includes_tracked_unstaged_changes_and_new_files() {
    let repo = TempRepo::new();
    repo.write("file", "base\n");
    repo.git(&["add", "file"]);
    repo.git(&["commit", "-m", "base"]);
    repo.write("file", "working tree\n");
    repo.write("other", "untracked\n");
    let message = "Subject é\n\nBody with `text` and $(touch SHOULD_NOT_EXIST)\n# preserved";
    commit(&SYSTEM_GIT, &repo.0, message, CommitContents::All).unwrap();
    assert_eq!(repo.git(&["show", "HEAD:file"]), "working tree\n");
    assert_eq!(repo.git(&["log", "-1", "--format=%B"]).trim_end(), message);
    assert_eq!(
        repo.git(&["ls-tree", "--name-only", "HEAD"]),
        "file\nother\n"
    );
    assert_eq!(repo.git(&["show", "HEAD:other"]), "untracked\n");
    assert_eq!(
        std::fs::read_to_string(repo.0.join("other")).unwrap(),
        "untracked\n"
    );
    assert!(!repo.0.join("SHOULD_NOT_EXIST").exists());
    let changes = load(&SYSTEM_GIT, &repo.0).unwrap().changes;
    assert!(changes.is_empty());
}
fn amend_replaces_root_and_allows_message_only_changes() {
    let repo = TempRepo::new();
    assert!(amend_message(&SYSTEM_GIT, &repo.0)
        .unwrap_err()
        .contains("no commit"));
    repo.write("file", "original\n");
    commit(
        &SYSTEM_GIT,
        &repo.0,
        "Original\n\nBody é",
        CommitContents::All,
    )
    .unwrap();
    let (head, message) = amend_message(&SYSTEM_GIT, &repo.0).unwrap();
    assert_eq!(message, "Original\n\nBody é");
    let author = repo.git(&["show", "-s", "--format=%an <%ae> %aI", "HEAD"]);
    amend_commit(
        &SYSTEM_GIT,
        &repo.0,
        "Reworded\n\nNew body",
        &head,
        CommitContents::All,
        false,
    )
    .unwrap();
    assert_ne!(repo.git(&["rev-parse", "HEAD"]).trim(), head);
    assert_eq!(repo.git(&["rev-list", "--count", "HEAD"]).trim(), "1");
    assert_eq!(repo.git(&["show", "-s", "--format=%P", "HEAD"]).trim(), "");
    assert_eq!(
        repo.git(&["show", "-s", "--format=%an <%ae> %aI", "HEAD"]),
        author
    );
    assert_eq!(
        repo.git(&["log", "-1", "--format=%B"]).trim_end(),
        "Reworded\n\nNew body"
    );
    assert_eq!(repo.git(&["show", "HEAD:file"]), "original\n");
}
fn amend_includes_all_changes_and_preserves_parents() {
    let repo = TempRepo::new();
    repo.write("file", "base\n");
    commit(&SYSTEM_GIT, &repo.0, "Base", CommitContents::All).unwrap();
    let parent = repo.git(&["rev-parse", "HEAD"]);
    repo.write("file", "second\n");
    commit(&SYSTEM_GIT, &repo.0, "Second", CommitContents::All).unwrap();
    let (head, _) = amend_message(&SYSTEM_GIT, &repo.0).unwrap();
    repo.write("file", "replacement\n");
    repo.write("new", "new file\n");
    amend_commit(
        &SYSTEM_GIT,
        &repo.0,
        "Replacement",
        &head,
        CommitContents::All,
        false,
    )
    .unwrap();
    assert_eq!(repo.git(&["rev-parse", "HEAD^"]), parent);
    assert_eq!(repo.git(&["rev-list", "--count", "HEAD"]).trim(), "2");
    assert_eq!(repo.git(&["show", "HEAD:file"]), "replacement\n");
    assert_eq!(repo.git(&["show", "HEAD:new"]), "new file\n");
    assert!(load(&SYSTEM_GIT, &repo.0).unwrap().changes.is_empty());
}
fn amend_rejects_stale_head_invalid_message_and_in_progress_operations_before_staging() {
    let repo = TempRepo::new();
    repo.write("file", "base\n");
    commit(&SYSTEM_GIT, &repo.0, "Base", CommitContents::All).unwrap();
    let (old_head, _) = amend_message(&SYSTEM_GIT, &repo.0).unwrap();
    repo.write("file", "second\n");
    commit(&SYSTEM_GIT, &repo.0, "Second", CommitContents::All).unwrap();
    let (head, _) = amend_message(&SYSTEM_GIT, &repo.0).unwrap();
    repo.write("new", "not staged\n");
    assert!(amend_commit(
        &SYSTEM_GIT,
        &repo.0,
        "Stale",
        &old_head,
        CommitContents::All,
        false,
    )
    .unwrap_err()
    .contains("HEAD has changed"));
    assert!(amend_commit(&SYSTEM_GIT, &repo.0, " ", &head, CommitContents::All, false).is_err());
    for marker in [
        "MERGE_HEAD",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
        "rebase-merge",
        "rebase-apply",
        "sequencer",
    ] {
        let path = repo.0.join(".git").join(marker);
        std::fs::write(&path, &head).unwrap();
        assert!(amend_commit(
            &SYSTEM_GIT,
            &repo.0,
            "Blocked",
            &head,
            CommitContents::All,
            false
        )
        .unwrap_err()
        .contains("Finish"));
        std::fs::remove_file(path).unwrap();
    }
    assert_eq!(repo.git(&["rev-parse", "HEAD"]).trim(), head);
    assert!(repo.git(&["diff", "--cached", "--name-only"]).is_empty());
    assert_eq!(repo.git(&["status", "--porcelain"]).trim(), "?? new");
}
fn unfinished_operations_preserve_index_worktree_and_head_in_linked_worktrees() {
    let repo = TempRepo::new();
    repo.write("file", "base\n");
    commit(&SYSTEM_GIT, &repo.0, "Base", CommitContents::All).unwrap();
    repo.git(&["branch", "other"]);
    let linked = repo.0.join("linked");
    repo.git(&["worktree", "add", "--detach", linked.to_str().unwrap()]);
    for root in [&repo.0, &linked] {
        std::fs::write(root.join("file"), "staged\n").unwrap();
        set_staged(&SYSTEM_GIT, root, "file", true).unwrap();
        std::fs::write(root.join("file"), "unstaged\n").unwrap();
        std::fs::write(root.join("new"), "untracked\n").unwrap();
        let head = text(run(&SYSTEM_GIT, root, &["rev-parse", "HEAD"]).unwrap()).unwrap();
        let index = run(&SYSTEM_GIT, root, &["ls-files", "--stage", "-z"]).unwrap();
        for marker in [
            "MERGE_HEAD",
            "CHERRY_PICK_HEAD",
            "REVERT_HEAD",
            "rebase-merge",
            "rebase-apply",
            "sequencer",
        ] {
            let marker_path =
                text(run(&SYSTEM_GIT, root, &["rev-parse", "--git-path", marker]).unwrap())
                    .unwrap();
            let marker_path = root.join(marker_path.trim_end_matches('\n'));
            let directory = matches!(marker, "rebase-merge" | "rebase-apply" | "sequencer");
            if directory {
                std::fs::create_dir(&marker_path).unwrap();
            } else {
                std::fs::write(&marker_path, &head).unwrap();
            }
            for mode in [CommitContents::All, CommitContents::Staged] {
                if !matches!(marker, "MERGE_HEAD" | "CHERRY_PICK_HEAD" | "REVERT_HEAD") {
                    assert!(commit(&SYSTEM_GIT, root, "Blocked", mode)
                        .unwrap_err()
                        .contains("Finish"));
                }
                assert!(
                    amend_commit(&SYSTEM_GIT, root, "Blocked", head.trim(), mode, false)
                        .unwrap_err()
                        .contains("Finish")
                );
            }
            assert!(amend_message(&SYSTEM_GIT, root)
                .unwrap_err()
                .contains("Finish"));
            if !matches!(marker, "MERGE_HEAD" | "CHERRY_PICK_HEAD" | "REVERT_HEAD") {
                assert!(set_staged(&SYSTEM_GIT, root, "file", true)
                    .unwrap_err()
                    .contains("Finish"));
            }
            assert!(set_staged(&SYSTEM_GIT, root, "file", false)
                .unwrap_err()
                .contains("Finish"));
            assert!(
                crate::branches::switch(&SYSTEM_GIT, root, "refs/heads/other")
                    .unwrap_err()
                    .contains("Finish")
            );
            assert_eq!(
                run(&SYSTEM_GIT, root, &["ls-files", "--stage", "-z"]).unwrap(),
                index
            );
            assert_eq!(
                text(run(&SYSTEM_GIT, root, &["rev-parse", "HEAD"]).unwrap()).unwrap(),
                head
            );
            assert_eq!(std::fs::read(root.join("file")).unwrap(), b"unstaged\n");
            assert_eq!(std::fs::read(root.join("new")).unwrap(), b"untracked\n");
            if directory {
                std::fs::remove_dir(marker_path).unwrap();
            } else {
                std::fs::remove_file(marker_path).unwrap();
            }
        }
        require_no_operation(&SYSTEM_GIT, root).unwrap();
    }
}
fn stages_deletion_and_unstages_both_sides_of_rename() {
    let repo = TempRepo::new();
    repo.write(
        "old",
        "unchanged content line one\nunchanged content line two\n",
    );
    set_staged(&SYSTEM_GIT, &repo.0, "old", true).unwrap();
    commit(&SYSTEM_GIT, &repo.0, "initial", CommitContents::All).unwrap();
    repo.git(&["mv", "old", "new"]);
    repo.write(
        "new",
        "unchanged content line one\nunchanged content line two\nupdated\n",
    );
    set_staged(&SYSTEM_GIT, &repo.0, "new", true).unwrap();
    set_staged(&SYSTEM_GIT, &repo.0, "new", false).unwrap();
    assert!(load(&SYSTEM_GIT, &repo.0)
        .unwrap()
        .changes
        .iter()
        .all(|c| !c.staged));
    assert!(!repo.0.join("old").exists());
    assert_eq!(
        std::fs::read_to_string(repo.0.join("new")).unwrap(),
        "unchanged content line one\nunchanged content line two\nupdated\n"
    );
    set_staged(&SYSTEM_GIT, &repo.0, "old", true).unwrap();
    assert!(load(&SYSTEM_GIT, &repo.0)
        .unwrap()
        .changes
        .iter()
        .any(|c| c.kind == ChangeKind::Deleted && c.staged));
    set_staged(&SYSTEM_GIT, &repo.0, "old", false).unwrap();
    assert!(!repo.0.join("old").exists());
}
fn ignored_directories_are_one_row_and_can_be_staged() {
    let repo = TempRepo::new();
    repo.write(".gitignore", "build/\n*.log\n");
    repo.git(&["add", ".gitignore"]);
    repo.git(&["commit", "-m", "ignore"]);
    std::fs::create_dir_all(repo.0.join("build/nested")).unwrap();
    for index in 0..30 {
        repo.write(&format!("build/nested/file{index}.txt"), "x");
    }
    repo.write("notes.log", "log");
    repo.write("kept.txt", "visible");

    let ignored = ignored_changes(&SYSTEM_GIT, &repo.0).unwrap();
    let paths: BTreeSet<_> = ignored.iter().map(|change| change.path.as_str()).collect();
    assert_eq!(paths, BTreeSet::from(["build/", "notes.log"]));
    assert!(ignored
        .iter()
        .all(|change| change.kind == ChangeKind::Ignored && !change.staged && change.unstaged));

    set_staged(&SYSTEM_GIT, &repo.0, "build/", true).unwrap();
    let staged = repo.git(&["diff", "--cached", "--name-only"]);
    assert!(staged.lines().any(|path| path == "build/nested/file0.txt"));
    assert!(!staged.lines().any(|path| path == "notes.log"));
    assert!(!staged.lines().any(|path| path == "kept.txt"));
}
fn scoped_staging_rejects_a_rename_source_and_checks_literal_ignored_paths() {
    let repo = TempRepo::new();
    repo.write("old", "rename contents\n");
    repo.write("ordinary", "base\n");
    repo.write(".gitignore", "*.ignored\n");
    commit(&SYSTEM_GIT, &repo.0, "base", CommitContents::All).unwrap();
    repo.git(&["mv", "old", "new"]);
    repo.write("ordinary", "edited\n");
    repo.git(&["add", "ordinary"]);
    let index_before = repo.git(&["diff", "--cached", "--name-status"]);
    assert!(set_staged_paths(
        &SYSTEM_GIT,
        &repo.0,
        &["ordinary".into(), "old".into()],
        false
    )
    .is_err());
    assert_eq!(
        repo.git(&["diff", "--cached", "--name-status"]),
        index_before
    );

    repo.write("[x].ignored", "selected\n");
    repo.write("x.ignored", "unrelated\n");
    set_staged(&SYSTEM_GIT, &repo.0, "[x].ignored", true).unwrap();
    let staged = repo.git(&["diff", "--cached", "--name-only"]);
    assert!(staged.lines().any(|path| path == "[x].ignored"));
    assert!(!staged.lines().any(|path| path == "x.ignored"));
}
fn refuses_empty_commit_and_reports_index_lock_without_touching_worktree() {
    let repo = TempRepo::new();
    for message in ["", " \n\t", "bad\0message"] {
        assert!(validate_message(message).is_err());
    }
    assert!(validate_message(&"a".repeat(65_537)).is_err());
    assert!(
        commit(&SYSTEM_GIT, &repo.0, "Nothing changed", CommitContents::All)
            .unwrap_err()
            .contains("no changes")
    );
    repo.write("file", "content\n");
    std::fs::write(repo.0.join(".git/index.lock"), "locked").unwrap();
    assert!(
        commit(&SYSTEM_GIT, &repo.0, "Add new file", CommitContents::All)
            .unwrap_err()
            .contains("locked")
    );
    assert!(set_staged(&SYSTEM_GIT, &repo.0, "file", true)
        .unwrap_err()
        .contains("locked"));
    assert_eq!(
        std::fs::read_to_string(repo.0.join("file")).unwrap(),
        "content\n"
    );
}
#[cfg(unix)]
fn commit_respects_rejecting_hook_and_keeps_index() {
    use std::os::unix::fs::PermissionsExt;
    let repo = TempRepo::new();
    repo.write("file", "content\n");
    commit(&SYSTEM_GIT, &repo.0, "Base", CommitContents::All).unwrap();
    let (head, _) = amend_message(&SYSTEM_GIT, &repo.0).unwrap();
    repo.write("file", "updated\n");
    set_staged(&SYSTEM_GIT, &repo.0, "file", true).unwrap();
    let hooks = repo.0.join("test-hooks");
    std::fs::create_dir(&hooks).unwrap();
    let hook = hooks.join("pre-commit");
    std::fs::write(
        &hook,
        "#!/bin/sh\necho 'unlabelled-hook-content' >&2\necho 'unlabelled-hook-stdout'\nexit 1\n",
    )
    .unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    repo.git(&[
        "config",
        "--local",
        "core.hooksPath",
        hooks.to_str().unwrap(),
    ]);
    repo.write("file", "unstaged after selection\n");
    repo.write("untracked", "not selected\n");
    let index = repo.git(&["ls-files", "--stage", "-z"]);
    let error = commit(
        &SYSTEM_GIT,
        &repo.0,
        "Rejected staged",
        CommitContents::Staged,
    )
    .unwrap_err();
    assert!(error.contains("exit code: 1"));
    assert!(error.contains("unlabelled-hook-content"));
    assert!(error.contains("unlabelled-hook-stdout"));
    assert!(amend_commit(
        &SYSTEM_GIT,
        &repo.0,
        "Rejected staged amend",
        &head,
        CommitContents::Staged,
        false,
    )
    .is_err());
    assert_eq!(repo.git(&["ls-files", "--stage", "-z"]), index);
    assert_eq!(repo.git(&["show", ":file"]), "updated\n");
    assert_eq!(
        std::fs::read_to_string(repo.0.join("file")).unwrap(),
        "unstaged after selection\n"
    );
    assert!(
        commit(&SYSTEM_GIT, &repo.0, "Rejected", CommitContents::All)
            .unwrap_err()
            .contains("hooks")
    );
    assert!(load(&SYSTEM_GIT, &repo.0).unwrap().changes[0].staged);
    assert!(amend_commit(
        &SYSTEM_GIT,
        &repo.0,
        "Rejected amend",
        &head,
        CommitContents::All,
        false,
    )
    .unwrap_err()
    .contains("hooks"));
    assert_eq!(repo.git(&["rev-parse", "HEAD"]).trim(), head);
    assert!(load(&SYSTEM_GIT, &repo.0).unwrap().changes[0].staged);
}
fn rejects_non_repository_and_bare_repository() {
    let repo = TempRepo::new();
    let missing = repo.0.join("missing");
    assert!(load(&SYSTEM_GIT, &missing).is_err());
    let bare = repo.0.join("bare.git");
    repo.git(&["init", "--bare", bare.to_str().unwrap()]);
    assert!(load(&SYSTEM_GIT, &bare).is_err());
}
