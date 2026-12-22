use super::*;

#[test]
fn explicit_push_and_fetch_preserve_worktree_and_do_not_push_tags_or_other_branches() {
    let (temp, source, other) = fixture();
    let state = load(&SYSTEM_GIT, &other).unwrap();
    assert_eq!(state.branch.as_deref(), Some("main"));
    assert_eq!(state.upstream_remote.as_deref(), Some("origin"));
    assert_eq!(state.upstream_ref.as_deref(), Some("main"));
    command(&source, &["branch", "private"]);
    commit(&source, "next\n");
    command(&source, &["tag", "-a", "v1", "-m", "private tag"]);
    command(&source, &["config", "push.followTags", "true"]);
    command(
        &source,
        &["config", "remote.origin.push", "+refs/heads/*:refs/heads/*"],
    );
    command(&source, &["config", "remote.origin.mirror", "true"]);
    assert!(run(
        &SYSTEM_GIT,
        &source,
        Operation::Push,
        "origin",
        "main",
        Some("main"),
        &AtomicBool::new(false)
    )
    .is_err());
    command(&source, &["config", "--unset", "remote.origin.mirror"]);
    run(
        &SYSTEM_GIT,
        &source,
        Operation::Push,
        "origin",
        "main",
        Some("main"),
        &AtomicBool::new(false),
    )
    .unwrap();
    let remote = temp.0.join("remote.git");
    assert!(command(&remote, &["tag", "--list"]).is_empty());
    assert!(!git::text(command(
        &remote,
        &["for-each-ref", "--format=%(refname)", "refs/heads"]
    ))
    .unwrap()
    .contains("private"));
    let old = head(&SYSTEM_GIT, &other).unwrap();
    fs::write(other.join("untracked"), "keep").unwrap();
    run(
        &SYSTEM_GIT,
        &other,
        Operation::Fetch,
        "origin",
        "",
        None,
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(head(&SYSTEM_GIT, &other).unwrap(), old);
    assert_eq!(fs::read_to_string(other.join("file")).unwrap(), "base\n");
    assert_eq!(fs::read_to_string(other.join("untracked")).unwrap(), "keep");
    assert_eq!(
        command(&other, &["rev-parse", "origin/main"]),
        command(&source, &["rev-parse", "HEAD"])
    );
    assert!(run(
        &SYSTEM_GIT,
        &other,
        Operation::Fetch,
        "origin",
        "",
        None,
        &AtomicBool::new(true)
    )
    .is_err());
}
#[test]
fn sync_pushes_then_pulls_only_the_selected_branch_and_is_repeatable() {
    let (temp, source, other) = fixture();
    let cancel = AtomicBool::new(false);
    commit(&source, "remote update\n");
    run(
        &SYSTEM_GIT,
        &source,
        Operation::Push,
        "origin",
        "main",
        Some("main"),
        &cancel,
    )
    .unwrap();
    run(
        &SYSTEM_GIT,
        &other,
        Operation::Sync,
        "origin",
        "main",
        Some("main"),
        &cancel,
    )
    .unwrap();
    assert_eq!(
        head(&SYSTEM_GIT, &other).unwrap(),
        head(&SYSTEM_GIT, &source).unwrap()
    );
    assert_eq!(
        fs::read_to_string(other.join("file")).unwrap(),
        "remote update\n"
    );
    commit(&other, "local update\n");
    command(&other, &["branch", "private"]);
    command(&other, &["tag", "-a", "private-tag", "-m", "private"]);
    command(&other, &["config", "push.followTags", "true"]);
    command(
        &other,
        &["config", "remote.origin.push", "+refs/heads/*:refs/heads/*"],
    );
    for _ in 0..2 {
        run(
            &SYSTEM_GIT,
            &other,
            Operation::Sync,
            "origin",
            "main",
            Some("main"),
            &cancel,
        )
        .unwrap();
        assert_eq!(
            head(&SYSTEM_GIT, &temp.0.join("remote.git")).unwrap(),
            head(&SYSTEM_GIT, &other).unwrap()
        );
    }
    assert_eq!(
        git::text(command(
            &temp.0.join("remote.git"),
            &[
                "for-each-ref",
                "--format=%(refname)",
                "refs/heads",
                "refs/tags"
            ]
        ))
        .unwrap()
        .trim(),
        "refs/heads/main"
    );
}
#[test]
fn sync_refuses_dirty_stale_and_cancelled_operations_and_stops_on_conflicts() {
    let (temp, source, other) = fixture();
    let cancel = AtomicBool::new(false);
    let remote = temp.0.join("remote.git");
    let base = head(&SYSTEM_GIT, &remote).unwrap();
    fs::write(other.join("file"), "keep local edits\n").unwrap();
    assert!(run(
        &SYSTEM_GIT,
        &other,
        Operation::Sync,
        "origin",
        "main",
        Some("main"),
        &cancel
    )
    .is_err());
    assert_eq!(
        fs::read_to_string(other.join("file")).unwrap(),
        "keep local edits\n"
    );
    fs::write(other.join("file"), "base\n").unwrap();
    commit(&other, "local commit\n");
    let local = head(&SYSTEM_GIT, &other).unwrap();
    assert!(run(
        &SYSTEM_GIT,
        &other,
        Operation::Sync,
        "origin",
        "main",
        Some("other"),
        &cancel
    )
    .is_err());
    assert!(run(
        &SYSTEM_GIT,
        &other,
        Operation::Sync,
        "origin",
        "main",
        Some("main"),
        &AtomicBool::new(true)
    )
    .is_err());
    assert_eq!(head(&SYSTEM_GIT, &remote).unwrap(), base);
    commit(&source, "remote commit\n");
    run(
        &SYSTEM_GIT,
        &source,
        Operation::Push,
        "origin",
        "main",
        Some("main"),
        &cancel,
    )
    .unwrap();
    run(
        &SYSTEM_GIT,
        &other,
        Operation::Sync,
        "origin",
        "main",
        Some("main"),
        &cancel,
    )
    .unwrap();
    assert_eq!(
        command(&other, &["rev-parse", "MERGE_HEAD"]),
        command(&source, &["rev-parse", "HEAD"])
    );
    assert!(!command(&other, &["ls-files", "-u"]).is_empty());
    assert_eq!(head(&SYSTEM_GIT, &other).unwrap(), local);
    assert_eq!(
        head(&SYSTEM_GIT, &remote).unwrap(),
        head(&SYSTEM_GIT, &source).unwrap()
    );
}
#[test]
fn sync_merges_diverged_branches_and_pushes_the_result() {
    let (temp, source, other) = fixture();
    let cancel = AtomicBool::new(false);
    fs::write(other.join("local-file"), "local change\n").unwrap();
    command(&other, &["add", "local-file"]);
    command(&other, &["commit", "-m", "Local change"]);
    let local = command(&other, &["rev-parse", "HEAD"]);
    commit(&source, "remote change\n");
    command(&source, &["push", "origin", "main"]);
    let upstream = command(&source, &["rev-parse", "HEAD"]);

    for _ in 0..2 {
        run(
            &SYSTEM_GIT,
            &other,
            Operation::Sync,
            "origin",
            "main",
            Some("main"),
            &cancel,
        )
        .unwrap();
        assert_eq!(command(&other, &["rev-parse", "HEAD^1"]), local);
        assert_eq!(command(&other, &["rev-parse", "HEAD^2"]), upstream);
        assert_eq!(
            command(&other, &["rev-parse", "HEAD"]),
            command(&temp.0.join("remote.git"), &["rev-parse", "HEAD"])
        );
    }
    assert_eq!(
        fs::read_to_string(other.join("file")).unwrap(),
        "remote change\n"
    );
    assert_eq!(
        fs::read_to_string(other.join("local-file")).unwrap(),
        "local change\n"
    );
}

#[test]
fn sync_pushes_before_fetch_and_keeps_published_commits_on_fetch_failure() {
    let (temp, _, other) = fixture();
    commit(&other, "local update\n");
    command(&other, &["config", "remote.origin.uploadpack", "false"]);
    assert!(run(
        &SYSTEM_GIT,
        &other,
        Operation::Sync,
        "origin",
        "main",
        Some("main"),
        &AtomicBool::new(false)
    )
    .is_err());
    assert_eq!(
        head(&SYSTEM_GIT, &temp.0.join("remote.git")).unwrap(),
        head(&SYSTEM_GIT, &other).unwrap()
    );
}
#[cfg(unix)]
#[test]
fn sync_does_not_pull_after_a_hook_rejects_push() {
    use std::os::unix::fs::PermissionsExt;
    let (temp, source, other) = fixture();
    commit(&source, "remote update\n");
    push_tip(
        &SYSTEM_GIT,
        &source,
        "origin",
        "refs/heads/main",
        &head(&SYSTEM_GIT, &source).unwrap(),
        None,
        &AtomicBool::new(false),
    )
    .unwrap();
    let original = head(&SYSTEM_GIT, &other).unwrap();
    let hook = other.join(".git/hooks/pre-push");
    fs::write(&hook, "#!/bin/sh\nexit 1\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(run(
        &SYSTEM_GIT,
        &other,
        Operation::Sync,
        "origin",
        "main",
        Some("main"),
        &AtomicBool::new(false)
    )
    .is_err());
    assert_eq!(head(&SYSTEM_GIT, &other).unwrap(), original);
    assert_eq!(
        head(&SYSTEM_GIT, &temp.0.join("remote.git")).unwrap(),
        head(&SYSTEM_GIT, &source).unwrap()
    );
}
#[test]
fn sync_does_not_hide_rejection_from_a_different_push_endpoint() {
    let (temp, source, other) = fixture();
    let destination = temp.0.join("push.git");
    command(
        &temp.0,
        &[
            "clone",
            "--bare",
            source.to_str().unwrap(),
            destination.to_str().unwrap(),
        ],
    );
    commit(&source, "push endpoint update\n");
    command(
        &source,
        &[
            "push",
            destination.to_str().unwrap(),
            "HEAD:refs/heads/main",
        ],
    );
    command(
        &other,
        &[
            "config",
            "remote.origin.pushurl",
            destination.to_str().unwrap(),
        ],
    );
    let original = head(&SYSTEM_GIT, &other).unwrap();
    let error = run(
        &SYSTEM_GIT,
        &other,
        Operation::Sync,
        "origin",
        "main",
        Some("main"),
        &AtomicBool::new(false),
    )
    .unwrap_err();
    assert!(error.contains("URLs differ"));
    assert_eq!(head(&SYSTEM_GIT, &other).unwrap(), original);
}
#[test]
fn sync_stops_on_transport_failure_before_pulling() {
    let (_temp, source, other) = fixture();
    let cancel = AtomicBool::new(false);
    commit(&source, "remote update\n");
    run(
        &SYSTEM_GIT,
        &source,
        Operation::Push,
        "origin",
        "main",
        Some("main"),
        &cancel,
    )
    .unwrap();
    let original = head(&SYSTEM_GIT, &other).unwrap();
    // A broken push endpoint must stop Sync before fetch or local updates.
    command(
        &other,
        &[
            "config",
            "remote.origin.pushurl",
            other.join("missing.git").to_str().unwrap(),
        ],
    );
    let error = run(
        &SYSTEM_GIT,
        &other,
        Operation::Sync,
        "origin",
        "main",
        Some("main"),
        &cancel,
    )
    .unwrap_err();
    assert!(error.contains("push failed"));
    assert_eq!(head(&SYSTEM_GIT, &other).unwrap(), original);
}

