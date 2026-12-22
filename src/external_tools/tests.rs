use super::*;
use crate::test_support::TempRepo;
#[cfg(unix)]
use std::time::{Duration, Instant};

#[test]
fn splits_and_expands_quoted_arguments_and_spaces_in_paths() {
    let args = expand_arguments(
        "--diff \"${leftFile}\" '${rightFile}' --title=\"Compare Files\" -o=${rightFile}",
        ExternalTool::DEFAULT_DIFF_ARGUMENTS,
        &[
            ("${leftFile}", Path::new("/tmp/left file.rs")),
            ("${rightFile}", Path::new("/work/my repo/src/main.rs")),
        ],
    )
    .unwrap();
    assert_eq!(
        args,
        vec![
            "--diff",
            "/tmp/left file.rs",
            "/work/my repo/src/main.rs",
            "--title=Compare Files",
            "-o=/work/my repo/src/main.rs",
        ]
    );
}

#[test]
fn empty_arguments_fall_back_to_default_placeholders() {
    let args = expand_arguments(
        "   ",
        ExternalTool::DEFAULT_MERGE_ARGUMENTS,
        &[
            ("${baseFile}", Path::new("/tmp/base.txt")),
            ("${leftFile}", Path::new("/tmp/left.txt")),
            ("${rightFile}", Path::new("/tmp/right.txt")),
            ("${mergedFile}", Path::new("/repo/file.txt")),
        ],
    )
    .unwrap();
    assert_eq!(
        args,
        vec![
            "/tmp/base.txt",
            "/tmp/left.txt",
            "/tmp/right.txt",
            "/repo/file.txt",
        ]
    );
}

#[test]
fn unclosed_quote_in_arguments_returns_error() {
    let error = split_arguments("--diff \"${leftFile}").unwrap_err();
    assert!(error.contains("unclosed quote"));
}

#[test]
fn unconfigured_tools_return_clear_errors() {
    let repo = TempRepo::new();
    let git = GitContext::new(String::new());
    let diff_error = launch_diff(
        &git,
        &repo.0,
        &DiffTarget {
            path: "file.txt".into(),
            original_path: None,
            kind: ChangeKind::Modified,
        },
        &ExternalTool::default_diff(),
    )
    .unwrap_err();
    assert!(diff_error.contains("External diff tool is not configured"));

    let merge_error = launch_merge(
        &git,
        &repo.0,
        "file.txt",
        &ExternalTool::default_merge(),
        None,
    )
    .unwrap_err();
    assert!(merge_error.contains("External merge tool is not configured"));
}

#[test]
fn prepares_diff_files_from_head_and_working_tree() {
    let repo = TempRepo::new();
    repo.write("notes.txt", "before\n");
    repo.git(&["add", "notes.txt"]);
    repo.git(&["commit", "-m", "initial"]);
    repo.write("notes.txt", "after\n");

    let temp_dir = create_temp_dir().unwrap();
    let git = GitContext::new(String::new());
    let (left, right) = prepare_diff_files(
        &git,
        &repo.0,
        &DiffTarget {
            path: "notes.txt".into(),
            original_path: None,
            kind: ChangeKind::Modified,
        },
        &temp_dir,
    )
    .unwrap();
    assert_eq!(fs::read_to_string(&left).unwrap(), "before\n");
    assert_eq!(right, repo.0.join("notes.txt"));
    assert_eq!(fs::read_to_string(&right).unwrap(), "after\n");

    let (untracked_left, untracked_right) = prepare_diff_files(
        &git,
        &repo.0,
        &DiffTarget {
            path: "new.txt".into(),
            original_path: None,
            kind: ChangeKind::Untracked,
        },
        &temp_dir,
    )
    .unwrap();
    assert_eq!(fs::read_to_string(&untracked_left).unwrap(), "");
    assert_eq!(fs::read_to_string(&untracked_right).unwrap(), "");
    let _ = fs::remove_dir_all(&temp_dir);
}

