//! SmartGit-aligned keyboard shortcuts and user overrides.

mod catalog;

pub use self::catalog::catalog;
use crate::menu::MenuAction;
use eframe::egui::{Key, KeyboardShortcut, Modifiers};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShortcutOverride {
    Custom(StoredShortcut),
    Cleared,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShortcutBindings {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub overrides: BTreeMap<String, ShortcutOverride>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredShortcut {
    pub modifiers: u16,
    pub key: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BranchShortcut {
    CheckOut,
    Merge,
    RebaseHeadTo,
    Push,
    PushTo,
    Log,
    Reset,
    ResetAdvanced,
    Rename,
    Copy,
    FastForward,
    SetTracking,
    StopTracking,
    CopyMessage,
    CopyId,
}

pub struct ShortcutCommand {
    pub id: &'static str,
    pub category_key: &'static str,
    #[cfg_attr(all(target_os = "macos", not(test)), allow(dead_code))]
    pub menu_action: Option<MenuAction>,
    pub branch: Option<BranchShortcut>,
    pub default: Option<KeyboardShortcut>,
}

#[cfg(target_os = "macos")]
const REMOTE_MODIFIERS: Modifiers = Modifiers::COMMAND;
#[cfg(not(target_os = "macos"))]
const REMOTE_MODIFIERS: Modifiers = Modifiers::ALT;

const PRIMARY_MODIFIERS: Modifiers = Modifiers::COMMAND;

pub fn default_shortcut(id: &str) -> Option<KeyboardShortcut> {
    catalog()
        .iter()
        .find(|entry| entry.id == id)
        .and_then(|entry| entry.default)
}

impl ShortcutCommand {
    pub fn label(&self) -> String {
        let key = match self.id {
            "tools.open_in_file_manager" => crate::menu::OPEN_IN_FILE_MANAGER_LABEL_KEY,
            "tools.reveal" => crate::menu::REVEAL_LABEL_KEY,
            other => other,
        };
        crate::i18n::tr_key(key)
    }

    pub fn category(&self) -> String {
        crate::i18n::tr_key(self.category_key)
    }
}

impl ShortcutBindings {
    pub fn effective(&self, id: &str) -> Option<KeyboardShortcut> {
        match self.overrides.get(id) {
            Some(ShortcutOverride::Cleared) => None,
            Some(ShortcutOverride::Custom(stored)) => stored.to_egui(),
            None => default_shortcut(id),
        }
    }

    #[cfg(any(not(target_os = "macos"), test))]
    pub fn menu_action(&self, action: MenuAction) -> Option<KeyboardShortcut> {
        let id = catalog()
            .iter()
            .find(|entry| entry.menu_action == Some(action))?
            .id;
        self.effective(id)
    }

    pub fn branch(&self, kind: BranchShortcut) -> Option<KeyboardShortcut> {
        let id = catalog()
            .iter()
            .find(|entry| entry.branch == Some(kind))?
            .id;
        self.effective(id)
    }

    pub fn assign(&mut self, id: &str, shortcut: Option<KeyboardShortcut>) {
        match shortcut {
            Some(shortcut) if default_shortcut(id) == Some(shortcut) => {
                self.overrides.remove(id);
            }
            Some(shortcut) => {
                self.overrides.insert(
                    id.to_owned(),
                    ShortcutOverride::Custom(StoredShortcut::from_egui(shortcut)),
                );
            }
            None => {
                self.overrides
                    .insert(id.to_owned(), ShortcutOverride::Cleared);
            }
        }
    }

    pub fn reset(&mut self, id: &str) {
        self.overrides.remove(id);
    }

    pub fn is_customized(&self, id: &str) -> bool {
        self.overrides.contains_key(id)
    }

    pub fn conflicts_for(&self, id: &str, shortcut: KeyboardShortcut) -> Vec<&'static str> {
        catalog()
            .iter()
            .filter(|command| command.id != id)
            .filter(|command| {
                self.effective(command.id)
                    .is_some_and(|assigned| chords_equivalent(assigned, shortcut))
            })
            .map(|command| command.id)
            .collect()
    }

    pub fn assign_resolving(&mut self, id: &str, shortcut: KeyboardShortcut, clear_others: bool) {
        if clear_others {
            let others = self.conflicts_for(id, shortcut);
            for other in others {
                self.assign(other, None);
            }
        }
        self.assign(id, Some(shortcut));
    }

    #[cfg(any(not(target_os = "macos"), test))]
    pub fn menu_actions_with_shortcuts() -> impl Iterator<Item = MenuAction> + 'static {
        catalog().iter().filter_map(|entry| entry.menu_action)
    }
}

/// Ctrl and Command name the same physical key on Windows and Linux.
pub fn chords_equivalent(left: KeyboardShortcut, right: KeyboardShortcut) -> bool {
    if left.logical_key != right.logical_key
        || left.modifiers.alt != right.modifiers.alt
        || left.modifiers.shift != right.modifiers.shift
    {
        return false;
    }
    if cfg!(target_os = "macos") {
        return left.modifiers.ctrl == right.modifiers.ctrl
            && left.modifiers.command == right.modifiers.command
            && left.modifiers.mac_cmd == right.modifiers.mac_cmd;
    }
    let left_primary = left.modifiers.ctrl || left.modifiers.command;
    let right_primary = right.modifiers.ctrl || right.modifiers.command;
    left_primary == right_primary
}

impl StoredShortcut {
    pub fn from_egui(shortcut: KeyboardShortcut) -> Self {
        let mut bits = 0u16;
        if shortcut.modifiers.ctrl {
            bits |= 1;
        }
        if shortcut.modifiers.shift {
            bits |= 2;
        }
        if shortcut.modifiers.alt {
            bits |= 4;
        }
        if shortcut.modifiers.mac_cmd {
            bits |= 8;
        }
        if shortcut.modifiers.command {
            bits |= 16;
        }
        Self {
            modifiers: bits,
            key: shortcut.logical_key.name().to_string(),
        }
    }

    pub fn to_egui(&self) -> Option<KeyboardShortcut> {
        let key = key_from_name(&self.key)?;
        let mut modifiers = Modifiers::NONE;
        if self.modifiers & 1 != 0 {
            modifiers = modifiers.plus(Modifiers::CTRL);
        }
        if self.modifiers & 2 != 0 {
            modifiers = modifiers.plus(Modifiers::SHIFT);
        }
        if self.modifiers & 4 != 0 {
            modifiers = modifiers.plus(Modifiers::ALT);
        }
        if self.modifiers & 8 != 0 {
            modifiers = modifiers.plus(Modifiers::MAC_CMD);
        }
        if self.modifiers & 16 != 0 {
            modifiers = modifiers.plus(Modifiers::COMMAND);
        }
        Some(KeyboardShortcut::new(modifiers, key))
    }
}

fn key_from_name(name: &str) -> Option<Key> {
    match name {
        "enter" | "Enter" => Some(Key::Enter),
        "comma" | "Comma" => Some(Key::Comma),
        "-" | "minus" | "Minus" => Some(Key::Minus),
        "del" | "delete" | "Delete" => Some(Key::Delete),
        "pageup" | "PageUp" => Some(Key::PageUp),
        "pagedown" | "PageDown" => Some(Key::PageDown),
        "ins" | "insert" | "Insert" => Some(Key::Insert),
        "backspace" | "Backspace" => Some(Key::Backspace),
        _ => catalog_keys().find(|key| key.name().eq_ignore_ascii_case(name)),
    }
}

fn catalog_keys() -> impl Iterator<Item = Key> {
    [
        Key::A,
        Key::B,
        Key::C,
        Key::D,
        Key::E,
        Key::F,
        Key::G,
        Key::H,
        Key::I,
        Key::J,
        Key::K,
        Key::L,
        Key::M,
        Key::N,
        Key::O,
        Key::P,
        Key::Q,
        Key::R,
        Key::S,
        Key::T,
        Key::U,
        Key::V,
        Key::W,
        Key::X,
        Key::Y,
        Key::Z,
        Key::Num0,
        Key::Num1,
        Key::Num2,
        Key::Num3,
        Key::Num4,
        Key::Num5,
        Key::Num6,
        Key::Num7,
        Key::Num8,
        Key::Num9,
        Key::F1,
        Key::F2,
        Key::F3,
        Key::F4,
        Key::F5,
        Key::F6,
        Key::F7,
        Key::F8,
        Key::F9,
        Key::F10,
        Key::F11,
        Key::F12,
        Key::Minus,
        Key::Delete,
        Key::ArrowUp,
        Key::ArrowDown,
        Key::PageUp,
        Key::PageDown,
        Key::Insert,
        Key::Backspace,
    ]
    .into_iter()
}

pub fn format_shortcut_text(ctx: &eframe::egui::Context, shortcut: KeyboardShortcut) -> String {
    let text = ctx.format_shortcut(&shortcut);
    let font = eframe::egui::TextStyle::Button.resolve(&ctx.style_of(ctx.theme()));
    let supported = ctx.fonts_mut(|fonts| fonts.has_glyphs(&font, &text));
    readable_shortcut_text(&text, shortcut, ctx.os().is_mac(), supported)
}

fn readable_shortcut_text(
    text: &str,
    shortcut: KeyboardShortcut,
    is_mac: bool,
    supported: bool,
) -> String {
    if supported {
        space_modifier_symbols(text)
    } else {
        // Use names for the entire chord, including special keys. Mixing missing
        // key symbols with readable modifier names still produces tofu boxes.
        shortcut.format(&eframe::egui::ModifierNames::NAMES, is_mac)
    }
}

fn space_modifier_symbols(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(character) = chars.next() {
        result.push(character);
        if matches!(character, '⌥' | '⌃' | '⇧' | '⌘')
            && chars.peek().is_some_and(|next| !next.is_whitespace())
        {
            result.push(' ');
        }
    }
    result
}

pub fn shortcut_from_input(key: Key, modifiers: Modifiers) -> Option<KeyboardShortcut> {
    if modifiers == Modifiers::NONE && matches!(key, Key::Escape | Key::Tab) {
        return None;
    }
    let shortcut = KeyboardShortcut::new(modifiers, key);
    if modifiers == Modifiers::NONE
        && !matches!(
            key,
            Key::Delete | Key::F2 | Key::F5 | Key::F6 | Key::F7 | Key::F11
        )
    {
        return None;
    }
    Some(shortcut)
}

#[cfg(test)]
fn parse_shortcut_text(text: &str) -> Option<KeyboardShortcut> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let mut modifiers = Modifiers::NONE;
    let mut key_part = None;
    for part in text.split('+') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => modifiers = modifiers.plus(Modifiers::CTRL),
            "shift" => modifiers = modifiers.plus(Modifiers::SHIFT),
            "alt" => modifiers = modifiers.plus(Modifiers::ALT),
            "cmd" | "command" | "meta" => modifiers = modifiers.plus(Modifiers::COMMAND),
            _ => key_part = Some(part.to_string()),
        }
    }
    let key_name = key_part?;
    let key = key_from_name(&key_name)?;
    Some(KeyboardShortcut::new(modifiers, key))
}

#[cfg(not(target_os = "macos"))]
pub fn menu_action_shortcut(
    bindings: &ShortcutBindings,
    action: MenuAction,
) -> Option<KeyboardShortcut> {
    bindings.menu_action(action)
}

#[cfg(test)]
mod tests;
