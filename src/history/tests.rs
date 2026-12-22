use super::*;
use crate::test_support::SYSTEM_GIT;
use crate::test_support::{linear_repo, TempRepo};

#[test]
fn file_history_follows_renames_across_pages_and_accepts_untracked_paths() {
    let repo = TempRepo::new();
    let cancel = AtomicBool::new(false);
    repo.write("new name.txt", "first version\n");
    let load = |path| {
        first_with_limits(
            &SYSTEM_GIT,
            &repo.0,
            Scope::File(path),
            1,
            &[],
            1,
            10,
            &cancel,
        )
    };
    assert!(load("new name.txt").unwrap().history.commits.is_empty());

    repo.git(&["add", "--", "new name.txt"]);
    repo.git(&["commit", "-m", "Create file"]);
    let created = repo.git(&["rev-parse", "HEAD"]);
    repo.git(&["mv", "new name.txt", "renamed.txt"]);
    repo.git(&["commit", "-m", "Rename file"]);
    let renamed = repo.git(&["rev-parse", "HEAD"]);
    repo.write("untracked.txt", "untracked\n");
    assert!(load("untracked.txt").unwrap().history.commits.is_empty());

    let first = load("renamed.txt").unwrap();
    assert_eq!(first.history.commits[0].hash, renamed.trim());
    assert!(first.cursor.has_more());
    let last = more(
        &SYSTEM_GIT,
        &repo.0,
        &first.cursor,
        first.history.commits,
        &cancel,
    )
    .unwrap();
    assert!(!last.cursor.has_more());
    assert_eq!(last.history.commits.len(), 2);
    assert_eq!(last.history.commits[1].hash, created.trim());
}

#[test]
fn first_page_avoids_redundant_repository_snapshot_reads() {
    let repo = linear_repo(3);
    let commands = crate::test_support::GitCommandCount::new(&repo.0);
    let page = first(&repo.0, false, 10);
    assert_eq!(page.history.commits.len(), 2);
    // One initial basis, the ID walk and page, and one final consistency check.
    assert!(commands.get() <= 10, "{} Git commands", commands.get());
}

fn first(root: &Path, all: bool, limit: usize) -> Page {
    first_with_limits(
        &SYSTEM_GIT,
        root,
        Scope::Branches {
            all,
            recyclable: false,
        },
        2,
        &[],
        2,
        limit,
        &AtomicBool::new(false),
    )
    .unwrap()
}

#[test]
fn tag_history_pages_keep_the_target_and_reject_a_moved_tag() {
    let repo = linear_repo(6);
    let oldest = repo.git(&["rev-parse", "HEAD~5"]);
    repo.git(&["tag", "old", oldest.trim()]);
    let cancel = AtomicBool::new(false);
    let tag = "refs/tags/old";
    let limited =
        first_with_limits(&SYSTEM_GIT, &repo.0, Scope::Tag(tag), 2, &[], 2, 3, &cancel).unwrap();
    assert!(limited.cursor.at_limit());
    assert_eq!(limited.history.commits.last().unwrap().hash, oldest.trim());

    repo.git(&["tag", "-f", "old", "HEAD"]);
    let page = first_with_limits(
        &SYSTEM_GIT,
        &repo.0,
        Scope::Tag(tag),
        2,
        &[],
        2,
        10,
        &cancel,
    )
    .unwrap();
    assert!(page.cursor.has_more());
    repo.git(&["tag", "unrelated-metadata", "HEAD~"]);
    assert!(more(
        &SYSTEM_GIT,
        &repo.0,
        &page.cursor,
        page.history.commits.clone(),
        &cancel
    )
    .is_ok());
    repo.git(&["tag", "-f", "old", "HEAD~"]);
    let error = more(
        &SYSTEM_GIT,
        &repo.0,
        &page.cursor,
        page.history.commits,
        &cancel,
    )
    .err()
    .unwrap();
    assert!(error.contains("History changed"));
}

