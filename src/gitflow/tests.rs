use super::*;
use crate::test_support::TempRepo;

fn git() -> GitContext {
    GitContext::new(String::new())
}

fn commit_file(repo: &TempRepo, name: &str, content: &str, message: &str) {
    repo.write(name, content);
    repo.git(&["add", name]);
    repo.git(&["commit", "-m", message]);
}

#[test]
fn parses_local_gitflow_config_and_classifies_light_and_full_branches() {
    let bytes = b"gitflow.branch.master\nmain\0gitflow.branch.develop\ndev\0gitflow.prefix.feature\nfeat/\0gitflow.prefix.release\nrel/\0gitflow.prefix.hotfix\nhot/\0gitflow.prefix.support\nsup/\0gitflow.prefix.versiontag\nv\0";
    let map = parse_local_config(bytes);
    assert_eq!(map.get(KEY_MASTER).map(String::as_str), Some("main"));
    assert_eq!(map.get(KEY_DEVELOP).map(String::as_str), Some("dev"));
    assert_eq!(map.get(KEY_SUPPORT).map(String::as_str), Some("sup/"));
    assert_eq!(map.get(KEY_VERSION_TAG).map(String::as_str), Some("v"));

    let full = GitFlowConfig {
        mode: GitFlowMode::Full,
        master: "main".into(),
        develop: "dev".into(),
        remote: "origin".into(),
        feature_prefix: "feat/".into(),
        release_prefix: "rel/".into(),
        hotfix_prefix: "hot/".into(),
        support_prefix: "sup/".into(),
        version_tag_prefix: "v".into(),
    };
    assert_eq!(
        classify_branch("feat/login", &full),
        Some((FlowKind::Feature, "login"))
    );
    assert_eq!(
        classify_branch("rel/1.2.0", &full),
        Some((FlowKind::Release, "1.2.0"))
    );
    assert_eq!(
        classify_branch("hot/crash", &full),
        Some((FlowKind::Hotfix, "crash"))
    );
    assert_eq!(
        classify_branch("sup/1.x", &full),
        Some((FlowKind::Support, "1.x"))
    );
    assert_eq!(classify_branch("feat/", &full), None);

    let light = GitFlowConfig {
        mode: GitFlowMode::Light,
        ..full
    };
    assert_eq!(
        classify_branch("feat/login", &light),
        Some((FlowKind::Feature, "login"))
    );
    assert_eq!(classify_branch("rel/1.2.0", &light), None);
    assert_eq!(classify_branch("sup/1.x", &light), None);
}

#[test]
fn inspect_uses_the_first_remote_unless_the_saved_remote_still_exists() {
    let repo = TempRepo::new();
    let root = &repo.0;
    repo.git(&["config", KEY_ORIGIN, "origin"]);

    assert!(inspect(&git(), root).unwrap().config.remote.is_empty());

    repo.git(&["remote", "add", "origin", "https://example.com/origin.git"]);
    repo.git(&["remote", "add", "backup", "https://example.com/backup.git"]);
    let state = inspect(&git(), root).unwrap();
    assert_eq!(state.default_remote, "backup");
    assert_eq!(state.config.remote, "origin");

    repo.git(&["config", KEY_ORIGIN, "missing"]);
    assert_eq!(inspect(&git(), root).unwrap().config.remote, "backup");
}

