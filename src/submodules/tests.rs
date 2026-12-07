use super::*;
use crate::test_support::TempRepo;

#[test]
fn parses_submodule_status_lines_including_spaces_and_descriptions() {
    let known = vec![
        "libs/core".to_owned(),
        "third party/my (lib)".to_owned(),
        "vendor/uninit".to_owned(),
        "vendor/conflict".to_owned(),
    ];
    let output = concat!(
        " 0123456789abcdef0123456789abcdef01234567 libs/core (v1.2.0)\n",
        "+fedcba9876543210fedcba9876543210fedcba98 third party/my (lib) (heads/main)\n",
        "-1111111111111111111111111111111111111111 vendor/uninit\n",
        "U2222222222222222222222222222222222222222 vendor/conflict\n",
    );
    let parsed = parse_status(output, &known).unwrap();
    assert_eq!(parsed.len(), 4);
    assert_eq!(parsed[0].status, SubmoduleStatus::Clean);
    assert_eq!(parsed[0].path, "libs/core");
    assert_eq!(parsed[0].describe.as_deref(), Some("v1.2.0"));
    assert_eq!(parsed[0].short_commit(), "0123456");

    assert_eq!(parsed[1].status, SubmoduleStatus::Modified);
    assert_eq!(parsed[1].path, "third party/my (lib)");
    assert_eq!(parsed[1].describe.as_deref(), Some("heads/main"));

    assert_eq!(parsed[2].status, SubmoduleStatus::Uninitialized);
    assert_eq!(parsed[2].path, "vendor/uninit");
    assert_eq!(parsed[2].describe, None);

    assert_eq!(parsed[3].status, SubmoduleStatus::MergeConflict);
    assert_eq!(parsed[3].path, "vendor/conflict");
}

