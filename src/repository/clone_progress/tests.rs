use super::*;

#[test]
fn parses_all_git_clone_progress_phases_and_ignores_banners() {
    assert_eq!(
        parse_clone_progress_line("remote: Enumerating objects: 42, done."),
        Some(CloneProgress::EnumeratingObjects { count: 42 })
    );
    assert_eq!(
        parse_clone_progress_line("remote: Counting objects: 100% (42/42), done."),
        Some(CloneProgress::CountingObjects {
            percent: 100,
            done: 42,
            total: 42,
        })
    );
    assert_eq!(
        parse_clone_progress_line("remote: Compressing objects:  50% (12/24)   "),
        Some(CloneProgress::CompressingObjects {
            percent: 50,
            done: 12,
            total: 24,
        })
    );
    assert_eq!(
        parse_clone_progress_line("Receiving objects:  42% (52/123), 1.20 MiB | 2.40 MiB/s"),
        Some(CloneProgress::ReceivingObjects {
            percent: 42,
            done: 52,
            total: 123,
            transfer: Some("1.20 MiB | 2.40 MiB/s".into()),
        })
    );
    assert_eq!(
        parse_clone_progress_line(
            "Receiving objects: 100% (123/123), 2.85 MiB | 3.10 MiB/s, done."
        ),
        Some(CloneProgress::ReceivingObjects {
            percent: 100,
            done: 123,
            total: 123,
            transfer: Some("2.85 MiB | 3.10 MiB/s".into()),
        })
    );
    assert_eq!(
        parse_clone_progress_line("Resolving deltas:  65% (16/25)"),
        Some(CloneProgress::ResolvingDeltas {
            percent: 65,
            done: 16,
            total: 25,
        })
    );
    assert_eq!(
        parse_clone_progress_line("Updating files:  80% (16/20)"),
        Some(CloneProgress::UpdatingFiles {
            percent: 80,
            done: 16,
            total: 20,
        })
    );
    assert_eq!(
        parse_clone_progress_line("Checking out files: 100% (20/20), done."),
        Some(CloneProgress::UpdatingFiles {
            percent: 100,
            done: 20,
            total: 20,
        })
    );
    assert_eq!(
        parse_clone_progress_line("Filtering content:  75% (3/4), 12.50 MiB | 4.00 MiB/s"),
        Some(CloneProgress::FilteringContent {
            percent: 75,
            done: 3,
            total: 4,
            transfer: Some("12.50 MiB | 4.00 MiB/s".into()),
        })
    );
    assert_eq!(
        parse_clone_progress_line(
            "Submodule 'deps/secret' (https://user:pass@private.example/repo.git) registered"
        ),
        Some(CloneProgress::CheckingOutSubmodules)
    );
    assert_eq!(
        parse_clone_progress_line("\u{1b}[KReceiving objects:  10% (1/10), 512 bytes"),
        Some(CloneProgress::ReceivingObjects {
            percent: 10,
            done: 1,
            total: 10,
            transfer: Some("512 bytes".into()),
        })
    );
}

#[test]
fn never_echoes_urls_paths_or_untrusted_text() {
    assert_eq!(
        parse_clone_progress_line("Cloning into '/secret/user/path'..."),
        None
    );
    assert_eq!(
        parse_clone_progress_line("remote: https://token@private.example.com/org/repo.git"),
        None
    );
    assert_eq!(
        parse_clone_progress_line(
            "Receiving objects: 50% (5/10), https://token@private.example/repo.git"
        ),
        Some(CloneProgress::ReceivingObjects {
            percent: 50,
            done: 5,
            total: 10,
            transfer: None,
        })
    );
    let status = CloneProgress::CheckingOutSubmodules.status_text();
    assert_eq!(status, "Checking out submodules…");
    assert!(!status.contains("http"));
    assert!(!status.contains("secret"));
    assert_eq!(
        CloneProgress::ReceivingObjects {
            percent: 42,
            done: 52,
            total: 123,
            transfer: Some("1.20 MiB | 2.40 MiB/s".into()),
        }
        .status_text(),
        "Receiving objects: 42% (52/123), 1.20 MiB | 2.40 MiB/s"
    );
}
