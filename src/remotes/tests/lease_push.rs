use super::*;

fn remote_head(remote: &std::path::Path, reference: &str) -> String {
    git::text(git::run(&SYSTEM_GIT, remote, &["rev-parse", reference]).unwrap())
        .unwrap()
        .trim_end_matches(['\r', '\n'])
        .to_owned()
}
#[test]
fn push_up_to_moves_the_tracked_remote_without_rewinding_it() {
    let repo = TempRepo::new();
    let origin = repo.0.join("origin.git");
    repo.git(&[
        "init",
        "--bare",
        "--initial-branch=main",
        origin.to_str().unwrap(),
    ]);
    repo.git(&["remote", "add", "origin", origin.to_str().unwrap()]);
    repo.git(&["commit", "--allow-empty", "-m", "base"]);
    let base = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&["push", "-u", "origin", "main"]);
    repo.git(&["commit", "--allow-empty", "-m", "middle"]);
    let middle = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&["commit", "--allow-empty", "-m", "tip"]);
    let tip = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    let cancel = AtomicBool::new(false);

    let preview = preview_push_up_to(&SYSTEM_GIT, &repo.0, &middle).unwrap();
    assert!(preview.fast_forward && preview.on_branch && !preview.already_pushed);
    assert_eq!(preview.head, tip);
    assert_eq!(preview.remote, "origin");
    assert_eq!(preview.destination, "refs/heads/main");
    push_up_to(&SYSTEM_GIT, &repo.0, &preview, false, &cancel).unwrap();
    assert_eq!(remote_head(&origin, "refs/heads/main"), middle);
    assert_eq!(repo.git(&["rev-parse", "HEAD"]).trim(), tip);

    let tip_preview = preview_push_up_to(&SYSTEM_GIT, &repo.0, &tip.to_ascii_uppercase()).unwrap();
    assert!(tip_preview.fast_forward);
    assert_eq!(tip_preview.commit, tip);
    push_up_to(&SYSTEM_GIT, &repo.0, &tip_preview, false, &cancel).unwrap();
    assert_eq!(remote_head(&origin, "refs/heads/main"), tip);

    let contained = preview_push_up_to(&SYSTEM_GIT, &repo.0, &middle).unwrap();
    assert!(contained.already_pushed && !contained.fast_forward);
    match push_up_to(&SYSTEM_GIT, &repo.0, &contained, false, &cancel) {
        Err(error) => assert!(error.contains("rewriting"), "{error}"),
        Ok(()) => panic!("already pushed commit was sent"),
    }
    assert_eq!(remote_head(&origin, "refs/heads/main"), tip);

    repo.git(&["branch", "side"]);
    repo.git(&["checkout", "side"]);
    repo.git(&["commit", "--allow-empty", "-m", "side"]);
    let side = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&["update-ref", "refs/remotes/origin/main", &side]);
    repo.git(&["checkout", "main"]);
    repo.git(&["commit", "--allow-empty", "-m", "diverged"]);
    let diverged = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    let refused = preview_push_up_to(&SYSTEM_GIT, &repo.0, &diverged).unwrap();
    assert!(refused.on_branch && !refused.fast_forward && !refused.already_pushed);
    let unrelated = preview_push_up_to(&SYSTEM_GIT, &repo.0, &side).unwrap();
    assert!(!unrelated.on_branch && !unrelated.fast_forward);
    match push_up_to(&SYSTEM_GIT, &repo.0, &refused, false, &cancel) {
        Err(error) => assert!(error.contains("rewriting"), "{error}"),
        Ok(()) => panic!("divergent commit was sent"),
    }
    assert_eq!(remote_head(&origin, "refs/heads/main"), tip);

    let stale = preview_push_up_to(&SYSTEM_GIT, &repo.0, &base).unwrap();
    repo.git(&["commit", "--allow-empty", "-m", "after review"]);
    match push_up_to(&SYSTEM_GIT, &repo.0, &stale, false, &cancel) {
        Err(error) => assert!(error.contains("changed"), "{error}"),
        Ok(()) => panic!("stale preview was pushed"),
    }
    assert_eq!(remote_head(&origin, "refs/heads/main"), tip);

    repo.git(&["switch", "--detach", &middle]);
    match preview_push_up_to(&SYSTEM_GIT, &repo.0, &middle) {
        Err(error) => assert!(error.contains("current branch"), "{error}"),
        Ok(_) => panic!("detached HEAD offered a push"),
    }
    repo.git(&["switch", "main"]);
    repo.git(&["branch", "--unset-upstream"]);
    match preview_push_up_to(&SYSTEM_GIT, &repo.0, &tip) {
        Err(error) => assert!(error.contains("track a remote branch"), "{error}"),
        Ok(_) => panic!("branch without upstream offered a push"),
    }
    repo.git(&["branch", "--set-upstream-to=origin/main"]);
    repo.git(&["update-ref", "-d", "refs/remotes/origin/main"]);
    match preview_push_up_to(&SYSTEM_GIT, &repo.0, &tip) {
        Err(error) => assert!(error.contains("not available locally"), "{error}"),
        Ok(_) => panic!("missing remote-tracking ref offered a push"),
    }
    match preview_push_up_to(&SYSTEM_GIT, &repo.0, "not-a-commit") {
        Err(error) => assert!(error.contains("not a commit"), "{error}"),
        Ok(_) => panic!("non-commit text was accepted"),
    }
}
#[test]
fn force_push_with_lease_requires_review_and_guards_against_stale_state() {
    let repo = TempRepo::new();
    let origin = repo.0.join("origin.git");
    repo.git(&[
        "init",
        "--bare",
        "--initial-branch=main",
        origin.to_str().unwrap(),
    ]);
    repo.git(&["remote", "add", "origin", origin.to_str().unwrap()]);
    repo.git(&["commit", "--allow-empty", "-m", "base"]);
    repo.git(&["push", "-u", "origin", "main"]);
    let base = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&["branch", "keep"]);
    repo.git(&["push", "origin", "keep"]);
    repo.git(&["commit", "--allow-empty", "-m", "published"]);
    let published = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&["push", "origin", "main"]);
    repo.git(&["tag", "keep-local"]);

    // Adversarial remote config must not override --no-force or widen push scope.
    repo.git(&["config", "remote.origin.push", "+refs/*:refs/*"]);
    repo.git(&["config", "remote.origin.mirror", "true"]);
    repo.git(&["config", "push.followTags", "true"]);

    repo.git(&["commit", "--amend", "--allow-empty", "-m", "rewritten"]);
    let rewritten = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    let cancel = AtomicBool::new(false);

    // Ordinary push stays --no-force and refuses non-fast-forward.
    assert!(run_with_options(
        &SYSTEM_GIT,
        &repo.0,
        Operation::Push,
        "origin",
        "main",
        &cancel,
        RunOptions {
            expected_branch: Some("main"),
            ..Default::default()
        },
    )
    .is_err());
    assert_eq!(remote_head(&origin, "refs/heads/main"), published);
    assert!(git::run(
        &SYSTEM_GIT,
        &origin,
        &["rev-parse", "--verify", "refs/tags/keep-local"]
    )
    .is_err());

    let state = load(&SYSTEM_GIT, &repo.0).unwrap();
    let lease = state
        .force_push_lease("origin", "main")
        .expect("diverged upstream must offer a force-push lease");
    assert_eq!(lease.expected_remote_oid, published);
    let reviewed = ReviewedForcePush {
        lease: lease.clone(),
        expected_local_oid: rewritten.clone(),
    };

    // Force push is never allowed for Sync or Pull.
    assert!(run_with_options(
        &SYSTEM_GIT,
        &repo.0,
        Operation::Sync,
        "origin",
        "main",
        &cancel,
        RunOptions {
            expected_branch: Some("main"),
            force_push: Some(&reviewed),
            ..Default::default()
        },
    )
    .is_err());
    assert!(run_with_options(
        &SYSTEM_GIT,
        &repo.0,
        Operation::Pull,
        "origin",
        "main",
        &cancel,
        RunOptions {
            expected_branch: Some("main"),
            force_push: Some(&reviewed),
            ..Default::default()
        },
    )
    .is_err());

    // Mirror remotes are rejected even with a reviewed force-push lease.
    assert!(run_with_options(
        &SYSTEM_GIT,
        &repo.0,
        Operation::Push,
        "origin",
        "main",
        &cancel,
        RunOptions {
            expected_branch: Some("main"),
            force_push: Some(&reviewed),
            ..Default::default()
        },
    )
    .is_err());
    assert_eq!(remote_head(&origin, "refs/heads/main"), published);
    repo.git(&["config", "--unset", "remote.origin.mirror"]);

    // If the remote moved on the server after review, --force-with-lease rejects without overwriting.
    let other_commit = repo.git(&[
        "commit-tree",
        &format!("{published}^{{tree}}"),
        "-p",
        &published,
        "-m",
        "server",
    ]);
    let other_commit = other_commit.trim().to_owned();
    repo.git(&[
        "push",
        "origin",
        &format!("{other_commit}:refs/heads/other-tmp"),
    ]);
    git::run(
        &SYSTEM_GIT,
        &origin,
        &["update-ref", "refs/heads/main", &other_commit],
    )
    .unwrap();
    assert!(run_with_options(
        &SYSTEM_GIT,
        &repo.0,
        Operation::Push,
        "origin",
        "main",
        &cancel,
        RunOptions {
            expected_branch: Some("main"),
            force_push: Some(&reviewed),
            ..Default::default()
        },
    )
    .is_err());
    assert_eq!(remote_head(&origin, "refs/heads/main"), other_commit);

    // Restore server ref to reviewed OID, then move local HEAD so reviewed local OID is stale.
    git::run(
        &SYSTEM_GIT,
        &origin,
        &["update-ref", "refs/heads/main", &published],
    )
    .unwrap();
    git::run(
        &SYSTEM_GIT,
        &origin,
        &["update-ref", "-d", "refs/heads/other-tmp"],
    )
    .unwrap();
    repo.git(&["commit", "--allow-empty", "-m", "after review"]);
    let moved_local = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    let stale_err = run_with_options(
        &SYSTEM_GIT,
        &repo.0,
        Operation::Push,
        "origin",
        "main",
        &cancel,
        RunOptions {
            expected_branch: Some("main"),
            force_push: Some(&reviewed),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(stale_err.contains("changed"), "{stale_err}");
    assert_eq!(remote_head(&origin, "refs/heads/main"), published);

    // Fresh review succeeds, overwrites only refs/heads/main, and leaves other refs/tags untouched.
    let fresh_state = load(&SYSTEM_GIT, &repo.0).unwrap();
    let fresh_reviewed = ReviewedForcePush {
        lease: fresh_state.force_push_lease("origin", "main").unwrap(),
        expected_local_oid: moved_local.clone(),
    };
    run_with_options(
        &SYSTEM_GIT,
        &repo.0,
        Operation::Push,
        "origin",
        "main",
        &cancel,
        RunOptions {
            expected_branch: Some("main"),
            force_push: Some(&fresh_reviewed),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(remote_head(&origin, "refs/heads/main"), moved_local);
    assert_eq!(
        repo.git(&["rev-parse", "refs/remotes/origin/main"]).trim(),
        moved_local
    );
    assert_eq!(remote_head(&origin, "refs/heads/keep"), base);
    assert!(git::run(
        &SYSTEM_GIT,
        &origin,
        &["rev-parse", "--verify", "refs/tags/keep-local"]
    )
    .is_err());
    assert!(load(&SYSTEM_GIT, &repo.0)
        .unwrap()
        .force_push_lease("origin", "main")
        .is_none());
}
#[test]
fn branch_push_with_lease_updates_remote_and_rejects_stale_remote() {
    let repo = TempRepo::new();
    let origin = repo.0.join("origin.git");
    repo.git(&[
        "init",
        "--bare",
        "--initial-branch=main",
        origin.to_str().unwrap(),
    ]);
    repo.git(&["remote", "add", "origin", origin.to_str().unwrap()]);
    repo.git(&["commit", "--allow-empty", "-m", "base"]);
    repo.git(&["push", "-u", "origin", "main"]);
    repo.git(&["checkout", "-b", "topic"]);
    repo.git(&["commit", "--allow-empty", "-m", "topic v1"]);
    let topic_v1 = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&["push", "-u", "origin", "topic"]);
    repo.git(&["commit", "--amend", "--allow-empty", "-m", "topic v2"]);
    let topic_v2 = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&["checkout", "main"]);
    let cancel = AtomicBool::new(false);

    let preview = preview_branch(&SYSTEM_GIT, &repo.0, "refs/heads/topic").unwrap();
    let lease = preview
        .force_push_lease("origin", None)
        .expect("diverged topic branch must expose a force-push lease");
    assert_eq!(lease.expected_remote_oid, topic_v1);

    // Ordinary push without lease fails.
    assert!(push_branch_to(
        &SYSTEM_GIT,
        &repo.0,
        &preview,
        "origin",
        None,
        None,
        &cancel
    )
    .is_err());
    assert_eq!(remote_head(&origin, "refs/heads/topic"), topic_v1);

    // Server moved since review -> lease rejects without overwriting.
    let main_oid = repo.git(&["rev-parse", "main"]).trim().to_owned();
    git::run(
        &SYSTEM_GIT,
        &origin,
        &["update-ref", "refs/heads/topic", &main_oid],
    )
    .unwrap();
    assert!(push_branch_to(
        &SYSTEM_GIT,
        &repo.0,
        &preview,
        "origin",
        None,
        Some(&lease),
        &cancel,
    )
    .is_err());
    assert_eq!(remote_head(&origin, "refs/heads/topic"), main_oid);

    // Restore server ref to reviewed OID -> force push succeeds and updates tracking ref.
    git::run(
        &SYSTEM_GIT,
        &origin,
        &["update-ref", "refs/heads/topic", &topic_v1],
    )
    .unwrap();
    push_branch_to(
        &SYSTEM_GIT,
        &repo.0,
        &preview,
        "origin",
        None,
        Some(&lease),
        &cancel,
    )
    .unwrap();
    assert_eq!(remote_head(&origin, "refs/heads/topic"), topic_v2);
    assert_eq!(
        repo.git(&["rev-parse", "refs/remotes/origin/topic"]).trim(),
        topic_v2
    );
    assert_eq!(repo.git(&["branch", "--show-current"]).trim(), "main");
}
#[test]
fn push_up_to_with_lease_allows_reviewed_rewrite_and_rejects_stale_remote() {
    let repo = TempRepo::new();
    let origin = repo.0.join("origin.git");
    repo.git(&[
        "init",
        "--bare",
        "--initial-branch=main",
        origin.to_str().unwrap(),
    ]);
    repo.git(&["remote", "add", "origin", origin.to_str().unwrap()]);
    repo.git(&["commit", "--allow-empty", "-m", "base"]);
    let base = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&["commit", "--allow-empty", "-m", "published"]);
    let published = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&["push", "-u", "origin", "main"]);
    let cancel = AtomicBool::new(false);

    // Same commit as upstream cannot be force pushed.
    let same = preview_push_up_to(&SYSTEM_GIT, &repo.0, &published).unwrap();
    assert!(!same.can_force_push());
    assert!(push_up_to(&SYSTEM_GIT, &repo.0, &same, true, &cancel).is_err());

    // Rewinding to an earlier commit on the branch requires force_with_lease = true.
    let rewind = preview_push_up_to(&SYSTEM_GIT, &repo.0, &base).unwrap();
    assert!(rewind.can_force_push());
    assert!(push_up_to(&SYSTEM_GIT, &repo.0, &rewind, false, &cancel).is_err());
    push_up_to(&SYSTEM_GIT, &repo.0, &rewind, true, &cancel).unwrap();
    assert_eq!(remote_head(&origin, "refs/heads/main"), base);
    assert_eq!(
        repo.git(&["rev-parse", "refs/remotes/origin/main"]).trim(),
        base
    );

    // Diverged commit: push published again, then amend locally.
    repo.git(&["push", "origin", "main"]);
    repo.git(&["commit", "--amend", "--allow-empty", "-m", "rewritten"]);
    let rewritten = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    let diverged = preview_push_up_to(&SYSTEM_GIT, &repo.0, &rewritten).unwrap();
    assert!(diverged.can_force_push());
    assert_eq!(diverged.upstream_oid, published);

    // If server changed to base since review, --force-with-lease rejects without overwriting.
    git::run(
        &SYSTEM_GIT,
        &origin,
        &["update-ref", "refs/heads/main", &base],
    )
    .unwrap();
    assert!(push_up_to(&SYSTEM_GIT, &repo.0, &diverged, true, &cancel).is_err());
    assert_eq!(remote_head(&origin, "refs/heads/main"), base);

    // With server at reviewed OID, force push succeeds and updates tracking ref.
    git::run(
        &SYSTEM_GIT,
        &origin,
        &["update-ref", "refs/heads/main", &published],
    )
    .unwrap();
    push_up_to(&SYSTEM_GIT, &repo.0, &diverged, true, &cancel).unwrap();
    assert_eq!(remote_head(&origin, "refs/heads/main"), rewritten);
    assert_eq!(
        repo.git(&["rev-parse", "refs/remotes/origin/main"]).trim(),
        rewritten
    );

    // Off-branch commit is rejected even with force_with_lease = true.
    repo.git(&["branch", "side", &base]);
    repo.git(&["checkout", "side"]);
    repo.git(&["commit", "--allow-empty", "-m", "side"]);
    let side = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
    repo.git(&["checkout", "main"]);
    let off_branch = preview_push_up_to(&SYSTEM_GIT, &repo.0, &side).unwrap();
    assert!(!off_branch.can_force_push());
    assert!(push_up_to(&SYSTEM_GIT, &repo.0, &off_branch, true, &cancel).is_err());
}
