use super::*;

#[test]
fn format_patch_exports_only_the_tagged_commit_and_replaces_the_previous_export() {
    let repo = committed_repo();
    let tagged = repo.git(&["rev-parse", "HEAD"]);
    repo.git(&["tag", "lightweight"]);
    repo.git(&["tag", "-a", "annotated", "-m", "Tag annotation"]);
    repo.write("file", "new commit\n");
    repo.git(&["add", "file"]);
    repo.git(&["commit", "-m", "Newer commit"]);
    repo.write("file", "local changes\n");
    let head = repo.git(&["rev-parse", "HEAD"]);
    let index = std::fs::read(repo.0.join(".git/index")).unwrap();
    let directory = repo.0.join("patch output");
    std::fs::create_dir(&directory).unwrap();
    let destination = directory.join("0001-fixture.patch");
    std::fs::write(&destination, "previous export").unwrap();
    let refs = load(&SYSTEM_GIT, &repo.0).unwrap().refs;

    for name in ["lightweight", "annotated"] {
        let tag = refs.iter().find(|r| r.name == name).unwrap();
        let path = format_tag_patch(&SYSTEM_GIT, &repo.0, &tag.hash, &directory).unwrap();
        assert_eq!(path, destination);
        let patch = std::fs::read_to_string(path).unwrap();
        assert!(patch.starts_with(&format!("From {} ", tagged.trim())));
        assert!(patch.contains("Subject: [PATCH] fixture"));
        assert!(patch.contains("+base"));
        assert!(!patch.contains("Newer commit") && !patch.contains("Tag annotation"));
    }
    assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);
    std::fs::remove_file(&destination).unwrap();
    std::fs::create_dir(&destination).unwrap();
    let tag = refs.iter().find(|r| r.name == "annotated").unwrap();
    assert!(format_tag_patch(&SYSTEM_GIT, &repo.0, &tag.hash, &directory).is_err());
    assert!(destination.is_dir());
    assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), head);
    assert_eq!(std::fs::read(repo.0.join(".git/index")).unwrap(), index);
    assert_eq!(
        std::fs::read_to_string(repo.0.join("file")).unwrap(),
        "local changes\n"
    );
}
#[test]
fn advanced_soft_and_mixed_keep_working_files_and_handle_the_index_differently() {
    for (strategy, expected_index) in [
        (ResetStrategy::Soft, "staged"),
        (ResetStrategy::Mixed, "base"),
    ] {
        let repo = committed_repo();
        repo.git(&["tag", "v1"]);
        repo.write("file", "new commit\n");
        repo.git(&["add", "file"]);
        repo.git(&["commit", "-m", "before reset"]);
        repo.write("file", "staged\n");
        repo.git(&["add", "file"]);
        repo.write("file", "unstaged\n");
        let preview = preview_reset(&SYSTEM_GIT, &repo.0, "refs/tags/v1").unwrap();
        assert!(preview.has_tracked_changes);

        reset_tag(
            &SYSTEM_GIT,
            &repo.0,
            &preview,
            ResetMode::Clean,
            Some(AdvancedReset {
                strategy,
                fix_line_endings: false,
            }),
        )
        .unwrap();

        assert_eq!(repo.git(&["rev-parse", "HEAD"]).trim(), preview.target);
        assert_eq!(repo.git(&["show", ":file"]).trim(), expected_index);
        assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"unstaged\n");
        assert!(repo.git(&["stash", "list"]).is_empty());
    }
}
#[test]
fn advanced_keep_and_merge_refuse_conflicting_files_and_preserve_unrelated_edits() {
    for strategy in [ResetStrategy::Keep, ResetStrategy::Merge] {
        let repo = committed_repo();
        repo.write("keep", "base\n");
        repo.git(&["add", "keep"]);
        repo.git(&["commit", "-m", "add unrelated file"]);
        repo.git(&["tag", "v1"]);
        repo.write("file", "new commit\n");
        repo.git(&["add", "file"]);
        repo.git(&["commit", "-m", "before reset"]);
        let before = repo.git(&["rev-parse", "HEAD"]);
        repo.write("file", "conflict\n");
        let preview = preview_reset(&SYSTEM_GIT, &repo.0, "refs/tags/v1").unwrap();
        let options = Some(AdvancedReset {
            strategy,
            fix_line_endings: false,
        });

        assert!(reset_tag(&SYSTEM_GIT, &repo.0, &preview, ResetMode::Clean, options).is_err());
        assert_eq!(repo.git(&["rev-parse", "HEAD"]), before);
        assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"conflict\n");

        repo.write("file", "new commit\n");
        repo.write("keep", "unrelated edit\n");
        reset_tag(&SYSTEM_GIT, &repo.0, &preview, ResetMode::Clean, options).unwrap();
        assert_eq!(repo.git(&["rev-parse", "HEAD"]).trim(), preview.target);
        assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"base\n");
        assert_eq!(
            std::fs::read(repo.0.join("keep")).unwrap(),
            b"unrelated edit\n"
        );
        assert!(repo.git(&["stash", "list"]).is_empty());
    }
}
#[test]
fn advanced_hard_refreshes_line_endings_even_for_an_unchanged_file() {
    let repo = committed_repo();
    repo.write(".gitattributes", "eol.txt text eol=crlf\n");
    repo.write("eol.txt", "first\nsecond\n");
    repo.git(&["add", ".gitattributes", "eol.txt"]);
    repo.git(&["commit", "-m", "line ending rules"]);
    repo.git(&["tag", "v1"]);
    repo.git(&["commit", "--allow-empty", "-m", "same tree"]);
    repo.git(&["switch", "--detach"]);
    repo.write("eol.txt", "first\nsecond\n");
    repo.git(&["update-index", "-q", "--refresh"]);
    repo.write("untracked", "keep\n");
    let preview = preview_reset(&SYSTEM_GIT, &repo.0, "refs/tags/v1").unwrap();
    assert!(!preview.has_tracked_changes);
    reset_tag(
        &SYSTEM_GIT,
        &repo.0,
        &preview,
        ResetMode::Clean,
        Some(AdvancedReset {
            strategy: ResetStrategy::Hard,
            fix_line_endings: true,
        }),
    )
    .unwrap();
    assert_eq!(repo.git(&["rev-parse", "HEAD"]).trim(), preview.target);
    assert_eq!(
        repo.git(&["rev-parse", "--symbolic-full-name", "HEAD"])
            .trim(),
        "HEAD"
    );
    assert_eq!(
        std::fs::read(repo.0.join("eol.txt")).unwrap(),
        b"first\r\nsecond\r\n"
    );
    assert_eq!(std::fs::read(repo.0.join("untracked")).unwrap(), b"keep\n");
}
#[test]
fn reset_handles_tracked_changes_and_preserves_unrelated_untracked_files() {
    for mode in [ResetMode::SaveStash, ResetMode::Discard] {
        let repo = committed_repo();
        repo.git(&["commit", "--allow-empty", "-m", "before reset"]);
        let before = repo.git(&["rev-parse", "HEAD"]);
        repo.git(&["switch", "-c", "release", "HEAD~"]);
        repo.write("collision", "target file\n");
        repo.git(&["add", "collision"]);
        repo.git(&["commit", "-m", "release"]);
        repo.git(&["tag", "-a", "-m", "release tag", "v1"]);
        let tagged = repo.git(&["rev-parse", "HEAD"]);
        repo.git(&["switch", "main"]);
        repo.write("file", "staged\n");
        repo.git(&["add", "file"]);
        repo.write("file", "unstaged\n");
        repo.write("collision", "an untracked file in the way\n");
        repo.write("keep", "unrelated\n");

        let preview = preview_reset(&SYSTEM_GIT, &repo.0, "refs/tags/v1").unwrap();
        assert!(preview.has_tracked_changes);
        assert_eq!(preview.target, tagged.trim());
        assert_eq!(repo.git(&["rev-parse", "HEAD"]), before);
        reset_tag(&SYSTEM_GIT, &repo.0, &preview, mode, None).unwrap();

        assert_eq!(repo.git(&["rev-parse", "HEAD"]), tagged);
        assert_eq!(
            repo.git(&["symbolic-ref", "--short", "HEAD"]).trim(),
            "main"
        );
        assert_eq!(repo.git(&["status", "--porcelain"]).trim(), "?? keep");
        assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"base\n");
        assert_eq!(
            std::fs::read(repo.0.join("collision")).unwrap(),
            b"target file\n"
        );
        assert_eq!(std::fs::read(repo.0.join("keep")).unwrap(), b"unrelated\n");
        if mode == ResetMode::SaveStash {
            assert_eq!(repo.git(&["show", "stash@{0}:file"]).trim(), "unstaged");
            assert_eq!(repo.git(&["show", "stash@{0}^2:file"]).trim(), "staged");
            assert!(
                repo.git(&["stash", "show", "--include-untracked", "--name-only"])
                    .trim()
                    == "file"
            );
        } else {
            assert!(repo.git(&["stash", "list"]).is_empty());
        }
    }
}
#[test]
fn reset_rejects_stale_tag_branch_and_new_changes_before_moving_head() {
    let repo = committed_repo();
    repo.git(&["tag", "v1"]);
    repo.git(&["commit", "--allow-empty", "-m", "before reset"]);
    let before = repo.git(&["rev-parse", "HEAD"]);
    let preview = preview_reset(&SYSTEM_GIT, &repo.0, "refs/tags/v1").unwrap();
    assert!(!preview.has_tracked_changes);
    repo.git(&["switch", "-c", "other"]);
    assert!(
        reset_tag(&SYSTEM_GIT, &repo.0, &preview, ResetMode::Clean, None)
            .unwrap_err()
            .contains("changed")
    );
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), before);
    repo.git(&["switch", "main"]);
    repo.git(&["tag", "-f", "v1"]);
    assert!(
        reset_tag(&SYSTEM_GIT, &repo.0, &preview, ResetMode::Clean, None)
            .unwrap_err()
            .contains("changed")
    );
    repo.git(&["tag", "-f", "v1", "HEAD~"]);

    repo.write("file", "new work\n");
    assert!(
        reset_tag(&SYSTEM_GIT, &repo.0, &preview, ResetMode::Clean, None)
            .unwrap_err()
            .contains("Tracked changes appeared")
    );
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), before);
    assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"new work\n");
    repo.write("file", "base\n");
    reset_tag(&SYSTEM_GIT, &repo.0, &preview, ResetMode::Clean, None).unwrap();
    assert_eq!(repo.git(&["rev-parse", "HEAD"]).trim(), preview.target);
}
#[test]
fn reset_to_a_commit_id_moves_head_and_rejects_other_text() {
    let repo = committed_repo();
    let first = repo
        .git(&["rev-parse", "--verify", "HEAD"])
        .trim()
        .to_owned();
    repo.write("file", "next\n");
    repo.git(&["add", "file"]);
    repo.git(&["commit", "-m", "next"]);
    let preview = preview_reset(&SYSTEM_GIT, &repo.0, &first).unwrap();
    assert_eq!(preview.target, first);
    assert_eq!(preview.tag, first);
    reset_tag(&SYSTEM_GIT, &repo.0, &preview, ResetMode::Clean, None).unwrap();
    assert_eq!(repo.git(&["rev-parse", "--verify", "HEAD"]).trim(), first);
    assert_eq!(
        std::fs::read_to_string(repo.0.join("file")).unwrap(),
        "base\n"
    );
    assert!(preview_reset(&SYSTEM_GIT, &repo.0, "abcdef").is_err());
    assert!(preview_reset(&SYSTEM_GIT, &repo.0, &"0".repeat(40)).is_err());
}
