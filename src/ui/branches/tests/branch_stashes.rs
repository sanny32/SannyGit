use super::*;
use crate::preferences::{DateFormat, Preferences, TimeFormat};
use crate::stash::Entry;

fn sample_stashes() -> Vec<Entry> {
    vec![
        Entry {
            oid: "1".repeat(40),
            date: "2026-12-01T19:49:00Z".into(),
            message: "On main: wip: experiment".into(),
        },
        Entry {
            oid: "2".repeat(40),
            date: "2026-11-30T08:15:00Z".into(),
            message: "On develop: draft layout".into(),
        },
    ]
}

fn text_rect(output: &eframe::egui::FullOutput, label: &str) -> Option<Rect> {
    output.shapes.iter().find_map(|shape| {
        let eframe::egui::Shape::Text(text) = &shape.shape else {
            return None;
        };
        (text.galley.job.text == label).then(|| text.galley.rect.translate(text.pos.to_vec2()))
    })
}

fn panel_with_stashes(theme: crate::theme::ThemeChoice) -> BranchPanel {
    let mut panel = BranchPanel::new(theme);
    panel.app.set_view_current(true);
    panel.app.branches.current = true;
    panel.app.branches.stashes = sample_stashes();
    panel
}

#[test]
fn stashes_section_hides_when_empty_and_aligns_after_tags_when_populated() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        let mut panel = BranchPanel::new(theme);
        panel.app.branches.current = true;
        let empty = panel.settle();
        assert!(!painted(&empty, "Stashes"));

        panel.app.branches.stashes = sample_stashes();
        let collapsed = panel.settle();
        assert!(painted(&collapsed, "Tags (1)"));
        assert!(painted(&collapsed, "Stashes (2)"));
        let expected_first = stashes::row_label(
            &panel.app.branches.stashes[0],
            &panel.app.settings.preferences,
        );
        assert!(
            !painted(&collapsed, &expected_first),
            "Stashes should start collapsed like Remote Branches and Tags"
        );
        let tags_rect = text_rect(&collapsed, "Tags (1)").unwrap();
        let stashes_rect = text_rect(&collapsed, "Stashes (2)").unwrap();
        assert!(
            stashes_rect.top() > tags_rect.top(),
            "Stashes should appear below Tags"
        );
        assert_eq!(
            stashes_rect.left(),
            tags_rect.left(),
            "Stashes header should share chevron/title alignment with Tags"
        );

        panel.click("Stashes (2)");
        let expanded = panel.settle();
        assert!(painted(&expanded, &expected_first));
        let main_x = text_rect(&expanded, "main").unwrap().left();
        let stash_x = text_rect(&expanded, &expected_first).unwrap().left();
        assert_eq!(
            stash_x, main_x,
            "Stash rows should share the branch row indent in {theme:?}"
        );
    }
}

#[test]
fn stash_row_label_and_tooltip_follow_preferences_and_handle_missing_date() {
    let entry = Entry {
        oid: "a".repeat(40),
        date: "2026-12-01T19:49:00Z".into(),
        message: "On main: wip: experiment".into(),
    };
    let prefs = Preferences {
        date_format: DateFormat::DayMonthYear,
        time_format: TimeFormat::Hours24,
        verbose_dates: false,
        ..Default::default()
    };
    let expected_date = prefs.commit_date(&entry.date);
    let label = stashes::row_label(&entry, &prefs);
    assert_eq!(label, format!("{expected_date}: On main: wip: experiment"));

    let tip = stashes::row_tooltip(0, &entry, &prefs);
    assert!(tip.contains("stash@{0}"), "{tip}");
    assert!(tip.contains(&expected_date), "{tip}");
    assert!(tip.contains("On main: wip: experiment"), "{tip}");
    assert!(tip.contains(&format!("Object: {}", entry.oid)), "{tip}");
    assert!(tip.contains("Double-click to preview and manage"), "{tip}");

    let no_date = Entry {
        oid: "b".repeat(40),
        date: String::new(),
        message: "On main: quick save".into(),
    };
    assert_eq!(stashes::row_label(&no_date, &prefs), "On main: quick save");
}

#[test]
fn stashes_group_expansion_is_remembered_per_repository_across_restarts() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        let mut panel = panel_with_stashes(theme);
        let first = stashes::row_label(
            &panel.app.branches.stashes[0],
            &panel.app.settings.preferences,
        );
        assert!(!painted(&panel.settle(), &first));

        panel.click("Stashes (2)");
        assert!(painted(&panel.settle(), &first));

        panel.app.repository_list.selected_repository = 1;
        assert!(!painted(&panel.settle(), &first));

        panel.app.repository_list.selected_repository = 0;
        assert!(painted(&panel.settle(), &first));

        let memory = crate::test_support::restart_memory(&panel.ctx);
        let mut restored = BranchPanel::from_memory(theme, memory);
        restored.app.branches.current = true;
        restored.app.branches.stashes = sample_stashes();
        assert!(painted(&restored.settle(), &first));
        restored.app.repository_list.selected_repository = 1;
        assert!(!painted(&restored.settle(), &first));
    }
}

