use crate::test_support::SYSTEM_GIT;
#[test]
fn repository_hosting_paths_launchers_and_terminal_helpers() {
    hosting_uses_origin_resolves_aliases_and_handles_removed_remotes();
    #[cfg(target_os = "windows")]
    stored_windows_paths_match_git_paths_without_merging_distinct_repositories();
    same_path_ignores_line_endings_and_a_trailing_separator();
    local_clone_source_is_an_encoded_file_url();
    folder_launchers_report_missing_paths_without_launching();
    open_in_terminal_rejects_missing_paths_and_files();
    terminal_command_builders_pass_paths_without_shell_interpolation();
    terminal_candidate_launcher_falls_back_on_not_found_and_stops_on_other_errors();
    windows_git_shell_commands_finds_git_bash_next_to_git_executable();
}

#[test]
fn repository_init_clone_and_search_flows() {
    init_creates_new_or_existing_directory_without_reinitializing_repositories();
    clone_uses_local_source_preserves_existing_destinations_and_supports_cancel();
    add_or_create_preserves_nonempty_directories();
    clone_selects_branch_and_limits_fetch();
    clone_with_options_and_progress_streams_git_progress_and_respects_cancel();
    search_discovers_worktrees_respects_depth_and_skips_symlinks();
}

#[test]
fn repository_worktrees_prune_and_parsing() {
    worktree_lifecycle_preserves_ignored_dirty_active_and_locked_directories();
    prune_previews_metadata_and_preserves_locked_records();
    parses_worktree_paths_with_newlines_and_rejects_truncation();
    parses_legacy_worktree_porcelain();
}

#[test]
fn repository_settings_safe_directory_and_tools() {
    settings_are_local_and_config_path_resolves_common_git_directory();
    add_safe_directory_writes_once_and_rejects_invalid_values();
    tools_set_executable_flag_updates_git_index_mode();
    tools_apply_patch_and_verify_database_work_in_temp_repo();
    tools_git_version_config_and_redaction_behave_safely();
    #[cfg(unix)]
    timeout_kills_descendants_so_pipe_readers_cannot_hang();
}

fn hosting_uses_origin_resolves_aliases_and_handles_removed_remotes() {
    use crate::{clone_source::Provider, test_support::TempRepo};
    let repo = TempRepo::new();
    assert_eq!(super::hosting_provider(&SYSTEM_GIT, &repo.0).unwrap(), None);
    repo.git(&["remote", "add", "upstream", "git@gitlab.com:group/repo.git"]);
    assert_eq!(
        super::hosting_provider(&SYSTEM_GIT, &repo.0).unwrap(),
        Some(Provider::GitLab)
    );
    repo.git(&[
        "remote",
        "add",
        "origin",
        "https://github.com/owner/repo.git",
    ]);
    assert_eq!(
        super::hosting_provider(&SYSTEM_GIT, &repo.0).unwrap(),
        Some(Provider::GitHub)
    );
    repo.git(&["config", "url.https://bitbucket.org/.insteadOf", "work:"]);
    repo.git(&["remote", "set-url", "origin", "work:team/repo.git"]);
    assert_eq!(
        super::hosting_provider(&SYSTEM_GIT, &repo.0).unwrap(),
        Some(Provider::Bitbucket)
    );
    repo.git(&[
        "remote",
        "set-url",
        "origin",
        "git@gitlab.company.local:group/repo.git",
    ]);
    assert_eq!(
        super::hosting_provider(&SYSTEM_GIT, &repo.0).unwrap(),
        Some(Provider::GitLabSelfHosted)
    );
    repo.git(&["remote", "set-url", "origin", "/local/repository"]);
    assert_eq!(super::hosting_provider(&SYSTEM_GIT, &repo.0).unwrap(), None);
    repo.git(&["remote", "remove", "origin"]);
    repo.git(&["remote", "remove", "upstream"]);
    assert_eq!(super::hosting_provider(&SYSTEM_GIT, &repo.0).unwrap(), None);
    assert!(super::hosting_provider(&SYSTEM_GIT, &repo.0.join("missing")).is_err());
}

use super::*;
use crate::test_support::TempRepo;

mod local_settings;

#[cfg(target_os = "windows")]
fn stored_windows_paths_match_git_paths_without_merging_distinct_repositories() {
    assert!(same_path(r"\\?\C:\Work\repo", "C:/Work/repo"));
    assert!(same_path(
        r"\\?\UNC\server\share\repo",
        "//server/share/repo"
    ));
    assert!(!same_path(r"\\?\C:\Work\repo", "D:/Work/repo"));
    assert!(!same_path(r"\\?\C:\Work\repo", "C:/Work/other"));
    assert!(same_path(r"C:\Work\Repo", "c:/work/repo"));
    assert!(!same_path(r"C:\Work\repo", "C:/Work/report"));
    assert!(same_path(r"C:\Work\repo", "C:/Work/repo/\r\n"));
}