#[test]
fn real_pages_cross_the_old_limit_without_duplicate_commits_or_index_writes() {
    let repo = linear_repo(620);
    let head = repo.git(&["rev-parse", "HEAD"]);
    let index = std::fs::read(repo.0.join(".git/index")).ok();
    let cancel = AtomicBool::new(false);
    let first = reload(&SYSTEM_GIT, &repo.0, false, PAGE_SIZE, &[], &cancel).unwrap();
    assert_eq!(first.history.commits.len(), PAGE_SIZE);
    assert!(first.cursor.has_more());
    let prefix = first
        .history
        .commits
        .iter()
        .map(|commit| (commit.hash.clone(), commit.lane))
        .collect::<Vec<_>>();
    assert!(more(
        &SYSTEM_GIT,
        &repo.0,
        &first.cursor,
        first.history.commits.clone(),
        &AtomicBool::new(true)
    )
    .is_err());
    let complete = more(
        &SYSTEM_GIT,
        &repo.0,
        &first.cursor,
        first.history.commits,
        &cancel,
    )
    .unwrap();
    assert_eq!(complete.history.commits.len(), 620);
    assert!(!complete.cursor.has_more());
    assert!(!complete.history.truncated);
    assert_eq!(
        complete
            .history
            .commits
            .iter()
            .take(PAGE_SIZE)
            .map(|commit| (commit.hash.clone(), commit.lane))
            .collect::<Vec<_>>(),
        prefix
    );
    let expected = repo.git(&["rev-list", "--topo-order", "HEAD"]);
    assert_eq!(
        complete
            .history
            .commits
            .iter()
            .map(|commit| commit.hash.as_str())
            .collect::<Vec<_>>(),
        expected.lines().collect::<Vec<_>>()
    );
    assert!(complete
        .history
        .edges
        .iter()
        .any(|edge| edge.child == PAGE_SIZE - 1 && edge.parent == PAGE_SIZE));
    assert_eq!(std::fs::read(repo.0.join(".git/index")).ok(), index);
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), head);
    assert_eq!(
        std::fs::read(repo.0.join("untracked")).unwrap(),
        b"keep local bytes\n"
    );
}

