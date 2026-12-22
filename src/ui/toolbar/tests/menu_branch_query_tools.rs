#[test]
fn branch_menu_matches_smartgit_structure_and_enables_actions_by_context() {
    use crate::app::{
        ref_management::{BranchAction, Kind},
        SannyGitApp,
    };
    use crate::git::Sequencing;
    use crate::menu::{MenuAction, MENUS};
    use crate::models::{BranchRef, ChangeFile, ChangeKind, Commit, RefKind};
    use crate::theme::ThemeChoice;
    use eframe::egui::Context;

    let branch_menu = MENUS
        .iter()
        .find(|menu| menu.title_key == "menu_title.branch")
        .expect("Branch menu");
    let top_actions: Vec<_> = branch_menu
        .items
        .iter()
        .filter_map(|item| item.action)
        .collect();
    assert_eq!(
        top_actions,
        vec![
            MenuAction::SwitchBranch,
            MenuAction::Merge,
            MenuAction::CherryPick,
            MenuAction::Revert,
            MenuAction::FastForwardMerge,
            MenuAction::ContinueSequence,
            MenuAction::AbortSequence,
            MenuAction::CreateBranch,
            MenuAction::AddTag,
            MenuAction::RenameBranch,
            MenuAction::DeleteBranch,
            MenuAction::ModifyCommit,
            MenuAction::SplitCommit,
            MenuAction::SquashCommits,
            MenuAction::EditCommitMessage,
            MenuAction::EditCommitAuthor,
            MenuAction::RebaseInteractiveFrom,
            MenuAction::SetTrackedBranch,
            MenuAction::StopTracking,
        ]
    );
    let submenus: Vec<_> = branch_menu
        .items
        .iter()
        .filter(|item| !item.children.is_empty())
        .map(|item| item.label_key)
        .collect();
    assert_eq!(
        submenus,
        vec!["menu.git_flow", "menu.rebase", "menu.bisect"]
    );
    let rebase_menu = branch_menu
        .items
        .iter()
        .find(|item| item.label_key == "menu.rebase")
        .expect("Rebase submenu");
    assert_eq!(
        rebase_menu
            .children
            .iter()
            .filter_map(|item| item.action)
            .collect::<Vec<_>>(),
        vec![MenuAction::Rebase, MenuAction::RebaseToHead]
    );
    let bisect_menu = branch_menu
        .items
        .iter()
        .find(|item| item.label_key == "menu.bisect")
        .expect("Bisect submenu");
    assert_eq!(
        bisect_menu
            .children
            .iter()
            .filter_map(|item| item.action)
            .collect::<Vec<_>>(),
        vec![
            MenuAction::BisectStart,
            MenuAction::BisectGood,
            MenuAction::BisectBad,
            MenuAction::BisectReset,
        ]
    );
    let pending_keys: Vec<_> = branch_menu
        .items
        .iter()
        .filter(|item| !item.separator && item.action.is_none() && item.children.is_empty())
        .map(|item| item.label_key)
        .collect();
    assert!(
        pending_keys.is_empty(),
        "unexpected pending branch items: {pending_keys:?}"
    );

    let empty = SannyGitApp::with_theme(ThemeChoice::Light);
    for action in [
        MenuAction::SwitchBranch,
        MenuAction::Merge,
        MenuAction::CherryPick,
        MenuAction::Revert,
        MenuAction::Rebase,
        MenuAction::RebaseToHead,
        MenuAction::BisectStart,
        MenuAction::BisectGood,
        MenuAction::BisectBad,
        MenuAction::BisectReset,
        MenuAction::FastForwardMerge,
        MenuAction::ContinueSequence,
        MenuAction::AbortSequence,
        MenuAction::CreateBranch,
        MenuAction::AddTag,
        MenuAction::RenameBranch,
        MenuAction::DeleteBranch,
        MenuAction::ModifyCommit,
        MenuAction::SplitCommit,
        MenuAction::SquashCommits,
        MenuAction::EditCommitMessage,
        MenuAction::EditCommitAuthor,
        MenuAction::RebaseInteractiveFrom,
        MenuAction::SetTrackedBranch,
        MenuAction::StopTracking,
    ] {
        assert!(
            !empty.menu_action_enabled(action),
            "{action:?} must be disabled with no open repository"
        );
    }

    let head = "0123456789abcdef0123456789abcdef01234567";
    let other = "fedcba9876543210fedcba9876543210fedcba98";
    let setup_app = || {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.repository_list.repositories = crate::mock_data::repositories();
        app.repository_list.selected_repository = 0;
        app.set_view_current(true);
        app.branches.current = true;
        app.branches.branch_head_exists = true;
        app.branches.head_commit = head.into();
        app.branches.current_branch = "main".into();
        app.branches.entries = vec![
            BranchRef {
                created_unix: 0,
                name: "main".into(),
                full_name: "refs/heads/main".into(),
                hash: head.into(),
                upstream: Some("origin/main".into()),
                upstream_remote: Some("origin".into()),
                upstream_delta: None,
                upstream_gone: false,
                kind: RefKind::Local,
                current: true,
                worktree_path: None,
                tag_subject: None,
            },
            BranchRef {
                created_unix: 0,
                name: "feature".into(),
                full_name: "refs/heads/feature".into(),
                hash: other.into(),
                upstream: None,
                upstream_remote: None,
                upstream_delta: None,
                upstream_gone: false,
                kind: RefKind::Local,
                current: false,
                worktree_path: None,
                tag_subject: None,
            },
            BranchRef {
                created_unix: 0,
                name: "origin/main".into(),
                full_name: "refs/remotes/origin/main".into(),
                hash: head.into(),
                upstream: None,
                upstream_remote: None,
                upstream_delta: None,
                upstream_gone: false,
                kind: RefKind::Remote,
                current: false,
                worktree_path: None,
                tag_subject: None,
            },
            BranchRef {
                created_unix: 0,
                name: "v1.0".into(),
                full_name: "refs/tags/v1.0".into(),
                hash: other.into(),
                upstream: None,
                upstream_remote: None,
                upstream_delta: None,
                upstream_gone: false,
                kind: RefKind::Tag,
                current: false,
                worktree_path: None,
                tag_subject: None,
            },
        ];
        app.branches.selected_branch = "refs/heads/main".into();
        app
    };
    let ctx = Context::default();

    // Current tracked branch selected: Merge/Rebase/AddBranch/AddTag/Rename/Tracking enabled;
    // Check Out, Fast-Forward, Delete, Cherry-Pick, Revert, Continue, Abort disabled.
    let mut app = setup_app();
    assert!(!app.menu_action_enabled(MenuAction::SwitchBranch));
    assert!(app.menu_action_enabled(MenuAction::Merge));
    assert!(app.menu_action_enabled(MenuAction::Rebase));
    assert!(!app.menu_action_enabled(MenuAction::CherryPick));
    assert!(!app.menu_action_enabled(MenuAction::Revert));
    assert!(!app.menu_action_enabled(MenuAction::FastForwardMerge));
    assert!(!app.menu_action_enabled(MenuAction::ContinueSequence));
    assert!(!app.menu_action_enabled(MenuAction::AbortSequence));
    assert!(app.menu_action_enabled(MenuAction::CreateBranch));
    assert!(app.menu_action_enabled(MenuAction::AddTag));
    assert!(app.menu_action_enabled(MenuAction::RenameBranch));
    assert!(!app.menu_action_enabled(MenuAction::DeleteBranch));
    assert!(app.menu_action_enabled(MenuAction::SetTrackedBranch));
    assert!(app.menu_action_enabled(MenuAction::StopTracking));
    assert!(!app.menu_action_enabled(MenuAction::EditCommitMessage));

    app.handle_menu_action(MenuAction::AddTag, &ctx);
    assert!(app.branches.tag_dialog_open);

    // Tracking dialogs open for tracked local branch.
    let mut app = setup_app();
    app.handle_menu_action(MenuAction::SetTrackedBranch, &ctx);
    assert!(matches!(
        app.branches.ref_dialog.as_ref().map(|d| &d.kind),
        Some(Kind::Branch {
            action: BranchAction::SetTracking { .. },
            ..
        })
    ));
    let mut app = setup_app();
    app.handle_menu_action(MenuAction::StopTracking, &ctx);
    assert!(matches!(
        app.branches.ref_dialog.as_ref().map(|d| &d.kind),
        Some(Kind::Branch {
            action: BranchAction::StopTracking,
            ..
        })
    ));

    // Non-current untracked local branch selected: Check Out, Fast-Forward, Delete enabled; StopTracking disabled.
    let mut app = setup_app();
    app.branches.selected_branch = "refs/heads/feature".into();
    assert!(app.menu_action_enabled(MenuAction::SwitchBranch));
    assert!(app.menu_action_enabled(MenuAction::FastForwardMerge));
    assert!(app.menu_action_enabled(MenuAction::DeleteBranch));
    assert!(app.menu_action_enabled(MenuAction::SetTrackedBranch));
    assert!(!app.menu_action_enabled(MenuAction::StopTracking));
    app.handle_menu_action(MenuAction::FastForwardMerge, &ctx);
    assert!(app
        .dialogs
        .merge_dialog
        .as_ref()
        .is_some_and(|d| d.fast_forward_only && d.tag.as_deref() == Some("refs/heads/feature")));

    // Remote branch & tag deletion route through Branch -> Delete...
    let mut app = setup_app();
    app.branches.selected_branch = "refs/remotes/origin/main".into();
    assert!(app.menu_action_enabled(MenuAction::DeleteBranch));
    assert!(!app.menu_action_enabled(MenuAction::RenameBranch));
    assert!(!app.menu_action_enabled(MenuAction::SetTrackedBranch));
    app.handle_menu_action(MenuAction::DeleteBranch, &ctx);
    assert!(matches!(
        app.branches.ref_dialog.as_ref().map(|d| &d.kind),
        Some(Kind::Branch {
            action: BranchAction::Delete { .. },
            ..
        })
    ));

    let mut app = setup_app();
    app.branches.selected_branch = "refs/tags/v1.0".into();
    assert!(app.menu_action_enabled(MenuAction::DeleteBranch));
    app.handle_menu_action(MenuAction::DeleteBranch, &ctx);
    assert!(matches!(
        app.branches.ref_dialog.as_ref().map(|d| &d.kind),
        Some(Kind::DeleteTag { .. })
    ));

    // Selected non-HEAD history commit enables Cherry-Pick, Revert, and Check Out.
    let mut app = setup_app();
    app.workspace.history.commits.push(Commit::new(
        "Other commit",
        "Alice",
        "alice@example.com",
        "2026-12-02",
        other,
        vec![],
        0,
    ));
    app.workspace.history.selected_commit = Some(other.into());
    assert!(app.menu_action_enabled(MenuAction::CherryPick));
    assert!(app.menu_action_enabled(MenuAction::Revert));
    assert!(app.menu_action_enabled(MenuAction::SwitchBranch));
    assert!(app.menu_action_enabled(MenuAction::EditCommitMessage));

    // Sequencing state disables Merge/Rebase/CherryPick/Revert/Edit message and enables Continue/Abort.
    let mut app = setup_app();
    app.workspace.history.commits.push(Commit::new(
        "Head",
        "Alice",
        "alice@example.com",
        "2026-12-02",
        head,
        vec![],
        0,
    ));
    app.workspace.history.selected_commit = Some(head.into());
    assert!(app.menu_action_enabled(MenuAction::EditCommitMessage));
    app.workspace.merging = true;
    app.workspace.sequencing = Sequencing::Rebase;
    assert!(!app.menu_action_enabled(MenuAction::Merge));
    assert!(!app.menu_action_enabled(MenuAction::Rebase));
    assert!(!app.menu_action_enabled(MenuAction::EditCommitMessage));
    assert!(app.menu_action_enabled(MenuAction::ContinueSequence));
    assert!(app.menu_action_enabled(MenuAction::AbortSequence));
    app.workspace.changes.push(ChangeFile {
        path: "conflict.rs".into(),
        original_path: None,
        kind: ChangeKind::Conflicted,
        conflict_status: None,
        staged: false,
        unstaged: true,
        diff: String::new(),
    });
    assert!(!app.menu_action_enabled(MenuAction::ContinueSequence));
    assert!(app.menu_action_enabled(MenuAction::AbortSequence));
    app.handle_menu_action(MenuAction::AbortSequence, &ctx);
    assert!(app.dialogs.abort_merge_dialog.is_some());
}

