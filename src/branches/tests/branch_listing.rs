use super::*;

#[test]
fn rename_preserves_dirty_files_index_head_and_tracking_configuration() {
    let repo = committed_repo();
    repo.git(&["config", "branch.main.remote", "origin"]);
    repo.git(&["config", "branch.main.merge", "refs/heads/main"]);
    let head = repo.git(&["rev-parse", "HEAD"]);
    repo.write("file", "staged\n");
    repo.git(&["add", "file"]);
    repo.write("file", "unstaged\n");
    repo.write("new", "untracked\n");
    let index = std::fs::read(repo.0.join(".git/index")).unwrap();
    rename(&SYSTEM_GIT, &repo.0, "refs/heads/main", "feature/новая").unwrap();
    assert_eq!(
        git::load(&SYSTEM_GIT, &repo.0).unwrap().branch,
        "feature/новая"
    );
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), head);
    assert_eq!(std::fs::read(repo.0.join(".git/index")).unwrap(), index);
    assert_eq!(
        std::fs::read_to_string(repo.0.join("file")).unwrap(),
        "unstaged\n"
    );
    assert_eq!(
        std::fs::read_to_string(repo.0.join("new")).unwrap(),
        "untracked\n"
    );
    assert_eq!(
        repo.git(&["config", "branch.feature/новая.remote"]).trim(),
        "origin"
    );
    assert_eq!(
        repo.git(&["config", "branch.feature/новая.merge"]).trim(),
        "refs/heads/main"
    );
    assert!(!load(&SYSTEM_GIT, &repo.0)
        .unwrap()
        .refs
        .iter()
        .any(|r| r.full_name == "refs/heads/main"));
    create(&SYSTEM_GIT, &repo.0, "other", false, None).unwrap();
    rename(&SYSTEM_GIT, &repo.0, "refs/heads/other", "renamed-other").unwrap();
    assert_eq!(
        git::load(&SYSTEM_GIT, &repo.0).unwrap().branch,
        "feature/новая"
    );
    assert_eq!(repo.git(&["rev-parse", "renamed-other"]), head);
}
#[test]
fn rename_rejects_invalid_missing_nonlocal_and_existing_targets_without_writes() {
    let repo = committed_repo();
    create(&SYSTEM_GIT, &repo.0, "existing", false, None).unwrap();
    repo.git(&["tag", "release"]);
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    let before = repo.git(&["show-ref"]);
    let index = std::fs::read(repo.0.join(".git/index")).unwrap();
    for name in [
        "",
        "HEAD",
        "-bad",
        "refs/heads/bad",
        "@{-1}",
        "a..b",
        "a.lock",
        "space name",
        "bad\0name",
        "existing",
        "main",
    ] {
        assert!(
            rename(&SYSTEM_GIT, &repo.0, "refs/heads/main", name).is_err(),
            "{name:?}"
        );
    }
    for source in [
        "main",
        "refs/heads/missing",
        "refs/tags/release",
        "refs/remotes/origin/main",
        "--all",
    ] {
        assert!(rename(&SYSTEM_GIT, &repo.0, source, "new-name").is_err());
    }
    assert_eq!(repo.git(&["show-ref"]), before);
    assert_eq!(std::fs::read(repo.0.join(".git/index")).unwrap(), index);
    assert_eq!(git::load(&SYSTEM_GIT, &repo.0).unwrap().branch, "main");
}
#[test]
fn lists_current_local_remote_upstream_and_annotated_tags_without_writes() {
    let repo = committed_repo();
    repo.git(&["branch", "feature/ветка"]);
    repo.git(&[
        "config",
        "--local",
        "remote.origin.url",
        "https://example.invalid/fixture.git",
    ]);
    repo.git(&[
        "config",
        "--local",
        "remote.origin.fetch",
        "+refs/heads/*:refs/remotes/origin/*",
    ]);
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    repo.git(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
    ]);
    repo.git(&["branch", "--set-upstream-to=origin/main", "main"]);
    repo.git(&["tag", "lightweight"]);
    repo.git(&[
        "tag",
        "-a",
        "release",
        "-m",
        "Версия 1.0\ncontinued\n\nDetails",
    ]);
    let index = std::fs::read(repo.0.join(".git/index")).unwrap();
    let snapshot = load(&SYSTEM_GIT, &repo.0).unwrap();
    assert!(snapshot.has_head);
    assert_eq!(snapshot.refs.len(), 5);
    let current = snapshot.refs.iter().find(|r| r.current).unwrap();
    assert_eq!(current.full_name, "refs/heads/main");
    assert_eq!(current.upstream.as_deref(), Some("origin/main"));
    assert_eq!(current.upstream_remote.as_deref(), Some("origin"));
    assert!(!current.upstream_gone);
    assert!(snapshot.refs.iter().any(|r| r.name == "feature/ветка"));
    assert!(snapshot
        .refs
        .iter()
        .any(|r| r.kind == RefKind::Remote && r.name == "origin/main"));
    assert_eq!(
        snapshot
            .refs
            .iter()
            .filter(|r| r.kind == RefKind::Tag)
            .count(),
        2
    );
    assert_eq!(
        snapshot
            .refs
            .iter()
            .find(|r| r.name == "release")
            .unwrap()
            .tag_subject
            .as_deref(),
        Some("Версия 1.0 continued")
    );
    assert!(snapshot
        .refs
        .iter()
        .filter(|r| r.name != "release")
        .all(|r| r.tag_subject.is_none()));
    let tag = snapshot.refs.iter().find(|r| r.name == "release").unwrap();
    assert_eq!(
        read_tag_message(&SYSTEM_GIT, &repo.0, &tag.hash).unwrap(),
        "Версия 1.0\ncontinued\n\nDetails\n"
    );
    let lightweight = snapshot
        .refs
        .iter()
        .find(|r| r.name == "lightweight")
        .unwrap();
    assert!(read_tag_message(&SYSTEM_GIT, &repo.0, &lightweight.hash).is_err());
    assert_eq!(std::fs::read(repo.0.join(".git/index")).unwrap(), index);
    assert!(snapshot
        .refs
        .iter()
        .filter(|reference| reference.kind == RefKind::Tag)
        .all(|reference| reference.created_unix > 0));
}