#[test]
fn changed_head_requires_reload_and_reload_keeps_requested_old_commit() {
    let repo = linear_repo(6);
    let page = first(&repo.0, false, HISTORY_LIMIT);
    let selected = page.history.commits[1].hash.clone();
    repo.git(&["commit", "--allow-empty", "-m", "New HEAD"]);
    assert!(more(
        &SYSTEM_GIT,
        &repo.0,
        &page.cursor,
        page.history.commits.clone(),
        &AtomicBool::new(false)
    )
    .err()
    .unwrap()
    .contains("History changed"));
    let refreshed = first_with_limits(
        &SYSTEM_GIT,
        &repo.0,
        Scope::Branches {
            all: false,
            recyclable: false,
        },
        2,
        std::slice::from_ref(&selected),
        2,
        HISTORY_LIMIT,
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(refreshed.history.commits.len(), 3);
    assert_eq!(refreshed.history.commits[2].hash, selected);
    assert_eq!(page.cursor.loaded(), 2);
}

#[test]
fn all_refs_changes_and_shallow_boundaries_cannot_mix_history_pages() {
    let repo = linear_repo(6);
    let all = first(&repo.0, true, HISTORY_LIMIT);
    let current = first(&repo.0, false, HISTORY_LIMIT);
    repo.git(&["tag", "new-ref"]);
    assert!(more(
        &SYSTEM_GIT,
        &repo.0,
        &all.cursor,
        all.history.commits,
        &AtomicBool::new(false)
    )
    .is_err());
    assert!(more(
        &SYSTEM_GIT,
        &repo.0,
        &current.cursor,
        current.history.commits.clone(),
        &AtomicBool::new(false)
    )
    .is_ok());
    let cutoff = repo.git(&["rev-parse", "HEAD~2"]);
    std::fs::write(repo.0.join(".git/shallow"), &cutoff).unwrap();
    assert!(more(
        &SYSTEM_GIT,
        &repo.0,
        &current.cursor,
        current.history.commits,
        &AtomicBool::new(false)
    )
    .is_err());
    let shallow = first(&repo.0, false, HISTORY_LIMIT);
    let complete = more(
        &SYSTEM_GIT,
        &repo.0,
        &shallow.cursor,
        shallow.history.commits,
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(complete.history.commits.len(), 3);
    assert!(complete.history.commits[2].parents.is_empty());
}

#[test]
fn snapshot_limits_empty_repositories_and_mismatched_prefixes_are_explicit() {
    let empty = TempRepo::new();
    assert!(!reload(
        &SYSTEM_GIT,
        &empty.0,
        true,
        PAGE_SIZE,
        &[],
        &AtomicBool::new(false)
    )
    .unwrap()
    .cursor
    .has_more());
    let repo = linear_repo(6);
    let capped = first(&repo.0, false, 3);
    assert!(more(
        &SYSTEM_GIT,
        &repo.0,
        &capped.cursor,
        Vec::new(),
        &AtomicBool::new(false)
    )
    .is_err());
    let last = more(
        &SYSTEM_GIT,
        &repo.0,
        &capped.cursor,
        capped.history.commits,
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(last.history.commits.len(), 3);
    assert!(last.cursor.at_limit() && last.history.truncated);
    assert!(!last.cursor.has_more());
    assert!(more(
        &SYSTEM_GIT,
        &repo.0,
        &last.cursor,
        last.history.commits,
        &AtomicBool::new(false)
    )
    .is_err());
    assert!(first_with_limits(
        &SYSTEM_GIT,
        &repo.0,
        Scope::Branches {
            all: false,
            recyclable: false,
        },
        1,
        &[],
        0,
        HISTORY_LIMIT,
        &AtomicBool::new(false)
    )
    .is_err());
}

#[test]
fn paged_merge_graph_preserves_lanes_and_links_parents_across_batches() {
    let repo = TempRepo::new();
    repo.git(&["commit", "--allow-empty", "-m", "Root"]);
    repo.git(&["switch", "-c", "topic"]);
    repo.git(&["commit", "--allow-empty", "-m", "Topic"]);
    repo.git(&["switch", "main"]);
    repo.git(&["commit", "--allow-empty", "-m", "Main"]);
    repo.git(&["merge", "--no-ff", "topic", "-m", "Merge"]);
    let mut page = first(&repo.0, false, HISTORY_LIMIT);
    let lanes = page
        .history
        .commits
        .iter()
        .map(|commit| (commit.hash.clone(), commit.lane))
        .collect::<Vec<_>>();
    while page.cursor.has_more() {
        page = more(
            &SYSTEM_GIT,
            &repo.0,
            &page.cursor,
            page.history.commits,
            &AtomicBool::new(false),
        )
        .unwrap();
    }
    assert_eq!(
        page.history
            .commits
            .iter()
            .take(2)
            .map(|commit| (commit.hash.clone(), commit.lane))
            .collect::<Vec<_>>(),
        lanes
    );
    assert_eq!(
        page.history
            .edges
            .iter()
            .filter(|edge| edge.child == 0)
            .count(),
        2
    );
    for edge in &page.history.edges {
        assert!(edge.child < edge.parent);
        assert!(page.history.commits[edge.child]
            .parents
            .contains(&page.history.commits[edge.parent].hash));
    }
}

#[test]
fn oversized_later_page_fails_without_changing_the_previous_page_or_cursor() {
    let repo = TempRepo::new();
    let tree =
        git::text(git::run_with_input(&SYSTEM_GIT, &repo.0, &["mktree"], Some(b"")).unwrap())
            .unwrap();
    let huge = "Huge message ".repeat(200_000);
    let root = git::text(
        git::run_with_input(
            &SYSTEM_GIT,
            &repo.0,
            &["commit-tree", tree.trim()],
            Some(huge.as_bytes()),
        )
        .unwrap(),
    )
    .unwrap();
    let mut parent = root.trim().to_owned();
    for message in ["Second", "Third"] {
        parent = git::text(
            git::run_with_input(
                &SYSTEM_GIT,
                &repo.0,
                &["commit-tree", tree.trim(), "-p", &parent],
                Some(message.as_bytes()),
            )
            .unwrap(),
        )
        .unwrap()
        .trim()
        .to_owned();
    }
    repo.git(&["update-ref", "refs/heads/main", &parent]);
    let page = first(&repo.0, false, HISTORY_LIMIT);
    let hashes = page
        .history
        .commits
        .iter()
        .map(|commit| commit.hash.clone())
        .collect::<Vec<_>>();
    let error = more(
        &SYSTEM_GIT,
        &repo.0,
        &page.cursor,
        page.history.commits.clone(),
        &AtomicBool::new(false),
    )
    .err()
    .unwrap();
    assert!(error.contains("limit"));
    assert_eq!(page.cursor.loaded(), 2);
    assert_eq!(
        page.history
            .commits
            .iter()
            .map(|commit| commit.hash.clone())
            .collect::<Vec<_>>(),
        hashes
    );
}

#[cfg(unix)]
#[test]
fn head_change_during_message_read_is_detected_before_the_page_is_published() {
    std::thread::spawn(|| {
        use std::os::unix::fs::PermissionsExt;
        let repo = linear_repo(6);
        let tree = repo.git(&["rev-parse", "HEAD^{tree}"]);
        let next = git::text(git::run_with_input(&SYSTEM_GIT, &repo.0, &["commit-tree", tree.trim(), "-p", "HEAD"], Some(b"New head")).unwrap()).unwrap();
        let wrapper = repo.0.join(".git/changing-history-git");
        let script = format!("#!/bin/sh\nchange=0\nfor arg in \"$@\"; do if [ \"$arg\" = log ]; then change=1; fi; done\ngit \"$@\"\nresult=$?\nif [ \"$change\" = 1 ]; then git update-ref HEAD {}; fi\nexit \"$result\"\n", next.trim());
        std::fs::write(&wrapper, script).unwrap(); std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o700)).unwrap();
        let git = &crate::git::GitContext::new(wrapper.to_string_lossy().into_owned());
        let error = first_with_limits(git, &repo.0, Scope::Branches { all: false, recyclable: false }, 2, &[], 2, HISTORY_LIMIT, &AtomicBool::new(false)).err().unwrap();
        assert!(error.contains("History changed"));
    }).join().unwrap();
}

#[test]
fn parses_full_messages_unicode_merge_parents_and_sha256_ids() {
    let hash = "a".repeat(40);
    let parent = "b".repeat(40);
    let other = "c".repeat(40);
    let bytes = format!("{hash}\0{parent} {other}\0Author é\0mail@example.invalid\02026-11-07T12:30:00+07:00\0Subject é\n\nBody\twith separators \u{1e} and \u{1f}\n\0");
    let commits = parse(bytes.as_bytes()).unwrap();
    assert_eq!(commits[0].parents, vec![parent, other]);
    assert_eq!(commits[0].subject(), "Subject é");
    assert!(commits[0].matches("body"));
    assert!(commits[0].matches("author é"));
    assert!(commits[0].matches("mail@"));
    assert!(commits[0].matches("aaaa"));
    let sha256 = format!("{}\0\0Author\0email\0date\0Root\0", "a".repeat(64));
    assert_eq!(parse(sha256.as_bytes()).unwrap()[0].hash.len(), 64);
}

#[test]
fn rejects_truncated_malformed_non_utf8_and_duplicate_records() {
    let record = format!("{}\0\0Author\0email\0date\0Message\0", "a".repeat(40));
    assert!(parse(&record.as_bytes()[..record.len() - 1]).is_err());
    assert!(parse(b"short\0fields\0").is_err());
    assert!(parse(format!("{record}{record}").as_bytes()).is_err());
    assert!(parse(record.replace(&"a".repeat(40), "--help").as_bytes()).is_err());
    let mut invalid = record.into_bytes();
    invalid[42] = 255;
    assert!(parse(&invalid).is_err());
}

#[test]
fn loads_real_scopes_graph_messages_and_first_parent_patches_without_writes() {
    let repo = TempRepo::new();
    assert!(load(&SYSTEM_GIT, &repo.0, false)
        .unwrap()
        .commits
        .is_empty());
    assert!(load(&SYSTEM_GIT, &repo.0, true).unwrap().commits.is_empty());
    repo.write("root", "root\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "Root"]);
    let root = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&["checkout", "-b", "topic"]);
    repo.write("topic", "topic\n");
    repo.git(&["add", "."]);
    repo.git(&[
        "commit",
        "-m",
        "Topic é",
        "-m",
        "Full body\nwith another line",
    ]);
    let topic = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&["checkout", "main"]);
    repo.write("main", "main\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "Main"]);
    assert_eq!(load(&SYSTEM_GIT, &repo.0, false).unwrap().commits.len(), 2);
    let all = load(&SYSTEM_GIT, &repo.0, true).unwrap();
    assert_eq!(all.commits.len(), 3);
    assert!(all.commits.iter().any(|c| c.message.contains("Full body")));
    repo.git(&["merge", "--no-ff", "topic", "-m", "Merge topic"]);
    repo.write("root", "unsaved worktree change\n");
    let index = std::fs::read(repo.0.join(".git/index")).unwrap();
    let history = load(&SYSTEM_GIT, &repo.0, false).unwrap();
    assert_eq!(history.commits.len(), 4);
    let merge = &history.commits[0];
    assert_eq!(merge.parents.len(), 2);
    assert_eq!(
        history.edges.iter().filter(|edge| edge.child == 0).count(),
        2
    );
    assert!(history.max_lane >= 1);
    for edge in &history.edges {
        assert!(edge.child < edge.parent);
        assert!(history.commits[edge.child]
            .parents
            .contains(&history.commits[edge.parent].hash));
    }
    let patch = patch(
        &SYSTEM_GIT,
        &repo.0,
        &merge.hash,
        merge.parents.first().map(String::as_str),
    )
    .unwrap();
    assert!(patch.contains("+topic"));
    assert!(!patch.contains("+main"));
    assert!(super::patch(&SYSTEM_GIT, &repo.0, &root, None)
        .unwrap()
        .contains("+root"));
    assert_eq!(std::fs::read(repo.0.join(".git/index")).unwrap(), index);
    assert_eq!(
        std::fs::read_to_string(repo.0.join("root")).unwrap(),
        "unsaved worktree change\n"
    );
    let limited = load_limited(&SYSTEM_GIT, &repo.0, false, 2).unwrap();
    assert!(limited.truncated);
    assert_eq!(limited.commits.len(), 2);
    assert!(limited.edges.iter().all(|e| e.parent < 2));
    repo.git(&["checkout", "--detach", &topic]);
    assert_eq!(load(&SYSTEM_GIT, &repo.0, false).unwrap().commits.len(), 2);
    assert_eq!(load(&SYSTEM_GIT, &repo.0, true).unwrap().commits.len(), 4);
}

#[test]
fn handles_empty_patch_unborn_head_with_other_refs_and_invalid_objects() {
    let repo = TempRepo::new();
    repo.git(&["commit", "--allow-empty", "-m", "Empty"]);
    let history = load(&SYSTEM_GIT, &repo.0, false).unwrap();
    assert!(patch(&SYSTEM_GIT, &repo.0, &history.commits[0].hash, None)
        .unwrap()
        .contains("no text changes"));
    assert!(patch(&SYSTEM_GIT, &repo.0, "--help", None).is_err());
    assert!(patch(&SYSTEM_GIT, &repo.0, &"f".repeat(40), None).is_err());
    repo.git(&["checkout", "--orphan", "new-branch"]);
    assert!(load(&SYSTEM_GIT, &repo.0, false)
        .unwrap()
        .commits
        .is_empty());
    assert_eq!(load(&SYSTEM_GIT, &repo.0, true).unwrap().commits.len(), 1);
}

#[test]
fn commit_file_list_survives_large_patches_and_limits_each_file_independently() {
    let repo = TempRepo::new();
    let medium = format!("{}\n", "x".repeat(160)).repeat(7_000);
    repo.write("medium-a", &medium);
    repo.write("medium-b", &medium);
    repo.write("oversized", &"large\n".repeat(11_000));
    repo.write("small", "small patch\n");
    std::fs::write(repo.0.join("binary"), b"\0binary\xff").unwrap();
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "Large root"]);
    let hash = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    let index = std::fs::read(repo.0.join(".git/index")).unwrap();
    assert!(patch(&SYSTEM_GIT, &repo.0, &hash, None).is_err());
    let list = files(&SYSTEM_GIT, &repo.0, &hash, None).unwrap();
    assert_eq!(list.len(), 5);
    for file in &list {
        let result = file_patch(&SYSTEM_GIT, &repo.0, &hash, None, file);
        if file.path == "oversized" {
            assert!(result.is_err());
        } else {
            let diff = result.unwrap();
            assert!(diff.contains(&file.path));
            if file.path == "small" {
                assert!(diff.contains("+small patch"));
            }
            if file.path == "binary" {
                assert!(diff.contains("Binary files"));
            }
        }
    }
    assert_eq!(files(&SYSTEM_GIT, &repo.0, &hash, None).unwrap(), list);
    assert_eq!(std::fs::read(repo.0.join(".git/index")).unwrap(), index);
    assert_eq!(
        std::fs::read_to_string(repo.0.join("small")).unwrap(),
        "small patch\n"
    );
    assert_eq!(repo.git(&["rev-parse", "HEAD"]).trim(), hash);
}

