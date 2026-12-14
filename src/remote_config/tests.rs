use super::*;
use crate::test_support::TempRepo;
use crate::test_support::SYSTEM_GIT;

#[test]
fn url_validation_and_redaction_never_return_embedded_credentials() {
    for value in [
        "https://example.test/team/repo.git",
        "ssh://git@example.test/team/repo.git",
        "git@example.test:team/repo.git",
        "/with spaces/repo.git",
        "../remote.git",
        "file:///tmp/remote.git",
    ] {
        assert!(url_hint(value).is_none(), "{value}");
    }
    for value in [
        "https://token@example.test/repo",
        "https://user:password@example.test/repo?key=secret#fragment",
        "ssh://git:password@example.test/repo",
        "ext::run-command",
        "--all",
        " user@host:repo",
        "ssh://git@-host/repo",
        "git@-host:repo",
    ] {
        assert!(url_hint(value).is_some(), "{value}");
    }
    for value in [
        "https://token@example.test/repo",
        "https://user:password@example.test/repo?key=secret#fragment",
        "ssh://git:password@example.test/repo",
        "ext::password",
        "invalid://password@host",
        "user:password@host:repo",
    ] {
        let display = redact_url(value);
        for secret in ["password", "token", "secret", "fragment"] {
            assert!(!display.contains(secret), "Redaction failed");
        }
    }
    assert!(records(b"remote.origin.url\ntruncated").is_err());
    assert!(records(b"remote.origin.url\n\xff\0").is_err());
}

#[test]
fn add_update_and_remove_are_local_preserve_other_remotes_refs_and_dirty_files() {
    let repo = TempRepo::new();
    repo.write("file", "base\n");
    repo.git(&["add", "file"]);
    repo.git(&["commit", "-m", "Base"]);
    change(
        &SYSTEM_GIT,
        &repo.0,
        &load(&SYSTEM_GIT, &repo.0).unwrap(),
        &Change::Add {
            name: "origin".into(),
            url: "../remote.git".into(),
            push_url: "ssh://git@example.test/push.git".into(),
        },
    )
    .unwrap();
    repo.git(&["remote", "add", "keep", "https://example.test/keep.git"]);
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    repo.git(&["update-ref", "refs/remotes/keep/main", "HEAD"]);
    repo.git(&["branch", "local"]);
    repo.git(&["config", "branch.local.remote", "origin"]);
    repo.git(&["config", "branch.local.merge", "refs/heads/main"]);
    repo.write("file", "staged\n");
    repo.git(&["add", "file"]);
    repo.write("file", "unstaged\n");
    let index = repo.git(&["ls-files", "--stage"]);
    let head = repo.git(&["rev-parse", "HEAD"]);
    let snapshot = load(&SYSTEM_GIT, &repo.0).unwrap();
    change(
        &SYSTEM_GIT,
        &repo.0,
        &snapshot,
        &Change::Update {
            name: "origin".into(),
            url: "https://example.test/new.git".into(),
            push_url: String::new(),
        },
    )
    .unwrap();
    let updated = load(&SYSTEM_GIT, &repo.0).unwrap();
    let origin = updated
        .entries
        .iter()
        .find(|entry| entry.name == "origin")
        .unwrap();
    assert_eq!(origin.fetch_display, "https://example.test/new.git");
    assert_eq!(origin.push_display, "Same as fetch");
    assert!(change(
        &SYSTEM_GIT,
        &repo.0,
        &snapshot,
        &Change::Remove {
            name: "origin".into()
        }
    )
    .unwrap_err()
    .contains("changed"));
    change(
        &SYSTEM_GIT,
        &repo.0,
        &updated,
        &Change::Remove {
            name: "origin".into(),
        },
    )
    .unwrap();
    assert_eq!(load(&SYSTEM_GIT, &repo.0).unwrap().entries.len(), 1);
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), head);
    assert_eq!(repo.git(&["ls-files", "--stage"]), index);
    assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"unstaged\n");
    assert!(repo.git(&["branch", "--list", "local"]).contains("local"));
    assert!(repo
        .git(&[
            "for-each-ref",
            "--format=%(refname)",
            "refs/remotes/origin/"
        ])
        .is_empty());
    assert!(repo
        .git(&["for-each-ref", "--format=%(refname)", "refs/remotes/keep/"])
        .contains("keep/main"));
}

