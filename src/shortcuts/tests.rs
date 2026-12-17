use super::*;
use MenuAction::*;

#[cfg(target_os = "macos")]
const LOCAL_PRIMARY: Modifiers = Modifiers::COMMAND;
#[cfg(not(target_os = "macos"))]
const LOCAL_PRIMARY: Modifiers = Modifiers::CTRL;

#[test]
fn smartgit_defaults_cover_all_menus() {
    smartgit_defaults_match_key_repository_and_local_actions();
    smartgit_defaults_match_edit_menu_actions_and_round_trip_insert();
    smartgit_defaults_match_view_menu_actions_and_round_trip_digits();
    smartgit_defaults_match_review_menu_actions();
    smartgit_defaults_match_remote_menu_actions();
    smartgit_defaults_match_local_menu_actions();
    smartgit_defaults_match_branch_menu_actions();
    smartgit_defaults_match_query_menu_actions();
}

#[test]
fn shortcut_overrides_conflicts_chords_and_dispatch() {
    overrides_round_trip_through_preferences();
    ctrl_and_command_name_the_same_chord_off_macos();
    branch_push_conflicts_with_the_remote_push_command();
    menu_dispatch_uses_every_catalog_menu_action();
}

#[test]
fn shortcut_formatting_fonts_and_parsing() {
    installed_fonts_cover_every_formatted_shortcut_label();
    missing_shortcut_glyphs_fall_back_to_platform_names();
    shortcut_labels_space_modifier_glyphs_without_changing_named_shortcuts();
    parse_shortcut_text_accepts_common_labels();
}

fn smartgit_defaults_match_key_repository_and_local_actions() {
    let bindings = ShortcutBindings::default();
    assert_eq!(
        bindings.menu_action(Open),
        Some(KeyboardShortcut::new(Modifiers::CTRL, Key::O))
    );
    assert_eq!(
        bindings.menu_action(RepositorySettings),
        Some(KeyboardShortcut::new(Modifiers::ALT, Key::Enter))
    );
    assert_eq!(
        bindings.menu_action(Commit),
        Some(KeyboardShortcut::new(LOCAL_PRIMARY, Key::K))
    );
    assert_eq!(
        bindings.menu_action(CreateBranch),
        Some(KeyboardShortcut::new(Modifiers::NONE, Key::F7))
    );
    assert_eq!(
        bindings.menu_action(StashAll),
        Some(KeyboardShortcut::new(LOCAL_PRIMARY, Key::S))
    );
    #[cfg(not(target_os = "macos"))]
    {
        assert_eq!(
            bindings.menu_action(Pull),
            Some(KeyboardShortcut::new(Modifiers::ALT, Key::PageDown))
        );
        assert_eq!(
            bindings.menu_action(Push),
            Some(KeyboardShortcut::new(Modifiers::ALT, Key::PageUp))
        );
        assert_eq!(
            bindings.menu_action(Fetch),
            Some(KeyboardShortcut::new(
                Modifiers::ALT.plus(Modifiers::SHIFT),
                Key::PageDown
            ))
        );
    }
}

fn overrides_round_trip_through_preferences() {
    let mut bindings = ShortcutBindings::default();
    let custom = KeyboardShortcut::new(Modifiers::CTRL, Key::J);
    bindings.assign("local.commit", Some(custom));
    assert_eq!(bindings.effective("local.commit"), Some(custom));
    bindings.reset("local.commit");
    assert_eq!(
        bindings.effective("local.commit"),
        Some(KeyboardShortcut::new(LOCAL_PRIMARY, Key::K))
    );
    bindings.assign("local.commit", None);
    assert_eq!(bindings.effective("local.commit"), None);
}

fn ctrl_and_command_name_the_same_chord_off_macos() {
    let ctrl = KeyboardShortcut::new(Modifiers::CTRL, Key::K);
    let command = KeyboardShortcut::new(Modifiers::COMMAND, Key::K);
    #[cfg(not(target_os = "macos"))]
    assert!(chords_equivalent(ctrl, command));
    #[cfg(target_os = "macos")]
    assert!(!chords_equivalent(ctrl, command));
    assert!(!chords_equivalent(
        ctrl,
        KeyboardShortcut::new(Modifiers::CTRL.plus(Modifiers::SHIFT), Key::K)
    ));
}

