use std::sync::atomic::AtomicBool;

use super::*;
use crate::{git::GitContext, test_support::TempRepo};

fn init_commit(repo: &TempRepo, path: &str, content: &str, message: &str) {
    repo.write(path, content);
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", message]);
}

#[test]
fn normalize_prefix_sanitizes_and_rejects_invalid_paths() {
    assert_eq!(normalize_prefix("  libs\\shared/ ").unwrap(), "libs/shared");
    assert_eq!(normalize_prefix("./vendor/pkg/").unwrap(), "vendor/pkg");
    assert!(normalize_prefix("").is_err());
    assert!(normalize_prefix("   ").is_err());
    assert!(normalize_prefix("../outside").is_err());
    assert!(normalize_prefix("a/../b").is_err());
    assert!(normalize_prefix("-flag").is_err());
}

#[test]
fn subtree_add_merge_split_push_and_reset_end_to_end() {
    let git = GitContext::new(String::new());
    let cancel = AtomicBool::new(false);

    // Upstream library repository
    let upstream = TempRepo::new();
    init_commit(&upstream, "lib.txt", "v1\n", "upstream v1");
    let upstream_branch = upstream
        .git(&["rev-parse", "--abbrev-ref", "HEAD"])
        .trim()
        .to_owned();
    let v1_sha = upstream.git(&["rev-parse", "HEAD"]).trim().to_owned();

    // Parent repository
    let parent = TempRepo::new();
    init_commit(&parent, "README.md", "parent\n", "parent initial");

    // 1. Add subtree from upstream repository
    let add_msg = add(
        &git,
        &parent.0,
        &AddOptions {
            prefix: "libs/dep".into(),
            repository: upstream.0.to_string_lossy().into_owned(),
            target_ref: upstream_branch.clone(),
            squash: true,
            message: String::new(),
        },
        &cancel,
    )
    .unwrap();
    assert!(add_msg.contains("libs/dep"));
    assert_eq!(
        std::fs::read_to_string(parent.0.join("libs/dep/lib.txt")).unwrap(),
        "v1\n"
    );

    // Discover subtree via inspect()
    let ctx = inspect(&git, &parent.0).unwrap();
    assert_eq!(ctx.subtrees.len(), 1);
    assert_eq!(ctx.subtrees[0].prefix, "libs/dep");

    // 2. Upstream updates to v2, then Merge subtree
    init_commit(&upstream, "lib.txt", "v2\n", "upstream v2");
    let merge_msg = merge(
        &git,
        &parent.0,
        &MergeOptions {
            prefix: "libs/dep".into(),
            repository: upstream.0.to_string_lossy().into_owned(),
            target_ref: upstream_branch.clone(),
            squash: true,
            message: String::new(),
        },
        &cancel,
    )
    .unwrap();
    assert!(merge_msg.contains("libs/dep"));
    assert_eq!(
        std::fs::read_to_string(parent.0.join("libs/dep/lib.txt")).unwrap(),
        "v2\n"
    );

    // 3. Local edit inside subtree, then Split to local branch
    init_commit(
        &parent,
        "libs/dep/lib.txt",
        "v3-local\n",
        "local subtree edit",
    );
    let split_msg = split(
        &git,
        &parent.0,
        &SplitOptions {
            prefix: "libs/dep".into(),
            branch: "dep-split".into(),
            ..Default::default()
        },
        &cancel,
    )
    .unwrap();
    assert!(split_msg.contains("dep-split"));
    let split_content = parent.git(&["show", "dep-split:lib.txt"]);
    assert_eq!(split_content, "v3-local\n");

    // 4. Push subtree to a bare target repository
    let bare_root = TempRepo::new();
    let bare_path = bare_root.0.join("bare.git");
    std::fs::create_dir_all(&bare_path).unwrap();
    let status = std::process::Command::new("git")
        .args(["init", "--bare"])
        .current_dir(&bare_path)
        .status()
        .unwrap();
    assert!(status.success());
    let push_msg = push(
        &git,
        &parent.0,
        &PushOptions {
            prefix: "libs/dep".into(),
            repository: bare_path.to_string_lossy().into_owned(),
            refspec: "exported".into(),
            ..Default::default()
        },
        &cancel,
    )
    .unwrap();
    assert!(push_msg.contains("libs/dep"));
    let pushed_out = std::process::Command::new("git")
        .args(["show", "refs/heads/exported:lib.txt"])
        .current_dir(&bare_path)
        .output()
        .unwrap();
    assert!(pushed_out.status.success());
    let pushed_content = String::from_utf8(pushed_out.stdout).unwrap();
    assert_eq!(pushed_content, "v3-local\n");

    // 5. Reset subtree back to v1 commit (staged only first, then committed)
    parent.git(&["fetch", &upstream.0.to_string_lossy(), &upstream_branch]);
    let reset_staged = reset(
        &git,
        &parent.0,
        &ResetOptions {
            prefix: "libs/dep".into(),
            repository: String::new(),
            target_ref: v1_sha.clone(),
            commit: false,
            message: String::new(),
        },
        &cancel,
    )
    .unwrap();
    assert!(reset_staged.contains("staged"));
    assert_eq!(
        std::fs::read_to_string(parent.0.join("libs/dep/lib.txt")).unwrap(),
        "v1\n"
    );
    // Clean up staged reset so we can test committed reset cleanly
    parent.git(&["reset", "--hard", "HEAD"]);
    assert_eq!(
        std::fs::read_to_string(parent.0.join("libs/dep/lib.txt")).unwrap(),
        "v3-local\n"
    );

    let reset_committed = reset(
        &git,
        &parent.0,
        &ResetOptions {
            prefix: "libs/dep".into(),
            repository: String::new(),
            target_ref: v1_sha.clone(),
            commit: true,
            message: String::new(),
        },
        &cancel,
    )
    .unwrap();
    assert!(reset_committed.contains("libs/dep"));
    assert_eq!(
        std::fs::read_to_string(parent.0.join("libs/dep/lib.txt")).unwrap(),
        "v1\n"
    );
    let head_body = parent.git(&["log", "-1", "--format=%B"]);
    assert!(head_body.contains("git-subtree-dir: libs/dep"));
    assert!(head_body.contains(&format!("git-subtree-split: {v1_sha}")));
}

#[test]
fn subtree_add_and_reset_refuse_dirty_working_tree() {
    let git = GitContext::new(String::new());
    let cancel = AtomicBool::new(false);
    let parent = TempRepo::new();
    init_commit(&parent, "README.md", "initial\n", "initial");
    parent.write("README.md", "dirty\n");

    let add_err = add(
        &git,
        &parent.0,
        &AddOptions {
            prefix: "libs/dep".into(),
            target_ref: "HEAD".into(),
            ..Default::default()
        },
        &cancel,
    )
    .unwrap_err();
    assert!(add_err.contains("uncommitted changes"));

    let reset_err = reset(
        &git,
        &parent.0,
        &ResetOptions {
            prefix: "libs/dep".into(),
            target_ref: "HEAD".into(),
            commit: true,
            ..Default::default()
        },
        &cancel,
    )
    .unwrap_err();
    assert!(reset_err.contains("uncommitted changes"));
}