#[test]
fn stash_selection_is_mutually_exclusive_with_branches_and_blocks_branch_shortcuts() {
    let mut panel = panel_with_stashes(crate::theme::ThemeChoice::Light);
    let first = stashes::row_label(
        &panel.app.branches.stashes[0],
        &panel.app.settings.preferences,
    );
    panel.click("main");
    assert_eq!(panel.app.branches.selected_branch, "refs/heads/main");
    assert_eq!(panel.app.branches.selected_stash, None);

    panel.click("Stashes (2)");
    assert!(panel.app.branches.selected_stashes_group);
    assert!(panel.app.branches.selected_branch.is_empty());
    assert_eq!(panel.app.branches.selected_ref_group, None);
    assert!(!branch_shortcut_handles(
        &panel.app,
        egui::Key::C,
        Modifiers::COMMAND
    ));

    panel.click(&first);
    assert_eq!(panel.app.branches.selected_stash, Some(0));
    assert!(!panel.app.branches.selected_stashes_group);
    assert!(panel.app.branches.selected_branch.is_empty());
    assert_eq!(panel.app.branches.selected_ref_group, None);
    assert!(!branch_shortcut_handles(
        &panel.app,
        egui::Key::C,
        Modifiers::COMMAND
    ));

    panel.click("main");
    assert_eq!(panel.app.branches.selected_branch, "refs/heads/main");
    assert_eq!(panel.app.branches.selected_stash, None);
    assert!(!panel.app.branches.selected_stashes_group);
}

#[test]
fn double_clicking_stash_row_opens_saved_stashes_dialog_for_that_entry() {
    let mut panel = panel_with_stashes(crate::theme::ThemeChoice::Light);
    let first = stashes::row_label(
        &panel.app.branches.stashes[0],
        &panel.app.settings.preferences,
    );
    panel.click("Stashes (2)");
    let output = panel.settle();
    let pos = label_center(&output, &first);
    for pressed in [true, false, true, false] {
        panel.render(vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            },
        ]);
    }
    let dialog = panel
        .app
        .dialogs
        .stash_dialog
        .as_ref()
        .expect("double-click should open Saved Stashes dialog");
    assert!(dialog.managing);
    assert!(dialog.preview_expanded);
    assert!(!dialog.focus_rename);
    assert_eq!(dialog.selected, Some(0));
    assert_eq!(dialog.rename_message, "On main: wip: experiment");
}

#[test]
fn stash_context_menus_expose_expected_actions_and_dispatch_rename_focus() {
    let entries = sample_stashes();
    let enabled_menu = stashes::stash_menu(1, &entries[1], true);
    let labels: Vec<&str> = enabled_menu
        .iter()
        .filter_map(|entry| match entry {
            popup_menu::Entry::Item { label, .. } => Some(label.as_str()),
            popup_menu::Entry::Separator | popup_menu::Entry::Submenu { .. } => None,
        })
        .collect();
    assert_eq!(
        labels,
        vec![
            "Apply Stash…",
            "Rename…",
            "Drop…",
            "Copy Message",
            "Copy ID"
        ]
    );
    let disabled_menu = stashes::stash_menu(1, &entries[1], false);
    let states: Vec<(&str, bool)> = disabled_menu
        .iter()
        .filter_map(|entry| match entry {
            popup_menu::Entry::Item { label, enabled, .. } => Some((label.as_str(), *enabled)),
            popup_menu::Entry::Separator | popup_menu::Entry::Submenu { .. } => None,
        })
        .collect();
    assert_eq!(
        states,
        vec![
            ("Apply Stash…", false),
            ("Rename…", false),
            ("Drop…", false),
            ("Copy Message", true),
            ("Copy ID", true),
        ]
    );

    let header_menu = stashes::header_menu(true);
    let header_labels: Vec<&str> = header_menu
        .iter()
        .filter_map(|entry| match entry {
            popup_menu::Entry::Item { label, .. } => Some(label.as_str()),
            popup_menu::Entry::Separator | popup_menu::Entry::Submenu { .. } => None,
        })
        .collect();
    assert_eq!(header_labels, vec!["Save Stash…", "Saved Stashes…"]);

    let mut panel = panel_with_stashes(crate::theme::ThemeChoice::Light);
    dispatch_stash_request(
        &panel.ctx,
        &mut panel.app,
        StashRequest::OpenEntry {
            index: 1,
            focus_rename: true,
        },
    );
    let dialog = panel.app.dialogs.stash_dialog.as_ref().unwrap();
    assert_eq!(dialog.selected, Some(1));
    assert!(dialog.focus_rename);
    assert!(dialog.preview_expanded);
    assert_eq!(panel.app.branches.selected_stash, Some(1));
}
