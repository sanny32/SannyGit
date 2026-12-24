use super::*;

#[test]
fn operation_state_classifies_sequences_without_head_markers_and_keeps_unknown_state_blocked() {
    let repo = TempRepo::new();
    let directory = operation_directory(&SYSTEM_GIT, &repo.0).unwrap();
    let sequencer = directory.join("sequencer");
    std::fs::create_dir(&sequencer).unwrap();
    for (todo, expected) in [
        (
            "# comment\n\npick deadbeef subject\n",
            Sequencing::CherryPick,
        ),
        ("revert deadbeef subject\n", Sequencing::Revert),
        ("", Sequencing::Sequencer),
        ("unknown deadbeef subject\n", Sequencing::Sequencer),
    ] {
        std::fs::write(sequencer.join("todo"), todo).unwrap();
        let state = OperationState::read(&directory).unwrap();
        assert_eq!(state.sequencing, expected);
        assert_eq!(detect_sequencing(&directory).unwrap(), expected);
        assert_eq!(state.allows_resolution, expected != Sequencing::Sequencer);
        assert!(require_no_operation(&SYSTEM_GIT, &repo.0).is_err());
        assert_eq!(
            check_operation(&SYSTEM_GIT, &repo.0, true).is_ok(),
            state.allows_resolution
        );
    }
    std::fs::write(sequencer.join("todo"), "pick deadbeef subject\n").unwrap();
    std::fs::create_dir(directory.join("rebase-merge")).unwrap();
    let state = OperationState::read(&directory).unwrap();
    assert_eq!(state.sequencing, Sequencing::Rebase);
    assert!(!state.allows_resolution);
    assert!(check_operation(&SYSTEM_GIT, &repo.0, true).is_err());
}
#[test]
fn multi_commit_sequences_can_stage_resolution_and_abort() {
    for (command, expected) in [
        ("cherry-pick", Sequencing::CherryPick),
        ("revert", Sequencing::Revert),
    ] {
        let repo = TempRepo::new();
        repo.write("file", "base\n");
        commit(&SYSTEM_GIT, &repo.0, "base", CommitContents::All).unwrap();
        repo.git(&["checkout", "-b", "feature"]);
        repo.write("file", "one\n");
        commit(&SYSTEM_GIT, &repo.0, "one", CommitContents::All).unwrap();
        let one = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
        repo.write("file", "two\n");
        commit(&SYSTEM_GIT, &repo.0, "two", CommitContents::All).unwrap();
        let two = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
        repo.git(&["checkout", "main"]);
        repo.write("file", "local\n");
        commit(&SYSTEM_GIT, &repo.0, "local", CommitContents::All).unwrap();
        let before = repo.git(&["rev-parse", "HEAD"]);
        let targets = if command == "cherry-pick" {
            [&one, &two]
        } else {
            [&two, &one]
        };
        assert!(run(&SYSTEM_GIT, &repo.0, &[command, targets[0], targets[1]]).is_err());
        let snapshot = load(&SYSTEM_GIT, &repo.0).unwrap();
        assert_eq!(snapshot.sequencing, expected);
        assert!(operation_directory(&SYSTEM_GIT, &repo.0)
            .unwrap()
            .join("sequencer")
            .exists());
        assert!(check_operation(&SYSTEM_GIT, &repo.0, false).is_err());
        repo.write("file", "resolved\n");
        set_staged(&SYSTEM_GIT, &repo.0, "file", true).unwrap();
        assert_eq!(repo.git(&["show", ":file"]), "resolved\n");
        crate::merge::abort(&SYSTEM_GIT, &repo.0).unwrap();
        assert_eq!(repo.git(&["rev-parse", "HEAD"]), before);
        assert_eq!(
            std::fs::read_to_string(repo.0.join("file")).unwrap(),
            "local\n"
        );
        assert_eq!(
            load(&SYSTEM_GIT, &repo.0).unwrap().sequencing,
            Sequencing::None
        );
    }
}
#[test]
fn head_branch_reads_the_checked_out_name_and_a_detached_head() {
    let repo = TempRepo::new();
    assert_eq!(head_branch(&SYSTEM_GIT, &repo.0).unwrap(), "main");
    repo.git(&["commit", "--allow-empty", "-m", "start"]);
    repo.git(&["checkout", "--detach", "HEAD"]);
    let detached = head_branch(&SYSTEM_GIT, &repo.0).unwrap();
    let short = repo.git(&["rev-parse", "--short", "HEAD"]);
    assert_eq!(detached, format!("Detached at {}", short.trim()));
    assert_eq!(load(&SYSTEM_GIT, &repo.0).unwrap().branch, detached);
}
#[test]
fn ignore_selection_appends_literal_root_rules_without_staging() {
    let repo = TempRepo::new();
    std::fs::create_dir(repo.0.join("nested")).unwrap();
    repo.write(".gitignore", "# existing rule without final newline");
    repo.write("nested/report [1].txt", "keep these bytes");
    repo.write("nested/report 1.txt", "neighbor");
    repo.write("report [1].txt", "different directory");
    repo.write("!local.txt", "keep this too");

    let paths = ["nested/report [1].txt".into(), "!local.txt".into()];
    ignore_paths(&SYSTEM_GIT, &repo.0, &paths, Path::new(""), None).unwrap();

    let rules = std::fs::read_to_string(repo.0.join(".gitignore")).unwrap();
    assert_eq!(
        rules,
        "# existing rule without final newline\n/nested/report\\ \\[1\\].txt\n/!local.txt\n"
    );
    assert_eq!(
        std::fs::read_to_string(repo.0.join(&paths[0])).unwrap(),
        "keep these bytes"
    );
    assert!(repo.git(&["ls-files"]).is_empty());
    let remaining: BTreeSet<_> = load_changes(&SYSTEM_GIT, &repo.0)
        .unwrap()
        .into_iter()
        .map(|change| change.path)
        .collect();
    assert_eq!(
        remaining,
        BTreeSet::from([
            ".gitignore".into(),
            "nested/report 1.txt".into(),
            "report [1].txt".into(),
        ])
    );
    assert!(ignore_paths(&SYSTEM_GIT, &repo.0, &paths, Path::new(""), None).is_err());
    assert_eq!(
        std::fs::read_to_string(repo.0.join(".gitignore")).unwrap(),
        rules
    );
}
#[test]
fn ignore_pattern_is_scoped_to_the_selected_folder() {
    for destination in ["", "nested"] {
        let repo = TempRepo::new();
        std::fs::create_dir(repo.0.join("nested")).unwrap();
        repo.write("nested/input.log", "");
        repo.write("nested/output.log", "");
        repo.write("other.log", "");
        ignore_paths(
            &SYSTEM_GIT,
            &repo.0,
            &["nested/input.log".into()],
            Path::new(destination),
            Some("*.log"),
        )
        .unwrap();
        let remaining: Vec<_> = load_changes(&SYSTEM_GIT, &repo.0)
            .unwrap()
            .into_iter()
            .map(|change| change.path)
            .collect();
        assert!(remaining.iter().any(|path| path == "other.log"));
        assert!(!remaining
            .iter()
            .any(|path| path.starts_with("nested/") && path.ends_with(".log")));
    }
}
#[cfg(unix)]
#[test]
fn ignore_selection_does_not_follow_a_symlinked_gitignore() {
    let repo = TempRepo::new();
    repo.write("other", "untouched");
    repo.write("selected", "");
    std::os::unix::fs::symlink("other", repo.0.join(".gitignore")).unwrap();

    assert!(ignore_paths(
        &SYSTEM_GIT,
        &repo.0,
        &["selected".into()],
        Path::new(""),
        None
    )
    .is_err());
    assert_eq!(
        std::fs::read_to_string(repo.0.join("other")).unwrap(),
        "untouched"
    );
}
#[test]
fn staging_round_trip_command_budget() {
    let mut repo = TempRepo::new();
    // Match load() on symlinked temporary directories and Windows path prefixes.
    let root = repo.git(&["rev-parse", "--show-toplevel"]);
    repo.0 = PathBuf::from(root.strip_suffix('\n').unwrap_or(&root));
    repo.write("file", "base\n");
    repo.git(&["add", "file"]);
    repo.git(&["commit", "-m", "base"]);
    repo.write("file", "edited\n");
    let counter = crate::test_support::GitCommandCount::new(&repo.0);
    let start = Instant::now();
    for _ in 0..5 {
        for staged in [true, false] {
            set_staged(&SYSTEM_GIT, &repo.0, "file", staged).unwrap();
            let snapshot = load(&SYSTEM_GIT, &repo.0).unwrap();
            assert_eq!(snapshot.changes.len(), 1);
            assert_eq!(snapshot.changes[0].staged, staged);
            assert_eq!(snapshot.changes[0].unstaged, !staged);
        }
    }
    println!(
        "Five stage/unstage round trips including refresh: {:?}, {} Git processes",
        start.elapsed(),
        counter.get()
    );
    // Three commands to stage, four to unstage, and five for each UI refresh,
    // including HEAD's commit id and the worktree-specific merge marker.
    assert_eq!(counter.get(), 85);
    assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"edited\n");
}
#[test]
fn ignored_collisions_compare_literal_paths_and_directory_boundaries() {
    assert_eq!(path_collisions("a b\n.txt\0", "a b\n.txt\0"), ["a b\n.txt"]);
    assert_eq!(path_collisions("dir/file\0", "dir\0"), ["dir/file"]);
    assert_eq!(path_collisions("dir\0", "dir/file\0"), ["dir"]);
    assert!(path_collisions("directory/file\0", "dir\0").is_empty());
    assert!(path_collisions("dir/file\0", "dir/other\0").is_empty());
    assert!(path_collisions("", "dir\0").is_empty());
    assert_eq!(
        !path_collisions("NAME\0", "name\0").is_empty(),
        cfg!(windows)
    );
}
#[test]
fn exited_parent_pipes_obey_timeout_cancellation_and_normal_completion() {
    let repo = TempRepo::new();
    let source = repo.0.join("pipe_fixture.rs");
    let executable = repo.0.join(if cfg!(windows) {
        "pipe_fixture.exe"
    } else {
        "pipe_fixture"
    });
    std::fs::write(
        &source,
        r#"
use std::{io::Write, path::PathBuf, process::{Command, Stdio}, thread, time::{Duration, Instant}};
fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).is_some_and(|arg| arg == "--descendant") {
        let directory = PathBuf::from(&args[2]);
        println!("descendant output");
        eprintln!("descendant diagnostic");
        std::io::stdout().flush().unwrap();
        std::fs::write(directory.join("ready"), b"").unwrap();
        let start = Instant::now();
        while !directory.join("release").exists() && start.elapsed() < Duration::from_secs(6) {
            thread::sleep(Duration::from_millis(10));
        }
        return;
    }
    let directory = args.last().unwrap();
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.arg("--descendant").arg(directory).stdin(Stdio::inherit())
        .stdout(Stdio::inherit()).stderr(Stdio::inherit());
    #[cfg(windows)] {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let _child = command.spawn().unwrap();
    // Deliberately exit without waiting: all three pipes stay in the descendant.
}
"#,
    )
    .unwrap();
    let mut compiler = Command::new("rustc");
    compiler
        .arg("--edition=2021")
        .arg(&source)
        .arg("-o")
        .arg(&executable);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        compiler.creation_flags(0x08000000);
    }
    let compiled = compiler.output().unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );

    thread::spawn(move || {
        let git = &GitContext::new(executable.to_string_lossy().into_owned());
        for scenario in ["timeout", "cancel", "blocked-input", "success"] {
            let directory = repo.0.join(scenario);
            std::fs::create_dir(&directory).unwrap();
            let cancel = AtomicBool::new(false);
            let start = Instant::now();
            let result = thread::scope(|scope| {
                if matches!(scenario, "cancel" | "success") {
                    let directory = &directory;
                    let cancel = &cancel;
                    scope.spawn(move || {
                        let deadline = Instant::now() + Duration::from_secs(3);
                        while !directory.join("ready").exists() && Instant::now() < deadline {
                            thread::sleep(Duration::from_millis(10));
                        }
                        // Let the wrapper exit before cancelling/releasing its descendant.
                        thread::sleep(Duration::from_millis(100));
                        if scenario == "cancel" {
                            signal_cancel(cancel);
                        } else {
                            std::fs::write(directory.join("release"), b"").unwrap();
                        }
                    });
                }
                let input = vec![b'x'; 2 * 1024 * 1024];
                execute(
                    git,
                    &repo.0,
                    &["status", directory.to_str().unwrap()],
                    (scenario == "blocked-input").then_some(input.as_slice()),
                    Some(if matches!(scenario, "cancel" | "success") {
                        Duration::from_secs(5)
                    } else {
                        Duration::from_millis(1_500)
                    }),
                    Some(&cancel),
                    CommandMode::Normal,
                )
            });
            // Release an orphan on Windows even if an assertion below fails.
            std::fs::write(directory.join("release"), b"").unwrap();
            assert!(
                directory.join("ready").exists(),
                "{scenario}: fixture did not start, command error: {:?}",
                result.as_ref().err()
            );
            assert!(
                start.elapsed() < Duration::from_secs(4),
                "{scenario}: pipes exceeded deadline"
            );
            if scenario == "success" {
                let output = result.unwrap();
                assert!(output.status.success());
                assert!(String::from_utf8(output.stdout)
                    .unwrap()
                    .contains("descendant output"));
            } else {
                let error = result.unwrap_err();
                assert_eq!(
                    error.kind,
                    if scenario == "cancel" {
                        FailureKind::Cancelled
                    } else {
                        FailureKind::TimedOut
                    },
                    "{scenario}"
                );
                assert!(!error.to_string().contains("descendant diagnostic"));
            }
        }
    })
    .join()
    .unwrap();
}