#[test]
fn query_menu_matches_smartgit_structure_and_enables_actions_by_context() {
    use crate::app::SannyGitApp;
    use crate::menu::{MenuAction, MENUS};
    use crate::models::{BranchRef, ChangeFile, ChangeKind, Commit, RefKind};
    use crate::theme::ThemeChoice;
    use eframe::egui::Context;

    let query = MENUS
        .iter()
        .find(|menu| menu.title_key == "menu_title.query")
        .expect("Query menu exists");
    assert_eq!(
        query
            .items
            .iter()
            .map(|item| (item.separator, item.label_key, item.action))
            .collect::<Vec<_>>(),
        vec![
            (false, "query.open", Some(MenuAction::QueryOpen)),
            (false, "query.show_changes", Some(MenuAction::ShowChanges)),
            (
                false,
                "query.conflict_solver",
                Some(MenuAction::QueryConflictSolver),
            ),
            (true, "", None),
            (false, "query.log", Some(MenuAction::ReloadHistory)),
            (false, "query.blame", Some(MenuAction::Blame)),
            (false, "query.investigate", Some(MenuAction::Investigate)),
        ]
    );

    let head = "1111111111111111111111111111111111111111";
    let setup_app = || {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.repository_list.repositories = crate::mock_data::repositories();
        app.repository_list.selected_repository = 0;
        app.set_view_current(true);
        app.branches.entries = vec![
            BranchRef {
                created_unix: 0,
                name: "main".into(),
                full_name: "refs/heads/main".into(),
                hash: head.into(),
                upstream: None,
                upstream_remote: None,
                upstream_delta: None,
                upstream_gone: false,
                kind: RefKind::Local,
                current: true,
                worktree_path: None,
                tag_subject: None,
            },
            BranchRef {
                created_unix: 0,
                name: "v1.0".into(),
                full_name: "refs/tags/v1.0".into(),
                hash: head.into(),
                upstream: None,
                upstream_remote: None,
                upstream_delta: None,
                upstream_gone: false,
                kind: RefKind::Tag,
                current: false,
                worktree_path: None,
                tag_subject: None,
            },
        ];
        app.branches.selected_branch = "refs/heads/main".into();
        app.workspace.history.commits = vec![Commit::new(
            "Initial commit",
            "Alice",
            "alice@example.com",
            "2026-12-02",
            head,
            vec![],
            0,
        )];
        app
    };
    let ctx = Context::default();

    // Clean working tree with no commit selected: Open, Show Changes, Conflict Solver disabled; Log enabled.
    let mut app = setup_app();
    assert!(!app.menu_action_enabled(MenuAction::QueryOpen));
    assert!(!app.menu_action_enabled(MenuAction::ShowChanges));
    assert!(!app.menu_action_enabled(MenuAction::QueryConflictSolver));
    assert!(!app.menu_action_enabled(MenuAction::Blame));
    assert!(!app.menu_action_enabled(MenuAction::Investigate));
    assert!(app.menu_action_enabled(MenuAction::ReloadHistory));

    // Selected tag opens ref log via Query -> Log.
    app.branches.selected_branch = "refs/tags/v1.0".into();
    app.handle_menu_action(MenuAction::ReloadHistory, &ctx);
    assert_eq!(
        app.workspace
            .tag_log
            .as_ref()
            .and_then(|view| view.tag.as_deref()),
        Some("refs/tags/v1.0")
    );
    assert!(app.history_window().commit_details_open);

    // Selected history commit enables Show Changes and opens commit details.
    let mut app = setup_app();
    app.workspace.history.selected_commit = Some(head.into());
    assert!(app.menu_action_enabled(MenuAction::ShowChanges));
    app.handle_menu_action(MenuAction::ShowChanges, &ctx);
    assert!(app.workspace.history.commit_details_open);

    // Modified file enables Open, Show Changes, and file Log; disables Conflict Solver.
    let mut app = setup_app();
    app.workspace.changes = vec![ChangeFile {
        path: "src/lib.rs".into(),
        original_path: None,
        kind: ChangeKind::Modified,
        conflict_status: None,
        staged: false,
        unstaged: true,
        diff: String::new(),
    }];
    app.workspace.selection.paths.insert("src/lib.rs".into());
    app.workspace.selection.active = usize::MAX;
    assert!(app.menu_action_enabled(MenuAction::QueryOpen));
    assert!(app.menu_action_enabled(MenuAction::ShowChanges));
    assert!(app.menu_action_enabled(MenuAction::Blame));
    assert!(app.menu_action_enabled(MenuAction::Investigate));
    assert!(!app.menu_action_enabled(MenuAction::QueryConflictSolver));
    app.handle_menu_action(MenuAction::Blame, &ctx);
    assert_eq!(
        app.dialogs.blame.as_ref().map(|w| w.path.as_str()),
        Some("src/lib.rs")
    );
    app.handle_menu_action(MenuAction::Investigate, &ctx);
    assert_eq!(
        app.dialogs.investigate.as_ref().map(|w| w.path.as_str()),
        Some("src/lib.rs")
    );
    app.handle_menu_action(MenuAction::ShowChanges, &ctx);
    assert_eq!(app.workspace.selection.active, 0);
    app.handle_menu_action(MenuAction::ReloadHistory, &ctx);
    assert_eq!(
        app.workspace
            .tag_log
            .as_ref()
            .and_then(|view| view.tag.as_deref()),
        Some("file:src/lib.rs")
    );

    // Deleted file disables Open, keeps Show Changes enabled.
    let mut app = setup_app();
    app.workspace.changes = vec![ChangeFile {
        path: "removed.rs".into(),
        original_path: None,
        kind: ChangeKind::Deleted,
        conflict_status: None,
        staged: false,
        unstaged: true,
        diff: String::new(),
    }];
    app.workspace.selection.active = 0;
    assert!(!app.menu_action_enabled(MenuAction::QueryOpen));
    assert!(app.menu_action_enabled(MenuAction::ShowChanges));

    // Conflicted file enables Conflict Solver; busy message generation disables Conflict Solver while keeping reads enabled.
    let mut app = setup_app();
    app.workspace.changes = vec![ChangeFile {
        path: "conflict.rs".into(),
        original_path: None,
        kind: ChangeKind::Conflicted,
        conflict_status: None,
        staged: false,
        unstaged: true,
        diff: String::new(),
    }];
    app.workspace.selection.active = 0;
    assert!(app.menu_action_enabled(MenuAction::QueryConflictSolver));
    app.workspace.commit.generating_message = true;
    assert!(!app.menu_action_enabled(MenuAction::QueryConflictSolver));
    assert!(app.menu_action_enabled(MenuAction::QueryOpen));
    assert!(app.menu_action_enabled(MenuAction::ShowChanges));
    assert!(app.menu_action_enabled(MenuAction::ReloadHistory));

    // No open repository disables all Query actions.
    let empty = SannyGitApp::with_theme(ThemeChoice::Light);
    assert!(!empty.menu_action_enabled(MenuAction::QueryOpen));
    assert!(!empty.menu_action_enabled(MenuAction::ShowChanges));
    assert!(!empty.menu_action_enabled(MenuAction::QueryConflictSolver));
    assert!(!empty.menu_action_enabled(MenuAction::ReloadHistory));
}

