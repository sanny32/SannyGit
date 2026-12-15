use super::*;

#[test]
fn creates_branches_with_and_without_switching_and_handles_detached_head() {
    let repo = committed_repo();
    let head = repo.git(&["rev-parse", "HEAD"]);
    create(&SYSTEM_GIT, &repo.0, "feature/новая", false, None).unwrap();
    assert_eq!(git::load(&SYSTEM_GIT, &repo.0).unwrap().branch, "main");
    assert_eq!(repo.git(&["rev-parse", "feature/новая"]), head);
    create(&SYSTEM_GIT, &repo.0, "another", true, None).unwrap();
    repo.git(&["tag", "main"]);
    assert_eq!(git::load(&SYSTEM_GIT, &repo.0).unwrap().branch, "another");
    switch(&SYSTEM_GIT, &repo.0, "refs/heads/main").unwrap();
    assert_eq!(git::load(&SYSTEM_GIT, &repo.0).unwrap().branch, "main");
    assert!(switch(&SYSTEM_GIT, &repo.0, "refs/heads/main").is_err());
    repo.git(&["checkout", "--detach"]);
    assert!(load(&SYSTEM_GIT, &repo.0)
        .unwrap()
        .refs
        .iter()
        .all(|r| !r.current));
    create(&SYSTEM_GIT, &repo.0, "from-detached", true, None).unwrap();
    assert_eq!(
        git::load(&SYSTEM_GIT, &repo.0).unwrap().branch,
        "from-detached"
    );
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), head);
}
#[test]
fn carries_staged_unstaged_and_untracked_changes_across_branch_switches() {
    let repo = committed_repo();
    create(&SYSTEM_GIT, &repo.0, "other", true, None).unwrap();
    repo.write("target-only", "from other\n");
    repo.git(&["add", "target-only"]);
    repo.git(&["commit", "-m", "Add target file"]);
    switch(&SYSTEM_GIT, &repo.0, "refs/heads/main").unwrap();

    repo.write("file", "staged\n");
    repo.git(&["add", "file"]);
    repo.write("file", "unstaged\n");
    repo.write("untracked", "keep\n");
    let status = repo.git(&["status", "--porcelain"]);
    let staged = repo.git(&["show", ":file"]);

    switch(&SYSTEM_GIT, &repo.0, "refs/heads/other").unwrap();
    assert_eq!(git::load(&SYSTEM_GIT, &repo.0).unwrap().branch, "other");
    assert_eq!(
        std::fs::read_to_string(repo.0.join("target-only")).unwrap(),
        "from other\n"
    );
    create(&SYSTEM_GIT, &repo.0, "new", true, None).unwrap();
    assert_eq!(git::load(&SYSTEM_GIT, &repo.0).unwrap().branch, "new");
    assert_eq!(repo.git(&["status", "--porcelain"]), status);
    assert_eq!(repo.git(&["show", ":file"]), staged);
    for (path, contents) in [("file", "unstaged\n"), ("untracked", "keep\n")] {
        assert_eq!(
            std::fs::read_to_string(repo.0.join(path)).unwrap(),
            contents
        );
    }
}
#[test]
fn refuses_switch_that_would_overwrite_untracked_file() {
    let repo = committed_repo();
    create(&SYSTEM_GIT, &repo.0, "other", true, None).unwrap();
    repo.write("collision", "tracked\n");
    repo.git(&["add", "collision"]);
    repo.git(&["commit", "-m", "Track collision"]);
    switch(&SYSTEM_GIT, &repo.0, "refs/heads/main").unwrap();

    repo.write("collision", "untracked\n");
    let error = switch(&SYSTEM_GIT, &repo.0, "refs/heads/other").unwrap_err();
    assert!(
        error.starts_with("Switching branches would overwrite untracked files."),
        "{error}"
    );
    assert_eq!(git::load(&SYSTEM_GIT, &repo.0).unwrap().branch, "main");
    assert_eq!(
        std::fs::read_to_string(repo.0.join("collision")).unwrap(),
        "untracked\n"
    );
}
#[test]
fn never_overwrites_ignored_files_when_switching() {
    let repo = committed_repo();
    repo.write(".gitignore", "ignored.data\n");
    repo.git(&["add", ".gitignore"]);
    repo.git(&["commit", "-m", "ignore"]);
    create(&SYSTEM_GIT, &repo.0, "target", true, None).unwrap();
    repo.write("ignored.data", "tracked target\n");
    repo.git(&["add", "-f", "ignored.data"]);
    repo.git(&["commit", "-m", "target file"]);
    switch(&SYSTEM_GIT, &repo.0, "refs/heads/main").unwrap();
    repo.write("ignored.data", "private local contents\n");
    assert!(git::load(&SYSTEM_GIT, &repo.0).unwrap().changes.is_empty());
    assert!(switch(&SYSTEM_GIT, &repo.0, "refs/heads/target").is_err());
    assert_eq!(
        std::fs::read_to_string(repo.0.join("ignored.data")).unwrap(),
        "private local contents\n"
    );
    assert_eq!(git::load(&SYSTEM_GIT, &repo.0).unwrap().branch, "main");
}
#[test]
fn refuses_branch_in_another_worktree_and_missing_local_targets() {
    let repo = committed_repo();
    create(&SYSTEM_GIT, &repo.0, "occupied", false, None).unwrap();
    repo.git(&[
        "worktree",
        "add",
        repo.0.join("linked").to_str().unwrap(),
        "occupied",
    ]);
    repo.write(".git/info/exclude", "linked/\n");
    assert!(git::load(&SYSTEM_GIT, &repo.0).unwrap().changes.is_empty());
    assert!(switch(&SYSTEM_GIT, &repo.0, "refs/heads/occupied").is_err());
    repo.git(&["tag", "main"]);
    repo.git(&["update-ref", "refs/remotes/origin/remote-only", "HEAD"]);
    assert!(switch(&SYSTEM_GIT, &repo.0, "refs/heads/remote-only").is_err());
    assert_eq!(git::load(&SYSTEM_GIT, &repo.0).unwrap().branch, "main");
}
#[test]
fn switches_tags_and_remote_refs_to_detached_commits_without_creating_branches() {
    let repo = committed_repo();
    let original = git::run(&SYSTEM_GIT, &repo.0, &["rev-parse", "HEAD"]).unwrap();
    repo.git(&["tag", "lightweight"]);
    repo.git(&["tag", "-a", "release", "-m", "Release"]);
    repo.git(&["update-ref", "refs/remotes/origin/remote-only", "HEAD"]);
    repo.write("file", "next\n");
    repo.git(&["commit", "-am", "next"]);
    for target in [
        "refs/tags/lightweight",
        "refs/tags/release",
        "refs/remotes/origin/remote-only",
    ] {
        switch(&SYSTEM_GIT, &repo.0, target).unwrap();
        assert_eq!(
            git::run(&SYSTEM_GIT, &repo.0, &["rev-parse", "HEAD"]).unwrap(),
            original
        );
        assert!(git::run(&SYSTEM_GIT, &repo.0, &["symbolic-ref", "-q", "HEAD"]).is_err());
        assert_eq!(
            std::fs::read_to_string(repo.0.join("file")).unwrap(),
            "base\n"
        );
        switch(&SYSTEM_GIT, &repo.0, "refs/heads/main").unwrap();
    }
    assert_eq!(
        load(&SYSTEM_GIT, &repo.0)
            .unwrap()
            .refs
            .iter()
            .filter(|r| r.kind == RefKind::Local)
            .count(),
        1
    );
    repo.write("file", "staged edits\n");
    repo.git(&["add", "file"]);
    repo.write("file", "local edits\n");
    assert!(switch(&SYSTEM_GIT, &repo.0, "refs/tags/release").is_err());
    assert_eq!(
        std::fs::read_to_string(repo.0.join("file")).unwrap(),
        "local edits\n"
    );
    assert_eq!(repo.git(&["show", ":file"]), "staged edits\n");
    assert_eq!(git::load(&SYSTEM_GIT, &repo.0).unwrap().branch, "main");
}
#[test]
fn remote_checkout_creates_tracking_branch_at_remote_commit_and_preserves_existing() {
    let repo = committed_repo();
    repo.git(&[
        "config",
        "remote.origin.url",
        "https://example.invalid/repo",
    ]);
    repo.git(&[
        "config",
        "remote.origin.fetch",
        "+refs/heads/*:refs/remotes/origin/*",
    ]);
    repo.git(&["update-ref", "refs/remotes/origin/topic", "HEAD"]);
    let remote = "refs/remotes/origin/topic";
    let original = git::run(&SYSTEM_GIT, &repo.0, &["rev-parse", "HEAD"]).unwrap();
    repo.write("file", "next\n");
    repo.git(&["commit", "-am", "next"]);
    checkout_remote(
        &SYSTEM_GIT,
        &repo.0,
        remote,
        &RemoteChoice::Create("topic".into()),
    )
    .unwrap();
    assert_eq!(
        git::run(&SYSTEM_GIT, &repo.0, &["rev-parse", "HEAD"]).unwrap(),
        original
    );
    let refs = load(&SYSTEM_GIT, &repo.0).unwrap().refs;
    let target = refs.iter().find(|r| r.full_name == remote).unwrap();
    let local = local_for_remote(&refs, target).unwrap();
    assert_eq!(local.name, "topic");
    assert_eq!(local.upstream.as_deref(), Some("origin/topic"));
    checkout_remote(
        &SYSTEM_GIT,
        &repo.0,
        remote,
        &RemoteChoice::Local("refs/heads/main".into()),
    )
    .unwrap();
    assert_eq!(git::load(&SYSTEM_GIT, &repo.0).unwrap().branch, "main");
    assert!(checkout_remote(
        &SYSTEM_GIT,
        &repo.0,
        remote,
        &RemoteChoice::Create("main".into())
    )
    .is_err());
    checkout_remote(&SYSTEM_GIT, &repo.0, remote, &RemoteChoice::Detached).unwrap();
    assert!(git::run(&SYSTEM_GIT, &repo.0, &["symbolic-ref", "-q", "HEAD"]).is_err());
    repo.write("file", "local\n");
    checkout_remote(
        &SYSTEM_GIT,
        &repo.0,
        remote,
        &RemoteChoice::Create("safe".into()),
    )
    .unwrap();
    assert_eq!(git::load(&SYSTEM_GIT, &repo.0).unwrap().branch, "safe");
    assert_eq!(
        std::fs::read_to_string(repo.0.join("file")).unwrap(),
        "local\n"
    );
}
#[test]
fn remote_local_matching_avoids_other_remotes_and_ambiguous_tracking() {
    let repo = committed_repo();
    repo.git(&["branch", "topic"]);
    repo.git(&[
        "config",
        "remote.origin.url",
        "https://example.invalid/repo",
    ]);
    repo.git(&[
        "config",
        "remote.origin.fetch",
        "+refs/heads/*:refs/remotes/origin/*",
    ]);
    repo.git(&["update-ref", "refs/remotes/origin/topic", "HEAD"]);
    let mut refs = load(&SYSTEM_GIT, &repo.0).unwrap().refs;
    let remote_index = refs.iter().position(|r| r.kind == RefKind::Remote).unwrap();
    assert_eq!(
        local_for_remote(&refs, &refs[remote_index]).unwrap().name,
        "topic"
    );
    let topic = refs.iter_mut().find(|r| r.name == "topic").unwrap();
    topic.upstream = Some("other/topic".into());
    assert!(local_for_remote(&refs, &refs[remote_index]).is_none());
    for local in refs.iter_mut().filter(|r| r.kind == RefKind::Local) {
        local.upstream = Some("origin/topic".into());
    }
    assert!(local_for_remote(&refs, &refs[remote_index]).is_none());
}
#[test]
fn validates_names_rejects_duplicates_and_handles_unborn_head() {
    let repo = TempRepo::new();
    let snapshot = load(&SYSTEM_GIT, &repo.0).unwrap();
    assert!(!snapshot.has_head);
    assert!(snapshot.refs.is_empty());
    assert!(create(&SYSTEM_GIT, &repo.0, "new", false, None)
        .unwrap_err()
        .contains("first commit"));
    repo.write("file", "fixture\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "fixture"]);
    for name in [
        "",
        "HEAD",
        "-option",
        "refs/heads/nested",
        "@{-1}",
        "a b",
        "a..b",
        ".hidden",
        "a.lock",
        "a\0b",
    ] {
        assert!(
            create(&SYSTEM_GIT, &repo.0, name, false, None).is_err(),
            "accepted {name:?}"
        );
    }
    assert!(create(&SYSTEM_GIT, &repo.0, "main", false, None)
        .unwrap_err()
        .contains("already exists"));
    assert_eq!(load(&SYSTEM_GIT, &repo.0).unwrap().refs.len(), 1);
}
#[test]
fn rejects_malformed_ref_records_and_bounds_ref_count() {
    let record = format!("refs/heads/main\0{}\0\0\0*\0\0\0\0\0\n", "a".repeat(40));
    assert_eq!(parse(record.as_bytes()).unwrap()[0].name, "main");
    assert!(parse(&record.as_bytes()[..record.len() - 1]).is_err());
    assert!(parse(b"short\0\n").is_err());
    assert!(parse(format!("{record}{record}").as_bytes()).is_err());
    assert!(parse(record.replace(&"a".repeat(40), "bad").as_bytes()).is_err());
    let mut bytes = record.into_bytes();
    bytes[12] = 255;
    assert!(parse(&bytes).is_err());
    let many: String = (0..=REF_LIMIT)
        .map(|i| format!("refs/heads/b{i}\0{}\0\0\0 \0\0\0\0\0\n", "a".repeat(40)))
        .collect();
    assert!(parse(many.as_bytes()).is_err_and(|error| error.contains("5,000")));
}
#[test]
fn load_marks_branches_checked_out_in_other_worktrees_and_switch_rejects_them() {
    let repo = committed_repo();
    repo.git(&["branch", "idle"]);
    let linked = repo.0.join("linked-topic");
    crate::repository::add_worktree(
        &SYSTEM_GIT,
        &repo.0,
        &linked,
        "topic",
        true,
        &std::sync::atomic::AtomicBool::new(false),
    )
    .unwrap();

    let main_refs = load(&SYSTEM_GIT, &repo.0).unwrap().refs;
    let main_ref = main_refs
        .iter()
        .find(|entry| entry.full_name == "refs/heads/main")
        .unwrap();
    let topic_ref = main_refs
        .iter()
        .find(|entry| entry.full_name == "refs/heads/topic")
        .unwrap();
    let idle_ref = main_refs
        .iter()
        .find(|entry| entry.full_name == "refs/heads/idle")
        .unwrap();
    assert!(main_ref.current);
    assert!(main_ref.worktree_path.is_none());
    assert!(!topic_ref.current);
    let marked_linked = topic_ref
        .worktree_path
        .as_deref()
        .expect("topic should be marked with its linked worktree path");
    assert_eq!(
        Path::new(marked_linked).canonicalize().unwrap(),
        linked.canonicalize().unwrap()
    );
    assert!(idle_ref.worktree_path.is_none());

    let err = switch(&SYSTEM_GIT, &repo.0, "refs/heads/topic").unwrap_err();
    assert!(err.contains("another worktree"), "unexpected error: {err}");
    assert!(err.contains(marked_linked), "unexpected error: {err}");
    assert_eq!(git::load(&SYSTEM_GIT, &repo.0).unwrap().branch, "main");

    let linked_refs = load(&SYSTEM_GIT, &linked).unwrap().refs;
    let main_from_linked = linked_refs
        .iter()
        .find(|entry| entry.full_name == "refs/heads/main")
        .unwrap();
    let topic_from_linked = linked_refs
        .iter()
        .find(|entry| entry.full_name == "refs/heads/topic")
        .unwrap();
    assert!(topic_from_linked.current);
    assert!(topic_from_linked.worktree_path.is_none());
    let marked_main = main_from_linked
        .worktree_path
        .as_deref()
        .expect("main should be marked when viewed from the linked worktree");
    assert_eq!(
        Path::new(marked_main).canonicalize().unwrap(),
        repo.0.canonicalize().unwrap()
    );
}
