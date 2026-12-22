#[test]
fn edit_menu_contains_only_supported_commands() {
    use crate::menu::{MenuAction, MENUS};

    let edit_menu = MENUS
        .iter()
        .find(|menu| menu.title_key == "menu_title.edit")
        .expect("Edit menu must exist");
    let actions: Vec<_> = edit_menu
        .items
        .iter()
        .filter_map(|item| item.action)
        .collect();
    assert_eq!(
        actions,
        vec![
            MenuAction::FilterFiles,
            MenuAction::SelectCommittableFiles,
            MenuAction::SelectDirectory,
            MenuAction::SelectRepositoryRoot,
            MenuAction::CopyName,
            MenuAction::CopyPath,
            MenuAction::CopyRelativePath,
            MenuAction::CopyMessage,
            MenuAction::CopyId,
            MenuAction::ClearOutput,
            MenuAction::Preferences,
        ]
    );
    assert!(edit_menu
        .items
        .iter()
        .all(|item| item.separator || item.action.is_some()));
    assert!(edit_menu.items.iter().all(|item| item.children.is_empty()));
}

#[test]
fn view_menu_matches_smartgit_structure_and_toggles_toolbar() {
    use crate::{
        app::SannyGitApp,
        menu::{MenuAction, MENUS},
        theme::ThemeChoice,
    };
    use eframe::egui::{Context, RawInput, Rect};

    let view_menu = MENUS
        .iter()
        .find(|menu| menu.title_key == "menu_title.view")
        .expect("View menu must exist");
    let actions: Vec<_> = view_menu
        .items
        .iter()
        .filter_map(|item| item.action)
        .collect();
    assert_eq!(
        actions,
        vec![
            MenuAction::PreviousChange,
            MenuAction::NextChange,
            MenuAction::Refresh,
            MenuAction::ShowToolbar,
            MenuAction::ShowOutputPanel,
            MenuAction::SeparateWorkingTreeAndIndex,
            MenuAction::ShowSubdirectoryFiles,
            MenuAction::ShowUnchangedFiles,
            MenuAction::ShowUnversionedFiles,
            MenuAction::ShowIgnoredFiles,
            MenuAction::ShowAssumeUnchangedFiles,
            MenuAction::ShowSkipWorktreeFiles,
            MenuAction::ShowOnlyStagedFiles,
            MenuAction::ShowRenameSource,
            MenuAction::ShowSubmoduleFiles,
            MenuAction::FullScreen,
        ]
    );
    let pending_keys: Vec<_> = view_menu
        .items
        .iter()
        .filter(|item| !item.separator && item.action.is_none() && item.children.is_empty())
        .map(|item| item.label_key)
        .collect();
    assert!(pending_keys.is_empty());

    let ctx = Context::default();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    assert_eq!(
        app.menu_action_checked(MenuAction::ShowToolbar, &ctx),
        Some(true)
    );
    let run = |app: &mut SannyGitApp| {
        let mut central_top = 0.0;
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(
                    eframe::egui::Pos2::ZERO,
                    eframe::egui::vec2(1100.0, 700.0),
                )),
                ..Default::default()
            },
            |ui| {
                super::super::show(ui, app);
                central_top = ui.available_rect_before_wrap().top();
            },
        );
        output.textures_delta.clear();
        central_top
    };
    let top_with_toolbar = run(&mut app);
    app.handle_menu_action(MenuAction::ShowToolbar, &ctx);
    assert_eq!(
        app.menu_action_checked(MenuAction::ShowToolbar, &ctx),
        Some(false)
    );
    let top_without_toolbar = run(&mut app);
    assert!(
        top_without_toolbar < top_with_toolbar - 40.0,
        "hiding toolbar should reclaim toolbar height: with={top_with_toolbar}, without={top_without_toolbar}"
    );
}

