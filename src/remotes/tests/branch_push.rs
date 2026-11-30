use super::*;

#[test]
fn push_rejects_non_fast_forward_and_stale_or_invalid_selections() {
    let (temp, source, other) = fixture();
    commit(&other, "remote advance\n");
    run(
        &SYSTEM_GIT,
        &other,
        Operation::Push,
        "origin",
        "main",
        Some("main"),
        &AtomicBool::new(false),
    )
    .unwrap();
    commit(&source, "local advance\n");
    let before = command(&temp.0.join("remote.git"), &["rev-parse", "main"]);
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
    assert_eq!(
        command(&temp.0.join("remote.git"), &["rev-parse", "main"]),
        before
    );
    for (remote, target, branch) in [
        ("--all", "main", Some("main")),
        ("origin", ":main", Some("main")),
        ("origin", "main", Some("other")),
    ] {
        assert!(run(
            &SYSTEM_GIT,
            &source,
            Operation::Push,
            remote,
            target,
            branch,
            &AtomicBool::new(false)
        )
        .is_err());
    }
    command(&source, &["switch", "--detach"]);
    assert!(run(
        &SYSTEM_GIT,
        &source,
        Operation::Push,
        "origin",
        "main",
        None,
        &AtomicBool::new(false)
    )
    .is_err());
}
#[test]
fn remote_labels_mask_credentials() {
    let repo = TempRepo::new();
    repo.git(&[
        "remote",
        "add",
        "origin",
        "https://private-user:private-password@example.test/repo?private-query#private-fragment",
    ]);
    let state = load(&SYSTEM_GIT, &repo.0).unwrap();
    let label = &state.remote_urls["origin"];
    for secret in [
        "private-user",
        "private-password",
        "private-query",
        "private-fragment",
    ] {
        assert!(!label.contains(secret));
    }
}
#[test]
fn remote_branch_push_and_delete_touch_only_the_reviewed_refs() {
    let repo = TempRepo::new();
    repo.git(&["commit", "--allow-empty", "-m", "base"]);
    let oid = repo.git(&["rev-parse", "HEAD"]);
    let origin = repo.0.join("origin.git");
    let backup = repo.0.join("backup.git");
    for (name, remote) in [("origin", &origin), ("backup", &backup)] {
        repo.git(&["init", "--bare", remote.to_str().unwrap()]);
        repo.git(&["remote", "add", name, remote.to_str().unwrap()]);
        repo.git(&["push", name, "HEAD:refs/heads/keep"]);
    }
    let branch = "refs/heads/team/topic";
    let tracking = "refs/remotes/origin/team/topic";
    repo.git(&["push", "origin", &format!("HEAD:{branch}")]);
    repo.git(&["tag", "keep-local"]);
    repo.git(&["commit", "--allow-empty", "-m", "new local head"]);

    let cancel = AtomicBool::new(false);
    let preview = preview_branch(&SYSTEM_GIT, &repo.0, tracking).unwrap();
    push_branch(&SYSTEM_GIT, &repo.0, &preview, None, None, &cancel).unwrap();
    push_branch(
        &SYSTEM_GIT,
        &repo.0,
        &preview,
        Some("refs/heads/review/topic"),
        None,
        &cancel,
    )
    .unwrap();
    assert!(push_branch(
        &SYSTEM_GIT,
        &repo.0,
        &preview,
        Some("bad:ref"),
        None,
        &cancel
    )
    .is_err());
    let custom = "refs/heads/review/topic";
    let read_ref = |root: &Path, name| {
        git::run(&SYSTEM_GIT, root, &["rev-parse", "--verify", name]).and_then(git::text)
    };
    assert_eq!(read_ref(&origin, custom).unwrap(), oid);
    assert!(read_ref(&backup, branch).is_err());
    assert_eq!(read_ref(&backup, "refs/heads/keep").unwrap(), oid);
    assert!(read_ref(&backup, "refs/tags/keep-local").is_err());

    delete_branch(&SYSTEM_GIT, &repo.0, &preview, false, &cancel).unwrap();
    assert!(read_ref(&repo.0, tracking).is_err());
    assert_eq!(read_ref(&origin, branch).unwrap(), oid);

    repo.git(&["fetch", "origin"]);
    repo.git(&["push", "origin", &format!("HEAD:{branch}")]);
    repo.git(&["update-ref", tracking, oid.trim()]);
    let stale = preview_branch(&SYSTEM_GIT, &repo.0, tracking).unwrap();
    assert!(delete_branch(&SYSTEM_GIT, &repo.0, &stale, true, &cancel).is_err());
    assert_eq!(read_ref(&repo.0, tracking).unwrap(), oid);
    assert_eq!(
        read_ref(&origin, branch).unwrap(),
        repo.git(&["rev-parse", "HEAD"])
    );

    repo.git(&["fetch", "origin"]);
    let fresh = preview_branch(&SYSTEM_GIT, &repo.0, tracking).unwrap();
    delete_branch(&SYSTEM_GIT, &repo.0, &fresh, true, &cancel).unwrap();
    assert!(read_ref(&repo.0, tracking).is_err());
    assert!(read_ref(&origin, branch).is_err());
    assert_eq!(read_ref(&origin, "refs/heads/keep").unwrap(), oid);
    assert_eq!(read_ref(&origin, custom).unwrap(), oid);
    assert!(read_ref(&backup, branch).is_err());
}
#[test]
fn delete_remote_branch_with_file_url() {
    let repo = TempRepo::new();
    repo.git(&["commit", "--allow-empty", "-m", "base"]);
    let origin = repo.0.join("origin.git");
    repo.git(&["init", "--bare", origin.to_str().unwrap()]);
    let url = reqwest::Url::from_file_path(&origin).unwrap().to_string();
    repo.git(&["remote", "add", "origin", &url]);
    repo.git(&["push", "origin", "HEAD:refs/heads/topic"]);
    let preview = preview_branch(&SYSTEM_GIT, &repo.0, "refs/remotes/origin/topic").unwrap();
    delete_branch(
        &SYSTEM_GIT,
        &repo.0,
        &preview,
        true,
        &AtomicBool::new(false),
    )
    .unwrap();
    assert!(git::run(
        &SYSTEM_GIT,
        &repo.0,
        &["rev-parse", "--verify", "refs/remotes/origin/topic"]
    )
    .is_err());
    assert!(git::run(
        &SYSTEM_GIT,
        &origin,
        &["rev-parse", "--verify", "refs/heads/topic"]
    )
    .is_err());
}
#[test]
fn local_branch_push_and_tracking_target_the_selected_branch() {
    let repo = TempRepo::new();
    repo.git(&["commit", "--allow-empty", "-m", "base"]);
    repo.git(&["branch", "topic"]);
    let topic = repo.git(&["rev-parse", "topic"]);
    repo.git(&["commit", "--allow-empty", "-m", "current only"]);
    let origin = repo.0.join("origin.git");
    repo.git(&["init", "--bare", origin.to_str().unwrap()]);
    repo.git(&["remote", "add", "origin", origin.to_str().unwrap()]);
    repo.git(&["push", "origin", "topic:refs/heads/upstream-topic"]);

    let selected = "refs/heads/topic";
    let prepared = preview_branch(&SYSTEM_GIT, &repo.0, selected).unwrap();
    update_branch_tracking(
        &SYSTEM_GIT,
        &repo.0,
        &prepared,
        Some("refs/remotes/origin/upstream-topic"),
    )
    .unwrap();
    let tracked = preview_branch(&SYSTEM_GIT, &repo.0, selected).unwrap();
    assert_eq!(tracked.branch, "upstream-topic");
    push_branch_to(
        &SYSTEM_GIT,
        &repo.0,
        &tracked,
        "origin",
        Some("review/topic"),
        None,
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(
        git::text(
            git::run(
                &SYSTEM_GIT,
                &origin,
                &["rev-parse", "refs/heads/review/topic"]
            )
            .unwrap()
        )
        .unwrap(),
        topic
    );
    update_branch_tracking(&SYSTEM_GIT, &repo.0, &tracked, None).unwrap();
    assert_eq!(
        preview_branch(&SYSTEM_GIT, &repo.0, selected)
            .unwrap()
            .upstream,
        None
    );
    assert_eq!(repo.git(&["branch", "--show-current"]).trim(), "main");
}
