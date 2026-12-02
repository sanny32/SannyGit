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
                    crate::remotes::Operation::Pull => "Pull remote commits from the %{repository} into the current branch.",
                    crate::remotes::Operation::Push => "Push local commits to the %{repository}.",
                    crate::remotes::Operation::Fetch => "Fetch branches and tags from the %{repository}.",
                    crate::remotes::Operation::Sync => "Push local commits to the %{repository}, then pull possible remote changes (fast-forward only).",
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
        let font_size = ui_font_size();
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
    fn edit_menu_matches_smartgit_structure() {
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
            ]
        );
        let pending_keys: Vec<_> = edit_menu
            .items
            .iter()
            .filter(|item| !item.separator && item.action.is_none() && item.children.is_empty())
            .map(|item| item.label_key)
            .collect();
        assert_eq!(
            pending_keys,
            vec!["edit.clear_output", "edit.configure_toolbar"]
        );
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
                MenuAction::ShowSubdirectoryFiles,
                MenuAction::ShowUnversionedFiles,
                MenuAction::ShowIgnoredFiles,
                MenuAction::ShowOnlyStagedFiles,
                MenuAction::ShowRenameSource,
                MenuAction::FullScreen,
            ]
        );
        let pending_keys: Vec<_> = view_menu
            .items
            .iter()
            .filter(|item| !item.separator && item.action.is_none() && item.children.is_empty())
            .map(|item| item.label_key)
            .collect();
        assert_eq!(
            pending_keys,
            vec![
                "view.separate_wt_index",
                "view.show_unchanged",
                "view.show_assume_unchanged",
                "view.show_skip_worktree",
                "view.show_submodule_files",
            ]
        );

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
                MenuAction::Synchronize,
                MenuAction::Push,
                MenuAction::PushTo,
                MenuAction::PushUpTo,
                MenuAction::AddRemote,
                MenuAction::DeleteRemote,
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
        assert_eq!(
            pending_keys,
            vec!["remote.fetch_more", "remote.rename", "remote.set_depth"]
        );

        let ctx = Context::default();
        let app = SannyGitApp::with_theme(ThemeChoice::Light);
        for action in [
            MenuAction::Pull,
            MenuAction::Fetch,
            MenuAction::FetchAll,
            MenuAction::Synchronize,
            MenuAction::Push,
            MenuAction::PushTo,
            MenuAction::PushUpTo,
            MenuAction::AddRemote,
            MenuAction::DeleteRemote,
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
            MenuAction::Synchronize,
            MenuAction::Push,
            MenuAction::PushTo,
            MenuAction::AddRemote,
            MenuAction::DeleteRemote,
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

        // Properties and Delete open RemoteEditor with select_first == true.
        for action in [MenuAction::ManageRemotes, MenuAction::DeleteRemote] {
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
    }
}