#[test]
fn configure_light_mode_supports_feature_integrate_and_finish_and_blocks_full_actions() {
    let repo = TempRepo::new();
    commit_file(&repo, "README.md", "init\n", "Initial commit");
    repo.git(&["remote", "add", "origin", "https://example.com/demo.git"]);
    let root = &repo.0;
    let initial_branch = repo.git(&["branch", "--show-current"]).trim().to_owned();

    let light = GitFlowConfig::defaults(GitFlowMode::Light, &initial_branch, "origin");
    let state = configure(&git(), root, &light).expect("configure light");
    assert!(state.initialized);
    assert_eq!(state.config.mode, GitFlowMode::Light);
    assert_eq!(state.config.develop, initial_branch);
    assert_eq!(state.config.remote, "origin");
    assert_eq!(state.remotes, vec!["origin".to_owned()]);

    let started = start(&git(), root, FlowKind::Feature, "search").expect("start feature");
    assert_eq!(started.current_branch.as_deref(), Some("feature/search"));
    assert!(started.on_feature_branch());
    commit_file(&repo, "search.txt", "feature work\n", "Feature work");

    // Advance main development branch and integrate it into the feature branch.
    repo.git(&["switch", &initial_branch]);
    commit_file(&repo, "main.txt", "upstream work\n", "Main branch work");
    repo.git(&["switch", "feature/search"]);

    let integrated = integrate_develop(&git(), root).expect("integrate develop");
    match integrated {
        FinishOutcome::Completed { state, .. } => {
            assert_eq!(state.current_branch.as_deref(), Some("feature/search"));
        }
        FinishOutcome::Conflicts { .. } => panic!("unexpected conflicts"),
    }
    assert!(root.join("main.txt").exists());
    assert!(root.join("search.txt").exists());

    // Full-only branches are rejected in Light mode.
    let err = start(&git(), root, FlowKind::Release, "1.0.0").unwrap_err();
    assert!(err.contains("Full mode"));
    let err = start_support(&git(), root, "1.x", None).unwrap_err();
    assert!(err.contains("Full mode"));

    // Finish feature merges into Main Development Branch and removes feature/search.
    let finished = finish(
        &git(),
        root,
        FlowKind::Feature,
        "feature/search",
        &FinishOptions::default(),
    )
    .expect("finish feature in light mode");
    match finished {
        FinishOutcome::Completed { state, .. } => {
            assert_eq!(
                state.current_branch.as_deref(),
                Some(initial_branch.as_str())
            );
            assert!(state.active_branches.is_empty());
        }
        FinishOutcome::Conflicts { .. } => panic!("unexpected conflicts"),
    }
}

#[test]
fn configure_full_mode_creates_develop_writes_local_config_and_starts_support_branch() {
    let repo = TempRepo::new();
    commit_file(&repo, "README.md", "hello\n", "Initial commit");
    repo.git(&["tag", "v1.0.0"]);
    let root = &repo.0;
    let initial_branch = repo.git(&["branch", "--show-current"]).trim().to_owned();

    let before = inspect(&git(), root).expect("inspect before configure");
    assert!(!before.initialized);
    assert_eq!(before.config.master, initial_branch);

    let config = GitFlowConfig {
        mode: GitFlowMode::Full,
        master: initial_branch.clone(),
        develop: "develop".into(),
        remote: String::new(),
        feature_prefix: "feature/".into(),
        release_prefix: "release/".into(),
        hotfix_prefix: "hotfix/".into(),
        support_prefix: "support/".into(),
        version_tag_prefix: "v".into(),
    };
    let after = configure(&git(), root, &config).expect("configure full git-flow");
    assert!(after.initialized);
    assert_eq!(after.config.mode, GitFlowMode::Full);
    assert!(after.has_master);
    assert!(after.has_develop);
    assert_eq!(after.config.support_prefix, "support/");
    assert!(after.support_bases.contains(&"v1.0.0".to_owned()));

    let with_support =
        start_support(&git(), root, "1.x", Some("v1.0.0")).expect("start support branch");
    assert_eq!(with_support.current_branch.as_deref(), Some("support/1.x"));
    assert!(with_support.has_active(FlowKind::Support));
}