#[test]
fn tools_menu_matches_smartgit_structure_and_enables_actions_by_context() {
    use crate::app::SannyGitApp;
    use crate::menu::{MenuAction, MENUS, OPEN_IN_FILE_MANAGER_LABEL_KEY, REVEAL_LABEL_KEY};
    use crate::models::{ChangeFile, ChangeKind, Commit, Repository};
    use crate::theme::ThemeChoice;
    use std::path::PathBuf;

    let tools = MENUS
        .iter()
        .find(|menu| menu.title_key == "menu_title.tools")
        .expect("Tools menu exists");
    assert_eq!(
        tools
            .items
            .iter()
            .map(|item| (item.separator, item.label_key, item.action))
            .collect::<Vec<_>>(),
        vec![
            (false, "tools.open_file", Some(MenuAction::ToolsOpenFile)),
            (
                false,
                OPEN_IN_FILE_MANAGER_LABEL_KEY,
                Some(MenuAction::OpenInFileManager),
            ),
            (
                false,
                "tools.open_in_terminal",
                Some(MenuAction::OpenInTerminal),
            ),
            (
                false,
                "tools.open_in_vscode",
                Some(MenuAction::OpenInVsCode),
            ),
            (
                false,
                REVEAL_LABEL_KEY,
                Some(MenuAction::RevealInFileManager),
            ),
            (false, "tools.edit", Some(MenuAction::ToolsEdit)),
            (
                false,
                "tools.open_in_git_shell",
                Some(MenuAction::OpenInGitShell),
            ),
            (
                false,
                "tools.set_executable_flag",
                Some(MenuAction::SetExecutableFlag),
            ),
            (
                false,
                "tools.unset_executable_flag",
                Some(MenuAction::UnsetExecutableFlag),
            ),
            (false, "tools.format_patch", Some(MenuAction::FormatPatch)),
            (false, "tools.apply_patch", Some(MenuAction::ApplyPatch)),
            (
                false,
                "tools.verify_database",
                Some(MenuAction::VerifyDatabase),
            ),
            (
                false,
                "tools.fast_forward_merge",
                Some(MenuAction::FastForwardMerge),
            ),
            (false, "tools.git_version", Some(MenuAction::GitVersion)),
            (
                false,
                "tools.git_lfs_version",
                Some(MenuAction::GitLfsVersion),
            ),
            (false, "tools.git_config", Some(MenuAction::GitConfig)),
        ]
    );
    let open_in_shortcut = crate::shortcuts::catalog()
        .iter()
        .find(|command| command.id == "tools.open_in_file_manager")
        .expect("tools.open_in_file_manager shortcut exists");
    assert_eq!(
        open_in_shortcut.label(),
        crate::i18n::tr_key(OPEN_IN_FILE_MANAGER_LABEL_KEY)
    );
    let reveal_shortcut = crate::shortcuts::catalog()
        .iter()
        .find(|command| command.id == "tools.reveal")
        .expect("tools.reveal shortcut exists");
    assert_eq!(
        reveal_shortcut.label(),
        crate::i18n::tr_key(REVEAL_LABEL_KEY)
    );

    let root =
        std::env::temp_dir().join(format!("sannygit-tools-menu-test-{}", std::process::id()));
    let nested = root.join("src");
    std::fs::create_dir_all(&nested).expect("create temp nested dir");
    let file = nested.join("lib.rs");
    std::fs::write(&file, "fn main() {}\n").expect("write temp file");
    let root_str = root.to_string_lossy().into_owned();

    let setup_app = || {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.repository_list.repositories = vec![Repository {
            name: "demo".into(),
            path: root_str.clone(),
        }];
        app.repository_list.selected_repository = 0;
        app.set_view_current(true);
        app
    };

    // Clean repository without file or commit selection.
    let app = setup_app();
    assert!(!app.menu_action_enabled(MenuAction::ToolsOpenFile));
    assert!(app.menu_action_enabled(MenuAction::OpenInFileManager));
    assert!(app.menu_action_enabled(MenuAction::OpenInTerminal));
    assert!(app.menu_action_enabled(MenuAction::OpenInGitShell));
    assert!(!app.menu_action_enabled(MenuAction::RevealInFileManager));
    assert!(!app.menu_action_enabled(MenuAction::ToolsEdit));
    assert!(!app.menu_action_enabled(MenuAction::SetExecutableFlag));
    assert!(!app.menu_action_enabled(MenuAction::UnsetExecutableFlag));
    assert!(!app.menu_action_enabled(MenuAction::FormatPatch));
    assert!(app.menu_action_enabled(MenuAction::ApplyPatch));
    assert!(app.menu_action_enabled(MenuAction::VerifyDatabase));
    assert!(app.menu_action_enabled(MenuAction::GitVersion));
    assert!(app.menu_action_enabled(MenuAction::GitLfsVersion));
    assert!(app.menu_action_enabled(MenuAction::GitConfig));
    assert!(app.tools_reveal_file_path().is_none());
    assert_eq!(
        app.tools_terminal_directory().as_deref(),
        Some(root_str.as_str())
    );

    // Modified tracked file and commit selected: file, chmod, and format-patch actions enabled.
    let mut app = setup_app();
    app.workspace.changes = vec![ChangeFile {
        path: "src/lib.rs".into(),
        original_path: None,
        kind: ChangeKind::Modified,
        conflict_status: None,
        staged: false,
        unstaged: true,
        diff: String::new(),
    }];
    app.workspace.selection.active = 0;
    app.workspace.history.commits = vec![Commit::new(
        "Initial commit",
        "Dev",
        "dev@example.com",
        "today",
        "0123456789abcdef0123456789abcdef01234567",
        Vec::new(),
        0,
    )];
    app.workspace.history.selected_commit = Some("0123456789abcdef0123456789abcdef01234567".into());
    assert!(app.menu_action_enabled(MenuAction::ToolsOpenFile));
    assert!(app.menu_action_enabled(MenuAction::OpenInFileManager));
    assert!(app.menu_action_enabled(MenuAction::OpenInTerminal));
    assert!(app.menu_action_enabled(MenuAction::OpenInGitShell));
    assert!(app.menu_action_enabled(MenuAction::RevealInFileManager));
    assert!(app.menu_action_enabled(MenuAction::ToolsEdit));
    assert!(app.menu_action_enabled(MenuAction::SetExecutableFlag));
    assert!(app.menu_action_enabled(MenuAction::UnsetExecutableFlag));
    assert!(app.menu_action_enabled(MenuAction::FormatPatch));
    assert!(app.menu_action_enabled(MenuAction::ApplyPatch));
    assert_eq!(
        app.tools_reveal_file_path(),
        Some(PathBuf::from(&root).join("src/lib.rs"))
    );
    assert_eq!(
        app.tools_terminal_directory().map(PathBuf::from),
        Some(nested.clone())
    );
    assert_eq!(
        app.tools_edit_file_path(),
        Some(PathBuf::from(&root).join("src/lib.rs"))
    );

    // During message generation (busy, not blocking reads): mutations disabled while read-only tools stay enabled.
    app.workspace.commit.generating_message = true;
    assert!(app.menu_action_enabled(MenuAction::ToolsOpenFile));
    assert!(app.menu_action_enabled(MenuAction::OpenInFileManager));
    assert!(app.menu_action_enabled(MenuAction::OpenInTerminal));
    assert!(app.menu_action_enabled(MenuAction::OpenInGitShell));
    assert!(app.menu_action_enabled(MenuAction::RevealInFileManager));
    assert!(!app.menu_action_enabled(MenuAction::ToolsEdit));
    assert!(!app.menu_action_enabled(MenuAction::SetExecutableFlag));
    assert!(!app.menu_action_enabled(MenuAction::UnsetExecutableFlag));
    assert!(app.menu_action_enabled(MenuAction::FormatPatch));
    assert!(!app.menu_action_enabled(MenuAction::ApplyPatch));
    assert!(app.menu_action_enabled(MenuAction::VerifyDatabase));
    assert!(app.menu_action_enabled(MenuAction::GitVersion));
    assert!(app.menu_action_enabled(MenuAction::GitLfsVersion));
    assert!(app.menu_action_enabled(MenuAction::GitConfig));

    // Untracked file cannot toggle executable flag in index, while Open File and Edit work.
    let mut app = setup_app();
    app.workspace.changes = vec![ChangeFile {
        path: "src/lib.rs".into(),
        original_path: None,
        kind: ChangeKind::Untracked,
        conflict_status: None,
        staged: false,
        unstaged: true,
        diff: String::new(),
    }];
    app.workspace.selection.active = 0;
    assert!(app.menu_action_enabled(MenuAction::ToolsOpenFile));
    assert!(app.menu_action_enabled(MenuAction::ToolsEdit));
    assert!(!app.menu_action_enabled(MenuAction::SetExecutableFlag));
    assert!(!app.menu_action_enabled(MenuAction::UnsetExecutableFlag));

    // Deleted file disables Open File, Edit, and executable flag toggles.
    let mut app = setup_app();
    app.workspace.changes = vec![ChangeFile {
        path: "missing-dir/removed.rs".into(),
        original_path: None,
        kind: ChangeKind::Deleted,
        conflict_status: None,
        staged: false,
        unstaged: true,
        diff: String::new(),
    }];
    app.workspace.selection.active = 0;
    assert!(!app.menu_action_enabled(MenuAction::ToolsOpenFile));
    assert!(app.menu_action_enabled(MenuAction::OpenInFileManager));
    assert!(app.menu_action_enabled(MenuAction::OpenInTerminal));
    assert!(app.menu_action_enabled(MenuAction::OpenInGitShell));
    assert!(app.menu_action_enabled(MenuAction::RevealInFileManager));
    assert!(!app.menu_action_enabled(MenuAction::ToolsEdit));
    assert!(!app.menu_action_enabled(MenuAction::SetExecutableFlag));
    assert!(!app.menu_action_enabled(MenuAction::UnsetExecutableFlag));
    assert_eq!(
        app.tools_terminal_directory().as_deref(),
        Some(root_str.as_str())
    );

    // No open repository disables repo-scoped tools while global Git info tools and Preferences stay enabled.
    let empty = SannyGitApp::with_theme(ThemeChoice::Light);
    assert!(!empty.menu_action_enabled(MenuAction::ToolsOpenFile));
    assert!(!empty.menu_action_enabled(MenuAction::OpenInFileManager));
    assert!(!empty.menu_action_enabled(MenuAction::OpenInTerminal));
    assert!(!empty.menu_action_enabled(MenuAction::OpenInGitShell));
    assert!(!empty.menu_action_enabled(MenuAction::RevealInFileManager));
    assert!(!empty.menu_action_enabled(MenuAction::ToolsEdit));
    assert!(!empty.menu_action_enabled(MenuAction::SetExecutableFlag));
    assert!(!empty.menu_action_enabled(MenuAction::UnsetExecutableFlag));
    assert!(!empty.menu_action_enabled(MenuAction::FormatPatch));
    assert!(!empty.menu_action_enabled(MenuAction::ApplyPatch));
    assert!(!empty.menu_action_enabled(MenuAction::VerifyDatabase));
    assert!(empty.menu_action_enabled(MenuAction::GitVersion));
    assert!(empty.menu_action_enabled(MenuAction::GitLfsVersion));
    assert!(empty.menu_action_enabled(MenuAction::GitConfig));
    assert!(empty.menu_action_enabled(MenuAction::Preferences));

    let missing = root.join("missing.txt");
    assert!(crate::repository::edit_file(&missing).is_err());
    assert!(!missing.exists());
    assert!(crate::repository::edit_file(&root).is_err());

    let _ = std::fs::remove_dir_all(&root);
}
