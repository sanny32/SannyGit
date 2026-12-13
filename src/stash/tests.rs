use super::*;
use crate::test_support::SYSTEM_GIT;
use crate::{git::CommitContents, test_support::TempRepo};

fn base() -> TempRepo {
    let repo = TempRepo::new();
    repo.write("file", "base\n");
    git::commit(&SYSTEM_GIT, &repo.0, "Base", CommitContents::All).unwrap();
    repo
}

#[test]
fn stash_list_parser_rejects_truncated_invalid_non_utf8_and_oversized_records() {
    assert!(parse_list(b"").unwrap().is_empty());
    let oid = "a".repeat(40);
    let date = "2026-12-01T19:49:00+03:00";
    let parsed = parse_list(format!("{oid}\0{date}\0message\0").as_bytes()).unwrap();
    assert_eq!(parsed[0].date, date);
    assert_eq!(parsed[0].message, "message");
    for bytes in [
        format!("hash\0{date}\0message\0").into_bytes(),
        format!("{oid}\0{date}\0message").into_bytes(),
        format!("{oid}\0{date}\0").into_bytes(),
        format!("{oid}\0").into_bytes(),
        [format!("{oid}\0{date}\0").as_bytes(), &[255, 0]].concat(),
        format!("{oid}\0{date}\0message\0")
            .repeat(1001)
            .into_bytes(),
    ] {
        assert!(parse_list(&bytes).is_err());
    }
}

#[test]
fn save_preview_and_apply_preserve_staged_unstaged_and_selected_untracked_files() {
    for include in [false, true] {
        let repo = base();
        repo.write("file", "staged\n");
        repo.git(&["add", "file"]);
        repo.write("file", "unstaged\n");
        repo.write("new file", "new contents\n");
        let head = repo.git(&["rev-parse", "HEAD"]);
        let index = repo.git(&["ls-files", "--stage"]);
        let preview = preview_save(&SYSTEM_GIT, &repo.0, include).unwrap();
        assert!(preview.patch.contains("+staged"));
        assert!(preview.patch.contains("+unstaged"));
        assert_eq!(preview.patch.contains("new contents"), include);
        assert_eq!(repo.git(&["ls-files", "--stage"]), index);
        assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"unstaged\n");
        save(&SYSTEM_GIT, &repo.0, "Work in progress", &preview).unwrap();
        let entries = list(&SYSTEM_GIT, &repo.0).unwrap();
        assert_eq!(entries.len(), 1);
        assert!(entries[0].message.contains("Work in progress"));
        assert!(chrono::DateTime::parse_from_rfc3339(&entries[0].date).is_ok());
        for _ in 0..3 {
            assert_eq!(list(&SYSTEM_GIT, &repo.0).unwrap(), entries);
        }
        assert_eq!(repo.git(&["rev-parse", "HEAD"]), head);
        assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"base\n");
        assert_eq!(repo.0.join("new file").exists(), !include);
        assert_eq!(
            entry_paths(&SYSTEM_GIT, &repo.0, &entries[0]).unwrap(),
            if include {
                vec!["file", "new file"]
            } else {
                vec!["file"]
            }
        );
        if !include {
            std::fs::remove_file(repo.0.join("new file")).unwrap();
        }
        apply(&SYSTEM_GIT, &repo.0, &entries, 0, true, false).unwrap();
        assert_eq!(repo.git(&["ls-files", "--stage"]), index);
        assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"unstaged\n");
        assert_eq!(repo.0.join("new file").exists(), include);
        assert_eq!(list(&SYSTEM_GIT, &repo.0).unwrap(), entries);
        assert_eq!(repo.git(&["rev-parse", "HEAD"]), head);
        assert!(apply(&SYSTEM_GIT, &repo.0, &entries, 0, true, true)
            .unwrap_err()
            .contains("local changes"));
        assert_eq!(list(&SYSTEM_GIT, &repo.0).unwrap(), entries);
    }
}