#[test]
fn release_and_hotfix_merge_to_master_and_develop_with_tags() {
    let repo = TempRepo::new();
    commit_file(&repo, "app.txt", "v1\n", "Initial commit");
    let root = &repo.0;
    let master = repo.git(&["branch", "--show-current"]).trim().to_owned();

    configure(
        &git(),
        root,
        &GitFlowConfig {
            mode: GitFlowMode::Full,
            master: master.clone(),
            develop: "develop".into(),
            remote: String::new(),
            version_tag_prefix: "v".into(),
            ..GitFlowConfig::default()
        },
    )
    .expect("configure");

    start(&git(), root, FlowKind::Release, "1.0.0").expect("start release");
    commit_file(&repo, "release.txt", "1.0.0\n", "Prepare 1.0.0");
    let release_done = finish(
        &git(),
        root,
        FlowKind::Release,
        "release/1.0.0",
        &FinishOptions {
            delete_branch: true,
            create_tag: true,
            tag_name: None,
        },
    )
    .expect("finish release");
    assert!(matches!(release_done, FinishOutcome::Completed { .. }));
    let tags = repo.git(&["tag", "--list"]);
    assert!(tags.lines().any(|tag| tag == "v1.0.0"));

    start(&git(), root, FlowKind::Hotfix, "1.0.1").expect("start hotfix");
    commit_file(&repo, "hotfix.txt", "fix\n", "Fix critical bug");
    let hotfix_done = finish(
        &git(),
        root,
        FlowKind::Hotfix,
        "hotfix/1.0.1",
        &FinishOptions {
            delete_branch: false,
            create_tag: true,
            tag_name: Some("v1.0.1-hotfix".into()),
        },
    )
    .expect("finish hotfix");
    match hotfix_done {
        FinishOutcome::Completed { state, .. } => {
            assert_eq!(state.current_branch.as_deref(), Some("develop"));
            assert!(state
                .active_branches
                .iter()
                .any(|branch| branch.full_branch == "hotfix/1.0.1"));
        }
        FinishOutcome::Conflicts { .. } => panic!("unexpected conflicts"),
    }
    assert!(repo
        .git(&["tag", "--list"])
        .lines()
        .any(|tag| tag == "v1.0.1-hotfix"));
    repo.git(&["switch", &master]);
    assert!(root.join("release.txt").exists());
    assert!(root.join("hotfix.txt").exists());
}

#[test]
fn finish_reports_conflicts_and_leaves_merge_open_for_solver() {
    let repo = TempRepo::new();
    commit_file(&repo, "shared.txt", "base\n", "Initial commit");
    let root = &repo.0;
    let master = repo.git(&["branch", "--show-current"]).trim().to_owned();

    configure(
        &git(),
        root,
        &GitFlowConfig {
            mode: GitFlowMode::Full,
            master,
            develop: "develop".into(),
            ..GitFlowConfig::default()
        },
    )
    .expect("configure");

    start(&git(), root, FlowKind::Feature, "conflict").expect("start feature");
    commit_file(&repo, "shared.txt", "from feature\n", "Feature change");

    repo.git(&["switch", "develop"]);
    commit_file(&repo, "shared.txt", "from develop\n", "Develop change");

    let outcome = finish(
        &git(),
        root,
        FlowKind::Feature,
        "feature/conflict",
        &FinishOptions::default(),
    )
    .expect("finish should surface conflicts cleanly");
    match outcome {
        FinishOutcome::Conflicts { target_branch, .. } => {
            assert_eq!(target_branch, "develop");
        }
        FinishOutcome::Completed { .. } => panic!("expected merge conflicts"),
    }
    let snapshot = git::load(&git(), root).expect("load snapshot");
    assert_eq!(snapshot.sequencing, git::Sequencing::Merge);
    assert!(snapshot
        .changes
        .iter()
        .any(|change| change.kind == ChangeKind::Conflicted));
}

#[test]
fn finish_refuses_dirty_working_tree_and_existing_tag() {
    let repo = TempRepo::new();
    commit_file(&repo, "file.txt", "one\n", "Initial commit");
    let root = &repo.0;
    let master = repo.git(&["branch", "--show-current"]).trim().to_owned();

    configure(
        &git(),
        root,
        &GitFlowConfig {
            mode: GitFlowMode::Full,
            master,
            develop: "develop".into(),
            ..GitFlowConfig::default()
        },
    )
    .expect("configure");

    start(&git(), root, FlowKind::Release, "2.0.0").expect("start release");
    commit_file(&repo, "file.txt", "two\n", "Release commit");
    repo.git(&["tag", "2.0.0"]);

    let tag_err = finish(
        &git(),
        root,
        FlowKind::Release,
        "release/2.0.0",
        &FinishOptions::default(),
    )
    .unwrap_err();
    assert!(tag_err.contains("already exists"));

    repo.write("file.txt", "dirty\n");
    let dirty_err = finish(
        &git(),
        root,
        FlowKind::Release,
        "release/2.0.0",
        &FinishOptions {
            delete_branch: true,
            create_tag: false,
            tag_name: None,
        },
    )
    .unwrap_err();
    assert!(dirty_err.contains("Commit or stash"));
}
