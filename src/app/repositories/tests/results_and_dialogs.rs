use super::*;
use crate::{
    gitflow::{FlowBranch, FlowKind, GitFlowConfig, GitFlowState},
    lfs::{LfsAvailability, LfsLockEntry, LfsOverview, LfsTrackRule},
    models::{ChangeFile, ChangeKind, Repository},
    repository::{SearchResult, Settings, Worktree},
    submodules::{Submodule, SubmoduleStatus},
    subtree::{SubtreeContext, SubtreeInfo},
    test_support::TempRepo,
};
use std::collections::{BTreeSet, HashSet};

fn app_with_repo(path: &str) -> SannyGitApp {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = vec![Repository {
        name: "demo".into(),
        path: path.into(),
    }];
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app
}

#[test]
fn apply_repository_result_handles_all_result_variants_and_errors() {
    let repo = TempRepo::new();
    repo.write("a.txt", "hello\n");
    repo.git(&["add", "a.txt"]);
    repo.git(&["commit", "-m", "init"]);
    let path = repo.0.to_string_lossy().into_owned();
    let snap = || git::load(&SYSTEM_GIT, &repo.0);

    let mut app = app_with_repo(&path);

    // 1. WorktreeBranches
    app.apply_repository_result(ResultMessage::WorktreeBranches(Ok(vec![
        "feature/wt".into(),
        "main".into(),
    ])));
    assert_eq!(app.manager.dialog, Some(Dialog::AddWorktree));
    assert_eq!(app.manager.worktree_branch, "feature/wt");
    assert!(app.manager.destination.ends_with("-feature-wt"));

    // 2. CloneBranches
    app.manager.dialog = Some(Dialog::Clone);
    app.manager.clone_source = "https://github.com/org/my-repo.git".into();
    app.apply_repository_result(ResultMessage::CloneBranches {
        source: "https://github.com/org/my-repo.git".into(),
        result: Ok(vec!["main".into(), "dev".into()]),
    });
    assert_eq!(app.manager.clone_step, 1);
    assert_eq!(app.manager.clone_name, "my-repo");
    assert_eq!(app.manager.clone_options.branch, "main");

    // 3. Window & Editor results (Ok and Err)
    app.apply_repository_result(ResultMessage::Window(Ok(())));
    app.apply_repository_result(ResultMessage::Editor(Err("no editor".into())));
    assert_eq!(app.workspace.error.as_deref(), Some("no editor"));
    app.workspace.error = None;

    // 4. ToolOutput (cancelled, empty with fallback, non-empty, error)
    app.apply_repository_result(ResultMessage::ToolOutput {
        title_key: "tools.title",
        description_key: "tools.desc",
        empty_message: Some("tools.empty"),
        cancelled: true,
        result: Ok(String::new()),
    });
    assert!(app.dialogs.tool_output.is_none());

    app.apply_repository_result(ResultMessage::ToolOutput {
        title_key: "tools.title",
        description_key: "tools.desc",
        empty_message: Some("tools.empty"),
        cancelled: false,
        result: Ok("   ".into()),
    });
    assert!(app.dialogs.tool_output.is_some());

    app.apply_repository_result(ResultMessage::ToolOutput {
        title_key: "tools.title",
        description_key: "tools.desc",
        empty_message: None,
        cancelled: false,
        result: Ok("some output".into()),
    });
    assert!(app.dialogs.tool_output.is_some());

    app.apply_repository_result(ResultMessage::ToolOutput {
        title_key: "tools.title",
        description_key: "tools.desc",
        empty_message: None,
        cancelled: false,
        result: Err("tool crashed".into()),
    });
    assert!(app.dialogs.tool_output.is_none());
    assert_eq!(app.workspace.error.as_deref(), Some("tool crashed"));
    app.workspace.error = None;

    // 5. ToolMutation (Ok + Err snapshot)
    app.apply_repository_result(ResultMessage::ToolMutation {
        status: "Ready",
        result: Ok(()),
        snapshot: snap(),
    });
    app.apply_repository_result(ResultMessage::ToolMutation {
        status: "Ready",
        result: Ok(()),
        snapshot: Err("bad snapshot".into()),
    });
    assert!(!app.view_is_current());
    app.set_view_current(true);
    app.workspace.error = None;

    // 6. Open & Cloned
    app.apply_repository_result(ResultMessage::Open {
        group: None,
        result: snap(),
    });
    assert_eq!(app.workspace.status, "Repository opened");

    app.manager.dialog = Some(Dialog::Clone);
    app.manager.pending_clone_path = Some("/clones/demo".into());
    app.apply_repository_result(ResultMessage::Cloned {
        parent: path.clone(),
        group: None,
        result: Err("clone failed".into()),
    });
    assert_eq!(
        app.manager.clone_retry_error.as_deref(),
        Some("clone failed")
    );
    assert!(app.manager.pending_clone_path.is_none());
    app.workspace.error = None;

    app.manager.pending_clone_path = Some("/clones/demo".into());
    app.apply_repository_result(ResultMessage::Cloned {
        parent: path.clone(),
        group: None,
        result: snap(),
    });
    assert!(app.manager.dialog.is_none());
    assert!(app.manager.pending_clone_path.is_none());

    // 7. Search (limited = false & limited = true)
    for limited in [false, true] {
        app.apply_repository_result(ResultMessage::Search(Ok(SearchResult {
            repositories: vec![Repository {
                name: "r1".into(),
                path: path.clone(),
            }],
            skipped: 2,
            limited,
        })));
        assert_eq!(app.manager.found.len(), 1);
    }

    // 8. Worktrees & Prune
    app.apply_repository_result(ResultMessage::Worktrees {
        result: Ok(vec![Worktree {
            path: path.clone(),
            branch: Some("main".into()),
            main: true,
            locked: false,
            prunable: false,
            bare: false,
        }]),
        snapshot: Some(snap()),
    });
    assert_eq!(app.workspace.status, "Worktrees updated");
    app.apply_repository_result(ResultMessage::Prune(Ok("Nothing to prune".into())));
    assert_eq!(
        app.manager.prune_preview.as_deref(),
        Some("Nothing to prune")
    );

    // 9. Submodules
    app.manager.submodule_url = "https://example.com/sub.git".into();
    app.apply_repository_result(ResultMessage::Submodules {
        result: Ok(vec![Submodule {
            path: "libs/sub".into(),
            commit: "1234567".into(),
            describe: None,
            url: Some("https://example.com/sub.git".into()),
            branch: Some("main".into()),
            status: SubmoduleStatus::Clean,
        }]),
        snapshot: Some(snap()),
        status: Some("Submodule added"),
        clear_form: true,
    });
    assert!(app.manager.submodule_url.is_empty());
    assert_eq!(app.manager.selected_submodule.as_deref(), Some("libs/sub"));

    // 10. Subtrees & SubtreeCompleted
    app.manager.subtree_form.kind = SubtreeDialogKind::Push;
    app.manager.subtree_form.prefix.clear();
    app.manager.subtree_form.repository.clear();
    app.apply_repository_result(ResultMessage::Subtrees(Ok(SubtreeContext {
        subtrees: vec![SubtreeInfo {
            prefix: "vendor/lib".into(),
            last_split: Some("abcdef1".into()),
        }],
        remotes: vec!["origin".into()],
        branches: vec!["main".into()],
    })));
    assert_eq!(app.manager.subtree_form.prefix, "vendor/lib");
    assert_eq!(app.manager.subtree_form.repository, "origin");

    app.apply_repository_result(ResultMessage::SubtreeCompleted {
        result: Ok("Subtree pushed".into()),
        snapshot: snap(),
    });
    assert_eq!(app.workspace.status, "Subtree pushed");

    // 11. LFS overview, lock/unlock, prune preview & pruned
    app.manager.lfs_pattern_input = "*.bin".into();
    app.apply_repository_result(ResultMessage::Lfs {
        result: Ok(LfsOverview {
            installed: true,
            version: Some("git-lfs/3.5.0".into()),
            repo_configured: true,
            tracked_patterns: vec![LfsTrackRule {
                pattern: "*.bin".into(),
                source: ".gitattributes".into(),
                lockable: true,
            }],
            locks: vec![LfsLockEntry {
                id: "1".into(),
                path: "assets/logo.bin".into(),
                owner: "alice".into(),
                locked_at: "2026-12-16".into(),
            }],
            ..Default::default()
        }),
        snapshot: Some(snap()),
        status: Some("LFS tracked"),
        clear_input: true,
    });
    assert!(app.manager.lfs_pattern_input.is_empty());
    assert_eq!(app.manager.selected_lfs_pattern.as_deref(), Some("*.bin"));

    for (locked, count) in [(true, 1), (true, 3), (false, 1), (false, 2)] {
        app.apply_repository_result(ResultMessage::LfsLock {
            result: Ok(count),
            locked,
            availability: Some(LfsAvailability {
                cli_installed: true,
                repo_configured: true,
                locked_paths: HashSet::new(),
                tracked_patterns: Vec::new(),
            }),
            snapshot: None,
        });
    }
    app.apply_repository_result(ResultMessage::LfsPrunePreview(Ok("0 objects".into())));
    app.apply_repository_result(ResultMessage::LfsPruned(Ok("Pruned".into())));
    assert_eq!(app.workspace.status, "Git LFS objects pruned");

    // 12. GitFlow (uninitialized Overview -> Configure, and initialized with active branches)
    app.manager.dialog = Some(Dialog::GitFlow(GitFlowDialogKind::Overview));
    app.apply_repository_result(ResultMessage::GitFlow {
        result: Ok(Box::new(GitFlowState {
            initialized: false,
            config: GitFlowConfig::default(),
            ..Default::default()
        })),
        snapshot: None,
        status: None,
        clear_inputs: false,
    });
    assert_eq!(
        app.manager.dialog,
        Some(Dialog::GitFlow(GitFlowDialogKind::Configure))
    );

    app.manager.dialog = Some(Dialog::GitFlow(GitFlowDialogKind::Finish(
        FlowKind::Feature,
    )));
    app.manager.gitflow_start_name = "demo".into();
    app.apply_repository_result(ResultMessage::GitFlow {
        result: Ok(Box::new(GitFlowState {
            initialized: true,
            config: GitFlowConfig::default(),
            active_branches: vec![FlowBranch {
                kind: FlowKind::Feature,
                short_name: "demo".into(),
                full_branch: "feature/demo".into(),
                current: true,
            }],
            ..Default::default()
        })),
        snapshot: Some(snap()),
        status: Some("GitFlow finished".into()),
        clear_inputs: true,
    });
    assert!(app.manager.gitflow_start_name.is_empty());
    assert_eq!(app.workspace.status, "GitFlow finished");

    // 13. Settings (loaded & saved) + keep_generation_status
    app.workspace.commit.generating_message = true;
    app.apply_repository_result(ResultMessage::Settings {
        result: Ok(Settings::default()),
        saved: true,
    });
    assert_eq!(app.workspace.status, "Generating commit message…");

    // LFS & GitFlow dialog openers on the same repo (avoids second TempRepo).
    let mut app = app_with_repo(&path);

    // Populate LFS availability so blockers pass.
    app.manager.lfs_availability = Some((
        path.clone(),
        LfsAvailability {
            cli_installed: true,
            repo_configured: true,
            locked_paths: HashSet::from(["assets/locked.png".into()]),
            tracked_patterns: Vec::new(),
        },
    ));
    app.workspace.changes = vec![
        ChangeFile {
            path: "assets/a.png".into(),
            original_path: None,
            kind: ChangeKind::Modified,
            conflict_status: None,
            staged: false,
            unstaged: true,
            diff: String::new(),
        },
        ChangeFile {
            path: "assets/locked.png".into(),
            original_path: None,
            kind: ChangeKind::Modified,
            conflict_status: None,
            staged: false,
            unstaged: true,
            diff: String::new(),
        },
    ];
    app.workspace.selection.paths = BTreeSet::from(["assets/a.png".into()]);

    app.open_lfs_install_dialog();
    assert_eq!(
        app.manager.dialog,
        Some(Dialog::Lfs(LfsDialogKind::Install))
    );
    app.tasks.worker = None;

    app.open_lfs_track_dialog();
    assert_eq!(app.manager.dialog, Some(Dialog::Lfs(LfsDialogKind::Track)));
    assert_eq!(app.manager.lfs_track_mode, LfsTrackMode::Extension);
    assert_eq!(app.manager.lfs_pattern_input, "*.png");
    app.tasks.worker = None;

    app.open_lfs_prune_dialog();
    assert_eq!(app.manager.dialog, Some(Dialog::Lfs(LfsDialogKind::Prune)));
    app.tasks.worker = None;

    // GitFlow dialog with cached uninitialized state switches Overview -> Configure.
    app.manager.gitflow_availability = Some((
        path.clone(),
        GitFlowState {
            initialized: false,
            config: GitFlowConfig::default(),
            ..Default::default()
        },
    ));
    app.open_git_flow_dialog(GitFlowDialogKind::Overview);
    assert_eq!(
        app.manager.dialog,
        Some(Dialog::GitFlow(GitFlowDialogKind::Configure))
    );
    assert!(app.manager.gitflow_loaded);
    app.tasks.worker = None;

    // GitFlow dialog with cached initialized state selects active branch.
    app.manager.gitflow_availability = Some((
        path.clone(),
        GitFlowState {
            initialized: true,
            config: GitFlowConfig::default(),
            active_branches: vec![FlowBranch {
                kind: FlowKind::Feature,
                short_name: "x".into(),
                full_branch: "feature/x".into(),
                current: true,
            }],
            ..Default::default()
        },
    ));
    app.open_git_flow_dialog(GitFlowDialogKind::Finish(FlowKind::Feature));
    assert_eq!(
        app.manager.gitflow_selected_branch.as_deref(),
        Some("feature/x")
    );

    // Exercise execute_job directly across read-only and validation jobs on the same TempRepo.
    let make_ctx = || super::job_runner::JobContext {
        root: Some(repo.0.clone()),
        repository_path: path.clone(),
        diff_tool: crate::preferences::ExternalTool::default_diff(),
        merge_tool: crate::preferences::ExternalTool::default_merge(),
        edit_tool: crate::preferences::ExternalTool::default_edit(),
        repaint: None,
        cancel: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        clone_progress: None,
    };
    let jobs = vec![
        Job::GitVersion,
        Job::GitLfsVersion,
        Job::GitConfig,
        Job::VerifyDatabase,
        Job::ListWorktrees,
        Job::PrepareAddWorktree,
        Job::PreviewPrune,
        Job::ListSubmodules,
        Job::InspectSubtrees,
        Job::InspectLfs,
        Job::InspectGitFlow,
        Job::LoadSettings,
        Job::Search {
            root: path.clone(),
            depth: 1,
        },
        Job::ExternalDiff(crate::external_tools::DiffTarget {
            path: "a.txt".into(),
            original_path: None,
            kind: ChangeKind::Modified,
        }),
        Job::ExternalMerge("a.txt".into()),
        Job::SetExecutableFlag {
            paths: vec!["a.txt".into()],
            executable: true,
        },
        Job::ApplyPatch(repo.0.join("missing.patch")),
        Job::PreviewLfsPrune { recent: false },
        Job::Reveal(repo.0.join("missing-dir").to_string_lossy().into_owned()),
        Job::OpenInTerminal(repo.0.join("missing-dir").to_string_lossy().into_owned()),
        Job::OpenInGitShell(repo.0.join("missing-dir").to_string_lossy().into_owned()),
        Job::OpenFile(repo.0.join("missing-file")),
        Job::EditFile(repo.0.join("missing-file")),
        Job::RevealFile(repo.0.join("missing-dir").join("missing-file")),
        Job::AddOrCreate {
            path: repo.0.to_string_lossy().into_owned(),
            group: None,
        },
        Job::InspectClone {
            source: repo.0.to_string_lossy().into_owned(),
            disable_ssl_verify: false,
            trusted_ssl_ca: None,
        },
        Job::AddWorktree {
            destination: repo.0.join("wt-bad").to_string_lossy().into_owned(),
            branch: "nonexistent-branch".into(),
            new_branch: false,
        },
        Job::RemoveWorktree(repo.0.join("wt-missing").to_string_lossy().into_owned()),
        Job::Prune,
        Job::SubtreeWorkflow(super::SubtreeForm::default()),
        Job::TrackLfs {
            patterns: vec![],
            options: crate::lfs::TrackOptions::default(),
        },
        Job::UntrackLfsPattern(String::new()),
        Job::LockLfs(vec![]),
        Job::UnlockLfs {
            paths: vec![],
            force: false,
        },
        Job::ConfigureGitFlow(GitFlowConfig::default()),
        Job::StartGitFlow {
            kind: FlowKind::Feature,
            name: String::new(),
        },
        Job::StartGitFlowSupport {
            name: String::new(),
            base_ref: String::new(),
        },
        Job::IntegrateGitFlowDevelop,
        Job::FinishGitFlow {
            kind: FlowKind::Feature,
            branch: "feature/none".into(),
            options: crate::gitflow::FinishOptions::default(),
        },
        Job::SaveSettings(Settings::default()),
    ];
    for job in jobs {
        let msg = super::job_runner::execute_job(&SYSTEM_GIT, job, make_ctx());
        let _ = msg;
    }
}
