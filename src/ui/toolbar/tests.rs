mod caption_tests {
    use super::super::*;
    use crate::theme::ThemeChoice;
    use eframe::egui::{self, Context, Pos2, RawInput};

    #[test]
    fn remote_tooltip_includes_the_selected_remote() {
        for locale in ["en", "ru"] {
            for operation in [
                crate::remotes::Operation::Pull,
                crate::remotes::Operation::Push,
                crate::remotes::Operation::Fetch,
                crate::remotes::Operation::Sync,
            ] {
                let text = remote_help(operation, Some("origin"));
                assert!(text.contains("origin") && !text.contains('{'), "{text}");
                let key = match operation {
                    crate::remotes::Operation::Pull => {
                        "Pull remote commits from the %{repository} into the current branch."
                    }
                    crate::remotes::Operation::Push => "Push local commits to the %{repository}.",
                    crate::remotes::Operation::Fetch
                    | crate::remotes::Operation::FetchMore
                    | crate::remotes::Operation::SetDepth => {
                        "Fetch branches and tags from the %{repository}."
                    }
                    crate::remotes::Operation::Sync => {
                        "Sync with %{repository}. Merge and push if the branches diverge."
                    }
                };
                assert!(crate::i18n::translate_for_test(locale, key).contains("%{repository}"));
            }
        }
    }

    #[test]
    fn toolbar_captions_fit_their_buttons_in_both_languages() {
        let left_labels = [
            "Pull",
            "Sync",
            "Push",
            "Stage",
            "Unstage",
            "Discard",
            "Save Stash",
            "Log",
            "Merge",
            "Rebase",
        ];
        let font_size = crate::theme::typography::platform_default();
        for locale in ["en", "ru"] {
            for label in left_labels.into_iter().chain(["Settings"]) {
                let caption =
                    crate::i18n::translate_for_test(locale, toolbar_caption_key(label).unwrap());
                assert!(
                    !caption.ends_with('.'),
                    "{locale}: toolbar caption for {label:?} should not be abbreviated: {caption:?}"
                );
            }
            for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
                for style in [
                    crate::theme::InterfaceStyle::Classic,
                    crate::theme::InterfaceStyle::Modern,
                ] {
                    let ctx = Context::default();
                    crate::theme::install_fonts(&ctx);
                    egui_extras::install_image_loaders(&ctx);
                    theme.apply_style(&ctx, style);
                    let palette = style.palette(theme);
                    let modern = style == crate::theme::InterfaceStyle::Modern;
                    let height = if modern { 68.0 } else { 56.0 };
                    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 700.0));
                    let mut left_rects = Vec::new();
                    let mut settings_rect = Rect::NOTHING;
                    let mut toolbar_rect = Rect::NOTHING;
                    let mut output = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(screen),
                            ..Default::default()
                        },
                        |ui| {
                            let response = Panel::top("working_tree.v3.toolbar.test")
                                .exact_size(height)
                                .frame(Frame::new().fill(palette.header).inner_margin(Margin {
                                    left: 8,
                                    right: 8,
                                    top: 4,
                                    bottom: 4,
                                }))
                                .show(ui, |ui| {
                                    ui.horizontal_centered(|ui| {
                                        if modern {
                                            brand(ui, palette);
                                            ui.add_space(12.0);
                                        }
                                        for label in left_labels {
                                            if matches!(
                                                label,
                                                "Stage" | "Save Stash" | "Log" | "Merge"
                                            ) {
                                                ui.separator();
                                            }
                                            let caption = crate::i18n::translate_for_test(
                                                locale,
                                                toolbar_caption_key(label).unwrap(),
                                            );
                                            let width =
                                                action_button_width(ui, &caption, font_size);
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(width, TOOLBAR_BUTTON_HEIGHT),
                                                Layout::top_down(Align::Center),
                                                |ui| {
                                                    ui.set_min_width(width);
                                                    left_rects.push(
                                                        toolbar_button(
                                                            ui,
                                                            (label, font_size, Some(caption)),
                                                            true,
                                                            palette,
                                                            width,
                                                            false,
                                                            |_, _, _| {},
                                                        )
                                                        .rect,
                                                    );
                                                },
                                            );
                                        }
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                let caption = crate::i18n::translate_for_test(
                                                    locale,
                                                    toolbar_caption_key("Settings").unwrap(),
                                                );
                                                let width =
                                                    action_button_width(ui, &caption, font_size);
                                                settings_rect = toolbar_button(
                                                    ui,
                                                    ("Settings", font_size, Some(caption)),
                                                    true,
                                                    palette,
                                                    width,
                                                    false,
                                                    |_, _, _| {},
                                                )
                                                .rect;
                                            },
                                        );
                                    });
                                });
                            toolbar_rect = response.response.rect;
                        },
                    );
                    output.textures_delta.clear();

                    let mut rects = left_rects.clone();
                    rects.push(settings_rect);
                    let expected_captions: Vec<_> = left_labels
                        .into_iter()
                        .chain(["Settings"])
                        .map(|label| {
                            crate::i18n::translate_for_test(
                                locale,
                                toolbar_caption_key(label).unwrap(),
                            )
                        })
                        .collect();
                    let labels: Vec<_> = output
                        .shapes
                        .iter()
                        .filter_map(|shape| match &shape.shape {
                            egui::Shape::Text(text)
                                if expected_captions.contains(&text.galley.job.text) =>
                            {
                                Some(text)
                            }
                            _ => None,
                        })
                        .collect();
                    assert_eq!(labels.len(), rects.len());
                    for (text, button) in labels.iter().zip(&rects) {
                        let bounds = text.galley.rect.translate(text.pos.to_vec2());
                        assert!(
                            button.expand(0.5).contains_rect(bounds),
                            "{locale} {style:?}: caption {:?} overflows {button:?}: {bounds:?}",
                            text.galley.job.text
                        );
                        assert!(
                            !text.galley.elided,
                            "{locale} {style:?}: caption {:?} is truncated",
                            text.galley.job.text
                        );
                        assert!(
                            toolbar_rect.expand(0.5).contains_rect(*button),
                            "{locale} {style:?}: button {:?} overflows toolbar {toolbar_rect:?}: {button:?}",
                            text.galley.job.text
                        );
                    }
                    for pair in left_rects.windows(2) {
                        assert!(
                            pair[0].right() <= pair[1].left() + 0.5,
                            "{locale} {style:?}: adjacent toolbar buttons overlap: {:?} and {:?}",
                            pair[0],
                            pair[1]
                        );
                    }
                    let last_left = left_rects.last().unwrap();
                    assert!(
                        last_left.right() < settings_rect.left(),
                        "{locale} {style:?}: toolbar buttons reach Settings at 1100px: last={last_left:?}, settings={settings_rect:?}"
                    );
                    let has_tagline = output.shapes.iter().any(|shape| {
                        matches!(
                            &shape.shape,
                            egui::Shape::Text(text)
                                if text.galley.job.text == crate::branding::APP_TAGLINE
                        )
                    });
                    assert_eq!(
                        has_tagline, modern,
                        "{locale} {theme:?} {style:?}: unexpected toolbar tagline presence"
                    );
                }
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod menu_tests {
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
            MenuAction::SetDepth,
            MenuAction::ManageRemotes,
        ] {
            assert!(
                app.menu_action_enabled(action),
                "{action:?} must be enabled with an open current repository"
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
                MenuAction::EditCommitMessage,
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
            vec![MenuAction::Rebase]
        );
        let pending_keys: Vec<_> = branch_menu
            .items
            .iter()
            .filter(|item| !item.separator && item.action.is_none() && item.children.is_empty())
            .map(|item| item.label_key)
            .collect();
        assert_eq!(
            pending_keys,
            vec![
                "branch.modify_commit",
                "branch.split_commit",
                "branch.squash_commits",
                "branch.edit_commit_author",
                "branch.rebase_interactive_from",
            ]
        );

        let empty = SannyGitApp::with_theme(ThemeChoice::Light);
        for action in [
            MenuAction::SwitchBranch,
            MenuAction::Merge,
            MenuAction::CherryPick,
            MenuAction::Revert,
            MenuAction::Rebase,
            MenuAction::FastForwardMerge,
            MenuAction::ContinueSequence,
            MenuAction::AbortSequence,
            MenuAction::CreateBranch,
            MenuAction::AddTag,
            MenuAction::RenameBranch,
            MenuAction::DeleteBranch,
            MenuAction::EditCommitMessage,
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
        assert!(
            app.dialogs.merge_dialog.as_ref().is_some_and(
                |d| d.fast_forward_only && d.tag.as_deref() == Some("refs/heads/feature")
            )
        );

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
                (false, "query.blame", None),
                (false, "query.investigate", None),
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
        assert!(!app.menu_action_enabled(MenuAction::QueryConflictSolver));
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
        app.workspace.history.selected_commit =
            Some("0123456789abcdef0123456789abcdef01234567".into());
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
}
