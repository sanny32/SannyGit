use super::*;
use crate::test_support::TempRepo;
use crate::test_support::SYSTEM_GIT;
use std::{fs, path::PathBuf};

mod branch_push;
mod depth_flow;
mod lease_push;
mod pull_flow;
mod sync_flow;
mod tag_refs;

impl PushUpToPreview {
    pub(crate) fn for_test(on_branch: bool, already_pushed: bool, fast_forward: bool) -> Self {
        Self {
            commit: "aaaaaaa111111111111111111111111111111111".into(),
            head: "bbbbbbb222222222222222222222222222222222".into(),
            branch: "refs/heads/main".into(),
            branch_name: "main".into(),
            remote: "origin".into(),
            destination: "refs/heads/main".into(),
            upstream_ref: "refs/remotes/origin/main".into(),
            upstream_oid: "ccccccc333333333333333333333333333333333".into(),
            on_branch,
            already_pushed,
            fast_forward,
            config: crate::remote_config::Snapshot::default(),
        }
    }
}

fn command(root: &Path, args: &[&str]) -> Vec<u8> {
    let mut configured = vec!["-c", "core.autocrlf=false"];
    configured.extend_from_slice(args);
    git::run(&SYSTEM_GIT, root, &configured).unwrap()
}
fn identity(root: &Path) {
    command(root, &["config", "core.autocrlf", "false"]);
    command(root, &["config", "user.name", "Remote Test"]);
    command(
        root,
        &["config", "user.email", "remote-test@example.invalid"],
    );
}
fn commit(root: &Path, text: &str) {
    fs::write(root.join("file"), text).unwrap();
    command(root, &["add", "file"]);
    command(root, &["commit", "-m", text]);
}
fn fixture() -> (TempRepo, PathBuf, PathBuf) {
    let temp = TempRepo::new();
    let remote = temp.0.join("remote.git");
    let source = temp.0.join("source");
    let other = temp.0.join("other");
    command(
        &temp.0,
        &[
            "init",
            "--bare",
            "--initial-branch=main",
            remote.to_str().unwrap(),
        ],
    );
    command(
        &temp.0,
        &[
            "clone",
            "--",
            remote.to_str().unwrap(),
            source.to_str().unwrap(),
        ],
    );
    identity(&source);
    commit(&source, "base\n");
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
    command(
        &temp.0,
        &[
            "clone",
            "--",
            remote.to_str().unwrap(),
            other.to_str().unwrap(),
        ],
    );
    identity(&other);
    (temp, source, other)
}

#[test]
fn fetch_all_fetches_every_configured_remote_and_rejects_empty_config() {
    let empty = TempRepo::new();
    command(&empty.0, &["init", "--initial-branch=main"]);
    let err = fetch_all(&SYSTEM_GIT, &empty.0, &AtomicBool::new(false)).unwrap_err();
    assert_eq!(err, "No configured remotes.");

    let (temp, source, other) = fixture();
    let mirror = temp.0.join("mirror.git");
    command(
        &temp.0,
        &[
            "init",
            "--bare",
            "--initial-branch=main",
            mirror.to_str().unwrap(),
        ],
    );
    command(
        &source,
        &["remote", "add", "mirror", mirror.to_str().unwrap()],
    );
    command(
        &other,
        &["remote", "add", "mirror", mirror.to_str().unwrap()],
    );

    // Advance `origin` from `source` on `main`.
    commit(&source, "from-origin\n");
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

    // Advance `mirror` from `source` on a separate branch `topic`.
    command(&source, &["checkout", "-b", "topic"]);
    commit(&source, "from-mirror\n");
    run(
        &SYSTEM_GIT,
        &source,
        Operation::Push,
        "mirror",
        "topic",
        Some("topic"),
        &AtomicBool::new(false),
    )
    .unwrap();

    // `fetch_all` in `other` updates refs from both `origin` and `mirror`.
    fetch_all(&SYSTEM_GIT, &other, &AtomicBool::new(false)).unwrap();
    let refs = branches::load(&SYSTEM_GIT, &other).unwrap();
    assert!(refs
        .refs
        .iter()
        .any(|r| r.full_name == "refs/remotes/origin/main"));
    assert!(refs
        .refs
        .iter()
        .any(|r| r.full_name == "refs/remotes/mirror/topic"));
}

#[test]
fn fetch_all_prunes_stale_branches_without_deleting_tags_on_other_remotes() {
    let (temp, source, other) = fixture();
    let upstream = temp.0.join("upstream.git");
    command(
        &temp.0,
        &[
            "init",
            "--bare",
            "--initial-branch=main",
            upstream.to_str().unwrap(),
        ],
    );
    command(
        &source,
        &["remote", "add", "upstream", upstream.to_str().unwrap()],
    );
    command(
        &other,
        &["remote", "add", "upstream", upstream.to_str().unwrap()],
    );
    command(&source, &["push", "upstream", "main"]);
    // Published only on `origin`. `upstream` is configured after it, so
    // pruning tags once per remote would delete this tag on that pass.
    command(&source, &["tag", "origin-only"]);
    command(&source, &["push", "origin", "refs/tags/origin-only"]);
    command(&source, &["branch", "gone"]);
    command(&source, &["push", "upstream", "gone"]);
    command(&other, &["fetch", "origin", "tag", "origin-only"]);
    command(&other, &["fetch", "upstream"]);
    command(&other, &["tag", "local-only"]);
    command(&source, &["push", "upstream", ":refs/heads/gone"]);
    command(&other, &["config", "fetch.prune", "true"]);
    command(&other, &["config", "fetch.pruneTags", "true"]);
    for reference in [
        "refs/tags/origin-only",
        "refs/tags/local-only",
        "refs/remotes/upstream/gone",
    ] {
        assert!(
            git::run(&SYSTEM_GIT, &other, &["rev-parse", "--verify", reference]).is_ok(),
            "{reference} missing before fetch"
        );
    }
    assert!(git::run(
        &SYSTEM_GIT,
        &temp.0.join("remote.git"),
        &["rev-parse", "--verify", "refs/tags/origin-only"]
    )
    .is_ok());

    fetch_all(&SYSTEM_GIT, &other, &AtomicBool::new(false)).unwrap();

    for reference in ["refs/tags/origin-only", "refs/tags/local-only"] {
        assert!(
            git::run(&SYSTEM_GIT, &other, &["rev-parse", "--verify", reference]).is_ok(),
            "{reference} was deleted"
        );
    }
    assert!(git::run(
        &SYSTEM_GIT,
        &other,
        &["rev-parse", "--verify", "refs/remotes/upstream/gone"]
    )
    .is_err());
}