fn same_path_ignores_line_endings_and_a_trailing_separator() {
    assert!(same_path("/work/repo", "/work/repo/"));
    assert!(same_path("/work/repo", "/work/repo\r\n"));
    assert!(!same_path("/work/repo", "/work/report"));
    assert!(same_path("/", "/"));
}

fn local_clone_source_is_an_encoded_file_url() {
    let repo = TempRepo::new();
    let path = repo.0.join("source é with spaces");
    fs::create_dir(&path).unwrap();
    let source = clone_source(path.to_str().unwrap()).unwrap();
    assert!(source.starts_with("file://"));
    assert!(!source.contains(' '));
    assert_eq!(
        reqwest::Url::parse(&source)
            .unwrap()
            .to_file_path()
            .unwrap()
            .canonicalize()
            .unwrap(),
        path.canonicalize().unwrap()
    );
}

fn folder_launchers_report_missing_paths_without_launching() {
    let repo = TempRepo::new();
    let missing = repo.0.join("missing folder");
    assert!(reveal(&missing)
        .unwrap_err()
        .contains("Cannot open repository folder"));
    assert!(new_repository_window(&missing)
        .unwrap_err()
        .contains("Cannot open repository"));
    let file = repo.0.join("regular-file");
    fs::write(&file, "text").unwrap();
    assert!(reveal(&file).is_err());
    assert!(new_repository_window(&file).is_err());
}

fn init_creates_new_or_existing_directory_without_reinitializing_repositories() {
    let container = TempRepo::new();
    let base = container.0.join("outside");
    fs::create_dir(&base).unwrap();
    // Use a separate parent outside the fixture working tree.
    let outside = std::env::temp_dir().join(format!(
        "sannygit-init-{}",
        container.0.file_name().unwrap().to_string_lossy()
    ));
    fs::create_dir(&outside).unwrap();
    let snapshot = init(&SYSTEM_GIT, &outside.join("new é")).unwrap();
    assert_eq!(snapshot.branch, "main");
    assert!(snapshot.changes.is_empty());
    assert!(init(&SYSTEM_GIT, Path::new(&snapshot.repository.path)).is_err());
    let existing = outside.join("existing");
    fs::create_dir(&existing).unwrap();
    fs::write(existing.join("keep"), "user bytes").unwrap();
    assert_eq!(init(&SYSTEM_GIT, &existing).unwrap().changes.len(), 1);
    assert_eq!(
        fs::read_to_string(existing.join("keep")).unwrap(),
        "user bytes"
    );
    assert!(init(&SYSTEM_GIT, &base).is_err());
    fs::remove_dir_all(outside).unwrap();
}

fn clone_uses_local_source_preserves_existing_destinations_and_supports_cancel() {
    let repo = TempRepo::new();
    repo.write("file", "fixture\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "fixture"]);
    let destination = repo.0.join("clone é");
    // Git for Windows rejects local clone sources with core.hooksPath set.
    // Fixture writes still disable hooks through command-scoped settings.
    repo.git(&["config", "--local", "--unset", "core.hooksPath"]);
    let cancel = AtomicBool::new(false);
    let snapshot =
        clone_repository(&SYSTEM_GIT, repo.0.to_str().unwrap(), &destination, &cancel).unwrap();
    assert!(snapshot.changes.is_empty());
    assert_eq!(
        fs::read_to_string(destination.join("file"))
            .unwrap()
            .replace("\r\n", "\n"),
        "fixture\n"
    );
    assert!(
        clone_repository(&SYSTEM_GIT, repo.0.to_str().unwrap(), &destination, &cancel).is_err()
    );
    let empty = repo.0.join("existing empty directory");
    fs::create_dir(&empty).unwrap();
    let snapshot =
        clone_repository(&SYSTEM_GIT, repo.0.to_str().unwrap(), &empty, &cancel).unwrap();
    assert!(snapshot.changes.is_empty());
    assert!(empty.join("file").is_file());

    let occupied = repo.0.join("existing nonempty directory");
    fs::create_dir(&occupied).unwrap();
    let existing_file = occupied.join("file");
    fs::write(&existing_file, "keep this file").unwrap();
    let error = clone_repository(&SYSTEM_GIT, repo.0.to_str().unwrap(), &occupied, &cancel)
        .err()
        .expect("cloning into a nonempty directory must fail");
    assert_eq!(
        error,
        "The destination folder is not empty. Choose an empty folder."
    );
    assert_eq!(fs::read_to_string(existing_file).unwrap(), "keep this file");

    crate::git::signal_cancel(&cancel);
    assert!(clone_repository(
        &SYSTEM_GIT,
        repo.0.to_str().unwrap(),
        &repo.0.join("cancelled"),
        &cancel
    )
    .is_err());
    assert!(!repo.0.join("cancelled").exists());
    for source in [
        "--help",
        "https://token@example.invalid/repo",
        "ssh://git:password@example.invalid/repo",
        "ext::not-supported",
    ] {
        assert!(clone_repository(
            &SYSTEM_GIT,
            source,
            &repo.0.join("invalid"),
            &AtomicBool::new(false)
        )
        .is_err());
        assert!(!repo.0.join("invalid").exists());
    }
}

fn add_or_create_preserves_nonempty_directories() {
    let repo = TempRepo::new();
    let empty = repo.0.join("empty");
    fs::create_dir(&empty).unwrap();
    // An empty child of an existing repository opens that repository.
    assert!(add_or_create(&SYSTEM_GIT, empty.to_str().unwrap()).is_ok());
    let outside = std::env::temp_dir().join(format!("sannygit-empty-{}", std::process::id()));
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("keep"), "contents").unwrap();
    assert!(add_or_create(&SYSTEM_GIT, outside.to_str().unwrap()).is_err());
    assert!(!outside.join(".git").exists());
    assert_eq!(
        fs::read_to_string(outside.join("keep")).unwrap(),
        "contents"
    );
    fs::remove_file(outside.join("keep")).unwrap();
    assert!(add_or_create(&SYSTEM_GIT, outside.to_str().unwrap()).is_ok());
    fs::remove_dir_all(outside).unwrap();
}

