use super::*;

#[test]
fn repository_settings_round_trip_local_keys_and_preserve_unedited_values() {
    let repo = TempRepo::new();
    let loaded = settings(&SYSTEM_GIT, &repo.0).unwrap();
    assert_eq!(loaded.name, "SannyGit Test");
    assert!(!loaded.pull_rebase);
    assert!(loaded.prune);
    assert!(!loaded.prune_tags);
    assert!(!loaded.sign_commits);
    assert_eq!(
        save_settings(&SYSTEM_GIT, &repo.0, &loaded).unwrap(),
        loaded
    );
    let names = repo.git(&["config", "--local", "--name-only", "--list"]);
    for key in [
        "pull.rebase",
        "fetch.prune",
        "fetch.pruneTags",
        "fetch.recurseSubmodules",
        "pull.recurseSubmodules",
        "push.recurseSubmodules",
        "sannygit.initializeSubmodules",
        "sannygit.textEncoding",
        "gpg.program",
        "user.signingkey",
    ] {
        assert!(!names.lines().any(|line| line == key), "{key} was pinned");
    }
    assert!(names.lines().any(|line| line == "commit.gpgsign"));
    assert!(names.lines().any(|line| line == "user.name"));

    let values = Settings {
        name: "Ada".into(),
        email: String::new(),
        pull_rebase: true,
        prune: false,
        prune_tags: true,
        fetch_submodules: true,
        update_submodules: true,
        initialize_submodules: true,
        push_submodules: PushSubmodules::Check,
        gpg_program: "C:/Program Files/GnuPG/bin/gpg.exe".into(),
        signing_key: "ABC123".into(),
        sign_commits: true,
        encoding: "windows-1251".into(),
    };
    assert_eq!(
        save_settings(&SYSTEM_GIT, &repo.0, &values).unwrap(),
        values
    );
    assert_eq!(
        repo.git(&["config", "--local", "--get", "fetch.prune"])
            .trim(),
        "false"
    );
    assert_eq!(
        repo.git(&["config", "--local", "--get", "fetch.pruneTags"])
            .trim(),
        "true"
    );
    assert_eq!(
        repo.git(&["config", "--local", "--get", "pull.rebase"])
            .trim(),
        "true"
    );
    assert_eq!(
        repo.git(&[
            "config",
            "--local",
            "--get",
            "sannygit.initializeSubmodules"
        ])
        .trim(),
        "true"
    );
    assert_eq!(
        repo.git(&["config", "--local", "--get", "sannygit.textEncoding"])
            .trim(),
        "windows-1251"
    );
    assert!(!repo
        .git(&["config", "--local", "--name-only", "--list"])
        .lines()
        .any(|line| line == "user.email"));

    repo.git(&["config", "--local", "pull.rebase", "merges"]);
    repo.git(&["config", "--local", "fetch.recurseSubmodules", "on-demand"]);
    repo.git(&["config", "--local", "push.recurseSubmodules", "only"]);
    let preserved = settings(&SYSTEM_GIT, &repo.0).unwrap();
    assert!(preserved.pull_rebase);
    assert!(!preserved.fetch_submodules);
    assert_eq!(preserved.push_submodules, PushSubmodules::OnDemand);
    assert_eq!(
        save_settings(&SYSTEM_GIT, &repo.0, &preserved).unwrap(),
        preserved
    );
    assert_eq!(
        repo.git(&["config", "--local", "--get", "pull.rebase"])
            .trim(),
        "merges"
    );
    assert_eq!(
        repo.git(&["config", "--local", "--get", "fetch.recurseSubmodules"])
            .trim(),
        "on-demand"
    );
    assert_eq!(
        repo.git(&["config", "--local", "--get", "push.recurseSubmodules"])
            .trim(),
        "only"
    );

    let mut edited = preserved;
    edited.pull_rebase = false;
    edited.fetch_submodules = true;
    save_settings(&SYSTEM_GIT, &repo.0, &edited).unwrap();
    assert_eq!(
        repo.git(&["config", "--local", "--get", "pull.rebase"])
            .trim(),
        "false"
    );
    assert_eq!(
        repo.git(&["config", "--local", "--get", "fetch.recurseSubmodules"])
            .trim(),
        "true"
    );
    edited.fetch_submodules = false;
    edited.name.clear();
    edited.gpg_program.clear();
    edited.signing_key.clear();
    edited.encoding.clear();
    save_settings(&SYSTEM_GIT, &repo.0, &edited).unwrap();
    assert_eq!(
        repo.git(&["config", "--local", "--get", "fetch.recurseSubmodules"])
            .trim(),
        "false"
    );
    let names = repo.git(&["config", "--local", "--name-only", "--list"]);
    for key in [
        "user.name",
        "gpg.program",
        "user.signingkey",
        "sannygit.textEncoding",
    ] {
        assert!(!names.lines().any(|line| line == key), "{key} stayed set");
    }

    let before = repo.git(&["config", "--local", "--list"]);
    edited.signing_key = "bad\nkey".into();
    assert!(save_settings(&SYSTEM_GIT, &repo.0, &edited).is_err());
    assert_eq!(repo.git(&["config", "--local", "--list"]), before);
}