#[test]
fn commit_files_handle_renames_deletions_literal_paths_and_first_parent_merges() {
    let repo = TempRepo::new();
    repo.write("old name", "rename contents\n");
    repo.write("delete", "deleted contents\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "Root"]);
    let root = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&["mv", "old name", "new name"]);
    repo.git(&["rm", "delete"]);
    repo.write("[literal] ü.txt", "literal patch\n");
    repo.write("l.txt", "unrelated patch\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "Files"]);
    let hash = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    let list = files(&SYSTEM_GIT, &repo.0, &hash, Some(&root)).unwrap();
    let renamed = list.iter().find(|f| f.path == "new name").unwrap();
    assert_eq!(renamed.original_path.as_deref(), Some("old name"));
    assert!(
        file_patch(&SYSTEM_GIT, &repo.0, &hash, Some(&root), renamed)
            .unwrap()
            .contains("rename from old name")
    );
    let deleted = list.iter().find(|f| f.path == "delete").unwrap();
    assert_eq!(deleted.status, "D");
    assert!(
        file_patch(&SYSTEM_GIT, &repo.0, &hash, Some(&root), deleted)
            .unwrap()
            .contains("-deleted contents")
    );
    let literal = list.iter().find(|f| f.path == "[literal] ü.txt").unwrap();
    let diff = file_patch(&SYSTEM_GIT, &repo.0, &hash, Some(&root), literal).unwrap();
    assert!(diff.contains("+literal patch"));
    assert!(!diff.contains("unrelated patch"));
    repo.git(&["checkout", "-b", "topic", &root]);
    repo.write("topic", "topic contents\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "Topic"]);
    repo.git(&["checkout", "main"]);
    repo.git(&["merge", "--no-ff", "topic", "-m", "Merge"]);
    let merge = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    let list = files(&SYSTEM_GIT, &repo.0, &merge, Some(&hash)).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].path, "topic");
    assert!(
        file_patch(&SYSTEM_GIT, &repo.0, &merge, Some(&hash), &list[0])
            .unwrap()
            .contains("+topic contents")
    );
    repo.git(&["commit", "--allow-empty", "-m", "Empty"]);
    let empty = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    assert!(files(&SYSTEM_GIT, &repo.0, &empty, Some(&merge))
        .unwrap()
        .is_empty());
    assert!(files(&SYSTEM_GIT, &repo.0, "--help", None).is_err());
    assert!(files(&SYSTEM_GIT, &repo.0, &"f".repeat(40), None).is_err());
}