#[test]
fn stale_save_preview_rejects_content_changes_including_binary_new_files() {
    let repo = base();
    repo.write("file", "modified\n");
    repo.write("binary", "\0first");
    let preview = preview_save(&SYSTEM_GIT, &repo.0, true).unwrap();
    repo.write("binary", "\0second");
    assert!(save(&SYSTEM_GIT, &repo.0, "Stale", &preview)
        .unwrap_err()
        .contains("Try saving again"));
    assert!(list(&SYSTEM_GIT, &repo.0).unwrap().is_empty());
    assert!(repo.git(&["diff", "--cached", "--name-only"]).is_empty());
    let preview = preview_save(&SYSTEM_GIT, &repo.0, true).unwrap();
    repo.git(&["add", "file"]);
    assert!(save(&SYSTEM_GIT, &repo.0, "Stale index", &preview).is_err());
    assert!(list(&SYSTEM_GIT, &repo.0).unwrap().is_empty());
    assert_eq!(std::fs::read(repo.0.join("binary")).unwrap(), b"\0second");
}

#[test]
fn save_rejects_unborn_empty_and_in_progress_repositories_without_writes() {
    let unborn = TempRepo::new();
    unborn.write("new", "contents");
    assert!(preview_save(&SYSTEM_GIT, &unborn.0, true).is_err());
    let repo = base();
    assert!(preview_save(&SYSTEM_GIT, &repo.0, true).is_err());
    repo.write("new", "contents");
    assert!(preview_save(&SYSTEM_GIT, &repo.0, false).is_err());
    let preview = preview_save(&SYSTEM_GIT, &repo.0, true).unwrap();
    std::fs::create_dir(repo.0.join(".git/rebase-merge")).unwrap();
    assert!(save(&SYSTEM_GIT, &repo.0, "Blocked", &preview)
        .unwrap_err()
        .contains("Finish"));
    assert!(repo.git(&["diff", "--cached", "--name-only"]).is_empty());
    assert!(list(&SYSTEM_GIT, &repo.0).unwrap().is_empty());
}

#[test]
fn successful_pop_restores_rename_deletion_and_untracked_files_then_drops_only_selected_entry() {
    let repo = base();
    repo.write("deleted", "remove me\n");
    git::commit(&SYSTEM_GIT, &repo.0, "More files", CommitContents::All).unwrap();
    repo.write("file", "older stash\n");
    save(
        &SYSTEM_GIT,
        &repo.0,
        "Older",
        &preview_save(&SYSTEM_GIT, &repo.0, false).unwrap(),
    )
    .unwrap();
    repo.git(&["mv", "file", "renamed"]);
    std::fs::remove_file(repo.0.join("deleted")).unwrap();
    repo.write("new", "untracked\n");
    let index = repo.git(&["ls-files", "--stage"]);
    save(
        &SYSTEM_GIT,
        &repo.0,
        "Newest",
        &preview_save(&SYSTEM_GIT, &repo.0, true).unwrap(),
    )
    .unwrap();
    let entries = list(&SYSTEM_GIT, &repo.0).unwrap();
    assert_eq!(entries.len(), 2);
    apply(&SYSTEM_GIT, &repo.0, &entries, 0, true, true).unwrap();
    assert_eq!(list(&SYSTEM_GIT, &repo.0).unwrap(), entries[1..]);
    assert_eq!(repo.git(&["ls-files", "--stage"]), index);
    assert!(!repo.0.join("file").exists() && !repo.0.join("deleted").exists());
    assert_eq!(std::fs::read(repo.0.join("renamed")).unwrap(), b"base\n");
    assert_eq!(std::fs::read(repo.0.join("new")).unwrap(), b"untracked\n");
}

