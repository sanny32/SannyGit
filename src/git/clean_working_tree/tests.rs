use super::*;
use crate::test_support::{TempRepo, SYSTEM_GIT};

#[test]
fn defaults_preview_and_remove_only_ignored_files_and_directories() {
    let repo = TempRepo::new();
    repo.write(".gitignore", "*.log\nbuild/\n");
    repo.write("tracked", "original");
    repo.git(&["add", ".gitignore", "tracked"]);
    repo.git(&["commit", "-m", "base"]);
    repo.write("tracked", "staged edit");
    repo.git(&["add", "tracked"]);
    repo.write("tracked", "unstaged edit");
    repo.write("local.log", "ignored");
    repo.write("notes", "untracked");
    std::fs::create_dir(repo.0.join("build")).unwrap();
    repo.write("build/output", "generated");

    let options = Options::default();
    let reviewed = preview(&SYSTEM_GIT, &repo.0, options).unwrap();
    assert!(reviewed
        .entries
        .iter()
        .any(|entry| entry.path == "local.log" && !entry.directory));
    assert!(reviewed
        .entries
        .iter()
        .any(|entry| entry.path == "build/" && entry.directory));
    assert!(!reviewed.entries.iter().any(|entry| entry.path == "notes"));
    assert!(repo.0.join("local.log").exists());
    assert!(repo.0.join("build/output").exists());

    clean(&SYSTEM_GIT, &repo.0, options, &reviewed).unwrap();

    assert!(!repo.0.join("local.log").exists());
    assert!(!repo.0.join("build").exists());
    assert!(repo.0.join("notes").exists());
    assert_eq!(repo.git(&["show", ":tracked"]).trim(), "staged edit");
    assert_eq!(
        std::fs::read_to_string(repo.0.join("tracked")).unwrap(),
        "unstaged edit"
    );
}

#[test]
fn broader_scope_removes_both_kinds_of_files_and_respects_directory_option() {
    let repo = TempRepo::new();
    repo.write(".gitignore", "*.log\n");
    repo.git(&["add", ".gitignore"]);
    repo.write("local.log", "ignored");
    repo.write("notes", "untracked");
    std::fs::create_dir(repo.0.join("scratch")).unwrap();
    repo.write("scratch/output", "untracked directory");

    let options = Options {
        only_ignored: false,
        directories: false,
    };
    let reviewed = preview(&SYSTEM_GIT, &repo.0, options).unwrap();
    assert!(reviewed
        .entries
        .iter()
        .any(|entry| entry.path == "local.log" && !entry.directory));
    assert!(reviewed.entries.iter().any(|entry| entry.path == "notes"));
    assert!(!reviewed
        .entries
        .iter()
        .any(|entry| entry.path.starts_with("scratch")));
    clean(&SYSTEM_GIT, &repo.0, options, &reviewed).unwrap();
    assert!(!repo.0.join("local.log").exists());
    assert!(!repo.0.join("notes").exists());
    assert!(repo.0.join("scratch/output").exists());

    // A single force flag protects nested repositories even with directories enabled.
    repo.git(&["init", "scratch"]);
    let options = Options {
        directories: true,
        ..options
    };
    let reviewed = preview(&SYSTEM_GIT, &repo.0, options).unwrap();
    assert!(reviewed.entries.is_empty());
    assert!(repo.0.join("scratch/.git").exists());
    assert!(repo.0.join("scratch/output").exists());
}

#[test]
fn changed_preview_rejects_cleanup_without_removing_any_candidates() {
    let repo = TempRepo::new();
    let options = Options {
        only_ignored: false,
        directories: true,
    };
    repo.write("reviewed.txt", "original");
    let reviewed = preview(&SYSTEM_GIT, &repo.0, options).unwrap();
    repo.write("new.txt", "appeared after review");
    let error = clean(&SYSTEM_GIT, &repo.0, options, &reviewed).unwrap_err();
    assert!(error.contains("cleanup list changed"));
    assert!(repo.0.join("reviewed.txt").exists());
    assert!(repo.0.join("new.txt").exists());
}