fn branch_push_conflicts_with_the_remote_push_command() {
    let bindings = ShortcutBindings::default();
    let push = bindings.menu_action(Push).unwrap();
    let others = bindings.conflicts_for("remote.push", push);
    assert!(others.contains(&"branch.push"));
}

#[test]
fn catalog_lists_every_menu_action_even_without_a_shortcut() {
    let actions = [
        NewWindow,
        MaximizeWindow,
        MinimizeWindow,
        FullScreen,
        AddGroup,
        Clone,
        SearchRepositories,
        CloseRepository,
        AddWorktree,
        RemoveWorktree,
        PruneWorktrees,
        Submodules,
        SubtreeAdd,
        SubtreeMerge,
        SubtreePush,
        SubtreeReset,
        SubtreeSplit,
        RepositorySettings,
        EditRepositoryConfig,
        EditUserConfig,
        Open,
        FilterFiles,
        SelectCommittableFiles,
        SelectDirectory,
        SelectRepositoryRoot,
        CopyName,
        CopyPath,
        CopyRelativePath,
        CopyMessage,
        EditCommitMessage,
        CopyId,
        PreviousChange,
        NextChange,
        Refresh,
        ReviewCreatePullRequest,
        ReviewSync,
        ReviewConfigure,
        ShowToolbar,
        ShowSubdirectoryFiles,
        ShowSubmoduleFiles,
        ShowUnversionedFiles,
        ShowIgnoredFiles,
        ShowOnlyStagedFiles,
        ShowRenameSource,
        SeparateWorkingTreeAndIndex,
        Fetch,
        FetchAll,
        Pull,
        Synchronize,
        Push,
        PushTo,
        PushUpTo,
        AddRemote,
        DeleteRemote,
        Stage,
        Unstage,
        Ignore,
        EditIgnoreFile,
        MoveOrRename,
        ResolveConflict,
        ResolveOurs,
        ResolveTheirs,
        ResolveRecreate,
        Commit,
        Reset,
        ResetAdvanced,
        UndoLastCommit,
        LfsInstall,
        LfsTrack,
        LfsLock,
        LfsUnlock,
        LfsPrune,
        Discard,
        Remove,
        DeleteFile,
        StashAll,
        StashSelection,
        ApplyStash,
        RenameStash,
        DropStash,
        Merge,
        CherryPick,
        Revert,
        Rebase,
        FastForwardMerge,
        ContinueSequence,
        AbortSequence,
        GitFlow,
        GitFlowStartFeature,
        GitFlowIntegrateDevelop,
        GitFlowFinishFeature,
        GitFlowStartHotfix,
        GitFlowFinishHotfix,
        GitFlowStartRelease,
        GitFlowFinishRelease,
        GitFlowStartSupport,
        GitFlowConfigure,
        DeleteBranch,
        ManageRemotes,
        CreateBranch,
        AddTag,
        SwitchBranch,
        RenameBranch,
        SetTrackedBranch,
        StopTracking,
        QueryOpen,
        ShowChanges,
        QueryConflictSolver,
        ReloadHistory,
        ToolsOpenFile,
        OpenInFileManager,
        RevealInFileManager,
        OpenInTerminal,
        OpenInGitShell,
        ToolsEdit,
        SetExecutableFlag,
        UnsetExecutableFlag,
        FormatPatch,
        ApplyPatch,
        VerifyDatabase,
        GitVersion,
        GitLfsVersion,
        GitConfig,
        Preferences,
        Close,
        Exit,
        CheckForUpdates,
        About,
    ];
    for action in actions {
        assert!(
            catalog()
                .iter()
                .any(|command| command.menu_action == Some(action)),
            "{action:?} is missing from the shortcut list"
        );
    }
    let bindings = ShortcutBindings::default();
    assert!(bindings.effective("repository.add_group").is_none());
    assert!(bindings.effective("local.stash_selection").is_none());
    assert!(bindings.effective("branch.fast_forward").is_none());
    assert!(bindings.effective("edit.select_directory").is_none());
    assert!(bindings.effective("edit.copy_name").is_none());
    let mut bindings = bindings;
    let shortcut = KeyboardShortcut::new(Modifiers::CTRL, Key::J);
    bindings.assign("local.discard", Some(shortcut));
    assert_eq!(bindings.menu_action(Discard), Some(shortcut));
}