#[test]
fn conflicting_apply_and_pop_retain_stash_and_do_not_report_success() {
    for pop in [false, true] {
        let repo = base();
        repo.write("file", "stashed change\n");
        save(
            &SYSTEM_GIT,
            &repo.0,
            "Conflict",
            &preview_save(&SYSTEM_GIT, &repo.0, false).unwrap(),
        )
        .unwrap();
        let entries = list(&SYSTEM_GIT, &repo.0).unwrap();
        repo.write("file", "different commit\n");
        git::commit(&SYSTEM_GIT, &repo.0, "Diverged", CommitContents::All).unwrap();
        let head = repo.git(&["rev-parse", "HEAD"]);
        let error = apply(&SYSTEM_GIT, &repo.0, &entries, 0, false, pop).unwrap_err();
        assert!(error.contains("retained") && error.contains("conflicts"));
        assert_eq!(list(&SYSTEM_GIT, &repo.0).unwrap(), entries);
        assert_eq!(repo.git(&["rev-parse", "HEAD"]), head);
        assert!(git::load(&SYSTEM_GIT, &repo.0)
            .unwrap()
            .changes
            .iter()
            .any(|change| change.kind == ChangeKind::Conflicted));
    }
}

#[test]
fn drop_rejects_stale_selection_and_preserves_worktree_and_other_entries() {
    let repo = base();
    repo.write("file", "first\n");
    save(
        &SYSTEM_GIT,
        &repo.0,
        "First",
        &preview_save(&SYSTEM_GIT, &repo.0, false).unwrap(),
    )
    .unwrap();
    let old = list(&SYSTEM_GIT, &repo.0).unwrap();
    repo.write("file", "second\n");
    save(
        &SYSTEM_GIT,
        &repo.0,
        "Second",
        &preview_save(&SYSTEM_GIT, &repo.0, false).unwrap(),
    )
    .unwrap();
    let current = list(&SYSTEM_GIT, &repo.0).unwrap();
    assert!(drop_entry(&SYSTEM_GIT, &repo.0, &old, 0)
        .unwrap_err()
        .contains("list has changed"));
    assert!(apply(&SYSTEM_GIT, &repo.0, &old, 0, true, true).is_err());
    repo.write("file", "local changes remain\n");
    drop_entry(&SYSTEM_GIT, &repo.0, &current, 1).unwrap();
    assert_eq!(list(&SYSTEM_GIT, &repo.0).unwrap(), current[..1]);
    assert_eq!(
        std::fs::read(repo.0.join("file")).unwrap(),
        b"local changes remain\n"
    );
    assert!(repo.git(&["diff", "--cached", "--name-only"]).is_empty());
}

#[test]
fn ignored_destinations_are_never_overwritten_by_apply_or_pop() {
    let repo = base();
    repo.write("new", "stashed contents\n");
    save(
        &SYSTEM_GIT,
        &repo.0,
        "Untracked",
        &preview_save(&SYSTEM_GIT, &repo.0, true).unwrap(),
    )
    .unwrap();
    repo.write(".git/info/exclude", "new\n");
    repo.write("new", "private ignored contents\n");
    let entries = list(&SYSTEM_GIT, &repo.0).unwrap();
    assert!(git::load(&SYSTEM_GIT, &repo.0).unwrap().changes.is_empty());
    for pop in [false, true] {
        assert!(apply(&SYSTEM_GIT, &repo.0, &entries, 0, true, pop)
            .unwrap_err()
            .contains("overwrite"));
        assert_eq!(
            std::fs::read(repo.0.join("new")).unwrap(),
            b"private ignored contents\n"
        );
        assert_eq!(list(&SYSTEM_GIT, &repo.0).unwrap(), entries);
    }
}

#[test]
fn applying_without_index_restoration_keeps_tracked_contents_unstaged() {
    let repo = base();
    repo.write("file", "staged\n");
    repo.git(&["add", "file"]);
    repo.write("file", "unstaged\n");
    save(
        &SYSTEM_GIT,
        &repo.0,
        "Unstaged apply",
        &preview_save(&SYSTEM_GIT, &repo.0, false).unwrap(),
    )
    .unwrap();
    let entries = list(&SYSTEM_GIT, &repo.0).unwrap();
    apply(&SYSTEM_GIT, &repo.0, &entries, 0, false, false).unwrap();
    assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"unstaged\n");
    assert!(repo.git(&["diff", "--cached", "--name-only"]).is_empty());
    assert_eq!(list(&SYSTEM_GIT, &repo.0).unwrap(), entries);
}