fn clone_selects_branch_and_limits_fetch() {
    let repo = TempRepo::new();
    repo.write("file", "main");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "main"]);
    repo.git(&["branch", "feature"]);
    repo.git(&["tag", "v1"]);
    // Keep the source compatible with Git for Windows clone protection.
    repo.git(&["config", "--local", "--unset", "core.hooksPath"]);
    let cancel = AtomicBool::new(false);
    let branches =
        clone_branches(&SYSTEM_GIT, repo.0.to_str().unwrap(), false, None, &cancel).unwrap();
    assert_eq!(branches.first().map(String::as_str), Some("main"));
    assert!(branches.contains(&"feature".into()));
    let destination = repo.0.join("limited");
    clone_with_options(
        &SYSTEM_GIT,
        repo.0.to_str().unwrap(),
        &destination,
        &CloneOptions {
            branch: "feature".into(),
            include_submodules: false,
            fetch_all: false,
            disable_ssl_verify: false,
            trusted_ssl_ca: None,
        },
        &cancel,
    )
    .unwrap();
    assert!(git::run(
        &SYSTEM_GIT,
        &destination,
        &["config", "--local", "--get", "http.sslVerify"]
    )
    .is_err());

    let insecure_branches =
        clone_branches(&SYSTEM_GIT, repo.0.to_str().unwrap(), true, None, &cancel).unwrap();
    assert_eq!(insecure_branches, branches);
    let insecure_destination = repo.0.join("insecure");
    clone_with_options(
        &SYSTEM_GIT,
        repo.0.to_str().unwrap(),
        &insecure_destination,
        &CloneOptions {
            disable_ssl_verify: true,
            ..CloneOptions::default()
        },
        &cancel,
    )
    .unwrap();
    assert_eq!(
        git::run(
            &SYSTEM_GIT,
            &insecure_destination,
            &["config", "--local", "--get", "http.sslVerify"],
        )
        .unwrap(),
        b"false\n"
    );
    assert_eq!(
        git::run(&SYSTEM_GIT, &destination, &["branch", "--show-current"]).unwrap(),
        b"feature\n"
    );
    assert!(git::run(&SYSTEM_GIT, &destination, &["tag", "--list"])
        .unwrap()
        .is_empty());
    let refs = git::run(
        &SYSTEM_GIT,
        &destination,
        &["for-each-ref", "--format=%(refname)", "refs/remotes/origin"],
    )
    .unwrap();
    assert!(!String::from_utf8(refs).unwrap().contains("origin/main"));
    assert!(parse_clone_branches("bad\trefs/heads/main").is_err());
}