fn smartgit_defaults_match_edit_menu_actions_and_round_trip_insert() {
    let bindings = ShortcutBindings::default();
    #[cfg(not(target_os = "macos"))]
    {
        assert_eq!(
            bindings.menu_action(FilterFiles),
            Some(KeyboardShortcut::new(Modifiers::CTRL, Key::F))
        );
        assert_eq!(
            bindings.menu_action(SelectCommittableFiles),
            Some(KeyboardShortcut::new(
                Modifiers::CTRL.plus(Modifiers::SHIFT),
                Key::A
            ))
        );
        assert_eq!(
            bindings.menu_action(CopyPath),
            Some(KeyboardShortcut::new(Modifiers::ALT, Key::Insert))
        );
        assert_eq!(
            bindings.menu_action(CopyRelativePath),
            Some(KeyboardShortcut::new(
                Modifiers::ALT.plus(Modifiers::SHIFT),
                Key::Insert
            ))
        );
    }
    #[cfg(target_os = "macos")]
    {
        assert_eq!(
            bindings.menu_action(FilterFiles),
            Some(KeyboardShortcut::new(Modifiers::COMMAND, Key::F))
        );
        assert_eq!(
            bindings.menu_action(SelectCommittableFiles),
            Some(KeyboardShortcut::new(
                Modifiers::ALT.plus(Modifiers::COMMAND),
                Key::A
            ))
        );
        assert_eq!(
            bindings.menu_action(CopyPath),
            Some(KeyboardShortcut::new(
                Modifiers::CTRL.plus(Modifiers::COMMAND),
                Key::C
            ))
        );
        assert_eq!(
            bindings.menu_action(CopyRelativePath),
            Some(KeyboardShortcut::new(
                Modifiers::SHIFT.plus(Modifiers::COMMAND),
                Key::C
            ))
        );
    }
    for shortcut in [
        KeyboardShortcut::new(Modifiers::ALT, Key::Insert),
        KeyboardShortcut::new(Modifiers::CTRL, Key::Backspace),
    ] {
        let stored = StoredShortcut::from_egui(shortcut);
        assert_eq!(stored.to_egui(), Some(shortcut));
    }
}

fn menu_dispatch_uses_every_catalog_menu_action() {
    let dispatched: Vec<_> = ShortcutBindings::menu_actions_with_shortcuts().collect();
    for command in catalog() {
        if let Some(action) = command.menu_action {
            assert!(dispatched.contains(&action), "{}", command.id);
        }
    }
}

fn installed_fonts_cover_every_formatted_shortcut_label() {
    use eframe::egui::{self, os::OperatingSystem};
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    for os in [
        OperatingSystem::Windows,
        OperatingSystem::Nix,
        OperatingSystem::Mac,
    ] {
        for theme in [egui::Theme::Light, egui::Theme::Dark] {
            ctx.set_os(os);
            ctx.set_theme(theme);
            let mut output = ctx.run_ui(Default::default(), |ui| {
                for key in Key::ALL {
                    let shortcut = KeyboardShortcut::new(
                        Modifiers::COMMAND
                            .plus(Modifiers::ALT)
                            .plus(Modifiers::SHIFT),
                        *key,
                    );
                    let label = format_shortcut_text(ui.ctx(), shortcut);
                    let font = egui::TextStyle::Button.resolve(ui.style());
                    assert!(
                        ui.fonts_mut(|fonts| fonts.has_glyphs(&font, &label)),
                        "{os:?}: {label}"
                    );
                }
            });
            output.textures_delta.clear();
        }
    }
}

fn missing_shortcut_glyphs_fall_back_to_platform_names() {
    let shortcut = KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Backspace);
    assert_eq!(
        readable_shortcut_text("⇧⌘⌫", shortcut, true, false),
        "Shift+Cmd+Backspace"
    );
    assert_eq!(
        readable_shortcut_text("⇧⌘⌫", shortcut, false, false),
        "Ctrl+Shift+Backspace"
    );
    assert_eq!(readable_shortcut_text("⇧⌘⌫", shortcut, true, true), "⇧ ⌘ ⌫");
    for key in [Key::ArrowUp, Key::Delete, Key::Enter, Key::PageDown] {
        let shortcut = KeyboardShortcut::new(Modifiers::ALT, key);
        let label = readable_shortcut_text("missing", shortcut, false, false);
        assert!(label.is_ascii(), "{label}");
        assert_eq!(parse_shortcut_text(&label), Some(shortcut));
    }
}