#[test]
fn legacy_secrets_are_hidden_and_complex_or_inherited_remotes_are_not_overwritten() {
    let repo = TempRepo::new();
    repo.git(&[
        "remote",
        "add",
        "origin",
        "https://token@example.test/repo?key=secret",
    ]);
    let snapshot = load(&SYSTEM_GIT, &repo.0).unwrap();
    let entry = &snapshot.entries[0];
    assert!(!entry.fetch_display.contains("token") && !entry.fetch_display.contains("secret"));
    assert!(entry.edit_url.is_empty());
    let before = repo.git(&["config", "--local", "--get", "remote.origin.url"]);
    assert!(change(
        &SYSTEM_GIT,
        &repo.0,
        &snapshot,
        &Change::Update {
            name: "origin".into(),
            url: "https://password@example.test/repo".into(),
            push_url: String::new()
        }
    )
    .is_err());
    assert_eq!(
        repo.git(&["config", "--local", "--get", "remote.origin.url"]),
        before
    );
    repo.git(&[
        "config",
        "--add",
        "remote.origin.url",
        "https://example.test/second",
    ]);
    assert!(!load(&SYSTEM_GIT, &repo.0).unwrap().entries[0].can_edit);
    repo.git(&["config", "remote.origin.fetch", "+refs/*:refs/*"]);
    let snapshot = load(&SYSTEM_GIT, &repo.0).unwrap();
    assert!(!snapshot.entries[0].can_remove);
    assert!(change(
        &SYSTEM_GIT,
        &repo.0,
        &snapshot,
        &Change::Remove {
            name: "origin".into()
        }
    )
    .is_err());
    let included = repo.0.join("included-config");
    std::fs::write(&included, "[remote \"inherited\"]\nurl = https://example.test/inherited.git\nfetch = +refs/heads/*:refs/remotes/inherited/*\n").unwrap();
    repo.git(&["config", "include.path", included.to_str().unwrap()]);
    let snapshot = load(&SYSTEM_GIT, &repo.0).unwrap();
    let inherited = snapshot
        .entries
        .iter()
        .find(|entry| entry.name == "inherited")
        .unwrap();
    assert!(!inherited.can_edit && !inherited.can_remove);
    assert!(change(
        &SYSTEM_GIT,
        &repo.0,
        &snapshot,
        &Change::Remove {
            name: "inherited".into()
        }
    )
    .is_err());
    assert!(std::fs::read_to_string(included)
        .unwrap()
        .contains("inherited.git"));
}

#[test]
fn rewritten_push_credentials_are_rejected_without_echoing_secrets() {
    let repo = TempRepo::new();
    repo.git(&["remote", "add", "origin", "safe:repo"]);
    repo.git(&[
        "config",
        "url.https://dummy-token@example.test/.insteadOf",
        "safe:",
    ]);
    let error = push_endpoint(&SYSTEM_GIT, &repo.0, "origin").err().unwrap();
    assert!(error.contains("credentials"));
    assert!(!error.contains("dummy-token"));
}

#[cfg(unix)]
#[test]
fn partial_url_updates_are_reported_and_are_not_rolled_back() {
    let repo = TempRepo::new();
    repo.git(&["remote", "add", "origin", "https://example.test/old.git"]);
    let snapshot = load(&SYSTEM_GIT, &repo.0).unwrap();
    let git = GitContext::new(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/git-fail-push-url.sh"
        )
        .into(),
    );
    let error = change(
        &git,
        &repo.0,
        &snapshot,
        &Change::Update {
            name: "origin".into(),
            url: "https://example.test/new.git".into(),
            push_url: "https://example.test/push.git".into(),
        },
    )
    .unwrap_err();
    assert!(
        error.contains("Fetch URL updated") && error.contains("push URL update failed"),
        "{error}"
    );
    assert_eq!(
        load(&SYSTEM_GIT, &repo.0).unwrap().entries[0].fetch_display,
        "https://example.test/new.git"
    );
}