#[cfg(unix)]
#[test]
fn launches_merge_tool_with_conflict_stages_and_cleans_up_temp_files() {
    use std::os::unix::fs::PermissionsExt;

    let repo = TempRepo::new();
    repo.write("conflict.txt", "base\n");
    repo.git(&["add", "conflict.txt"]);
    repo.git(&["commit", "-m", "base"]);
    repo.git(&["checkout", "-b", "feature"]);
    repo.write("conflict.txt", "theirs\n");
    repo.git(&["commit", "-am", "theirs"]);
    repo.git(&["checkout", "main"]);
    repo.write("conflict.txt", "ours\n");
    repo.git(&["commit", "-am", "ours"]);
    let merge_output = Command::new("git")
        .current_dir(&repo.0)
        .args(["merge", "feature"])
        .output()
        .unwrap();
    assert!(!merge_output.status.success());

    let record_dir = create_temp_dir().unwrap();
    let record_file = record_dir.join("captured.txt");
    let script = record_dir.join("fake-merge.sh");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\nprintf 'BASE=%s|LEFT=%s|RIGHT=%s|MERGED=%s\\n' \"$(cat \"$1\")\" \"$(cat \"$2\")\" \"$(cat \"$3\")\" \"$4\" > \"{}\"\nprintf '%s\\n' \"$1\" >> \"{}\"\nprintf 'resolved\\n' > \"$4\"\n",
            record_file.display(),
            record_file.display()
        ),
    )
    .unwrap();
    let mut perms = fs::metadata(&script).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&script, perms).unwrap();

    let git = GitContext::new(String::new());
    let tool = ExternalTool {
        command: script.to_string_lossy().into_owned(),
        arguments: ExternalTool::DEFAULT_MERGE_ARGUMENTS.into(),
    };
    let done = launch_merge(&git, &repo.0, "conflict.txt", &tool, None).unwrap();
    done.receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("merge tool should finish");

    let captured = fs::read_to_string(&record_file).unwrap();
    let mut lines = captured.lines();
    assert_eq!(
        lines.next().unwrap(),
        format!(
            "BASE=base|LEFT=ours|RIGHT=theirs|MERGED={}",
            repo.0.join("conflict.txt").display()
        )
    );
    let temp_base_path = PathBuf::from(lines.next().unwrap());
    assert!(
        !temp_base_path.exists(),
        "temporary conflict stage file should be cleaned up after tool exits"
    );
    assert_eq!(
        fs::read_to_string(repo.0.join("conflict.txt")).unwrap(),
        "resolved\n"
    );
    let _ = fs::remove_dir_all(&record_dir);
}