fn shortcut_labels_space_modifier_glyphs_without_changing_named_shortcuts() {
    for (input, expected) in [
        ("⇧⌘PageDown", "⇧ ⌘ PageDown"),
        ("⌥Enter", "⌥ Enter"),
        ("⌃F4", "⌃ F4"),
        ("⌥⌃⇧⌘A", "⌥ ⌃ ⇧ ⌘ A"),
        ("F11", "F11"),
        ("Ctrl+Shift+O", "Ctrl+Shift+O"),
        ("⌘ A", "⌘ A"),
    ] {
        assert_eq!(space_modifier_symbols(input), expected);
    }
}

fn parse_shortcut_text_accepts_common_labels() {
    assert_eq!(
        parse_shortcut_text("Ctrl+Shift+O"),
        Some(KeyboardShortcut::new(
            Modifiers::CTRL.plus(Modifiers::SHIFT),
            Key::O
        ))
    );
    assert_eq!(
        parse_shortcut_text("Alt+PageDown"),
        Some(KeyboardShortcut::new(Modifiers::ALT, Key::PageDown))
    );
}

fn smartgit_defaults_match_view_menu_actions_and_round_trip_digits() {
    let bindings = ShortcutBindings::default();
    assert_eq!(
        bindings.menu_action(PreviousChange),
        Some(KeyboardShortcut::new(Modifiers::SHIFT, Key::F6))
    );
    assert_eq!(
        bindings.menu_action(NextChange),
        Some(KeyboardShortcut::new(Modifiers::NONE, Key::F6))
    );
    assert!(bindings.menu_action(ShowToolbar).is_none());
    assert_eq!(
        shortcut_from_input(Key::F6, Modifiers::NONE),
        Some(KeyboardShortcut::new(Modifiers::NONE, Key::F6))
    );
    #[cfg(not(target_os = "macos"))]
    {
        for (action, key) in [
            (ShowSubdirectoryFiles, Key::Num0),
            (ShowUnversionedFiles, Key::Num2),
            (ShowIgnoredFiles, Key::Num3),
            (ShowOnlyStagedFiles, Key::Num6),
            (ShowRenameSource, Key::Num7),
        ] {
            assert_eq!(
                bindings.menu_action(action),
                Some(KeyboardShortcut::new(Modifiers::CTRL, key)),
                "{action:?}"
            );
        }
        assert_eq!(
            bindings.menu_action(FullScreen),
            Some(KeyboardShortcut::new(Modifiers::NONE, Key::F11))
        );
    }
    #[cfg(target_os = "macos")]
    {
        for (action, key) in [
            (ShowSubdirectoryFiles, Key::Num0),
            (ShowUnversionedFiles, Key::Num2),
            (ShowIgnoredFiles, Key::Num3),
            (ShowOnlyStagedFiles, Key::Num6),
            (ShowRenameSource, Key::Num7),
        ] {
            assert_eq!(
                bindings.menu_action(action),
                Some(KeyboardShortcut::new(Modifiers::COMMAND, key)),
                "{action:?}"
            );
        }
        assert_eq!(
            bindings.menu_action(FullScreen),
            Some(KeyboardShortcut::new(
                Modifiers::CTRL.plus(Modifiers::COMMAND),
                Key::F
            ))
        );
    }
    for shortcut in [
        KeyboardShortcut::new(Modifiers::SHIFT, Key::F6),
        KeyboardShortcut::new(Modifiers::NONE, Key::F6),
        KeyboardShortcut::new(Modifiers::CTRL, Key::Num0),
        KeyboardShortcut::new(Modifiers::CTRL, Key::Num2),
        KeyboardShortcut::new(Modifiers::CTRL, Key::Num3),
        KeyboardShortcut::new(Modifiers::CTRL, Key::Num6),
        KeyboardShortcut::new(Modifiers::CTRL, Key::Num7),
    ] {
        let stored = StoredShortcut::from_egui(shortcut);
        assert_eq!(stored.to_egui(), Some(shortcut));
    }
}

fn smartgit_defaults_match_review_menu_actions() {
    let bindings = ShortcutBindings::default();
    assert_eq!(
        bindings.menu_action(ReviewSync),
        Some(KeyboardShortcut::new(Modifiers::SHIFT, Key::F5))
    );
    assert!(bindings.menu_action(ReviewConfigure).is_none());
    #[cfg(target_os = "macos")]
    assert_eq!(
        bindings.menu_action(ReviewCreatePullRequest),
        Some(KeyboardShortcut::new(
            Modifiers::CTRL.plus(Modifiers::ALT),
            Key::U
        ))
    );
    #[cfg(not(target_os = "macos"))]
    assert!(bindings.menu_action(ReviewCreatePullRequest).is_none());
}