#[test]
fn rename_updates_remote_config_tracking_refs_and_rejects_invalid_targets() {
    let temp = TempRepo::new();
    let bare = temp.0.join("remote.git");
    let local = temp.0.join("local");
    let run = |dir: &std::path::Path, args: &[&str]| {
        git::text(git::run(&SYSTEM_GIT, dir, args).unwrap()).unwrap()
    };
    run(
        &temp.0,
        &[
            "init",
            "--bare",
            "--initial-branch=main",
            bare.to_str().unwrap(),
        ],
    );
    run(
        &temp.0,
        &[
            "clone",
            "--",
            bare.to_str().unwrap(),
            local.to_str().unwrap(),
        ],
    );
    run(&local, &["config", "user.name", "Remote Test"]);
    run(
        &local,
        &["config", "user.email", "remote-test@example.invalid"],
    );
    std::fs::write(local.join("file.txt"), "hello\n").unwrap();
    run(&local, &["add", "file.txt"]);
    run(&local, &["commit", "-m", "initial"]);
    run(&local, &["push", "-u", "origin", "main"]);
    run(
        &local,
        &["remote", "add", "mirror", "https://example.test/mirror.git"],
    );

    let snapshot = load(&SYSTEM_GIT, &local).unwrap();
    assert!(
        snapshot
            .entries
            .iter()
            .find(|e| e.name == "origin")
            .unwrap()
            .can_rename
    );

    // Same name is rejected.
    assert!(change(
        &SYSTEM_GIT,
        &local,
        &snapshot,
        &Change::Rename {
            name: "origin".into(),
            new_name: "origin".into(),
        }
    )
    .is_err());

    // Duplicate name is rejected.
    assert!(change(
        &SYSTEM_GIT,
        &local,
        &snapshot,
        &Change::Rename {
            name: "origin".into(),
            new_name: "mirror".into(),
        }
    )
    .is_err());

    // Invalid name is rejected.
    assert!(change(
        &SYSTEM_GIT,
        &local,
        &snapshot,
        &Change::Rename {
            name: "origin".into(),
            new_name: "-bad".into(),
        }
    )
    .is_err());

    // Valid rename moves config, refs/remotes/*, and branch.main.remote.
    change(
        &SYSTEM_GIT,
        &local,
        &snapshot,
        &Change::Rename {
            name: "origin".into(),
            new_name: "upstream".into(),
        },
    )
    .unwrap();
    let updated = load(&SYSTEM_GIT, &local).unwrap();
    assert!(updated.entries.iter().any(|e| e.name == "upstream"));
    assert!(!updated.entries.iter().any(|e| e.name == "origin"));
    assert_eq!(
        run(&local, &["config", "--get", "branch.main.remote"]).trim(),
        "upstream"
    );
    let refs = run(&local, &["for-each-ref", "--format=%(refname)"]);
    assert!(refs.contains("refs/remotes/upstream/main"));
    assert!(!refs.contains("refs/remotes/origin/main"));

    // Inherited remote cannot be renamed.
    let included = local.join("included-config");
    std::fs::write(
        &included,
        "[remote \"inherited\"]\nurl = https://example.test/inherited.git\n",
    )
    .unwrap();
    run(
        &local,
        &["config", "include.path", included.to_str().unwrap()],
    );
    let snapshot = load(&SYSTEM_GIT, &local).unwrap();
    let inherited = snapshot
        .entries
        .iter()
        .find(|e| e.name == "inherited")
        .unwrap();
    assert!(!inherited.can_rename);
    assert!(change(
        &SYSTEM_GIT,
        &local,
        &snapshot,
        &Change::Rename {
            name: "inherited".into(),
            new_name: "renamed".into(),
        }
    )
    .is_err());
}