#[test]
fn tags_follow_creation_time_with_the_later_name_first_when_times_match() {
    let repo = committed_repo();
    git_at(
        &repo,
        "2020-01-02 03:04:05 +0000",
        &["tag", "-a", "z-tag", "-m", "From 2020"],
    );
    repo.git(&["commit", "--allow-empty", "-m", "middle"]);
    git_at(
        &repo,
        "2024-06-01 03:04:05 +0000",
        &["tag", "-a", "a-tag", "-m", "From 2024\n\nDetails"],
    );
    repo.git(&["commit", "--allow-empty", "-m", "tip-commit"]);
    let snapshot = load(&SYSTEM_GIT, &repo.0).unwrap();
    assert_eq!(
        tags_newest_first(&snapshot.refs),
        vec!["a-tag".to_string(), "z-tag".to_string()]
    );
    let newer = snapshot
        .refs
        .iter()
        .find(|reference| reference.name == "a-tag")
        .unwrap();
    let older = snapshot
        .refs
        .iter()
        .find(|reference| reference.name == "z-tag")
        .unwrap();
    assert!(newer.created_unix > older.created_unix);
    let same_time = [
        tag_ref("2026.09.28", 10),
        tag_ref("2026.09.28-1", 10),
        tag_ref("2026.09.29", 11),
    ];
    assert_eq!(
        tags_newest_first(&same_time),
        ["2026.09.29", "2026.09.28-1", "2026.09.28"]
    );
    let source = load_tag_suggestion_source(&SYSTEM_GIT, &repo.0, None).unwrap();
    assert_eq!(source.tags[0].name, "a-tag");
    assert!(source.tags[0].message.contains("From 2024"));
    assert!(source.tags[0].message.contains("Details"));
    assert_eq!(source.since_tag.as_deref(), Some("a-tag"));
    assert!(source
        .commits
        .iter()
        .any(|line| line.ends_with(" tip-commit")));
    assert!(source
        .commits
        .iter()
        .all(|line| !line.contains("middle") && !line.contains("fixture")));
    repo.git(&["tag", "-a", "head-tag", "-m", "Same commit"]);
    let retag = load_tag_suggestion_source(&SYSTEM_GIT, &repo.0, None).unwrap();
    assert_eq!(retag.tags[0].name, "head-tag");
    assert_eq!(retag.since_tag.as_deref(), Some("a-tag"));
    assert!(retag
        .commits
        .iter()
        .any(|line| line.ends_with(" tip-commit")));
}