#[test]
fn sync_pull_then_push_fast_forwards_pushes_merges_and_stops_on_conflict() {
    let (temp, source, other) = fixture();
    let cancel = AtomicBool::new(false);
    let remote = temp.0.join("remote.git");
    let pull_then_push = |repo: &Path| {
        run_with_options(
            &SYSTEM_GIT,
            repo,
            Operation::Sync,
            "origin",
            "main",
            &cancel,
            RunOptions {
                expected_branch: Some("main"),
                sync_order: SyncOrder::PullThenPush,
                ..Default::default()
            },
        )
    };

    // 1. Remote is ahead: fast-forwards without needing a push.
    commit(&source, "remote update\n");
    command(&source, &["push", "origin", "main"]);
    pull_then_push(&other).unwrap();
    assert_eq!(
        head(&SYSTEM_GIT, &other).unwrap(),
        head(&SYSTEM_GIT, &source).unwrap()
    );

    // 2. Local is ahead: pulls (already up to date) and pushes local tip.
    commit(&other, "local ahead\n");
    let local_ahead = head(&SYSTEM_GIT, &other).unwrap();
    pull_then_push(&other).unwrap();
    assert_eq!(head(&SYSTEM_GIT, &remote).unwrap(), local_ahead);

    // 3. Already in sync: repeatable no-op.
    pull_then_push(&other).unwrap();
    assert_eq!(head(&SYSTEM_GIT, &other).unwrap(), local_ahead);
    assert_eq!(head(&SYSTEM_GIT, &remote).unwrap(), local_ahead);

    // 4. Diverged (non-conflicting): pulls/merges then pushes the merged commit.
    fs::write(other.join("local-only"), "local\n").unwrap();
    command(&other, &["add", "local-only"]);
    command(&other, &["commit", "-m", "Local only"]);
    let diverged_local = head(&SYSTEM_GIT, &other).unwrap();
    command(&source, &["pull", "--ff-only", "origin", "main"]);
    fs::write(source.join("remote-only"), "remote\n").unwrap();
    command(&source, &["add", "remote-only"]);
    command(&source, &["commit", "-m", "Remote only"]);
    command(&source, &["push", "origin", "main"]);
    pull_then_push(&other).unwrap();
    let merged = head(&SYSTEM_GIT, &other).unwrap();
    assert_eq!(head(&SYSTEM_GIT, &remote).unwrap(), merged);
    assert_eq!(
        git::text(command(&other, &["rev-parse", "HEAD^1"]))
            .unwrap()
            .trim(),
        diverged_local
    );

    // 5. Diverged (conflicting): stops at merge conflict without pushing.
    command(&source, &["pull", "--ff-only", "origin", "main"]);
    commit(&other, "local conflict\n");
    let conflict_local = head(&SYSTEM_GIT, &other).unwrap();
    commit(&source, "remote conflict\n");
    command(&source, &["push", "origin", "main"]);
    let conflict_remote = head(&SYSTEM_GIT, &remote).unwrap();
    pull_then_push(&other).unwrap();
    assert!(!command(&other, &["ls-files", "-u"]).is_empty());
    assert_eq!(head(&SYSTEM_GIT, &other).unwrap(), conflict_local);
    assert_eq!(head(&SYSTEM_GIT, &remote).unwrap(), conflict_remote);
}