#[test]
fn commit_file_parser_rejects_invalid_records_and_bounds_file_counts() {
    for bytes in [
        b"M\0path".as_slice(),
        b"R100\0old\0",
        b"R101\0a\0b\0",
        b"X\0path\0",
        b"A\0\0",
        b"M\0\xff\0",
    ] {
        assert!(parse_files(bytes).is_err(), "{bytes:?}");
    }
    let list = parse_files(b"R100\0old\tname\0new\nname\0T\0link\0").unwrap();
    assert_eq!(list[0].original_path.as_deref(), Some("old\tname"));
    assert_eq!(list[0].path, "new\nname");
    assert_eq!(list[1].status, "T");
    assert!(parse_files(&b"M\0file\0".repeat(5_000)).is_ok());
    assert!(parse_files(&b"M\0file\0".repeat(5_001)).is_err());
}

#[test]
fn journal_walk_adds_upstream_auxiliary_and_rewritten_commits() {
    let repo = linear_repo(3);
    repo.git(&["config", "core.logAllRefUpdates", "true"]);
    repo.git(&["checkout", "-B", "main"]);
    let root = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&["checkout", "-b", "topic"]);
    repo.git(&["commit", "--allow-empty", "-m", "Incoming only"]);
    let incoming = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&["checkout", "main"]);
    repo.git(&["branch", "--set-upstream-to=topic"]);
    let load = |walk: &JournalWalk| {
        reload_walk(
            &SYSTEM_GIT,
            &repo.0,
            walk,
            HISTORY_LIMIT,
            &[],
            &AtomicBool::new(false),
        )
        .unwrap()
    };
    let plain = reload(
        &SYSTEM_GIT,
        &repo.0,
        false,
        HISTORY_LIMIT,
        &[],
        &AtomicBool::new(false),
    )
    .unwrap();
    assert!(plain
        .history
        .commits
        .iter()
        .all(|commit| commit.hash != incoming));
    assert!(plain.cursor.accepts_walk(false, &JournalWalk::default()));
    assert!(!plain.cursor.accepts_walk(true, &JournalWalk::default()));

    let walk = JournalWalk {
        incoming: true,
        common: true,
        ..JournalWalk::default()
    };
    let with_incoming = load(&walk);
    assert!(with_incoming
        .history
        .commits
        .iter()
        .any(|commit| commit.hash == incoming));
    assert!(with_incoming
        .history
        .commits
        .iter()
        .any(|commit| commit.hash == root));
    assert!(with_incoming.cursor.accepts_walk(false, &walk));
    assert!(!with_incoming
        .cursor
        .accepts_walk(false, &JournalWalk::default()));

    let unique = load(&JournalWalk {
        incoming: true,
        common: false,
        ..JournalWalk::default()
    });
    assert_eq!(unique.history.commits.len(), 1);
    assert_eq!(unique.history.commits[0].hash, incoming);

    repo.git(&["branch", "--unset-upstream"]);
    let auxiliary = load(&JournalWalk {
        auxiliary: Some("refs/heads/topic".into()),
        ..JournalWalk::default()
    });
    assert!(auxiliary
        .history
        .commits
        .iter()
        .any(|commit| commit.hash == incoming));
    let ignored = load(&JournalWalk {
        auxiliary: Some("not a ref".into()),
        ..JournalWalk::default()
    });
    assert!(ignored
        .history
        .commits
        .iter()
        .all(|commit| commit.hash != incoming));

    repo.git(&["commit", "--allow-empty", "-m", "Replace me"]);
    let old = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&["commit", "--amend", "--allow-empty", "-m", "Replaced"]);
    let rewritten = load(&JournalWalk {
        rewritten: true,
        ..JournalWalk::default()
    });
    assert!(rewritten
        .history
        .commits
        .iter()
        .any(|commit| commit.hash == old));
    let hidden = load(&JournalWalk::default());
    assert!(hidden
        .history
        .commits
        .iter()
        .all(|commit| commit.hash != old));
}

