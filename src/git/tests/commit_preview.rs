use super::*;

#[test]
fn staged_commit_preview_and_commit_preserve_partial_file_and_untracked_contents() {
    for unborn in [true, false] {
        let repo = TempRepo::new();
        if !unborn {
            repo.write("file", "base\n");
            commit(&SYSTEM_GIT, &repo.0, "Base", CommitContents::All).unwrap();
        }
        repo.write("file", "selected\n");
        repo.git(&["add", "file"]);
        repo.write("file", "excluded\n");
        repo.write("new", "private untracked\n");
        let index = std::fs::read(repo.0.join(".git/index")).unwrap();
        let patch = commit_patch(
            &SYSTEM_GIT,
            &repo.0,
            CommitContents::Staged,
            None,
            CommitPatchOptions {
                max_new_file_content_bytes: usize::MAX,
                ..CommitPatchOptions::default()
            },
        )
        .unwrap();
        assert!(patch.contains("+selected"));
        assert!(!patch.contains("excluded"));
        assert!(!patch.contains("private untracked"));
        let all = commit_patch(
            &SYSTEM_GIT,
            &repo.0,
            CommitContents::All,
            None,
            CommitPatchOptions {
                max_new_file_content_bytes: usize::MAX,
                ..CommitPatchOptions::default()
            },
        )
        .unwrap();
        assert!(all.contains("+excluded"));
        assert!(!all.contains("+selected"));
        assert!(all.contains("private untracked"));
        assert_eq!(std::fs::read(repo.0.join(".git/index")).unwrap(), index);
        commit(&SYSTEM_GIT, &repo.0, "Selected", CommitContents::Staged).unwrap();
        assert_eq!(repo.git(&["show", "HEAD:file"]), "selected\n");
        assert_eq!(repo.git(&["ls-tree", "--name-only", "HEAD"]), "file\n");
        assert!(repo.git(&["diff", "--cached"]).is_empty());
        assert_eq!(
            std::fs::read_to_string(repo.0.join("file")).unwrap(),
            "excluded\n"
        );
        assert_eq!(
            std::fs::read_to_string(repo.0.join("new")).unwrap(),
            "private untracked\n"
        );
        let head = repo.git(&["rev-parse", "HEAD"]);
        assert!(
            commit(&SYSTEM_GIT, &repo.0, "Empty", CommitContents::Staged)
                .unwrap_err()
                .contains("no staged")
        );
        assert_eq!(repo.git(&["rev-parse", "HEAD"]), head);
    }
}
#[test]
fn staged_commit_handles_deletion_rename_and_recreated_working_file() {
    let repo = TempRepo::new();
    repo.write("old", "rename contents\n");
    repo.write("deleted", "delete contents\n");
    commit(&SYSTEM_GIT, &repo.0, "Base", CommitContents::All).unwrap();
    repo.git(&["mv", "old", "renamed"]);
    repo.git(&["rm", "deleted"]);
    repo.write("deleted", "recreated unstaged\n");
    repo.write("renamed", "changed after rename\n");
    let patch = commit_patch(
        &SYSTEM_GIT,
        &repo.0,
        CommitContents::Staged,
        None,
        CommitPatchOptions {
            max_new_file_content_bytes: usize::MAX,
            ..CommitPatchOptions::default()
        },
    )
    .unwrap();
    assert!(patch.contains("deleted"));
    assert!(patch.contains("renamed"));
    assert!(!patch.contains("recreated unstaged"));
    assert!(!patch.contains("changed after rename"));
    commit(
        &SYSTEM_GIT,
        &repo.0,
        "Rename and delete",
        CommitContents::Staged,
    )
    .unwrap();
    assert_eq!(repo.git(&["ls-tree", "--name-only", "HEAD"]), "renamed\n");
    assert_eq!(repo.git(&["show", "HEAD:renamed"]), "rename contents\n");
    assert!(repo.git(&["diff", "--cached"]).is_empty());
    assert_eq!(
        std::fs::read_to_string(repo.0.join("deleted")).unwrap(),
        "recreated unstaged\n"
    );
    assert_eq!(
        std::fs::read_to_string(repo.0.join("renamed")).unwrap(),
        "changed after rename\n"
    );
}
#[test]
fn staged_amend_preview_includes_original_commit_and_preserves_unstaged_changes() {
    for root_commit in [true, false] {
        let repo = TempRepo::new();
        if !root_commit {
            repo.write("parent", "parent content\n");
            commit(&SYSTEM_GIT, &repo.0, "Parent", CommitContents::All).unwrap();
        }
        repo.write("original", "original commit content\n");
        commit(&SYSTEM_GIT, &repo.0, "Original", CommitContents::All).unwrap();
        let (head, _) = amend_message(&SYSTEM_GIT, &repo.0).unwrap();
        let parents = repo.git(&["show", "-s", "--format=%P", "HEAD"]);
        repo.write("original", "unstaged private content\n");
        repo.write("new", "selected addition\n");
        repo.git(&["add", "new"]);
        repo.write("new", "excluded addition\n");
        let index = std::fs::read(repo.0.join(".git/index")).unwrap();
        let patch = commit_patch(
            &SYSTEM_GIT,
            &repo.0,
            CommitContents::Staged,
            Some(&head),
            CommitPatchOptions {
                max_new_file_content_bytes: usize::MAX,
                ..CommitPatchOptions::default()
            },
        )
        .unwrap();
        assert!(patch.contains("+original commit content"));
        assert!(patch.contains("+selected addition"));
        assert!(!patch.contains("unstaged private"));
        assert!(!patch.contains("excluded addition"));
        assert_eq!(std::fs::read(repo.0.join(".git/index")).unwrap(), index);
        amend_commit(
            &SYSTEM_GIT,
            &repo.0,
            "Amended",
            &head,
            CommitContents::Staged,
            false,
        )
        .unwrap();
        assert_eq!(repo.git(&["show", "-s", "--format=%P", "HEAD"]), parents);
        assert_eq!(
            repo.git(&["show", "HEAD:original"]),
            "original commit content\n"
        );
        assert_eq!(repo.git(&["show", "HEAD:new"]), "selected addition\n");
        let (next, _) = amend_message(&SYSTEM_GIT, &repo.0).unwrap();
        let tree = repo.git(&["rev-parse", "HEAD^{tree}"]);
        assert!(repo.git(&["diff", "--cached"]).is_empty());
        amend_commit(
            &SYSTEM_GIT,
            &repo.0,
            "Message only",
            &next,
            CommitContents::Staged,
            false,
        )
        .unwrap();
        assert_eq!(repo.git(&["rev-parse", "HEAD^{tree}"]), tree);
        assert_eq!(
            std::fs::read_to_string(repo.0.join("original")).unwrap(),
            "unstaged private content\n"
        );
        assert_eq!(
            std::fs::read_to_string(repo.0.join("new")).unwrap(),
            "excluded addition\n"
        );
        let before = std::fs::read(repo.0.join(".git/index")).unwrap();
        for mode in [CommitContents::All, CommitContents::Staged] {
            assert!(
                amend_commit(&SYSTEM_GIT, &repo.0, "Stale", &head, mode, false)
                    .unwrap_err()
                    .contains("HEAD has changed")
            );
            assert!(commit_patch(
                &SYSTEM_GIT,
                &repo.0,
                mode,
                Some(&head),
                CommitPatchOptions {
                    max_new_file_content_bytes: usize::MAX,
                    ..CommitPatchOptions::default()
                },
            )
            .unwrap_err()
            .contains("HEAD has changed"));
        }
        assert_eq!(std::fs::read(repo.0.join(".git/index")).unwrap(), before);
    }
}
#[test]
fn commit_patch_honors_path_excludes_for_untracked_files() {
    let repo = TempRepo::new();
    repo.write("keep.txt", "keep\n");
    repo.write("skip.txt", "skip\n");
    let patch = commit_patch(
        &SYSTEM_GIT,
        &repo.0,
        CommitContents::All,
        None,
        CommitPatchOptions {
            path_excludes: vec!["skip.txt".into()],
            ..CommitPatchOptions::default()
        },
    )
    .unwrap();
    assert!(patch.contains("keep.txt"));
    assert!(!patch.contains("skip.txt"));
}
#[test]
fn commit_patch_omits_untracked_binary_and_oversized_file_contents() {
    let repo = TempRepo::new();
    repo.write("note.txt", "describe the font\n");
    repo.write("Noto.otf", "\0binary");
    let large = repo.0.join("large.bin");
    std::fs::write(&large, vec![b'a'; 2 * 1024 * 1024 + 1]).unwrap();
    let limit = crate::llm::DEFAULT_MAX_NEW_FILE_CONTENT_BYTES as usize;
    let patch = commit_patch(
        &SYSTEM_GIT,
        &repo.0,
        CommitContents::All,
        None,
        CommitPatchOptions {
            max_new_file_content_bytes: limit,
            ..CommitPatchOptions::default()
        },
    )
    .unwrap();
    assert!(patch.contains("New file: Noto.otf (content omitted"));
    assert!(!patch.contains("\0binary"));
    assert!(patch.contains("New file: large.bin (content omitted"));
    assert!(patch.contains("+describe the font"));
}
#[test]
fn commit_patch_includes_new_files_without_changing_the_index() {
    let repo = TempRepo::new();
    repo.write("file.txt", "base\n");
    repo.git(&["add", "file.txt"]);
    repo.git(&["commit", "-m", "base"]);
    repo.write("file.txt", "unstaged\n");
    repo.write("untracked.txt", "new contents\n");
    repo.write(".gitignore", "ignored.txt\n");
    repo.write("ignored.txt", "ignored contents\n");
    let before = repo.git(&["status", "--porcelain=v1", "-z"]);

    let patch = commit_patch(
        &SYSTEM_GIT,
        &repo.0,
        CommitContents::All,
        None,
        CommitPatchOptions {
            max_new_file_content_bytes: usize::MAX,
            ..CommitPatchOptions::default()
        },
    )
    .unwrap();
    assert!(patch.contains("+unstaged"));
    assert!(patch.contains("untracked.txt"));
    assert!(patch.contains("+new contents"));
    assert!(!patch.contains("ignored contents"));
    assert_eq!(repo.git(&["status", "--porcelain=v1", "-z"]), before);
}
#[test]
fn new_files_can_generate_a_patch_and_create_the_initial_commit() {
    let repo = TempRepo::new();
    repo.write("new file.txt", "initial contents\n");
    repo.write(".gitignore", "ignored\n");
    repo.write("ignored", "keep private\n");
    let patch = commit_patch(
        &SYSTEM_GIT,
        &repo.0,
        CommitContents::All,
        None,
        CommitPatchOptions {
            max_new_file_content_bytes: usize::MAX,
            ..CommitPatchOptions::default()
        },
    )
    .unwrap();
    assert!(patch.contains("new file.txt"));
    assert!(patch.contains("+initial contents"));
    assert!(!patch.contains("keep private"));
    assert!(load(&SYSTEM_GIT, &repo.0)
        .unwrap()
        .changes
        .iter()
        .all(|c| !c.staged));
    commit(
        &SYSTEM_GIT,
        &repo.0,
        "Add initial files",
        CommitContents::All,
    )
    .unwrap();
    assert_eq!(
        repo.git(&["show", "HEAD:new file.txt"]),
        "initial contents\n"
    );
    assert!(!repo
        .git(&["ls-tree", "--name-only", "HEAD"])
        .lines()
        .any(|path| path == "ignored"));
    assert!(load(&SYSTEM_GIT, &repo.0).unwrap().changes.is_empty());
}