#[cfg(unix)]
#[test]
fn launches_diff_tool_and_passes_head_and_working_files() {
    use std::os::unix::fs::PermissionsExt;

    let repo = TempRepo::new();
    repo.write("item.txt", "v1\n");
    repo.git(&["add", "item.txt"]);
    repo.git(&["commit", "-m", "v1"]);
    repo.write("item.txt", "v2\n");

    let record_dir = create_temp_dir().unwrap();
    let record_file = record_dir.join("diff-captured.txt");
    let script = record_dir.join("fake-diff.sh");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\nprintf 'LEFT=%s|RIGHT=%s\\n' \"$(cat \"$1\")\" \"$(cat \"$2\")\" > \"{}\"\n",
            record_file.display()
        ),
    )
    .unwrap();
    let mut perms = fs::metadata(&script).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&script, perms).unwrap();

    let git = GitContext::new(String::new());
    let tool = ExternalTool {
        command: script.to_string_lossy().into_owned(),
        arguments: ExternalTool::DEFAULT_DIFF_ARGUMENTS.into(),
    };
    launch_diff(
        &git,
        &repo.0,
        &DiffTarget {
            path: "item.txt".into(),
            original_path: None,
            kind: ChangeKind::Modified,
        },
        &tool,
    )
    .unwrap();

    let deadline = Instant::now() + Duration::from_secs(5);
    let captured = loop {
        if let Ok(content) = fs::read_to_string(&record_file) {
            if content.ends_with('\n') {
                break Some(content);
            }
        }
        if Instant::now() >= deadline {
            break None;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let _ = fs::remove_dir_all(&record_dir);
    assert_eq!(captured.as_deref(), Some("LEFT=v1|RIGHT=v2\n"));
}

#[test]
fn external_tools_prepare_diff_variants_and_launch_validation() {
    // Escaped quotes & backslashes in split_arguments.
    let parsed = split_arguments(r#"--arg "hello \"world\" \\" 'single\n'"#).unwrap();
    assert_eq!(parsed, vec!["--arg", "hello \"world\" \\", "single\\n"]);

    let repo = TempRepo::new();
    repo.write("a.txt", "orig\n");
    repo.write("del.txt", "gone\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "init"]);
    repo.write("added.txt", "new\n");
    repo.git(&["add", "added.txt"]);
    fs::remove_file(repo.0.join("del.txt")).unwrap();
    repo.git(&["mv", "a.txt", "renamed.txt"]);
    repo.write("renamed.txt", "renamed edit\n");

    let temp_dir = create_temp_dir().unwrap();
    let git = GitContext::new(String::new());
    for target in [
        DiffTarget {
            path: "added.txt".into(),
            original_path: None,
            kind: ChangeKind::Added,
        },
        DiffTarget {
            path: "del.txt".into(),
            original_path: None,
            kind: ChangeKind::Deleted,
        },
        DiffTarget {
            path: "renamed.txt".into(),
            original_path: Some("a.txt".into()),
            kind: ChangeKind::Renamed,
        },
    ] {
        let (left, right) = prepare_diff_files(&git, &repo.0, &target, &temp_dir).unwrap();
        assert!(left.exists() && right.exists());
    }
    let _ = fs::remove_dir_all(&temp_dir);

    // Invalid arguments and missing binary fail cleanly and clean up temp dir.
    let bad_args = ExternalTool {
        command: "nonexistent-diff-tool-xyz".into(),
        arguments: "\"unclosed".into(),
    };
    assert!(launch_diff(
        &git,
        &repo.0,
        &DiffTarget {
            path: "added.txt".into(),
            original_path: None,
            kind: ChangeKind::Added,
        },
        &bad_args,
    )
    .is_err());

    let missing_bin = ExternalTool {
        command: "nonexistent-diff-tool-xyz-12345".into(),
        arguments: "${leftFile} ${rightFile}".into(),
    };
    assert!(launch_diff(
        &git,
        &repo.0,
        &DiffTarget {
            path: "added.txt".into(),
            original_path: None,
            kind: ChangeKind::Added,
        },
        &missing_bin,
    )
    .is_err());
}

#[test]
fn launch_edit_expands_file_path_and_validates_inputs() {
    let dir = create_temp_dir().unwrap();
    let file = dir.join("note.txt");
    fs::write(&file, "hello\n").unwrap();

    let unconfigured = ExternalTool::default_edit();
    assert!(launch_edit(Some(&dir), &file, &unconfigured).is_err());

    let missing_file = dir.join("missing.txt");
    let configured = ExternalTool {
        command: "nonexistent-edit-tool-xyz-12345".into(),
        arguments: ExternalTool::DEFAULT_EDIT_ARGUMENTS.into(),
    };
    assert!(launch_edit(Some(&dir), &missing_file, &configured).is_err());
    assert!(launch_edit(Some(&dir), &dir, &configured).is_err());

    let expanded = expand_arguments(
        "--wait \"${filePath}\"",
        ExternalTool::DEFAULT_EDIT_ARGUMENTS,
        &[("${filePath}", file.as_path())],
    )
    .unwrap();
    assert_eq!(expanded, vec!["--wait", &file.to_string_lossy()]);

    let _ = fs::remove_dir_all(&dir);
}