#[test]
fn classifies_incoming_outgoing_rewritten_recyclable_and_filters_selected_refs() {
    use crate::models::CommitRelation;

    let repo = TempRepo::new();
    let bare = repo.0.parent().unwrap().join(format!(
        "sannygit-bare-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&bare).unwrap();
    git::run(&SYSTEM_GIT, &bare, &["init", "--bare"]).unwrap();
    repo.git(&["commit", "--allow-empty", "-m", "Base"]);
    let base = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&["tag", "v1"]);
    repo.git(&["remote", "add", "origin", bare.to_str().unwrap()]);
    repo.git(&["push", "-u", "origin", "main"]);

    // Incoming commit on origin/main (via a second clone or branch push).
    repo.git(&["checkout", "-b", "remote-tip"]);
    repo.git(&["commit", "--allow-empty", "-m", "Incoming from upstream"]);
    let incoming = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&["push", "origin", "remote-tip:main"]);
    repo.git(&["fetch", "origin"]);

    // Outgoing commit on local main.
    repo.git(&["checkout", "main"]);
    repo.git(&["branch", "-D", "remote-tip"]);
    repo.git(&["commit", "--allow-empty", "-m", "Local outgoing"]);
    let outgoing = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();

    // Recyclable commit: create and reset away.
    repo.git(&["commit", "--allow-empty", "-m", "Dropped recyclable"]);
    let dropped = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&["reset", "--hard", &outgoing]);

    let page = reload_walk(
        &SYSTEM_GIT,
        &repo.0,
        &JournalWalk {
            incoming: true,
            rewritten: false,
            recyclable: true,
            common: true,
            auxiliary: None,
            selected_refs: Vec::new(),
        },
        PAGE_SIZE,
        &[],
        &AtomicBool::new(false),
    )
    .unwrap();

    let relation = |hash: &str| {
        page.history
            .commits
            .iter()
            .find(|c| c.hash == hash)
            .map(|c| c.relation)
    };
    assert_eq!(relation(&outgoing), Some(CommitRelation::Outgoing));
    assert_eq!(relation(&incoming), Some(CommitRelation::Incoming));
    assert_eq!(relation(&dropped), Some(CommitRelation::Recyclable));
    assert_eq!(relation(&base), Some(CommitRelation::Normal));

    // Filter by selected ref (v1 tag only) excludes outgoing and incoming.
    let filtered = reload_walk(
        &SYSTEM_GIT,
        &repo.0,
        &JournalWalk {
            selected_refs: vec!["refs/tags/v1".into()],
            ..JournalWalk::default()
        },
        PAGE_SIZE,
        &[],
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(filtered.history.commits.len(), 1);
    assert_eq!(filtered.history.commits[0].hash, base);

    // Resolve commit works for short hash, tag, and fails for missing rev.
    assert_eq!(
        resolve_commit(&SYSTEM_GIT, &repo.0, &base[..7]).unwrap(),
        base
    );
    assert_eq!(resolve_commit(&SYSTEM_GIT, &repo.0, "v1").unwrap(), base);
    assert!(resolve_commit(&SYSTEM_GIT, &repo.0, "no-such-ref-xyz").is_err());
}