fn clone_with_options_and_progress_streams_git_progress_and_respects_cancel() {
    let repo = TempRepo::new();
    repo.write("file.txt", "progress fixture\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "fixture"]);
    // Keep the source compatible with Git for Windows clone protection.
    repo.git(&["config", "--local", "--unset", "core.hooksPath"]);

    let cancel = AtomicBool::new(false);
    let destination = repo.0.join("progress-clone");
    let updates = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let collector = std::sync::Arc::clone(&updates);
    let source = repo.0.to_string_lossy().into_owned();
    let snapshot = clone_with_options_and_progress(
        &SYSTEM_GIT,
        &source,
        &destination,
        &CloneOptions::default(),
        &cancel,
        Some(std::sync::Arc::new(move |progress| {
            collector.lock().unwrap().push(progress);
        })),
    )
    .unwrap();
    assert_eq!(snapshot.branch, "main");
    let seen = updates.lock().unwrap();
    assert!(
        seen.iter().any(|progress| matches!(
            progress,
            CloneProgress::EnumeratingObjects { .. }
                | CloneProgress::CountingObjects { .. }
                | CloneProgress::ReceivingObjects { .. }
                | CloneProgress::UpdatingFiles { .. }
        )),
        "expected at least one git clone --progress phase, got: {seen:?}"
    );
    assert_eq!(seen.last(), Some(&CloneProgress::OpeningRepository));
    for progress in seen.iter() {
        let text = progress.status_text();
        assert!(!text.contains(&source), "progress leaked source: {text}");
    }

    let cancelled = AtomicBool::new(true);
    let cancelled_updates = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let collector = std::sync::Arc::clone(&cancelled_updates);
    let err = clone_with_options_and_progress(
        &SYSTEM_GIT,
        &source,
        &repo.0.join("cancelled-clone"),
        &CloneOptions::default(),
        &cancelled,
        Some(std::sync::Arc::new(move |progress| {
            collector.lock().unwrap().push(progress);
        })),
    )
    .err()
    .expect("cancelled clone must fail");
    assert!(err.contains("cancelled"), "unexpected error: {err}");
    assert!(cancelled_updates.lock().unwrap().is_empty());
}

fn search_discovers_worktrees_respects_depth_and_skips_symlinks() {
    let repo = TempRepo::new();
    repo.write("file", "fixture");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "fixture"]);
    let linked = repo.0.join("nested");
    add_worktree(
        &SYSTEM_GIT,
        &repo.0,
        &linked,
        "linked",
        true,
        &AtomicBool::new(false),
    )
    .unwrap();
    let shallow = search(&SYSTEM_GIT, &repo.0, 0, &AtomicBool::new(false)).unwrap();
    assert_eq!(shallow.repositories.len(), 1);
    assert!(shallow.limited);
    let deep = search(&SYSTEM_GIT, &repo.0, 4, &AtomicBool::new(false)).unwrap();
    assert_eq!(deep.repositories.len(), 2);
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&repo.0, repo.0.join("loop")).unwrap();
        assert_eq!(
            search(&SYSTEM_GIT, &repo.0, 4, &AtomicBool::new(false))
                .unwrap()
                .repositories
                .len(),
            2
        );
    }
    assert!(search(&SYSTEM_GIT, &repo.0, 4, &AtomicBool::new(true)).is_err());
}