#[test]
fn save_rejects_stale_head_and_locked_index_without_losing_files() {
    let repo = base();
    repo.write("file", "keep modified\n");
    let stale = preview_save(&SYSTEM_GIT, &repo.0, false).unwrap();
    repo.git(&["commit", "--allow-empty", "-m", "External HEAD"]);
    assert!(save(&SYSTEM_GIT, &repo.0, "Stale HEAD", &stale).is_err());
    let preview = preview_save(&SYSTEM_GIT, &repo.0, false).unwrap();
    repo.write(".git/index.lock", "busy");
    assert!(save(&SYSTEM_GIT, &repo.0, "Locked index", &preview).is_err());
    assert!(list(&SYSTEM_GIT, &repo.0).unwrap().is_empty());
    assert_eq!(
        std::fs::read(repo.0.join("file")).unwrap(),
        b"keep modified\n"
    );
    assert!(repo.git(&["diff", "--cached", "--name-only"]).is_empty());
}

#[cfg(unix)]
#[test]
fn symbolic_links_are_previewed_without_following_targets_and_restore_as_links() {
    use std::os::unix::fs::symlink;
    let repo = base();
    symlink("missing-target", repo.0.join("link")).unwrap();
    let preview = preview_save(&SYSTEM_GIT, &repo.0, true).unwrap();
    save(&SYSTEM_GIT, &repo.0, "Link", &preview).unwrap();
    let entries = list(&SYSTEM_GIT, &repo.0).unwrap();
    assert!(repo.0.join("link").symlink_metadata().is_err());
    apply(&SYSTEM_GIT, &repo.0, &entries, 0, true, true).unwrap();
    assert_eq!(
        std::fs::read_link(repo.0.join("link")).unwrap(),
        Path::new("missing-target")
    );
    assert!(list(&SYSTEM_GIT, &repo.0).unwrap().is_empty());
}

#[cfg(unix)]
#[test]
fn successful_git_exit_with_incomplete_cleanup_is_reported_as_partial_save() {
    std::thread::spawn(|| {
        use std::os::unix::fs::PermissionsExt;
        let repo = base();
        repo.write("file", "modified\n");
        repo.write("new", "new\n");
        let preview = preview_save(&SYSTEM_GIT, &repo.0, true).unwrap();
        // Git used to exit 0 while leaving untracked files when literal pathspecs
        // made `git clean :/` a no-op. Newer Git fails that clean after the stash
        // entry is stored, so `save` reports a different error. Replay the
        // successful-but-incomplete outcome instead of depending on that version.
        let wrapper = repo.0.join(".git/partial-stash");
        std::fs::write(
            &wrapper,
            "#!/bin/sh\n\
             is_push=0\n\
             seen_stash=0\n\
             for arg in \"$@\"; do\n\
                 if [ \"$seen_stash\" = 1 ] && [ \"$arg\" = push ]; then is_push=1; break; fi\n\
                 if [ \"$arg\" = stash ]; then seen_stash=1; fi\n\
             done\n\
             git \"$@\"\n\
             status=$?\n\
             if [ \"$is_push\" = 1 ] && [ \"$status\" = 0 ]; then printf '%s\\n' new > new; fi\n\
             exit \"$status\"\n",
        )
        .unwrap();
        std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o700)).unwrap();
        let git = &GitContext::new(wrapper.to_string_lossy().into_owned());
        let error = save(git, &repo.0, "Partial cleanup", &preview).unwrap_err();
        assert!(
            error.contains("Stash saved") && error.contains("changes remain"),
            "{error}"
        );
        assert_eq!(list(git, &repo.0).unwrap().len(), 1);
        assert_eq!(std::fs::read(repo.0.join("new")).unwrap(), b"new\n");
        assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"base\n");
    })
    .join()
    .unwrap();
}