#[test]
fn validates_submodule_add_inputs_against_option_injection_and_traversal() {
    assert!(validate_url("").is_err());
    assert!(validate_url("--upload-pack=evil").is_err());
    assert!(validate_url("https://example.com/repo.git").is_ok());

    assert!(validate_relative_path("").is_err());
    assert!(validate_relative_path("../escape").is_err());
    assert!(validate_relative_path("/abs/path").is_err());
    assert!(validate_relative_path("-flag").is_err());
    assert_eq!(validate_relative_path(r"libs\dep\").unwrap(), "libs/dep");

    assert!(validate_branch(Some("--bad")).is_err());
    assert!(validate_branch(Some("bad branch")).is_err());
    assert_eq!(validate_branch(Some("  ")).unwrap(), None);
    assert_eq!(validate_branch(Some("main")).unwrap(), Some("main"));
}

#[test]
fn adds_initializes_updates_and_resets_submodule_gitlink_in_temp_repo() {
    let upstream = TempRepo::new();
    upstream.write("lib.txt", "v1\n");
    upstream.git(&["add", "lib.txt"]);
    upstream.git(&["commit", "-m", "v1"]);
    let v1 = upstream.git(&["rev-parse", "HEAD"]).trim().to_owned();
    upstream.write("lib.txt", "v2\n");
    upstream.git(&["commit", "-am", "v2"]);
    let v2 = upstream.git(&["rev-parse", "HEAD"]).trim().to_owned();
    upstream.git(&["checkout", "-q", &v1]);

    let superproject = TempRepo::new();
    superproject.write("README.md", "super\n");
    superproject.git(&["add", "README.md"]);
    superproject.git(&["commit", "-m", "init"]);

    let git = GitContext::new(String::new());
    let cancel = AtomicBool::new(false);
    let upstream_url = upstream.0.to_string_lossy().replace('\\', "/");
    let allow_file = ["-c", "protocol.file.allow=always"];

    add_with_prefix(
        &git,
        &superproject.0,
        &allow_file,
        &upstream_url,
        "libs/dep",
        None,
        &cancel,
    )
    .unwrap();
    superproject.git(&["commit", "-m", "add submodule"]);

    let entries = list(&git, &superproject.0).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path, "libs/dep");
    assert_eq!(entries[0].commit, v1);
    assert_eq!(entries[0].status, SubmoduleStatus::Clean);
    assert_eq!(entries[0].url.as_deref(), Some(upstream_url.as_str()));

    // Clone without recursing into submodules so we can test Uninitialized -> init -> update.
    let clone_parent = TempRepo::new();
    let clone_dir = clone_parent.0.join("cloned");
    git::run(
        &git,
        &clone_parent.0,
        &[
            "clone",
            "--no-recurse-submodules",
            superproject.0.to_str().unwrap(),
            clone_dir.to_str().unwrap(),
        ],
    )
    .unwrap();

    let uninit_entries = list(&git, &clone_dir).unwrap();
    assert_eq!(uninit_entries.len(), 1);
    assert_eq!(uninit_entries[0].status, SubmoduleStatus::Uninitialized);

    init(&git, &clone_dir, Some("libs/dep")).unwrap();
    update_with_prefix(
        &git,
        &clone_dir,
        &allow_file,
        Some("libs/dep"),
        false,
        false,
        &cancel,
    )
    .unwrap();
    let updated_entries = list(&git, &clone_dir).unwrap();
    assert_eq!(updated_entries[0].status, SubmoduleStatus::Clean);
    assert_eq!(updated_entries[0].commit, v1);

    // Move submodule checkout to v2 and stage the gitlink change in the superproject.
    let sub_dir = clone_dir.join("libs/dep");
    git::run(&git, &sub_dir, &["fetch", "origin"]).unwrap();
    git::run(&git, &sub_dir, &["checkout", "-q", &v2]).unwrap();
    git::run(&git, &clone_dir, &["add", "libs/dep"]).unwrap();

    // Discard must keep refusing submodules.
    let discard_error = crate::discard::prepare(&git, &clone_dir, "libs/dep").unwrap_err();
    assert!(
        discard_error.contains("submodule"),
        "expected discard to refuse submodule, got: {discard_error}"
    );

    let modified = list(&git, &clone_dir).unwrap();
    assert_eq!(modified[0].commit, v2);

    // Reset gitlink back to HEAD (v1) and verify both index and submodule checkout match v1.
    reset_gitlink(&git, &clone_dir, "libs/dep").unwrap();
    let after_reset = list(&git, &clone_dir).unwrap();
    assert_eq!(after_reset[0].status, SubmoduleStatus::Clean);
    assert_eq!(after_reset[0].commit, v1);
    let sub_head = git::text(git::run(&git, &sub_dir, &["rev-parse", "HEAD"]).unwrap())
        .unwrap()
        .trim()
        .to_owned();
    assert_eq!(sub_head, v1);
    assert!(after_reset[0]
        .describe
        .as_deref()
        .unwrap()
        .contains("Detached"));
    std::fs::write(sub_dir.join("local.txt"), "keep me").unwrap();
    assert!(list(&git, &clone_dir).unwrap()[0]
        .describe
        .as_deref()
        .unwrap()
        .contains("Dirty"));
    assert!(manage(
        &git,
        &clone_dir,
        "libs/dep",
        ManagementAction::Deinit,
        false
    )
    .is_err());
    assert!(sub_dir.join("local.txt").exists());
    manage(
        &git,
        &clone_dir,
        "libs/dep",
        ManagementAction::Synchronize,
        true,
    )
    .unwrap();
    assert!(manage(&git, &clone_dir, "../dep", ManagementAction::Deinit, false).is_err());
    manage(
        &git,
        &clone_dir,
        "libs/dep",
        ManagementAction::Unregister,
        false,
    )
    .unwrap();
    assert!(sub_dir.join("local.txt").exists());
    assert!(list(&git, &clone_dir).unwrap().is_empty());
    manage(
        &git,
        &superproject.0,
        "libs/dep",
        ManagementAction::Deinit,
        false,
    )
    .unwrap();
    assert_eq!(
        list(&git, &superproject.0).unwrap()[0].status,
        SubmoduleStatus::Uninitialized
    );
}

#[test]
fn lists_changed_files_in_initialized_nested_submodules_and_reads_the_owning_diff() {
    let source = TempRepo::new();
    source.write("tracked.txt", "original\n");
    source.git(&["add", "tracked.txt"]);
    source.git(&["commit", "-m", "source"]);
    let parent = TempRepo::new();
    parent.write("tracked.txt", "parent\n");
    parent.git(&["add", "tracked.txt"]);
    parent.git(&["commit", "-m", "parent"]);
    let git = GitContext::new(String::new());
    let source_url = source.0.to_string_lossy().replace('\\', "/");
    let add = |root: &Path, path| {
        git::run(
            &git,
            root,
            &[
                "-c",
                "protocol.file.allow=always",
                "submodule",
                "add",
                "--",
                &source_url,
                path,
            ],
        )
        .unwrap();
    };
    add(&parent.0, "libs/first child");
    add(&parent.0, "libs/uninitialized");
    parent.git(&["commit", "-am", "register modules"]);
    parent.git(&["submodule", "deinit", "--", "libs/uninitialized"]);
    let child = parent.0.join("libs/first child");
    add(&child, "nested");
    std::fs::write(child.join("tracked.txt"), "staged change\n").unwrap();
    git::run(&git, &child, &["add", "tracked.txt"]).unwrap();
    std::fs::write(child.join("tracked.txt"), "working change\n").unwrap();
    std::fs::write(child.join("nested/new.txt"), "nested content\n").unwrap();

    let rows = changes::read(&git, &parent.0, false).unwrap();
    let partial = rows
        .iter()
        .find(|row| row.display_path == "libs/first child/tracked.txt")
        .unwrap();
    assert_eq!(partial.key.module, "libs/first child");
    assert_eq!(partial.key.path, "tracked.txt");
    assert!(partial.change.staged && partial.change.unstaged);
    assert!(rows
        .iter()
        .any(|row| row.display_path == "libs/first child/nested/new.txt"
            && row.key.module == "libs/first child/nested"));
    assert!(rows
        .iter()
        .all(|row| !row.display_path.starts_with("libs/uninitialized/")));
    let diff = changes::diff(&git, &parent.0, partial, false).unwrap();
    assert!(diff.section_split.is_some());
    for line in ["original", "staged change", "working change"] {
        assert!(diff.lines.iter().any(|row| row.text == line));
    }
    let parent_index = parent.git(&["ls-files", "--stage"]);
    changes::set_staged(&git, &parent.0, &partial.key, false).unwrap();
    assert!(
        git::run(&git, &child, &["diff", "--cached", "--", "tracked.txt"])
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        std::fs::read_to_string(child.join("tracked.txt")).unwrap(),
        "working change\n"
    );
    changes::set_staged(&git, &parent.0, &partial.key, true).unwrap();
    assert_eq!(
        git::run(&git, &child, &["show", ":tracked.txt"]).unwrap(),
        b"working change\n"
    );

    let nested = rows
        .iter()
        .find(|row| row.display_path == "libs/first child/nested/new.txt")
        .unwrap();
    let child_index = git::run(&git, &child, &["ls-files", "--stage"]).unwrap();
    changes::set_staged(&git, &parent.0, &nested.key, true).unwrap();
    let nested_root = child.join("nested");
    assert_eq!(
        git::run(&git, &nested_root, &["show", ":new.txt"]).unwrap(),
        b"nested content\n"
    );
    changes::set_staged(&git, &parent.0, &nested.key, false).unwrap();
    assert_eq!(
        std::fs::read_to_string(nested_root.join("new.txt")).unwrap(),
        "nested content\n"
    );
    assert_eq!(parent.git(&["ls-files", "--stage"]), parent_index);
    assert_eq!(
        git::run(&git, &child, &["ls-files", "--stage"]).unwrap(),
        child_index
    );

    parent.git(&["update-index", "--force-remove", "--", "libs/first child"]);
    assert!(changes::set_staged(&git, &parent.0, &partial.key, false).is_err());
    assert_eq!(
        git::run(&git, &child, &["ls-files", "--stage"]).unwrap(),
        child_index
    );
}
