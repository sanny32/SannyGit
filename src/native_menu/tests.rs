use super::*;

#[test]
fn standard_edit_items_have_native_shortcuts() {
    use crate::menu::EditAction as E;
    for (edit, key, shift) in [
        (E::Undo, "z", false),
        (E::Redo, "z", true),
        (E::Cut, "x", false),
        (E::Copy, "c", false),
        (E::Paste, "v", false),
        (E::SelectAll, "a", false),
    ] {
        let item = standard_edit_item(edit);
        assert_eq!((item.key, item.shift), (key, shift));
    }
    for action in [
        NativeEditAction::Cut,
        NativeEditAction::Copy,
        NativeEditAction::Paste,
        NativeEditAction::Undo,
        NativeEditAction::Redo,
        NativeEditAction::SelectAll,
    ] {
        assert_eq!(NativeEditAction::from_tag(action.tag()), Some(action));
    }
    assert_eq!(
        standard_edit_item(crate::menu::EditAction::Paste).native_action,
        Some(NativeEditAction::Paste)
    );
}

#[test]
fn native_edit_shortcuts_reach_egui() {
    for (action, key, shift) in [
        (NativeEditAction::Undo, egui::Key::Z, false),
        (NativeEditAction::Redo, egui::Key::Z, true),
        (NativeEditAction::SelectAll, egui::Key::A, false),
    ] {
        let Some(egui::Event::Key {
            key: actual,
            modifiers,
            pressed,
            ..
        }) = action.event()
        else {
            panic!("Expected a text editing key event");
        };
        assert_eq!(actual, key);
        assert!(pressed && modifiers.command && modifiers.mac_cmd);
        assert_eq!(modifiers.shift, shift);
    }
}

#[test]
fn paste_event_is_delivered_to_the_focused_text_edit() {
    let context = egui::Context::default();
    let id = egui::Id::unique("paste.target");
    let mut value = String::new();
    let mut output = context.run_ui(egui::RawInput::default(), |ui| {
        ui.memory_mut(|memory| memory.request_focus(id));
        ui.input_mut(|input| input.events.push(egui::Event::Paste("pasted".into())));
        ui.add(egui::TextEdit::singleline(&mut value).id(id));
    });
    output.textures_delta.clear();
    assert_eq!(value, "pasted");
}

fn assert_menu_tree_matches_language(root: &NSMenu, language: Language, app_menu_title: &str) {
    fn assert_items(menu: &NSMenu, definitions: &[crate::menu::MenuItem], language: Language) {
        assert_eq!(menu.numberOfItems() as usize, definitions.len());
        let expected_tooltip = crate::i18n::tr_key_for(language, NOT_IMPLEMENTED_TOOLTIP);
        for (index, definition) in definitions.iter().enumerate() {
            let item = menu
                .itemAtIndex(index as isize)
                .expect("expected NSMenuItem at index");
            if definition.separator {
                assert!(item.isSeparatorItem());
                continue;
            }
            let expected = crate::i18n::tr_key_for(language, definition.label_key);
            assert_eq!(item.title().to_string(), expected);
            if !definition.children.is_empty() {
                let child = item.submenu().expect("expected child submenu");
                assert_eq!(child.title().to_string(), expected);
                assert_items(&child, definition.children, language);
            } else if definition.action.is_none() && definition.edit_action.is_none() {
                assert!(!item.isEnabled());
                assert_eq!(
                    item.toolTip().map(|tip| tip.to_string()).as_deref(),
                    Some(expected_tooltip.as_str())
                );
            }
        }
    }

    assert_eq!(root.numberOfItems() as usize, MENUS.len() + 1);
    let app_item = root.itemAtIndex(0).expect("expected winit app menu");
    assert_eq!(app_item.title().to_string(), app_menu_title);
    let app_submenu = app_item.submenu().expect("expected app submenu");
    assert_eq!(app_submenu.title().to_string(), app_menu_title);

    for (index, definition) in MENUS.iter().enumerate() {
        let expected = crate::i18n::tr_key_for(language, definition.title_key);
        let item = root
            .itemAtIndex((index + 1) as isize)
            .expect("expected top-level menu item");
        assert_eq!(item.title().to_string(), expected);
        let submenu = item.submenu().expect("expected top-level submenu");
        assert_eq!(submenu.title().to_string(), expected);
        assert_items(&submenu, definition.items, language);
    }
}

#[test]
fn native_menu_updates_titles_and_preserves_state_across_language_changes() {
    let Some(marker) = MainThreadMarker::new() else {
        return;
    };
    let context = egui::Context::default();
    let root = NSMenu::initWithTitle(NSMenu::alloc(marker), &NSString::from_str("MainMenu"));
    let _ = submenu(marker, &root, "SannyGit");

    let mut native = NativeMenu::new_in_root(marker, &root, &context, Language::English);
    assert_menu_tree_matches_language(&root, Language::English, "SannyGit");

    let enabled_pattern = |action: MenuAction| {
        matches!(
            action,
            MenuAction::Open | MenuAction::Clone | MenuAction::Commit | MenuAction::Preferences
        )
    };
    native.update_enabled(enabled_pattern);
    let before_state: Vec<_> = native
        .items
        .iter()
        .map(|(action, item)| {
            (
                *action,
                item.tag(),
                item.isEnabled(),
                item.keyEquivalent().to_string(),
                item.keyEquivalentModifierMask(),
            )
        })
        .collect();

    native.update_language(Language::Russian);
    assert_menu_tree_matches_language(&root, Language::Russian, "SannyGit");

    let after_state: Vec<_> = native
        .items
        .iter()
        .map(|(action, item)| {
            (
                *action,
                item.tag(),
                item.isEnabled(),
                item.keyEquivalent().to_string(),
                item.keyEquivalentModifierMask(),
            )
        })
        .collect();
    assert_eq!(after_state, before_state);

    native.update_language(Language::English);
    assert_menu_tree_matches_language(&root, Language::English, "SannyGit");
}

#[test]
fn native_menu_starts_in_saved_non_default_language() {
    let Some(marker) = MainThreadMarker::new() else {
        return;
    };
    let context = egui::Context::default();
    let root = NSMenu::initWithTitle(NSMenu::alloc(marker), &NSString::from_str("MainMenu"));
    let _ = submenu(marker, &root, "SannyGit");

    let _native = NativeMenu::new_in_root(marker, &root, &context, Language::Russian);
    assert_menu_tree_matches_language(&root, Language::Russian, "SannyGit");
}

#[test]
fn popup_position_uses_the_usable_bounds_of_the_clicked_display() {
    use objc2_foundation::{NSPoint, NSRect, NSSize};

    let visible = NSRect::new(NSPoint::new(-800.0, -400.0), NSSize::new(800.0, 600.0));
    let menu = NSSize::new(180.0, 240.0);
    for (pointer, expected) in [
        ((-550.0, 100.0), (-550.0, 100.0)),
        ((-550.0, -350.0), (-550.0, -110.0)),
        ((-30.0, -370.0), (-188.0, -130.0)),
        ((-550.0, 199.0), (-550.0, 192.0)),
    ] {
        let origin = popup_origin(NSPoint::new(pointer.0, pointer.1), menu, visible);
        assert_eq!(origin, NSPoint::new(expected.0, expected.1));
    }
}
