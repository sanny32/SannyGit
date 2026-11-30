use super::*;

#[test]
fn tag_delete_defaults_to_local_and_can_delete_from_all_reviewed_remotes() {
    let repo = TempRepo::new();
    repo.write("file", "base\n");
    repo.git(&["add", "file"]);
    repo.git(&["commit", "-m", "base"]);
    repo.git(&["tag", "-a", "release", "-m", "release notes"]);
    repo.git(&["branch", "release"]);
    let reference = "refs/tags/release";
    let oid = repo.git(&["rev-parse", reference]);
    let origin = repo.0.join("origin.git");
    let backup = repo.0.join("backup.git");
    for (name, remote) in [("origin", &origin), ("backup", &backup)] {
        repo.git(&["init", "--bare", remote.to_str().unwrap()]);
        repo.git(&["remote", "add", name, remote.to_str().unwrap()]);
        repo.git(&["push", name, reference, "refs/heads/release"]);
    }
    let cancel = AtomicBool::new(false);
    let first = preview_tag_delete(&SYSTEM_GIT, &repo.0, reference).unwrap();
    delete_tag(&SYSTEM_GIT, &repo.0, &first, false, &cancel).unwrap();
    assert!(repo.git(&["tag", "--list"]).is_empty());
    for remote in [&origin, &backup] {
        assert_eq!(
            git::text(git::run(&SYSTEM_GIT, remote, &["rev-parse", reference]).unwrap()).unwrap(),
            oid
        );
    }
    repo.git(&[
        "fetch",
        "--no-tags",
        "origin",
        "refs/tags/release:refs/tags/release",
    ]);
    let reviewed = preview_tag_delete(&SYSTEM_GIT, &repo.0, reference).unwrap();
    delete_tag(&SYSTEM_GIT, &repo.0, &reviewed, true, &cancel).unwrap();
    assert!(repo.git(&["tag", "--list"]).is_empty());
    assert_eq!(repo.git(&["branch", "--list", "release"]).trim(), "release");
    for remote in [&origin, &backup] {
        assert!(git::run(&SYSTEM_GIT, remote, &["tag", "--list"])
            .unwrap()
            .is_empty());
        assert!(git::run(
            &SYSTEM_GIT,
            remote,
            &["rev-parse", "--verify", "refs/heads/release"]
        )
        .is_ok());
    }
}
#[test]
fn tag_delete_rejects_stale_local_and_remote_objects_before_removing_any_ref() {
    let repo = TempRepo::new();
    repo.git(&["commit", "--allow-empty", "-m", "base"]);
    repo.git(&["tag", "release"]);
    let reference = "refs/tags/release";
    let original = repo.git(&["rev-parse", reference]);
    let origin = repo.0.join("origin.git");
    let backup = repo.0.join("backup.git");
    for (name, remote) in [("origin", &origin), ("backup", &backup)] {
        repo.git(&["init", "--bare", remote.to_str().unwrap()]);
        repo.git(&["remote", "add", name, remote.to_str().unwrap()]);
        repo.git(&["push", name, reference]);
    }
    let reviewed = preview_tag_delete(&SYSTEM_GIT, &repo.0, reference).unwrap();
    let cancel = AtomicBool::new(false);
    repo.git(&["commit", "--allow-empty", "-m", "different object"]);
    repo.git(&["tag", "-f", "release"]);
    assert!(delete_tag(&SYSTEM_GIT, &repo.0, &reviewed, false, &cancel)
        .unwrap_err()
        .contains("local tag changed"));
    repo.git(&["push", "--force", "origin", reference]);
    repo.git(&["tag", "-f", "release", original.trim()]);
    assert!(delete_tag(&SYSTEM_GIT, &repo.0, &reviewed, true, &cancel)
        .unwrap_err()
        .contains("different object"));
    assert_eq!(repo.git(&["rev-parse", reference]), original);
    assert_eq!(
        git::text(git::run(&SYSTEM_GIT, &backup, &["rev-parse", reference]).unwrap()).unwrap(),
        original
    );
}
#[test]
fn tag_push_targets_one_reviewed_object_and_ignores_unsafe_push_defaults() {
    let (temp, source, _other) = fixture();
    command(&source, &["tag", "-a", "chosen", "-m", "Chosen"]);
    command(&source, &["tag", "-a", "private", "-m", "Private"]);
    command(&source, &["branch", "private-branch"]);
    command(&source, &["config", "remote.origin.push", "+refs/*:refs/*"]);
    command(&source, &["config", "remote.origin.mirror", "true"]);
    command(&source, &["config", "push.followTags", "true"]);
    let before = command(&source, &["ls-files", "--stage"]);
    fs::write(source.join("file"), "local edits\n").unwrap();
    let preview = preview_tag_push(&SYSTEM_GIT, &source, "refs/tags/chosen", "origin").unwrap();
    push_tag(&SYSTEM_GIT, &source, &preview, &AtomicBool::new(false)).unwrap();
    let remote = temp.0.join("remote.git");
    assert_eq!(
        git::text(command(&remote, &["rev-parse", "refs/tags/chosen"]))
            .unwrap()
            .trim(),
        preview.oid
    );
    assert_eq!(
        git::text(command(&remote, &["tag", "--list"]))
            .unwrap()
            .trim(),
        "chosen"
    );
    assert!(!git::text(command(&remote, &["branch", "--list"]))
        .unwrap()
        .contains("private-branch"));
    assert_eq!(command(&source, &["ls-files", "--stage"]), before);
    assert_eq!(fs::read(source.join("file")).unwrap(), b"local edits\n");
    // An existing remote tag is never overwritten, even with forced refspec defaults.
    command(&source, &["tag", "-f", "chosen", "HEAD"]);
    let replacement = preview_tag_push(&SYSTEM_GIT, &source, "refs/tags/chosen", "origin").unwrap();
    assert!(push_tag(&SYSTEM_GIT, &source, &replacement, &AtomicBool::new(false)).is_err());
    assert_eq!(
        git::text(command(&remote, &["rev-parse", "refs/tags/chosen"]))
            .unwrap()
            .trim(),
        preview.oid
    );
}
#[test]
fn tag_push_rejects_stale_refs_endpoints_fanout_and_cancellation() {
    let (temp, source, _) = fixture();
    command(&source, &["tag", "chosen"]);
    let preview = preview_tag_push(&SYSTEM_GIT, &source, "refs/tags/chosen", "origin").unwrap();
    assert!(push_tag(&SYSTEM_GIT, &source, &preview, &AtomicBool::new(true)).is_err());
    command(
        &source,
        &[
            "config",
            "remote.origin.pushurl",
            "https://example.invalid/new.git",
        ],
    );
    assert!(
        push_tag(&SYSTEM_GIT, &source, &preview, &AtomicBool::new(false))
            .unwrap_err()
            .contains("changed")
    );
    command(
        &source,
        &[
            "config",
            "--add",
            "remote.origin.pushurl",
            "https://example.invalid/second.git",
        ],
    );
    assert!(
        preview_tag_push(&SYSTEM_GIT, &source, "refs/tags/chosen", "origin")
            .err()
            .unwrap()
            .contains("exactly one")
    );
    command(&source, &["config", "--unset-all", "remote.origin.pushurl"]);
    command(&source, &["tag", "-d", "chosen"]);
    assert!(push_tag(&SYSTEM_GIT, &source, &preview, &AtomicBool::new(false)).is_err());
    assert!(command(&temp.0.join("remote.git"), &["tag", "--list"]).is_empty());
}
#[test]
fn tag_push_local_path_cannot_be_reinterpreted_as_another_configured_remote() {
    let (_temp, source, _) = fixture();
    let destination = source.join("destination");
    let victim = source.join("victim");
    for path in [&destination, &victim] {
        command(&source, &["init", "--bare", path.to_str().unwrap()]);
    }
    command(&source, &["remote", "set-url", "origin", "destination"]);
    command(
        &source,
        &["remote", "add", "destination", victim.to_str().unwrap()],
    );
    command(&source, &["tag", "chosen"]);
    let preview = preview_tag_push(&SYSTEM_GIT, &source, "refs/tags/chosen", "origin").unwrap();
    assert!(preview.endpoint_display.starts_with("file:"));
    push_tag(&SYSTEM_GIT, &source, &preview, &AtomicBool::new(false)).unwrap();
    assert!(git::text(command(&destination, &["tag", "--list"]))
        .unwrap()
        .contains("chosen"));
    assert!(command(&victim, &["tag", "--list"]).is_empty());
}