fn git_at(repo: &TempRepo, date: &str, args: &[&str]) {
    let output = crate::test_support::git_command()
        .current_dir(&repo.0)
        .env("GIT_AUTHOR_DATE", date)
        .env("GIT_COMMITTER_DATE", date)
        .args([
            "-c",
            "user.name=SannyGit Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "tag.gpgSign=false",
            "-c",
            "core.hooksPath=disabled-test-hooks",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn tag_ref(name: &str, created_unix: i64) -> BranchRef {
    BranchRef {
        name: name.into(),
        full_name: format!("refs/tags/{name}"),
        hash: "a".repeat(40),
        tag_subject: None,
        created_unix,
        upstream: None,
        upstream_remote: None,
        upstream_delta: None,
        upstream_gone: false,
        worktree_path: None,
        current: false,
        kind: RefKind::Tag,
    }
}
#[test]
fn marks_only_configured_remote_upstreams_missing_from_loaded_remote_refs() {
    let repo = committed_repo();
    for name in ["kept", "deleted", "local-track"] {
        repo.git(&["branch", name]);
    }
    repo.git(&[
        "config",
        "--local",
        "remote.origin.url",
        "https://example.invalid/fixture.git",
    ]);
    repo.git(&[
        "config",
        "--local",
        "remote.origin.fetch",
        "+refs/heads/*:refs/remotes/origin/*",
    ]);
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    repo.git(&["update-ref", "refs/remotes/origin/kept", "HEAD"]);
    repo.git(&["branch", "--set-upstream-to=origin/main", "main"]);
    repo.git(&["branch", "--set-upstream-to=origin/kept", "kept"]);
    repo.git(&["config", "branch.deleted.remote", "origin"]);
    repo.git(&["config", "branch.deleted.merge", "refs/heads/deleted"]);
    repo.git(&["branch", "--set-upstream-to=main", "local-track"]);

    let refs = load(&SYSTEM_GIT, &repo.0).unwrap().refs;
    let find = |name: &str| {
        refs.iter()
            .find(|entry| entry.kind == RefKind::Local && entry.name == name)
            .unwrap()
    };
    assert_eq!(find("main").upstream_remote.as_deref(), Some("origin"));
    assert!(!find("main").upstream_gone);
    assert!(!find("kept").upstream_gone);
    let deleted = find("deleted");
    assert_eq!(deleted.upstream.as_deref(), Some("origin/deleted"));
    assert_eq!(deleted.upstream_remote.as_deref(), Some("origin"));
    assert!(deleted.upstream_gone);
    let local = find("local-track");
    assert_eq!(local.upstream.as_deref(), Some("main"));
    assert_eq!(local.upstream_remote, None);
    assert!(!local.upstream_gone);
}
#[test]
fn never_marks_upstreams_gone_when_the_remote_was_not_fetched() {
    let repo = committed_repo();
    repo.git(&["branch", "topic"]);
    repo.git(&[
        "config",
        "--local",
        "remote.origin.url",
        "https://example.invalid/fixture.git",
    ]);
    repo.git(&[
        "config",
        "--local",
        "remote.origin.fetch",
        "+refs/heads/*:refs/remotes/origin/*",
    ]);
    repo.git(&["config", "branch.topic.remote", "origin"]);
    repo.git(&["config", "branch.topic.merge", "refs/heads/topic"]);

    let refs = load(&SYSTEM_GIT, &repo.0).unwrap().refs;
    let topic = refs
        .iter()
        .find(|entry| entry.kind == RefKind::Local && entry.name == "topic")
        .unwrap();
    assert_eq!(topic.upstream.as_deref(), Some("origin/topic"));
    assert_eq!(topic.upstream_remote.as_deref(), Some("origin"));
    assert!(!topic.upstream_gone);
}
#[test]
fn reads_the_commit_message_without_git_log_newline() {
    let repo = committed_repo();
    repo.write("file", "next\n");
    repo.git(&["add", "file"]);
    repo.git(&["commit", "-m", "subject\n\nbody line"]);
    let oid = repo.git(&["rev-parse", "--verify", "HEAD"]);
    assert_eq!(
        read_commit_message(&SYSTEM_GIT, &repo.0, oid.trim()).unwrap(),
        "subject\n\nbody line"
    );
    assert!(read_commit_message(&SYSTEM_GIT, &repo.0, "abc").is_err());
}
#[test]
fn upstream_delta_preserves_both_sides_of_divergence() {
    assert_eq!(parse_delta("ahead 2, behind 5"), Some((2, 5)));
    assert_eq!(parse_delta("behind 46"), Some((0, 46)));
    assert_eq!(parse_delta(""), Some((0, 0)));
    assert_eq!(parse_delta("gone"), None);
}
