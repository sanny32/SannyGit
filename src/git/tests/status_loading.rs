use super::*;

#[test]
fn parses_nul_paths_renames_mixed_and_conflicted_status() {
    let files = parse_status(b"MM a file\0R  new\nname\0old name\0?? unicode-\xc3\xa9\0UU conflict\0 D deleted\0AA both\0").unwrap();
    assert_eq!(files.len(), 6);
    assert_eq!(files[0].kind, ChangeKind::Modified);
    assert!(files[0].staged);
    assert_eq!(files[1].path, "new\nname");
    assert_eq!(files[1].kind, ChangeKind::Renamed);
    assert_eq!(files[1].original_path.as_deref(), Some("old name"));
    assert_eq!(files[2].kind, ChangeKind::Untracked);
    assert!(!files[2].staged);
    assert_eq!(files[3].kind, ChangeKind::Conflicted);
    assert!(!files[3].staged);
    assert_eq!(files[4].kind, ChangeKind::Deleted);
    assert_eq!(files[5].kind, ChangeKind::Conflicted);
}
#[test]
fn labels_each_unmerged_status() {
    let files = parse_status(b"DD a\0AU b\0UD c\0UA d\0DU e\0AA f\0UU g\0 M h\0").unwrap();
    assert_eq!(
        files
            .iter()
            .map(|file| file.conflict_status)
            .collect::<Vec<_>>(),
        [
            Some("Both deleted"),
            Some("Added by us"),
            Some("Deleted by them"),
            Some("Added by them"),
            Some("Deleted by us"),
            Some("Both added"),
            Some("Both modified"),
            None,
        ],
    );
}
#[test]
fn rejects_malformed_oversized_and_non_utf8_status() {
    for input in [
        b"M\0".as_slice(),
        b"M  missing terminator",
        b"R  new\0",
        b"ZZ file\0",
        b"?? \xff\0",
    ] {
        assert!(parse_status(input).is_err());
    }
    assert!(parse_status(&b"?? file\0".repeat(FILE_LIMIT + 1)).is_err());
    assert!(limit_diff("+line\n".repeat(10_001)).is_err());
    assert!(limit_diff("a".repeat(OUTPUT_LIMIT + 1)).is_err());
}
#[test]
fn oversized_working_tree_diffs_return_a_preview_notice() {
    let repo = TempRepo::new();
    repo.write("cache.json", &"x".repeat(16_384));
    for kind in [ChangeKind::Untracked, ChangeKind::Added] {
        if kind == ChangeKind::Added {
            repo.git(&["add", "--", "cache.json"]);
        }
        assert!(diff(&SYSTEM_GIT, &repo.0, "cache.json", kind, None).is_err());
        let notice =
            file_diff_preview(&SYSTEM_GIT, &repo.0, "cache.json", kind, None, false).unwrap();
        assert!(notice.contains("2 MiB"));
    }
    assert!(file_diff_preview(
        &SYSTEM_GIT,
        &repo.0,
        "missing",
        ChangeKind::Untracked,
        None,
        false
    )
    .is_err());
}

