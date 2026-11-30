use super::*;
use MenuAction::*;

#[test]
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
        Some(KeyboardShortcut::new(Modifiers::CTRL, Key::K))
    );
    assert_eq!(
        bindings.menu_action(CreateBranch),
        Some(KeyboardShortcut::new(Modifiers::NONE, Key::F7))
    );
    assert_eq!(
        bindings.menu_action(Stashes),
        Some(KeyboardShortcut::new(Modifiers::CTRL, Key::S))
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

#[test]
fn overrides_round_trip_through_preferences() {
    let mut bindings = ShortcutBindings::default();
    let custom = KeyboardShortcut::new(Modifiers::CTRL, Key::J);
    bindings.assign("local.commit", Some(custom));
    assert_eq!(bindings.effective("local.commit"), Some(custom));
    bindings.reset("local.commit");
    assert_eq!(
        bindings.effective("local.commit"),
        Some(KeyboardShortcut::new(Modifiers::CTRL, Key::K))
    );
    bindings.assign("local.commit", None);
    assert_eq!(bindings.effective("local.commit"), None);
}

#[test]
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

#[test]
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
        RepositorySettings,
        EditRepositoryConfig,
        EditUserConfig,
        Open,
        Refresh,
        Fetch,
        Pull,
        Push,
        Stage,
        Unstage,
        Commit,
        LfsInstall,
        LfsTrack,
        LfsLock,
        LfsUnlock,
        LfsPrune,
        Stashes,
        Merge,
        Rebase,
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
        Discard,
        DeleteBranch,
        PushTag,
        ManageRemotes,
        CreateBranch,
        SwitchBranch,
        RenameBranch,
        ReloadHistory,
        Preferences,
        LightTheme,
        DarkTheme,
        Close,
        Exit,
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
    assert!(bindings.effective("local.discard").is_none());
    assert!(bindings.effective("branch.fast_forward").is_none());
    let mut bindings = bindings;
    let shortcut = KeyboardShortcut::new(Modifiers::CTRL, Key::J);
    bindings.assign("local.discard", Some(shortcut));
    assert_eq!(bindings.menu_action(Discard), Some(shortcut));
}

#[test]
fn menu_dispatch_uses_every_catalog_menu_action() {
    let dispatched: Vec<_> = ShortcutBindings::menu_actions_with_shortcuts().collect();
    for command in catalog() {
        if let Some(action) = command.menu_action {
            assert!(dispatched.contains(&action), "{}", command.id);
        }
    }
}

#[test]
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

#[test]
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