fn worktree_lifecycle_preserves_ignored_dirty_active_and_locked_directories() {
    let repo = TempRepo::new();
    assert_eq!(
        worktree_availability(&SYSTEM_GIT, &repo.0).unwrap(),
        (false, false)
    );
    assert!(available_worktree_branches(&SYSTEM_GIT, &repo.0)
        .unwrap()
        .is_empty());
    repo.write("file", "fixture\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "fixture"]);
    let linked = repo.0.join("linked");
    let trees = add_worktree(
        &SYSTEM_GIT,
        &repo.0,
        &linked,
        "feature",
        true,
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(trees.len(), 2);
    assert!(available_worktree_branches(&SYSTEM_GIT, &repo.0)
        .unwrap()
        .is_empty());
    repo.git(&["branch", "available"]);
    repo.git(&["tag", "not-a-branch"]);
    assert_eq!(
        available_worktree_branches(&SYSTEM_GIT, &linked).unwrap(),
        vec!["available"]
    );
    assert!(trees[0].main);
    assert_eq!(
        worktree_availability(&SYSTEM_GIT, &repo.0).unwrap(),
        (true, false)
    );
    assert_eq!(
        worktree_availability(&SYSTEM_GIT, &linked).unwrap(),
        (false, false)
    );
    // Git resolves aliases such as macOS /var -> /private/var and Windows
    // path casing. Availability must still exclude the active worktree.
    let alias = linked.join("..").join("linked");
    assert_eq!(
        worktree_availability(&SYSTEM_GIT, &alias).unwrap(),
        (false, false)
    );
    assert_eq!(
        worktree_availability(&SYSTEM_GIT, &linked.canonicalize().unwrap()).unwrap(),
        (false, false)
    );
    assert!(remove_worktree(&SYSTEM_GIT, &repo.0, &repo.0).is_err());
    assert!(remove_worktree(&SYSTEM_GIT, &linked, &linked).is_err());
    repo.git(&["worktree", "lock", linked.to_str().unwrap()]);
    assert_eq!(
        worktree_availability(&SYSTEM_GIT, &repo.0).unwrap(),
        (false, false)
    );
    assert!(remove_worktree(&SYSTEM_GIT, &repo.0, &linked).is_err());
    repo.git(&["worktree", "unlock", linked.to_str().unwrap()]);
    fs::write(linked.join("file"), "dirty").unwrap();
    assert!(remove_worktree(&SYSTEM_GIT, &repo.0, &linked).is_err());
    repo.git(&["-C", linked.to_str().unwrap(), "restore", "file"]);
    fs::write(repo.0.join(".git/info/exclude"), "ignored\nlinked/\n").unwrap();
    fs::write(linked.join("ignored"), "valuable bytes").unwrap();
    assert!(remove_worktree(&SYSTEM_GIT, &repo.0, &linked).is_err());
    assert_eq!(
        fs::read_to_string(linked.join("ignored")).unwrap(),
        "valuable bytes"
    );
    fs::remove_file(linked.join("ignored")).unwrap();
    assert_eq!(
        remove_worktree(&SYSTEM_GIT, &repo.0, &linked)
            .unwrap()
            .len(),
        1
    );
    assert!(!linked.exists());
    assert_eq!(
        worktree_availability(&SYSTEM_GIT, &repo.0).unwrap(),
        (false, false)
    );
    assert_eq!(
        available_worktree_branches(&SYSTEM_GIT, &repo.0).unwrap(),
        vec!["available", "feature"]
    );
    assert!(crate::branches::load(&SYSTEM_GIT, &repo.0)
        .unwrap()
        .refs
        .iter()
        .any(|r| r.name == "feature"));
}

fn prune_previews_metadata_and_preserves_locked_records() {
    let repo = TempRepo::new();
    repo.write("file", "fixture");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "fixture"]);
    let linked = repo.0.join("gone");
    add_worktree(
        &SYSTEM_GIT,
        &repo.0,
        &linked,
        "gone",
        true,
        &AtomicBool::new(false),
    )
    .unwrap();
    repo.git(&["worktree", "lock", linked.to_str().unwrap()]);
    fs::remove_dir_all(&linked).unwrap();
    assert!(prune_preview(&SYSTEM_GIT, &repo.0).unwrap().is_empty());
    assert_eq!(
        worktree_availability(&SYSTEM_GIT, &repo.0).unwrap(),
        (false, false)
    );
    assert_eq!(prune(&SYSTEM_GIT, &repo.0).unwrap().len(), 2);
    repo.git(&["worktree", "unlock", linked.to_str().unwrap()]);
    fs::File::options()
        .write(true)
        .open(repo.0.join(".git/worktrees/gone/gitdir"))
        .unwrap()
        .set_modified(std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1000))
        .unwrap();
    assert!(!prune_preview(&SYSTEM_GIT, &repo.0).unwrap().is_empty());
    assert_eq!(
        worktree_availability(&SYSTEM_GIT, &repo.0).unwrap(),
        (false, true)
    );
    assert_eq!(worktrees(&SYSTEM_GIT, &repo.0).unwrap().len(), 2);
    assert_eq!(prune(&SYSTEM_GIT, &repo.0).unwrap().len(), 1);
    assert_eq!(
        worktree_availability(&SYSTEM_GIT, &repo.0).unwrap(),
        (false, false)
    );
    assert!(repo.0.join("file").exists());
}

fn settings_are_local_and_config_path_resolves_common_git_directory() {
    let repo = TempRepo::new();
    let values = Settings {
        name: "Name é".into(),
        email: "person@example.invalid".into(),
        prune: true,
        prune_tags: true,
        ..Settings::default()
    };
    assert_eq!(
        save_settings(&SYSTEM_GIT, &repo.0, &values).unwrap(),
        values
    );
    assert_eq!(settings(&SYSTEM_GIT, &repo.0).unwrap(), values);
    assert!(save_settings(
        &SYSTEM_GIT,
        &repo.0,
        &Settings {
            name: "bad\nname".into(),
            ..Settings::default()
        }
    )
    .is_err());
    assert_eq!(
        save_settings(&SYSTEM_GIT, &repo.0, &Settings::default()).unwrap(),
        Settings::default()
    );
    repo.git(&["config", "--local", "user.name", ""]);
    save_settings(&SYSTEM_GIT, &repo.0, &Settings::default()).unwrap();
    assert!(!repo
        .git(&["config", "--local", "--name-only", "--list"])
        .lines()
        .any(|key| key == "user.name"));
    assert_eq!(
        config_path(&SYSTEM_GIT, &repo.0)
            .unwrap()
            .canonicalize()
            .unwrap(),
        repo.0.join(".git/config").canonicalize().unwrap()
    );
    repo.write("file", "fixture");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "fixture"]);
    let linked = repo.0.join("linked");
    add_worktree(
        &SYSTEM_GIT,
        &repo.0,
        &linked,
        "linked",
        true,
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(
        config_path(&SYSTEM_GIT, &linked)
            .unwrap()
            .canonicalize()
            .unwrap(),
        repo.0.join(".git/config").canonicalize().unwrap()
    );
}

