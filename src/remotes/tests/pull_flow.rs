use super::*;

#[test]
fn pull_fast_forwards_and_refuses_dirty_or_diverged_worktrees() {
    let (_temp, source, other) = fixture();
    commit(&source, "next\n");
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
    fs::write(other.join("file"), "local edits\n").unwrap();
    let dirty = head(&SYSTEM_GIT, &other).unwrap();
    let error = run(
        &SYSTEM_GIT,
        &other,
        Operation::Pull,
        "origin",
        "main",
        Some("main"),
        &AtomicBool::new(false),
    )
    .unwrap_err();
    assert!(
        error.contains("fast-forward") || error.contains("merge"),
        "{error}"
    );
    assert!(!error.contains("move aside"), "{error}");
    assert_eq!(head(&SYSTEM_GIT, &other).unwrap(), dirty);
    assert_eq!(
        fs::read_to_string(other.join("file")).unwrap(),
        "local edits\n"
    );
    fs::write(other.join("file"), "base\n").unwrap();
    run(
        &SYSTEM_GIT,
        &other,
        Operation::Pull,
        "origin",
        "main",
        Some("main"),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(
        head(&SYSTEM_GIT, &other).unwrap(),
        head(&SYSTEM_GIT, &source).unwrap()
    );
    assert_eq!(fs::read_to_string(other.join("file")).unwrap(), "next\n");
    commit(&other, "local commit\n");
    commit(&source, "remote commit\n");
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
    let old = head(&SYSTEM_GIT, &other).unwrap();
    run(
        &SYSTEM_GIT,
        &other,
        Operation::Pull,
        "origin",
        "main",
        Some("main"),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(head(&SYSTEM_GIT, &other).unwrap(), old);
    assert!(other.join(".git/MERGE_HEAD").is_file());
    let merged = fs::read_to_string(other.join("file")).unwrap();
    assert!(merged.contains("<<<<<<<"), "{merged}");
    assert!(merged.contains("local commit"), "{merged}");
    assert!(merged.contains("remote commit"), "{merged}");
}
#[test]
fn pull_fast_forward_keeps_unrelated_local_changes() {
    let (_temp, source, other) = fixture();
    fs::write(source.join("stable.txt"), "stable\n").unwrap();
    command(&source, &["add", "stable.txt"]);
    command(&source, &["commit", "-m", "stable"]);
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
    run(
        &SYSTEM_GIT,
        &other,
        Operation::Pull,
        "origin",
        "main",
        Some("main"),
        &AtomicBool::new(false),
    )
    .unwrap();
    commit(&source, "next\n");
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
    fs::write(other.join("stable.txt"), "local stable\n").unwrap();
    fs::write(other.join("extra.txt"), "staged extra\n").unwrap();
    command(&other, &["add", "extra.txt"]);
    fs::write(other.join("scratch.txt"), "untracked\n").unwrap();
    run(
        &SYSTEM_GIT,
        &other,
        Operation::Pull,
        "origin",
        "main",
        Some("main"),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(
        head(&SYSTEM_GIT, &other).unwrap(),
        head(&SYSTEM_GIT, &source).unwrap()
    );
    assert_eq!(fs::read_to_string(other.join("file")).unwrap(), "next\n");
    assert_eq!(
        fs::read_to_string(other.join("stable.txt")).unwrap(),
        "local stable\n"
    );
    assert_eq!(
        fs::read_to_string(other.join("extra.txt")).unwrap(),
        "staged extra\n"
    );
    assert_eq!(
        fs::read_to_string(other.join("scratch.txt")).unwrap(),
        "untracked\n"
    );
    let status = String::from_utf8(command(&other, &["status", "--porcelain"])).unwrap();
    assert!(status.contains(" M stable.txt"), "{status}");
    assert!(status.contains("A  extra.txt"), "{status}");
    assert!(status.contains("?? scratch.txt"), "{status}");
}
#[test]
fn pull_replaces_untracked_files_the_incoming_commit_adds() {
    let (_temp, source, other) = fixture();
    fs::create_dir(source.join("nested")).unwrap();
    fs::write(source.join("nested").join("incoming file.txt"), "theirs\n").unwrap();
    command(&source, &["add", "nested/incoming file.txt"]);
    command(&source, &["commit", "-m", "add incoming"]);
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
    fs::create_dir(other.join("nested")).unwrap();
    fs::write(other.join("nested").join("incoming file.txt"), "mine\n").unwrap();
    fs::write(other.join("file"), "local edits\n").unwrap();
    fs::write(other.join("scratch.txt"), "untracked\n").unwrap();
    run(
        &SYSTEM_GIT,
        &other,
        Operation::Pull,
        "origin",
        "main",
        Some("main"),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(
        head(&SYSTEM_GIT, &other).unwrap(),
        head(&SYSTEM_GIT, &source).unwrap()
    );
    assert_eq!(
        fs::read_to_string(other.join("nested").join("incoming file.txt")).unwrap(),
        "theirs\n"
    );
    assert_eq!(
        fs::read_to_string(other.join("file")).unwrap(),
        "local edits\n"
    );
    assert_eq!(
        fs::read_to_string(other.join("scratch.txt")).unwrap(),
        "untracked\n"
    );
    let tracked = String::from_utf8(command(
        &other,
        &["ls-files", "--", "nested/incoming file.txt"],
    ))
    .unwrap();
    assert!(tracked.contains("nested/incoming file.txt"), "{tracked}");
    let status = String::from_utf8(command(&other, &["status", "--porcelain"])).unwrap();
    assert!(!status.contains("incoming"), "{status}");
    assert!(status.contains(" M file"), "{status}");
    assert!(status.contains("?? scratch.txt"), "{status}");
    assert!(!other.join(".git").join("sannygit-pull-aside").exists());
}
#[test]
fn pull_restores_untracked_files_when_tracked_edits_block_merge() {
    let (_temp, source, other) = fixture();
    fs::write(source.join("incoming.txt"), "theirs\n").unwrap();
    fs::write(source.join("file"), "next\n").unwrap();
    command(&source, &["add", "incoming.txt", "file"]);
    command(&source, &["commit", "-m", "add incoming"]);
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
    let before = head(&SYSTEM_GIT, &other).unwrap();
    fs::write(other.join("incoming.txt"), "mine\n").unwrap();
    fs::write(other.join("file"), "local edits\n").unwrap();
    let error = run(
        &SYSTEM_GIT,
        &other,
        Operation::Pull,
        "origin",
        "main",
        Some("main"),
        &AtomicBool::new(false),
    )
    .unwrap_err();
    assert!(
        error.contains("merge") || error.contains("overwritten"),
        "{error}"
    );
    assert_eq!(head(&SYSTEM_GIT, &other).unwrap(), before);
    assert!(!other.join(".git").join("MERGE_HEAD").exists());
    assert_eq!(
        fs::read_to_string(other.join("incoming.txt")).unwrap(),
        "mine\n"
    );
    assert_eq!(
        fs::read_to_string(other.join("file")).unwrap(),
        "local edits\n"
    );
    assert!(!other.join(".git").join("sannygit-pull-aside").exists());
}
#[test]
fn pull_rebase_still_requires_a_clean_worktree() {
    let (_temp, source, other) = fixture();
    commit(&source, "remote commit\n");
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
    fs::write(other.join("notes.txt"), "local\n").unwrap();
    let before = head(&SYSTEM_GIT, &other).unwrap();
    let error = run_with_options(
        &SYSTEM_GIT,
        &other,
        Operation::Pull,
        "origin",
        "main",
        &AtomicBool::new(false),
        RunOptions {
            expected_branch: Some("main"),
            pull_strategy: Some(PullStrategy::Rebase),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(error.contains("move aside"), "{error}");
    assert_eq!(head(&SYSTEM_GIT, &other).unwrap(), before);
    assert_eq!(
        fs::read_to_string(other.join("notes.txt")).unwrap(),
        "local\n"
    );
}
#[test]
fn pull_merges_diverged_branches_and_keeps_unrelated_local_changes() {
    let (_temp, source, other) = fixture();
    fs::write(other.join("local.txt"), "local\n").unwrap();
    command(&other, &["add", "local.txt"]);
    command(&other, &["commit", "-m", "local only"]);
    let local = head(&SYSTEM_GIT, &other).unwrap();
    fs::write(other.join("local.txt"), "local dirty\n").unwrap();
    fs::write(other.join("scratch.txt"), "untracked\n").unwrap();
    commit(&source, "remote commit\n");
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
    let remote = head(&SYSTEM_GIT, &source).unwrap();
    command(&other, &["config", "merge.ff", "only"]);
    run(
        &SYSTEM_GIT,
        &other,
        Operation::Pull,
        "origin",
        "main",
        Some("main"),
        &AtomicBool::new(false),
    )
    .unwrap();
    let head = head(&SYSTEM_GIT, &other).unwrap();
    assert_ne!(head, local);
    assert_ne!(head, remote);
    let parents = String::from_utf8(command(
        &other,
        &["rev-list", "--parents", "-n", "1", "HEAD"],
    ))
    .unwrap();
    assert!(parents.contains(local.trim()), "{parents}");
    assert!(parents.contains(remote.trim()), "{parents}");
    let subject = String::from_utf8(command(&other, &["log", "-1", "--format=%s"])).unwrap();
    assert!(
        subject.contains("Merge remote-tracking branch 'origin/main'"),
        "{subject}"
    );
    assert_eq!(
        fs::read_to_string(other.join("file")).unwrap(),
        "remote commit\n"
    );
    assert_eq!(
        fs::read_to_string(other.join("local.txt")).unwrap(),
        "local dirty\n"
    );
    assert_eq!(
        fs::read_to_string(other.join("scratch.txt")).unwrap(),
        "untracked\n"
    );
    assert!(!other.join(".git/MERGE_HEAD").exists());
}
#[test]
fn pull_rebase_replays_local_commits_when_branches_diverged() {
    let (_temp, source, other) = fixture();
    fs::write(other.join("local.txt"), "local\n").unwrap();
    command(&other, &["add", "local.txt"]);
    command(&other, &["commit", "-m", "local only"]);
    commit(&source, "remote commit\n");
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
    let remote = head(&SYSTEM_GIT, &source).unwrap();
    run_with_options(
        &SYSTEM_GIT,
        &other,
        Operation::Pull,
        "origin",
        "main",
        &AtomicBool::new(false),
        RunOptions {
            expected_branch: Some("main"),
            pull_strategy: Some(PullStrategy::Rebase),
            ..Default::default()
        },
    )
    .unwrap();
    assert_ne!(head(&SYSTEM_GIT, &other).unwrap(), remote);
    assert!(git::is_ancestor(
        &SYSTEM_GIT,
        &other,
        &remote,
        &head(&SYSTEM_GIT, &other).unwrap()
    )
    .unwrap());
    assert_eq!(
        fs::read_to_string(other.join("file")).unwrap(),
        "remote commit\n"
    );
    assert_eq!(
        fs::read_to_string(other.join("local.txt")).unwrap(),
        "local\n"
    );
}
#[test]
fn pull_overwrites_ignored_files_and_refuses_in_progress_operations() {
    let (_temp, source, other) = fixture();
    let original = head(&SYSTEM_GIT, &other).unwrap();
    fs::write(other.join(".git/MERGE_HEAD"), format!("{original}\n")).unwrap();
    assert!(run(
        &SYSTEM_GIT,
        &other,
        Operation::Pull,
        "origin",
        "main",
        Some("main"),
        &AtomicBool::new(false)
    )
    .unwrap_err()
    .contains("in-progress"));
    fs::remove_file(other.join(".git/MERGE_HEAD")).unwrap();

    // Locally ignored files (both via `.gitignore` and `.git/info/exclude`), such
    // as a generated `Cargo.lock` before it is tracked upstream, are replaced by
    // incoming tracked files during pull while unrelated ignored files stay intact.
    fs::write(source.join(".gitignore"), "Cargo.lock\nkeep.log\n").unwrap();
    command(&source, &["add", ".gitignore"]);
    command(&source, &["commit", "-m", "ignore lockfile"]);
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
    run(
        &SYSTEM_GIT,
        &other,
        Operation::Pull,
        "origin",
        "main",
        Some("main"),
        &AtomicBool::new(false),
    )
    .unwrap();

    fs::write(other.join("Cargo.lock"), "local generated lock\n").unwrap();
    fs::write(other.join("keep.log"), "keep ignored log\n").unwrap();
    fs::write(other.join(".git/info/exclude"), "excluded.txt\n").unwrap();
    fs::write(other.join("excluded.txt"), "local excluded\n").unwrap();

    fs::write(source.join(".gitignore"), "keep.log\n").unwrap();
    fs::write(source.join("Cargo.lock"), "upstream lock\n").unwrap();
    fs::write(source.join("excluded.txt"), "upstream excluded\n").unwrap();
    command(
        &source,
        &["add", ".gitignore", "Cargo.lock", "excluded.txt"],
    );
    command(&source, &["commit", "-m", "track Cargo.lock and excluded"]);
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

    run(
        &SYSTEM_GIT,
        &other,
        Operation::Pull,
        "origin",
        "main",
        Some("main"),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(
        head(&SYSTEM_GIT, &other).unwrap(),
        head(&SYSTEM_GIT, &source).unwrap()
    );
    assert_eq!(
        fs::read_to_string(other.join("Cargo.lock")).unwrap(),
        "upstream lock\n"
    );
    assert_eq!(
        fs::read_to_string(other.join("excluded.txt")).unwrap(),
        "upstream excluded\n"
    );
    assert_eq!(
        fs::read_to_string(other.join("keep.log")).unwrap(),
        "keep ignored log\n"
    );
}
#[test]
fn pull_tag_option_updates_only_when_requested_and_fetch_only_preserves_work() {
    let (_temp, source, other) = fixture();
    let old = head(&SYSTEM_GIT, &other).unwrap();
    command(&other, &["tag", "release"]);
    commit(&source, "next\n");
    command(&source, &["tag", "release"]);
    command(&source, &["tag", "new-tag"]);
    command(
        &source,
        &[
            "push",
            "origin",
            "main",
            "refs/tags/release",
            "refs/tags/new-tag",
        ],
    );
    run_with_options(
        &SYSTEM_GIT,
        &other,
        Operation::Pull,
        "origin",
        "main",
        &AtomicBool::new(false),
        RunOptions {
            expected_branch: Some("main"),
            update_tags: Some(false),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        command(&other, &["rev-parse", "release"]),
        format!("{old}\n").as_bytes()
    );
    assert!(git::run(
        &SYSTEM_GIT,
        &other,
        &["rev-parse", "--verify", "refs/tags/new-tag"]
    )
    .is_err());
    let before = head(&SYSTEM_GIT, &other).unwrap();
    fs::write(other.join("file"), "keep local edits\n").unwrap();
    commit(&source, "later\n");
    command(&source, &["push", "origin", "main"]);
    run_with_options(
        &SYSTEM_GIT,
        &other,
        Operation::Fetch,
        "origin",
        "",
        &AtomicBool::new(false),
        RunOptions {
            update_tags: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(head(&SYSTEM_GIT, &other).unwrap(), before);
    assert_eq!(
        fs::read_to_string(other.join("file")).unwrap(),
        "keep local edits\n"
    );
    assert_eq!(
        command(&other, &["rev-parse", "release"]),
        format!("{before}\n").as_bytes()
    );
    assert_eq!(
        command(&other, &["rev-parse", "new-tag"]),
        format!("{before}\n").as_bytes()
    );
}

#[test]
fn pull_updates_all_remote_tracking_branches_and_prunes_when_configured() {
    let (_temp, source, other) = fixture();
    // Create a branch that sorts before `main` so we also verify FETCH_HEAD
    // still resolves `main` rather than the alphabetically earliest branch.
    command(&source, &["checkout", "-b", "alpha/feature"]);
    commit(&source, "alpha 1\n");
    command(&source, &["push", "origin", "alpha/feature"]);
    command(&source, &["checkout", "-b", "obsolete"]);
    commit(&source, "obsolete\n");
    command(&source, &["push", "origin", "obsolete"]);
    command(&other, &["fetch", "origin"]);
    assert!(git::run(
        &SYSTEM_GIT,
        &other,
        &["rev-parse", "--verify", "refs/remotes/origin/obsolete"]
    )
    .is_ok());

    // Advance `alpha/feature`, add a brand new branch, delete `obsolete`, and advance `main`.
    command(&source, &["checkout", "alpha/feature"]);
    commit(&source, "alpha 2\n");
    command(&source, &["push", "origin", "alpha/feature"]);
    let alpha_tip = head(&SYSTEM_GIT, &source).unwrap();

    command(&source, &["checkout", "-b", "topic/new"]);
    commit(&source, "topic\n");
    command(&source, &["push", "origin", "topic/new"]);
    let topic_tip = head(&SYSTEM_GIT, &source).unwrap();

    command(&source, &["push", "origin", ":obsolete"]);
    command(&source, &["checkout", "main"]);
    commit(&source, "main 2\n");
    command(&source, &["push", "origin", "main"]);
    let main_tip = head(&SYSTEM_GIT, &source).unwrap();

    // Default behavior (with `fetch.prune` unset) prunes obsolete remote-tracking branches.
    run(
        &SYSTEM_GIT,
        &other,
        Operation::Pull,
        "origin",
        "main",
        Some("main"),
        &AtomicBool::new(false),
    )
    .unwrap();

    assert_eq!(head(&SYSTEM_GIT, &other).unwrap(), main_tip);
    assert_eq!(
        git::text(command(&other, &["rev-parse", "refs/remotes/origin/main"]))
            .unwrap()
            .trim(),
        main_tip
    );
    assert_eq!(
        git::text(command(
            &other,
            &["rev-parse", "refs/remotes/origin/alpha/feature"]
        ))
        .unwrap()
        .trim(),
        alpha_tip
    );
    assert_eq!(
        git::text(command(
            &other,
            &["rev-parse", "refs/remotes/origin/topic/new"]
        ))
        .unwrap()
        .trim(),
        topic_tip
    );
    assert!(git::run(
        &SYSTEM_GIT,
        &other,
        &["rev-parse", "--verify", "refs/remotes/origin/obsolete"]
    )
    .is_err());

    // Explicit `fetch.prune = false` keeps deleted remote-tracking branches.
    command(&source, &["push", "origin", ":topic/new"]);
    command(&other, &["config", "fetch.prune", "false"]);
    run(
        &SYSTEM_GIT,
        &other,
        Operation::Pull,
        "origin",
        "main",
        Some("main"),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert!(git::run(
        &SYSTEM_GIT,
        &other,
        &["rev-parse", "--verify", "refs/remotes/origin/topic/new"]
    )
    .is_ok());
}

#[test]
fn pull_prunes_deleted_tags_only_when_prune_tags_is_enabled() {
    let (_temp, source, other) = fixture();
    command(&source, &["tag", "removed-tag"]);
    command(&source, &["tag", "kept-tag"]);
    command(
        &source,
        &[
            "push",
            "origin",
            "refs/tags/removed-tag",
            "refs/tags/kept-tag",
        ],
    );
    command(&other, &["fetch", "origin", "--tags"]);
    command(&other, &["tag", "local-only"]);
    // Delete `removed-tag` on the remote and add `added-tag`.
    command(&source, &["push", "origin", ":refs/tags/removed-tag"]);
    command(&source, &["tag", "added-tag"]);
    command(&source, &["push", "origin", "refs/tags/added-tag"]);

    // Even with `fetch.prune = true` and `fetch.pruneTags = true`, `prune_tags: false`
    // must keep local tags intact.
    command(&other, &["config", "fetch.prune", "true"]);
    command(&other, &["config", "fetch.pruneTags", "true"]);
    run_with_options(
        &SYSTEM_GIT,
        &other,
        Operation::Pull,
        "origin",
        "main",
        &AtomicBool::new(false),
        RunOptions {
            expected_branch: Some("main"),
            update_tags: Some(true),
            prune_tags: false,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(git::run(
        &SYSTEM_GIT,
        &other,
        &["rev-parse", "--verify", "refs/tags/added-tag"]
    )
    .is_ok());
    assert!(git::run(
        &SYSTEM_GIT,
        &other,
        &["rev-parse", "--verify", "refs/tags/removed-tag"]
    )
    .is_ok());
    assert!(git::run(
        &SYSTEM_GIT,
        &other,
        &["rev-parse", "--verify", "refs/tags/local-only"]
    )
    .is_ok());

    // Even with `fetch.prune = false`, `prune_tags: true` removes tags missing on the remote.
    command(&other, &["config", "fetch.prune", "false"]);
    run_with_options(
        &SYSTEM_GIT,
        &other,
        Operation::Pull,
        "origin",
        "main",
        &AtomicBool::new(false),
        RunOptions {
            expected_branch: Some("main"),
            update_tags: Some(true),
            prune_tags: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(git::run(
        &SYSTEM_GIT,
        &other,
        &["rev-parse", "--verify", "refs/tags/kept-tag"]
    )
    .is_ok());
    assert!(git::run(
        &SYSTEM_GIT,
        &other,
        &["rev-parse", "--verify", "refs/tags/added-tag"]
    )
    .is_ok());
    assert!(git::run(
        &SYSTEM_GIT,
        &other,
        &["rev-parse", "--verify", "refs/tags/removed-tag"]
    )
    .is_err());
    assert!(git::run(
        &SYSTEM_GIT,
        &other,
        &["rev-parse", "--verify", "refs/tags/local-only"]
    )
    .is_err());
}