#[test]
fn remote_menu_matches_smartgit_structure_and_enables_actions_by_context() {
    use crate::{
        app::{ref_management::Kind, SannyGitApp},
        menu::{MenuAction, MENUS},
        models::{BranchRef, Commit, RefKind},
        remotes::Operation,
        theme::ThemeChoice,
    };
    use eframe::egui::Context;

    let remote_menu = MENUS
        .iter()
        .find(|menu| menu.title_key == "menu_title.remote")
        .expect("Remote menu must exist");
    let top_actions: Vec<_> = remote_menu
        .items
        .iter()
        .filter_map(|item| item.action)
        .collect();
    assert_eq!(
        top_actions,
        vec![
            MenuAction::Pull,
            MenuAction::Fetch,
            MenuAction::FetchAll,
            MenuAction::FetchMore,
            MenuAction::Synchronize,
            MenuAction::Push,
            MenuAction::PushTo,
            MenuAction::PushUpTo,
            MenuAction::AddRemote,
            MenuAction::RenameRemote,
            MenuAction::DeleteRemote,
            MenuAction::SetDepth,
            MenuAction::ManageRemotes,
        ]
    );
    let submenus: Vec<_> = remote_menu
        .items
        .iter()
        .filter(|item| !item.children.is_empty())
        .map(|item| item.label_key)
        .collect();
    assert_eq!(submenus, vec!["menu.submodule", "menu.subtree"]);
    let subtree_menu = remote_menu
        .items
        .iter()
        .find(|item| item.label_key == "menu.subtree")
        .expect("Remote menu should contain Subtree submenu");
    let subtree_entries: Vec<_> = subtree_menu
        .children
        .iter()
        .map(|item| {
            if item.separator {
                None
            } else {
                Some(item.action.expect("subtree item should have action"))
            }
        })
        .collect();
    assert_eq!(
        subtree_entries,
        vec![
            Some(MenuAction::SubtreeAdd),
            None,
            Some(MenuAction::SubtreeMerge),
            Some(MenuAction::SubtreeSplit),
            Some(MenuAction::SubtreeReset),
            None,
            Some(MenuAction::SubtreePush),
        ]
    );
    let pending_keys: Vec<_> = remote_menu
        .items
        .iter()
        .filter(|item| !item.separator && item.action.is_none() && item.children.is_empty())
        .map(|item| item.label_key)
        .collect();
    assert!(pending_keys.is_empty());

    let ctx = Context::default();
    let app = SannyGitApp::with_theme(ThemeChoice::Light);
    for action in [
        MenuAction::Pull,
        MenuAction::Fetch,
        MenuAction::FetchAll,
        MenuAction::FetchMore,
        MenuAction::Synchronize,
        MenuAction::Push,
        MenuAction::PushTo,
        MenuAction::PushUpTo,
        MenuAction::AddRemote,
        MenuAction::RenameRemote,
        MenuAction::DeleteRemote,
        MenuAction::SubtreeAdd,
        MenuAction::SubtreeMerge,
        MenuAction::SubtreePush,
        MenuAction::SubtreeReset,
        MenuAction::SubtreeSplit,
        MenuAction::SetDepth,
        MenuAction::ManageRemotes,
    ] {
        assert!(
            !app.menu_action_enabled(action),
            "{action:?} must be disabled with no open repository"
        );
    }

    let setup_app = || {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.repository_list.repositories = crate::mock_data::repositories();
        app.repository_list.selected_repository = 0;
        app.set_view_current(true);
        app.branches.current = true;
        app.branches.entries = vec![
            BranchRef {
                created_unix: 0,
                name: "main".into(),
                full_name: "refs/heads/main".into(),
                hash: "0123456789abcdef0123456789abcdef01234567".into(),
                upstream: Some("origin/main".into()),
                upstream_remote: Some("origin".into()),
                upstream_delta: Some((0, 0)),
                upstream_gone: false,
                worktree_path: None,
                tag_subject: None,
                current: true,
                kind: RefKind::Local,
            },
            BranchRef {
                created_unix: 0,
                name: "v1.0".into(),
                full_name: "refs/tags/v1.0".into(),
                hash: "0123456789abcdef0123456789abcdef01234567".into(),
                upstream: None,
                upstream_remote: None,
                upstream_delta: None,
                upstream_gone: false,
                worktree_path: None,
                tag_subject: Some("Release".into()),
                current: false,
                kind: RefKind::Tag,
            },
        ];
        app
    };

    let mut app = setup_app();
    for action in [
        MenuAction::Pull,
        MenuAction::Fetch,
        MenuAction::FetchAll,
        MenuAction::FetchMore,
        MenuAction::Synchronize,
        MenuAction::Push,
        MenuAction::PushTo,
        MenuAction::AddRemote,
        MenuAction::RenameRemote,
        MenuAction::DeleteRemote,
        MenuAction::SubtreeAdd,
        MenuAction::SetDepth,
        MenuAction::ManageRemotes,
    ] {
        assert!(
            app.menu_action_enabled(action),
            "{action:?} must be enabled with an open current repository"
        );
    }
    for action in [
        MenuAction::SubtreeMerge,
        MenuAction::SubtreeSplit,
        MenuAction::SubtreeReset,
        MenuAction::SubtreePush,
    ] {
        assert!(
            !app.menu_action_enabled(action),
            "{action:?} must be disabled when repository has no subtrees"
        );
    }
    // Selecting a non-current branch disables Add and enables Merge (matching SmartGit).
    app.branches.selected_branch = "refs/tags/v1.0".into();
    assert!(!app.menu_action_enabled(MenuAction::SubtreeAdd));
    assert!(app.menu_action_enabled(MenuAction::SubtreeMerge));
    assert!(!app.menu_action_enabled(MenuAction::SubtreeSplit));
    assert!(!app.menu_action_enabled(MenuAction::SubtreeReset));
    assert!(!app.menu_action_enabled(MenuAction::SubtreePush));
    app.branches.selected_branch.clear();

    let active_path = app.repository_list.repositories[0].path.clone();
    app.manager.subtree_availability = Some((active_path, true));
    for action in [
        MenuAction::SubtreeAdd,
        MenuAction::SubtreeMerge,
        MenuAction::SubtreeSplit,
        MenuAction::SubtreeReset,
        MenuAction::SubtreePush,
    ] {
        assert!(
            app.menu_action_enabled(action),
            "{action:?} must be enabled when repository has subtrees"
        );
    }
    // Push Up To stays disabled until a commit is selected in history.
    assert!(!app.menu_action_enabled(MenuAction::PushUpTo));

    let hash = "0123456789abcdef0123456789abcdef01234567";
    app.workspace.history.commits.push(Commit::new(
        "Initial",
        "Alice",
        "alice@example.com",
        "2026-12-02",
        hash,
        vec![],
        0,
    ));
    app.workspace.history.selected_commit = Some(hash.into());
    assert!(app.menu_action_enabled(MenuAction::PushUpTo));

    // Synchronize opens the Sync remote dialog.
    app.handle_menu_action(MenuAction::Synchronize, &ctx);
    assert_eq!(
        app.dialogs.network_dialog.as_ref().map(|d| d.operation),
        Some(Operation::Sync)
    );

    // Push To opens destination-choosing PushLocal for the current local branch.
    let mut app = setup_app();
    app.handle_menu_action(MenuAction::PushTo, &ctx);
    assert!(matches!(
        app.branches.ref_dialog.as_ref().map(|d| &d.kind),
        Some(Kind::Branch {
            source,
            action: crate::app::ref_management::BranchAction::PushLocal {
                choose_destination: true,
                ..
            },
            ..
        }) if source == "refs/heads/main"
    ));

    // Add Remote opens RemoteEditor in add mode (select_first == false).
    let mut app = setup_app();
    app.handle_menu_action(MenuAction::AddRemote, &ctx);
    assert!(matches!(
        app.branches.ref_dialog.as_ref().map(|d| &d.kind),
        Some(Kind::Remotes(editor)) if !editor.select_first && editor.selected.is_none()
    ));

    // Properties, Rename, and Delete open RemoteEditor with select_first == true.
    for action in [
        MenuAction::ManageRemotes,
        MenuAction::RenameRemote,
        MenuAction::DeleteRemote,
    ] {
        let mut app = setup_app();
        app.handle_menu_action(action, &ctx);
        assert!(
            matches!(
                app.branches.ref_dialog.as_ref().map(|d| &d.kind),
                Some(Kind::Remotes(editor)) if editor.select_first
            ),
            "{action:?} should auto-select the primary remote"
        );
    }

    // Fetch More and Set Depth open the corresponding remote dialogs.
    for (action, expected) in [
        (MenuAction::FetchMore, Operation::FetchMore),
        (MenuAction::SetDepth, Operation::SetDepth),
    ] {
        let mut app = setup_app();
        app.handle_menu_action(action, &ctx);
        assert_eq!(
            app.dialogs.network_dialog.as_ref().map(|d| d.operation),
            Some(expected)
        );
    }
}