fn smartgit_defaults_match_remote_menu_actions() {
    let bindings = ShortcutBindings::default();
    assert!(bindings.menu_action(FetchAll).is_none());
    assert!(bindings.menu_action(PushUpTo).is_none());
    assert!(bindings.menu_action(AddRemote).is_none());
    assert!(bindings.menu_action(DeleteRemote).is_none());
    assert!(bindings.menu_action(ManageRemotes).is_none());
    #[cfg(not(target_os = "macos"))]
    {
        assert_eq!(
            bindings.menu_action(Pull),
            Some(KeyboardShortcut::new(Modifiers::ALT, Key::PageDown))
        );
        assert_eq!(
            bindings.menu_action(Fetch),
            Some(KeyboardShortcut::new(
                Modifiers::ALT.plus(Modifiers::SHIFT),
                Key::PageDown
            ))
        );
        assert_eq!(
            bindings.menu_action(Synchronize),
            Some(KeyboardShortcut::new(Modifiers::CTRL, Key::Y))
        );
        assert_eq!(
            bindings.menu_action(Push),
            Some(KeyboardShortcut::new(Modifiers::ALT, Key::PageUp))
        );
        assert_eq!(
            bindings.menu_action(PushTo),
            Some(KeyboardShortcut::new(
                Modifiers::ALT.plus(Modifiers::SHIFT),
                Key::PageUp
            ))
        );
    }
    #[cfg(target_os = "macos")]
    {
        assert_eq!(
            bindings.menu_action(Pull),
            Some(KeyboardShortcut::new(Modifiers::COMMAND, Key::PageDown))
        );
        assert_eq!(
            bindings.menu_action(Fetch),
            Some(KeyboardShortcut::new(
                Modifiers::COMMAND.plus(Modifiers::SHIFT),
                Key::PageDown
            ))
        );
        assert_eq!(
            bindings.menu_action(Synchronize),
            Some(KeyboardShortcut::new(Modifiers::COMMAND, Key::Y))
        );
        assert_eq!(
            bindings.menu_action(Push),
            Some(KeyboardShortcut::new(Modifiers::COMMAND, Key::PageUp))
        );
        assert_eq!(
            bindings.menu_action(PushTo),
            Some(KeyboardShortcut::new(
                Modifiers::COMMAND.plus(Modifiers::SHIFT),
                Key::PageUp
            ))
        );
    }
    let push_to = bindings.menu_action(PushTo).unwrap();
    assert!(bindings
        .conflicts_for("remote.push_to", push_to)
        .contains(&"branch.push_to"));
}

fn smartgit_defaults_match_local_menu_actions() {
    let bindings = ShortcutBindings::default();
    assert_eq!(
        bindings.menu_action(MoveOrRename),
        Some(KeyboardShortcut::new(Modifiers::NONE, Key::F2))
    );
    assert_eq!(
        bindings.menu_action(RenameStash),
        Some(KeyboardShortcut::new(Modifiers::NONE, Key::F2))
    );
    assert_eq!(
        bindings.menu_action(DeleteFile),
        Some(KeyboardShortcut::new(Modifiers::NONE, Key::Delete))
    );
    assert!(bindings.menu_action(EditIgnoreFile).is_none());
    assert!(bindings.menu_action(StashSelection).is_none());
    assert!(bindings.menu_action(DropStash).is_none());

    #[cfg(not(target_os = "macos"))]
    let primary = Modifiers::CTRL;
    #[cfg(target_os = "macos")]
    let primary = Modifiers::COMMAND;
    let primary_shift = primary.plus(Modifiers::SHIFT);

    for (action, expected) in [
        (Stage, KeyboardShortcut::new(primary, Key::T)),
        (Unstage, KeyboardShortcut::new(primary_shift, Key::T)),
        (Ignore, KeyboardShortcut::new(primary, Key::I)),
        (
            ResolveConflict,
            KeyboardShortcut::new(primary_shift, Key::V),
        ),
        (Commit, KeyboardShortcut::new(primary, Key::K)),
        (Reset, KeyboardShortcut::new(primary, Key::R)),
        (ResetAdvanced, KeyboardShortcut::new(primary_shift, Key::R)),
        (Discard, KeyboardShortcut::new(primary, Key::Z)),
        (Remove, KeyboardShortcut::new(primary, Key::Minus)),
        (StashAll, KeyboardShortcut::new(primary, Key::S)),
        (ApplyStash, KeyboardShortcut::new(primary_shift, Key::S)),
    ] {
        assert_eq!(bindings.menu_action(action), Some(expected), "{action:?}");
    }

    assert_eq!(
        shortcut_from_input(Key::Delete, Modifiers::NONE),
        Some(KeyboardShortcut::new(Modifiers::NONE, Key::Delete))
    );
    for shortcut in [
        KeyboardShortcut::new(primary, Key::Minus),
        KeyboardShortcut::new(Modifiers::NONE, Key::Delete),
    ] {
        let stored = StoredShortcut::from_egui(shortcut);
        assert_eq!(stored.to_egui(), Some(shortcut));
    }
}