fn parses_worktree_paths_with_newlines_and_rejects_truncation() {
    let trees = parse_worktrees(b"worktree /root\0HEAD abc\0branch refs/heads/main\0\0worktree /with\nnewline\0HEAD def\0detached\0locked reason\0prunable missing\0\0").unwrap();
    assert_eq!(trees[1].path, "/with\nnewline");
    assert!(trees[1].locked && trees[1].prunable);
    assert!(parse_worktrees(b"worktree /truncated\0HEAD abc\0").is_err());
    assert!(parse_worktrees(b"HEAD abc\0\0").is_err());
    assert!(parse_worktrees(b"worktree /bad\xff\0\0").is_err());
}

fn parses_legacy_worktree_porcelain() {
    let git_230 = b"worktree /root\nHEAD 0123456789012345678901234567890123456789\nbranch refs/heads/main\n\n\
                    worktree /linked\nHEAD 0123456789012345678901234567890123456789\ndetached\n\n";
    let trees = parse_worktree_lines(git_230).unwrap();
    assert_eq!(trees.len(), 2);
    assert_eq!(trees[0].branch.as_deref(), Some("main"));
    assert!(trees[1].branch.is_none());

    use super::worktrees::parse_worktree_lines;

    let trees = parse_worktree_lines(
        b"worktree /repo with spaces\nHEAD 0123456789012345678901234567890123456789\nbranch refs/heads/main\n\n\
          worktree /linked\nHEAD 0123456789012345678901234567890123456789\ndetached\nlocked \"offline\\nbackup\"\n\n\
          worktree /missing\nHEAD 0123456789012345678901234567890123456789\nbranch refs/heads/topic\nprunable gitdir file points to non-existent location\n\n",
    )
    .unwrap();
    assert_eq!(trees.len(), 3);
    assert!(trees[0].main);
    assert_eq!(trees[0].path, "/repo with spaces");
    assert_eq!(trees[0].branch.as_deref(), Some("main"));
    assert!(trees[1].locked);
    assert!(trees[1].branch.is_none());
    assert!(trees[2].prunable);
    assert!(parse_worktree_lines(b"worktree /truncated\nHEAD abc\n").is_err());
    assert!(parse_worktree_lines(b"worktree /with\nnewline\nHEAD abc\n\n").is_err());
}

#[cfg(unix)]
fn timeout_kills_descendants_so_pipe_readers_cannot_hang() {
    let repo = TempRepo::new();
    let start = Instant::now();
    assert!(git::run_controlled(
        &SYSTEM_GIT,
        &repo.0,
        &["-c", "alias.wait=!sleep 30", "wait"],
        Duration::from_millis(100),
        None
    )
    .is_err());
    assert!(start.elapsed() < Duration::from_secs(3));
}

fn open_in_terminal_rejects_missing_paths_and_files() {
    let repo = TempRepo::new();
    let missing = repo.0.join("does-not-exist");
    let missing_err = open_in_terminal(&missing).unwrap_err();
    assert!(
        missing_err.contains("Cannot open terminal"),
        "{missing_err}"
    );

    let file = repo.0.join("plain.txt");
    std::fs::write(&file, "fixture").unwrap();
    assert_eq!(
        open_in_terminal(&file).unwrap_err(),
        "Repository folder does not exist"
    );
}

fn terminal_command_builders_pass_paths_without_shell_interpolation() {
    let tricky = Path::new("/work/my repo's \"$dir\"; echo hi");

    let mac = macos_terminal_commands(tricky);
    assert_eq!(mac.len(), 1);
    assert_eq!(mac[0].program, std::ffi::OsStr::new("open"));
    assert_eq!(
        mac[0].args,
        vec![
            std::ffi::OsString::from("-a"),
            std::ffi::OsString::from("Terminal"),
            tricky.as_os_str().to_os_string(),
        ]
    );
    assert!(!mac[0].new_console);

    let win_drive = windows_terminal_commands(Path::new(r"\\?\C:\Users\Dev\my repo"));
    assert_eq!(win_drive[0].program, std::ffi::OsStr::new("wt.exe"));
    assert_eq!(
        win_drive[0].args,
        vec![
            std::ffi::OsString::from("-d"),
            std::ffi::OsString::from(r"C:\Users\Dev\my repo"),
        ]
    );
    assert_eq!(
        win_drive[0].current_dir.as_deref(),
        Some(Path::new(r"C:\Users\Dev\my repo"))
    );
    assert!(!win_drive[0].new_console);
    assert_eq!(
        win_drive[1..]
            .iter()
            .map(|c| c.program.to_string_lossy().into_owned())
            .collect::<Vec<_>>(),
        vec!["pwsh.exe", "powershell.exe", "cmd.exe"]
    );
    assert!(win_drive[1..].iter().all(|c| c.new_console
        && c.args.is_empty()
        && c.current_dir.as_deref() == Some(Path::new(r"C:\Users\Dev\my repo"))));

    assert_eq!(
        strip_windows_verbatim(Path::new(r"\\?\UNC\server\share\repo")),
        PathBuf::from(r"\\server\share\repo")
    );

    let linux_with_env = linux_terminal_commands(tricky, Some(std::ffi::OsStr::new("kitty")));
    assert_eq!(linux_with_env[0].program, std::ffi::OsStr::new("kitty"));
    assert_eq!(linux_with_env[0].current_dir.as_deref(), Some(tricky));
    assert!(linux_with_env[0].args.is_empty());

    let linux_blank_env = linux_terminal_commands(tricky, Some(std::ffi::OsStr::new("   ")));
    assert_eq!(
        linux_blank_env[0].program,
        std::ffi::OsStr::new("xdg-terminal-exec")
    );
    let gnome = linux_blank_env
        .iter()
        .find(|c| c.program == std::ffi::OsStr::new("gnome-terminal"))
        .unwrap();
    assert_eq!(
        gnome.args,
        vec![flag_with_path("--working-directory=", tricky)]
    );
    let konsole = linux_blank_env
        .iter()
        .find(|c| c.program == std::ffi::OsStr::new("konsole"))
        .unwrap();
    assert_eq!(
        konsole.args,
        vec![
            std::ffi::OsString::from("--workdir"),
            tricky.as_os_str().to_os_string(),
        ]
    );
}