#[test]
fn local_menu_matches_smartgit_structure_and_enables_actions_by_context() {
    use crate::app::{ref_management::Kind, SannyGitApp};
    use crate::menu::{MenuAction, MENUS};
    use crate::models::{BranchRef, ChangeFile, ChangeKind, Commit, RefKind};
    use crate::stash::Entry as StashEntry;
    use crate::theme::ThemeChoice;
    use eframe::egui::Context;

    let local_menu = MENUS
        .iter()
        .find(|menu| menu.title_key == "menu_title.local")
        .expect("Local menu");
    let top_actions: Vec<_> = local_menu
        .items
        .iter()
        .filter_map(|item| item.action)
        .collect();
    assert_eq!(
        top_actions,
        vec![
            MenuAction::FixLineEndings,
            MenuAction::Stage,
            MenuAction::Unstage,
            MenuAction::IndexEditor,
            MenuAction::Ignore,
            MenuAction::EditIgnoreFile,
            MenuAction::MoveOrRename,
            MenuAction::FixCaseChange,
            MenuAction::Commit,
            MenuAction::Reset,
            MenuAction::ResetAdvanced,
            MenuAction::UndoLastCommit,
            MenuAction::Discard,
            MenuAction::Remove,
            MenuAction::DeleteFile,
            MenuAction::CleanWorkingTree,
            MenuAction::StashAll,
            MenuAction::StashSelection,
            MenuAction::ApplyStash,
            MenuAction::RenameStash,
            MenuAction::DropStash,
            MenuAction::RunGarbageCollector,
        ]
    );
    let submenus: Vec<_> = local_menu
        .items
        .iter()
        .filter(|item| !item.children.is_empty())
        .map(|item| item.label_key)
        .collect();
    assert_eq!(
        submenus,
        vec![
            "menu.resolve",
            "local.assume_unchanged",
            "local.skip_worktree",
            "menu.lfs"
        ]
    );
    let resolve_actions: Vec<_> = local_menu
        .items
        .iter()
        .find(|item| item.label_key == "menu.resolve")
        .expect("Resolve submenu")
        .children
        .iter()
        .filter_map(|item| item.action)
        .collect();
    assert_eq!(
        resolve_actions,
        vec![
            MenuAction::ResolveConflict,
            MenuAction::ResolveOurs,
            MenuAction::ResolveTheirs,
            MenuAction::ResolveRecreate,
        ]
    );
    let pending_keys: Vec<_> = local_menu
        .items
        .iter()
        .filter(|item| !item.separator && item.action.is_none() && item.children.is_empty())
        .map(|item| item.label_key)
        .collect();
    assert!(pending_keys.is_empty());

    let ctx = Context::default();
    let empty = SannyGitApp::with_theme(ThemeChoice::Light);
    for action in [
        MenuAction::Stage,
        MenuAction::Unstage,
        MenuAction::Ignore,
        MenuAction::EditIgnoreFile,
        MenuAction::MoveOrRename,
        MenuAction::ResolveConflict,
        MenuAction::ResolveOurs,
        MenuAction::ResolveTheirs,
        MenuAction::ResolveRecreate,
        MenuAction::Commit,
        MenuAction::Reset,
        MenuAction::ResetAdvanced,
        MenuAction::UndoLastCommit,
        MenuAction::Discard,
        MenuAction::Remove,
        MenuAction::DeleteFile,
        MenuAction::StashAll,
        MenuAction::StashSelection,
        MenuAction::ApplyStash,
        MenuAction::RenameStash,
        MenuAction::DropStash,
    ] {
        assert!(
            !empty.menu_action_enabled(action),
            "{action:?} must be disabled with no open repository"
        );
    }

    let head = "0123456789abcdef0123456789abcdef01234567";
    let make_change = |path: &str, kind: ChangeKind| ChangeFile {
        path: path.into(),
        original_path: None,
        kind,
        conflict_status: None,
        staged: false,
        unstaged: true,
        diff: String::new(),
    };
    let setup_app = || {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.repository_list.repositories = crate::mock_data::repositories();
        app.repository_list.selected_repository = 0;
        app.set_view_current(true);
        app.branches.current = true;
        app.branches.branch_head_exists = true;
        app.branches.head_commit = head.into();
        app.branches.entries = vec![BranchRef {
            created_unix: 0,
            name: "main".into(),
            full_name: "refs/heads/main".into(),
            hash: head.into(),
            upstream: Some("origin/main".into()),
            upstream_remote: Some("origin".into()),
            upstream_delta: Some((0, 0)),
            upstream_gone: false,
            worktree_path: None,
            tag_subject: None,
            current: true,
            kind: RefKind::Local,
        }];
        app.branches.selected_branch = "refs/heads/main".into();
        app.workspace.changes = vec![
            make_change("tracked.txt", ChangeKind::Modified),
            make_change("untracked.log", ChangeKind::Untracked),
            make_change("conflict.rs", ChangeKind::Conflicted),
        ];
        app.select_change(0, false, false, &[0, 1, 2]);
        app
    };

    // Tracked modified file selected: Remove & Discard & MoveOrRename & StashSelection enabled; Ignore & DeleteFile & Resolve disabled.
    let mut app = setup_app();
    assert!(app.menu_action_enabled(MenuAction::EditIgnoreFile));
    assert!(app.menu_action_enabled(MenuAction::MoveOrRename));
    assert!(app.menu_action_enabled(MenuAction::Discard));
    assert!(app.menu_action_enabled(MenuAction::Remove));
    assert!(!app.menu_action_enabled(MenuAction::DeleteFile));
    assert!(!app.menu_action_enabled(MenuAction::Ignore));
    assert!(!app.menu_action_enabled(MenuAction::ResolveConflict));
    assert!(app.menu_action_enabled(MenuAction::Reset));
    assert!(app.menu_action_enabled(MenuAction::ResetAdvanced));
    assert!(app.menu_action_enabled(MenuAction::StashAll));
    assert!(app.menu_action_enabled(MenuAction::StashSelection));
    // No stashes yet -> Apply / Rename / Drop stay disabled.
    assert!(!app.menu_action_enabled(MenuAction::ApplyStash));
    assert!(!app.menu_action_enabled(MenuAction::RenameStash));
    assert!(!app.menu_action_enabled(MenuAction::DropStash));

    // Untracked file selected: Ignore & DeleteFile enabled; Remove disabled.
    app.select_change(1, false, false, &[0, 1, 2]);
    assert!(app.menu_action_enabled(MenuAction::Ignore));
    assert!(app.menu_action_enabled(MenuAction::DeleteFile));
    assert!(!app.menu_action_enabled(MenuAction::Remove));
    app.handle_menu_action(MenuAction::Ignore, &ctx);
    assert!(app.dialogs.ignore_dialog.is_some());

    // DeleteFile opens DeleteUntracked discard review dialog.
    let mut app = setup_app();
    app.select_change(1, false, false, &[0, 1, 2]);
    app.handle_menu_action(MenuAction::DeleteFile, &ctx);
    assert_eq!(
        app.dialogs.discard_dialog.as_ref().map(|d| d.action),
        Some(crate::discard::Action::DeleteUntracked)
    );

    // Conflicted file selected: Resolve actions enabled.
    let mut app = setup_app();
    app.select_change(2, false, false, &[0, 1, 2]);
    assert!(app.menu_action_enabled(MenuAction::ResolveConflict));
    assert!(app.menu_action_enabled(MenuAction::ResolveOurs));
    assert!(app.menu_action_enabled(MenuAction::ResolveTheirs));
    assert!(app.menu_action_enabled(MenuAction::ResolveRecreate));
    app.handle_menu_action(MenuAction::ResolveConflict, &ctx);
    assert!(matches!(
        app.dialogs.conflict_dialog.as_ref().map(|d| d.action),
        Some(crate::conflict::Action::Edit)
    ));

    // Reset targets selected history commit when present.
    let mut app = setup_app();
    let older = "fedcba9876543210fedcba9876543210fedcba98";
    app.workspace.history.commits.push(Commit::new(
        "Older",
        "Alice",
        "alice@example.com",
        "2026-12-02",
        older,
        vec![],
        0,
    ));
    app.workspace.history.selected_commit = Some(older.into());
    app.handle_menu_action(MenuAction::ResetAdvanced, &ctx);
    assert!(matches!(
        app.branches.ref_dialog.as_ref().map(|d| &d.kind),
        Some(Kind::Reset {
            source,
            advanced: Some(_),
            ..
        }) if source == older
    ));

    // Stash actions: StashAll opens save mode; Apply/Rename/Drop follow stash selection.
    let mut app = setup_app();
    app.handle_menu_action(MenuAction::StashAll, &ctx);
    assert!(app
        .dialogs
        .stash_dialog
        .as_ref()
        .is_some_and(|d| !d.managing && d.paths.is_empty()));

    let mut app = setup_app();
    app.branches.stashes = vec![StashEntry {
        oid: head.into(),
        message: "WIP".into(),
        date: String::new(),
    }];
    assert!(app.menu_action_enabled(MenuAction::ApplyStash));
    assert!(!app.menu_action_enabled(MenuAction::RenameStash));
    assert!(!app.menu_action_enabled(MenuAction::DropStash));
    app.branches.selected_stash = Some(0);
    assert!(app.menu_action_enabled(MenuAction::RenameStash));
    assert!(app.menu_action_enabled(MenuAction::DropStash));
    app.handle_menu_action(MenuAction::RenameStash, &ctx);
    assert!(app
        .dialogs
        .stash_dialog
        .as_ref()
        .is_some_and(|d| d.managing && d.selected == Some(0) && d.focus_rename));
}