fn smartgit_defaults_match_branch_menu_actions() {
    let bindings = ShortcutBindings::default();
    assert_eq!(
        bindings.menu_action(CreateBranch),
        Some(KeyboardShortcut::new(Modifiers::NONE, Key::F7))
    );
    assert_eq!(
        bindings.menu_action(AddTag),
        Some(KeyboardShortcut::new(Modifiers::SHIFT, Key::F7))
    );
    assert_eq!(
        bindings.menu_action(RenameBranch),
        Some(KeyboardShortcut::new(Modifiers::NONE, Key::F2))
    );
    assert!(bindings.menu_action(FastForwardMerge).is_none());
    assert!(bindings.menu_action(ContinueSequence).is_none());
    assert!(bindings.menu_action(AbortSequence).is_none());
    assert!(bindings.menu_action(DeleteBranch).is_none());
    assert!(bindings.menu_action(SetTrackedBranch).is_none());
    assert!(bindings.menu_action(StopTracking).is_none());

    #[cfg(not(target_os = "macos"))]
    let primary = Modifiers::CTRL;
    #[cfg(target_os = "macos")]
    let primary = Modifiers::COMMAND;
    let primary_shift = primary.plus(Modifiers::SHIFT);
    let primary_alt = primary.plus(Modifiers::ALT);

    for (action, expected) in [
        (SwitchBranch, KeyboardShortcut::new(primary, Key::G)),
        (Merge, KeyboardShortcut::new(primary, Key::M)),
        (CherryPick, KeyboardShortcut::new(primary_shift, Key::M)),
        (Revert, KeyboardShortcut::new(primary_alt, Key::M)),
        (Rebase, KeyboardShortcut::new(primary, Key::D)),
    ] {
        assert_eq!(bindings.menu_action(action), Some(expected), "{action:?}");
    }

    // Unified branch + menu commands share a single catalog entry without self-conflicts.
    assert_eq!(
        bindings.branch(BranchShortcut::CheckOut),
        bindings.menu_action(SwitchBranch)
    );
    assert_eq!(
        bindings.branch(BranchShortcut::Merge),
        bindings.menu_action(Merge)
    );
    assert_eq!(
        bindings.branch(BranchShortcut::RebaseHeadTo),
        bindings.menu_action(Rebase)
    );
    assert!(bindings
        .conflicts_for("branch.merge", KeyboardShortcut::new(primary, Key::M))
        .is_empty());
}

fn smartgit_defaults_match_query_menu_actions() {
    let bindings = ShortcutBindings::default();
    assert!(bindings.menu_action(QueryOpen).is_none());
    assert!(bindings.menu_action(QueryConflictSolver).is_none());
    assert_eq!(
        bindings.menu_action(ShowChanges),
        Some(KeyboardShortcut::new(Modifiers::NONE, Key::F4))
    );
    assert_eq!(
        bindings.menu_action(Close),
        Some(KeyboardShortcut::new(Modifiers::CTRL, Key::F4))
    );
    assert!(bindings
        .conflicts_for(
            "query.show_changes",
            KeyboardShortcut::new(Modifiers::NONE, Key::F4),
        )
        .is_empty());

    #[cfg(not(target_os = "macos"))]
    let primary = Modifiers::CTRL;
    #[cfg(target_os = "macos")]
    let primary = Modifiers::COMMAND;
    let log_shortcut = KeyboardShortcut::new(primary, Key::L);
    assert_eq!(bindings.menu_action(ReloadHistory), Some(log_shortcut));
    assert_eq!(bindings.branch(BranchShortcut::Log), Some(log_shortcut));
    assert!(bindings.conflicts_for("query.log", log_shortcut).is_empty());
}