fn terminal_candidate_launcher_falls_back_on_not_found_and_stops_on_other_errors() {
    let candidates = vec![
        TerminalCommand::new("first"),
        TerminalCommand::new("second"),
        TerminalCommand::new("third"),
    ];

    let mut tried = Vec::new();
    try_spawn_terminal_candidates(&candidates, |candidate| {
        tried.push(candidate.program.to_string_lossy().into_owned());
        if candidate.program == std::ffi::OsStr::new("second") {
            Ok(())
        } else {
            Err(std::io::Error::new(std::io::ErrorKind::NotFound, "missing"))
        }
    })
    .unwrap();
    assert_eq!(tried, vec!["first", "second"]);

    let mut stopped = Vec::new();
    let perm_err = try_spawn_terminal_candidates(&candidates, |candidate| {
        stopped.push(candidate.program.to_string_lossy().into_owned());
        if candidate.program == std::ffi::OsStr::new("first") {
            Err(std::io::Error::new(std::io::ErrorKind::NotFound, "missing"))
        } else {
            Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "denied",
            ))
        }
    })
    .unwrap_err();
    assert_eq!(stopped, vec!["first", "second"]);
    assert!(perm_err.contains("Cannot open terminal"), "{perm_err}");
    assert!(perm_err.contains("denied"), "{perm_err}");

    let all_missing = try_spawn_terminal_candidates(&candidates, |_| {
        Err(std::io::Error::new(std::io::ErrorKind::NotFound, "missing"))
    })
    .unwrap_err();
    assert_eq!(
        all_missing,
        "Cannot open terminal: no supported terminal emulator was found"
    );
}

fn add_safe_directory_writes_once_and_rejects_invalid_values() {
    use crate::test_support::TempRepo;
    let dir = TempRepo::new();
    let config = dir.0.join("gitconfig");
    let config_str = config.to_string_lossy().into_owned();
    let scope = ["--file", config_str.as_str()];

    for invalid in ["", "*", "bad\npath"] {
        assert!(super::add_safe_directory_in(&SYSTEM_GIT, &scope, invalid).is_err());
    }

    super::add_safe_directory_in(&SYSTEM_GIT, &scope, "D:/Work/Example Repo").unwrap();
    super::add_safe_directory_in(&SYSTEM_GIT, &scope, "D:/Work/Example Repo").unwrap();
    super::add_safe_directory_in(&SYSTEM_GIT, &scope, "D:/Work/Other").unwrap();

    let entries = crate::git::text(
        crate::git::run(
            &SYSTEM_GIT,
            &dir.0,
            &[
                "config",
                "--file",
                config_str.as_str(),
                "--null",
                "--get-all",
                "safe.directory",
            ],
        )
        .unwrap(),
    )
    .unwrap();
    let list: Vec<_> = entries.split('\0').filter(|s| !s.is_empty()).collect();
    assert_eq!(list, vec!["D:/Work/Example Repo", "D:/Work/Other"]);
}