#[test]
fn loads_unborn_repository_and_previews_untracked_files() {
    let repo = TempRepo::new();
    repo.write("hello é.txt", "hello\nworld\n");
    repo.write("binary", "a\0b");
    let snapshot = load(&SYSTEM_GIT, &repo.0).unwrap();
    assert_eq!(snapshot.branch, "main");
    assert_eq!(snapshot.changes.len(), 2);
    let patch = diff(
        &SYSTEM_GIT,
        &repo.0,
        "hello é.txt",
        ChangeKind::Untracked,
        None,
    )
    .unwrap();
    assert!(patch.contains("+hello\n+world"));
    assert!(
        diff(&SYSTEM_GIT, &repo.0, "binary", ChangeKind::Untracked, None)
            .unwrap()
            .contains("Binary file")
    );
    repo.git(&["add", "--", "hello é.txt"]);
    assert!(
        diff(&SYSTEM_GIT, &repo.0, "hello é.txt", ChangeKind::Added, None)
            .unwrap()
            .contains("Staged changes")
    );
}
#[test]
fn loads_real_index_worktree_rename_deletion_and_detached_head() {
    let repo = TempRepo::new();
    repo.write("file.txt", "original\n");
    repo.write("delete.txt", "delete\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "fixture"]);
    repo.write("file.txt", "staged\n");
    repo.git(&["add", "file.txt"]);
    repo.write("file.txt", "unstaged\n");
    repo.git(&["mv", "delete.txt", "renamed.txt"]);
    let snapshot = load(&SYSTEM_GIT, &repo.0).unwrap();
    assert!(snapshot
        .changes
        .iter()
        .any(|c| c.kind == ChangeKind::Renamed));
    let rename_patch = diff(
        &SYSTEM_GIT,
        &repo.0,
        "renamed.txt",
        ChangeKind::Renamed,
        Some("delete.txt"),
    )
    .unwrap();
    assert!(rename_patch.contains("rename from delete.txt"));
    assert!(rename_patch.contains("rename to renamed.txt"));
    let patch = diff(&SYSTEM_GIT, &repo.0, "file.txt", ChangeKind::Modified, None).unwrap();
    assert!(patch.contains("+staged"));
    assert!(patch.contains("+unstaged"));
    assert!(patch.contains("Staged changes"));
    assert!(patch.contains("Working tree changes"));
    std::fs::remove_file(repo.0.join("file.txt")).unwrap();
    assert!(load(&SYSTEM_GIT, &repo.0)
        .unwrap()
        .changes
        .iter()
        .any(|c| c.kind == ChangeKind::Deleted));
    repo.git(&["checkout", "--detach"]);
    assert!(load(&SYSTEM_GIT, &repo.0)
        .unwrap()
        .branch
        .starts_with("Detached at "));
}
#[test]
fn literal_bracket_path_does_not_include_other_files() {
    let repo = TempRepo::new();
    repo.write("[x].txt", "one\n");
    repo.write("x.txt", "two\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "fixture"]);
    repo.write("[x].txt", "literal\n");
    repo.write("x.txt", "unrelated\n");
    let patch = diff(&SYSTEM_GIT, &repo.0, "[x].txt", ChangeKind::Modified, None).unwrap();
    assert!(patch.contains("+literal"));
    assert!(!patch.contains("unrelated"));
}
#[test]
fn load_keeps_the_requested_path_when_it_names_the_same_directory() {
    let repo = TempRepo::new();
    let link = std::env::temp_dir().join(format!(
        "sannygit-link-{}-{}",
        std::process::id(),
        repo.0.file_name().unwrap().to_string_lossy()
    ));
    let _ = std::fs::remove_dir(&link);
    struct RemoveLink(std::path::PathBuf);
    impl Drop for RemoveLink {
        fn drop(&mut self) {
            #[cfg(windows)]
            let _ = std::fs::remove_dir(&self.0);
            #[cfg(unix)]
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let _remove = RemoveLink(link.clone());
    #[cfg(windows)]
    {
        let created = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&repo.0)
            .output()
            .expect("mklink");
        assert!(
            created.status.success(),
            "mklink /J failed: {}",
            String::from_utf8_lossy(&created.stderr)
        );
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(&repo.0, &link).unwrap();
    let snapshot = load(&SYSTEM_GIT, &link).unwrap();
    assert_eq!(snapshot.repository.path, link.to_string_lossy());
}
#[test]
fn loads_linked_worktree_from_subdirectory() {
    let repo = TempRepo::new();
    repo.write("file", "fixture");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "fixture"]);
    let linked = repo.0.join("linked");
    repo.git(&["worktree", "add", "--detach", linked.to_str().unwrap()]);
    std::fs::create_dir(linked.join("nested")).unwrap();
    let snapshot = load(&SYSTEM_GIT, &linked.join("nested")).unwrap();
    assert_eq!(
        PathBuf::from(snapshot.repository.path)
            .canonicalize()
            .unwrap(),
        linked.canonicalize().unwrap()
    );
    assert!(snapshot.changes.is_empty());
    assert!(snapshot.branch.starts_with("Detached at "));
}
#[test]
fn previews_conflict_against_ours_without_combined_diff() {
    let repo = TempRepo::new();
    repo.write("file", "base\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "base"]);
    repo.git(&["checkout", "-b", "other"]);
    repo.write("file", "theirs\n");
    repo.git(&["commit", "-am", "theirs"]);
    repo.git(&["checkout", "main"]);
    repo.write("file", "ours\n");
    repo.git(&["commit", "-am", "ours"]);
    let output = crate::test_support::git_command()
        .current_dir(&repo.0)
        .args([
            "-c",
            "core.hooksPath=disabled-test-hooks",
            "merge",
            "--no-commit",
            "other",
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_eq!(
        load(&SYSTEM_GIT, &repo.0).unwrap().changes[0].kind,
        ChangeKind::Conflicted
    );
    let index_before = std::fs::read(repo.0.join(".git/index")).unwrap();
    assert!(commit(
        &SYSTEM_GIT,
        &repo.0,
        "Must not commit conflict",
        CommitContents::All
    )
    .is_err());
    assert_eq!(
        std::fs::read(repo.0.join(".git/index")).unwrap(),
        index_before
    );
    let patch = diff(&SYSTEM_GIT, &repo.0, "file", ChangeKind::Conflicted, None).unwrap();
    assert!(patch.contains("Conflict: working tree compared with ours"));
    assert!(patch.contains("+<<<<<<<"));
    assert!(!patch.contains("@@@"));
}