fn tools_set_executable_flag_updates_git_index_mode() {
    let repo = TempRepo::new();
    let script = repo.0.join("run.sh");
    fs::write(&script, "#!/bin/sh\necho hi\n").unwrap();
    repo.git(&["add", "run.sh"]);
    repo.git(&["commit", "-m", "Add script"]);

    let paths = vec!["run.sh".to_string()];
    super::set_executable_flag(&SYSTEM_GIT, &repo.0, &paths, true).unwrap();
    let stage = crate::git::text(
        crate::git::run(&SYSTEM_GIT, &repo.0, &["ls-files", "--stage", "run.sh"]).unwrap(),
    )
    .unwrap();
    assert!(stage.starts_with("100755 "), "expected 100755, got {stage}");

    super::set_executable_flag(&SYSTEM_GIT, &repo.0, &paths, false).unwrap();
    let stage = crate::git::text(
        crate::git::run(&SYSTEM_GIT, &repo.0, &["ls-files", "--stage", "run.sh"]).unwrap(),
    )
    .unwrap();
    assert!(stage.starts_with("100644 "), "expected 100644, got {stage}");
    assert!(super::set_executable_flag(&SYSTEM_GIT, &repo.0, &[], true).is_err());
}

fn tools_apply_patch_and_verify_database_work_in_temp_repo() {
    let repo = TempRepo::new();
    fs::write(repo.0.join("note.txt"), "hello\n").unwrap();
    repo.git(&["add", "note.txt"]);
    repo.git(&["commit", "-m", "Initial"]);

    fs::write(repo.0.join("note.txt"), "hello\nworld\n").unwrap();
    repo.git(&["add", "note.txt"]);
    repo.git(&["commit", "-m", "Second"]);
    let head =
        crate::git::text(crate::git::run(&SYSTEM_GIT, &repo.0, &["rev-parse", "HEAD"]).unwrap())
            .unwrap();
    let patch_dir = repo.0.join("patches");
    fs::create_dir(&patch_dir).unwrap();
    let patch =
        crate::branches::format_tag_patch(&SYSTEM_GIT, &repo.0, head.trim(), &patch_dir).unwrap();

    repo.git(&["reset", "--hard", "HEAD~1"]);
    assert_eq!(
        fs::read_to_string(repo.0.join("note.txt")).unwrap(),
        "hello\n"
    );

    super::apply_patch(&SYSTEM_GIT, &repo.0, &patch).unwrap();
    assert_eq!(
        fs::read_to_string(repo.0.join("note.txt")).unwrap(),
        "hello\nworld\n"
    );
    assert!(super::apply_patch(&SYSTEM_GIT, &repo.0, &repo.0.join("missing.patch")).is_err());

    let cancel = AtomicBool::new(false);
    let fsck = super::verify_database(&SYSTEM_GIT, &repo.0, &cancel).unwrap();
    assert!(fsck.is_empty() || fsck.contains("dangling"));
}

fn tools_git_version_config_and_redaction_behave_safely() {
    let version = super::git_version(&SYSTEM_GIT).unwrap();
    assert!(version.to_ascii_lowercase().contains("git version"));

    let repo = TempRepo::new();
    repo.git(&["config", "user.name", "Tool Tester"]);
    let config = super::git_config_list(&SYSTEM_GIT, Some(&repo.0)).unwrap();
    assert!(config.contains("user.name=Tool Tester"));

    let redacted = super::redact_config_output(
        "file:.git/config\tcredential.helper=manager\n\
         file:.git/config\tremote.origin.url=https://alice:secret123@example.com/org/repo.git\n\
         file:.git/config\thttp.extraheader=AUTHORIZATION: basic abcdef\n\
         file:.git/config\tsome.token=ghp_12345\n\
         file:.git/config\tuser.name=Alice",
    );
    assert!(redacted.contains("credential.helper=manager"));
    assert!(redacted.contains("remote.origin.url=https://[redacted]@example.com/org/repo.git"));
    assert!(redacted.contains("http.extraheader=[redacted]"));
    assert!(redacted.contains("some.token=[redacted]"));
    assert!(!redacted.contains("secret123"));
    assert!(!redacted.contains("abcdef"));
    assert!(!redacted.contains("ghp_12345"));
    assert!(redacted.contains("user.name=Alice"));
}

fn windows_git_shell_commands_finds_git_bash_next_to_git_executable() {
    let temp = TempRepo::new();
    let git_root = temp.0.join("Git");
    let cmd_dir = git_root.join("cmd");
    let bin_dir = git_root.join("bin");
    fs::create_dir_all(&cmd_dir).unwrap();
    fs::create_dir_all(&bin_dir).unwrap();
    let git_exe = cmd_dir.join("git.exe");
    let git_bash = git_root.join("git-bash.exe");
    let bash_exe = bin_dir.join("bash.exe");
    fs::write(&git_exe, b"").unwrap();
    fs::write(&git_bash, b"").unwrap();
    fs::write(&bash_exe, b"").unwrap();

    let commands =
        super::windows_git_shell_commands(Path::new(r"\\?\D:\Work\Repo"), Some(&git_exe), &[]);
    assert_eq!(commands[0].program, git_bash.as_os_str());
    assert_eq!(
        commands[0].args,
        vec![std::ffi::OsString::from(r"--cd=D:\Work\Repo")]
    );
    assert_eq!(commands[1].program, bash_exe.as_os_str());
    assert!(commands[1].new_console);
}
