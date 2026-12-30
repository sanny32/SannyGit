//! macOS menu bar. AppKit callbacks enqueue actions instead of borrowing the egui app.
use eframe::egui;
use objc2::{define_class, msg_send, rc::Retained, sel, AnyThread, DefinedClass, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSAttributedStringAttachmentConveniences, NSImage, NSMenu, NSMenuItem,
    NSTextAttachment,
};
use objc2_foundation::{
    MainThreadMarker, NSAttributedString, NSCopying, NSMutableAttributedString, NSObject,
    NSObjectProtocol, NSPoint, NSProcessInfo, NSRect, NSSize, NSString,
};
use std::cell::Cell;
use std::sync::mpsc::{self, Receiver, Sender};

use crate::menu::{MenuAction, MENUS};
use crate::preferences::Language;

pub fn set_application_name() {
    // Winit uses the process name for the About, Hide and Quit labels.
    NSProcessInfo::processInfo().setProcessName(&NSString::from_str(crate::branding::APP_NAME));
}

struct HandlerState {
    sender: Sender<MenuAction>,
    context: egui::Context,
    actions: Vec<MenuAction>,
}

define_class!(
    // SAFETY: NSObject has no additional subclassing requirements. The handler
    // lives and receives AppKit callbacks exclusively on the main thread.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = HandlerState]
    struct MenuHandler;

    unsafe impl NSObjectProtocol for MenuHandler {}

    impl MenuHandler {
        // SAFETY: AppKit passes the NSMenuItem that invokes this action.
        #[unsafe(method(performMenuAction:))]
        fn perform_menu_action(&self, sender: &NSMenuItem) {
            if let Ok(index) = usize::try_from(sender.tag()) {
                if let Some(action) = self.ivars().actions.get(index).copied() { self.enqueue(action); }
            }
        }
    }
);

impl MenuHandler {
    fn new(marker: MainThreadMarker, state: HandlerState) -> Retained<Self> {
        let object = Self::alloc(marker).set_ivars(state);
        // SAFETY: NSObject's init initializes this allocated subclass.
        unsafe { msg_send![super(object), init] }
    }

    fn enqueue(&self, action: MenuAction) {
        let _ = self.ivars().sender.send(action);
        self.ivars().context.request_repaint();
    }
}

enum LocalizedEntry {
    Submenu {
        key: &'static str,
        item: Retained<NSMenuItem>,
        menu: Retained<NSMenu>,
    },
    Item {
        key: &'static str,
        item: Retained<NSMenuItem>,
        external: bool,
    },
}

#[derive(Default, Clone)]
struct ItemState {
    enabled: Cell<Option<bool>>,
    tooltip: Cell<Option<(Language, &'static str)>>,
    checked: Cell<Option<bool>>,
}

pub struct NativeMenu {
    states: Vec<ItemState>,
    _handler: Retained<MenuHandler>,
    language: Language,
    items: Vec<(MenuAction, Retained<NSMenuItem>)>,
    localized: Vec<LocalizedEntry>,
    receiver: Receiver<MenuAction>,
}

impl NativeMenu {
    pub fn new(context: &egui::Context, language: Language) -> Option<Self> {
        let marker = MainThreadMarker::new()?;
        let application = NSApplication::sharedApplication(marker);
        // Extend winit's application menu and keep its system actions.
        let root = application.mainMenu()?;
        Some(Self::new_in_root(marker, &root, context, language))
    }

    fn new_in_root(
        marker: MainThreadMarker,
        root: &NSMenu,
        context: &egui::Context,
        language: Language,
    ) -> Self {
        let (sender, receiver) = mpsc::channel();
        let handler = MenuHandler::new(
            marker,
            HandlerState {
                sender,
                context: context.clone(),
                actions: crate::menu::actions(),
            },
        );
        let mut items = Vec::new();
        let mut localized = Vec::new();
        let application_menu = root.itemAtIndex(0).and_then(|item| item.submenu());
        for definition in MENUS {
            let title = crate::i18n::tr_key_for(language, definition.title_key);
            let (item, menu) = submenu(marker, root, &title);
            localized.push(LocalizedEntry::Submenu {
                key: definition.title_key,
                item,
                menu: menu.clone(),
            });
            append_items(
                marker,
                &menu,
                definition.items,
                language,
                &handler,
                &mut items,
                &mut localized,
            );
            if let Some(application_menu) = application_menu
                .as_deref()
                .filter(|_| definition.title_key == "menu_title.help")
            {
                move_about_to_application_menu(&menu, application_menu, &items);
            }
        }
        Self {
            states: vec![ItemState::default(); items.len()],
            _handler: handler,
            language,
            items,
            localized,
            receiver,
        }
    }

    pub fn update_language(&mut self, language: Language) {
        if self.language == language {
            return;
        }
        self.language = language;
        for entry in &self.localized {
            match entry {
                LocalizedEntry::Submenu { key, item, menu } => {
                    let title = NSString::from_str(&crate::i18n::tr_key_for(language, key));
                    item.setTitle(&title);
                    menu.setTitle(&title);
                }
                LocalizedEntry::Item {
                    key,
                    item,
                    external,
                } => {
                    apply_menu_title(item, &crate::i18n::tr_key_for(language, key), *external);
                }
            }
        }
    }

    pub fn update_enabled(
        &self,
        enabled: impl Fn(MenuAction) -> bool,
        review_blocker: impl Fn(MenuAction) -> Option<&'static str>,
    ) {
        for ((action, item), previous) in self.items.iter().zip(&self.states) {
            let enabled = enabled(*action);
            if previous.enabled.replace(Some(enabled)) != Some(enabled) {
                item.setEnabled(enabled);
            }
            let tooltip = review_blocker(*action).map(|key| (self.language, key));
            if previous.tooltip.replace(tooltip) != tooltip {
                let text = tooltip.map(|(language, key)| {
                    NSString::from_str(&crate::i18n::tr_key_for(language, key))
                });
                item.setToolTip(text.as_deref());
            }
        }
    }
    pub fn update_checked(&self, checked: impl Fn(MenuAction) -> Option<bool>) {
        for ((action, item), previous) in self.items.iter().zip(&self.states) {
            if let Some(state) = checked(*action) {
                if previous.checked.replace(Some(state)) != Some(state) {
                    item.setState(if state { 1 } else { 0 });
                }
            }
        }
    }
    pub fn take_actions(&self) -> Vec<MenuAction> {
        self.receiver.try_iter().collect()
    }
}

fn move_about_to_application_menu(
    help: &NSMenu,
    application: &NSMenu,
    items: &[(MenuAction, Retained<NSMenuItem>)],
) {
    let Some((_, about)) = items
        .iter()
        .find(|(action, _)| *action == MenuAction::About)
    else {
        return;
    };
    let index = help.indexOfItem(about);
    if index < 0 {
        return;
    }
    help.removeItem(about);
    if index > 0 {
        if let Some(separator) = help
            .itemAtIndex(index - 1)
            .filter(|item| item.isSeparatorItem())
        {
            help.removeItem(&separator);
        }
    }
    if let Some(stock_about) = application
        .itemArray()
        .iter()
        .find(|item| item.action() == Some(sel!(orderFrontStandardAboutPanel:)))
    {
        application.removeItem(&stock_about);
    }
    application.insertItem_atIndex(about, 0);
}

impl Drop for NativeMenu {
    fn drop(&mut self) {
        // Detach the weak target before releasing the retained handler.
        for (_, item) in &self.items {
            item.setEnabled(false);
            // SAFETY: nil removes the callback target and selector.
            unsafe {
                item.setTarget(None);
                item.setAction(None);
            }
        }
    }
}

fn submenu(
    marker: MainThreadMarker,
    root: &NSMenu,
    title: &str,
) -> (Retained<NSMenuItem>, Retained<NSMenu>) {
    let title = NSString::from_str(title);
    let menu = NSMenu::initWithTitle(NSMenu::alloc(marker), &title);
    menu.setAutoenablesItems(false);
    let item = NSMenuItem::new(marker);
    item.setTitle(&title);
    item.setSubmenu(Some(&menu));
    root.addItem(&item);
    (item, menu)
}

#[allow(clippy::too_many_arguments)]
fn append_items(
    marker: MainThreadMarker,
    menu: &NSMenu,
    definitions: &[crate::menu::MenuItem],
    language: Language,
    handler: &MenuHandler,
    items: &mut Vec<(MenuAction, Retained<NSMenuItem>)>,
    localized: &mut Vec<LocalizedEntry>,
) {
    for definition in definitions {
        if definition.separator {
            menu.addItem(&NSMenuItem::separatorItem(marker));
            continue;
        }
        let label = crate::i18n::tr_key_for(language, definition.label_key);
        // SAFETY: The selector below has AppKit's NSMenuItem target/action ABI.
        let item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(marker),
                &NSString::from_str(&label),
                definition.action.map(|_| sel!(performMenuAction:)),
                &NSString::from_str(
                    definition
                        .action
                        .map_or("", |action| menu_key_equivalent(action).0),
                ),
            )
        };
        if !definition.children.is_empty() {
            let child = NSMenu::initWithTitle(NSMenu::alloc(marker), &NSString::from_str(&label));
            child.setAutoenablesItems(false);
            localized.push(LocalizedEntry::Submenu {
                key: definition.label_key,
                item: item.clone(),
                menu: child.clone(),
            });
            append_items(
                marker,
                &child,
                definition.children,
                language,
                handler,
                items,
                localized,
            );
            item.setSubmenu(Some(&child));
        } else if let Some(action) = definition.action {
            item.setTag(items.len() as isize);
            if let Some(modifiers) = menu_key_equivalent(action).1 {
                item.setKeyEquivalentModifierMask(modifiers);
            }
            // SAFETY: NativeMenu retains the handler until its targets are detached.
            unsafe {
                item.setTarget(Some(handler));
            }
            item.setEnabled(matches!(
                action,
                MenuAction::NewWindow
                    | MenuAction::Open
                    | MenuAction::ShowToolbar
                    | MenuAction::FullScreen
                    | MenuAction::AddGroup
                    | MenuAction::Clone
                    | MenuAction::SearchRepositories
                    | MenuAction::EditUserConfig
                    | MenuAction::GitVersion
                    | MenuAction::GitLfsVersion
                    | MenuAction::GitConfig
                    | MenuAction::Preferences
                    | MenuAction::Close
                    | MenuAction::Exit
                    | MenuAction::CheckForUpdates
                    | MenuAction::About
            ));
            items.push((action, item.clone()));
            localized.push(LocalizedEntry::Item {
                key: definition.label_key,
                item: item.clone(),
                external: definition.external,
            });
        } else {
            item.setEnabled(false);
            localized.push(LocalizedEntry::Item {
                key: definition.label_key,
                item: item.clone(),
                external: false,
            });
        }
        if definition.external {
            apply_menu_title(&item, &label, true);
        }
        menu.addItem(&item);
    }
}

fn apply_menu_title(item: &NSMenuItem, title: &str, external: bool) {
    let title = NSString::from_str(title);
    item.setTitle(&title);
    let mark = external.then(|| external_link_title(&title)).flatten();
    item.setAttributedTitle(mark.as_deref());
}

/// Title plus the external-link mark. The plain `title` stays unchanged for shortcuts
/// and for tests; AppKit draws this attributed string instead.
fn external_link_title(title: &NSString) -> Option<Retained<NSAttributedString>> {
    let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str("arrow.up.forward.square"),
        None,
    )?;
    image.setSize(NSSize {
        width: 12.0,
        height: 12.0,
    });
    image.setTemplate(true);
    let attachment = NSTextAttachment::new();
    attachment.setImage(Some(&image));
    attachment.setBounds(NSRect {
        origin: NSPoint { x: 0.0, y: -2.0 },
        size: NSSize {
            width: 12.0,
            height: 12.0,
        },
    });
    let text = NSMutableAttributedString::initWithString(NSMutableAttributedString::alloc(), title);
    text.appendAttributedString(&NSAttributedString::initWithString(
        NSAttributedString::alloc(),
        &NSString::from_str("\u{2004}"),
    ));
    text.appendAttributedString(&NSAttributedString::attributedStringWithAttachment(
        &attachment,
    ));
    Some(text.copy())
}

fn menu_key_equivalent(
    action: MenuAction,
) -> (&'static str, Option<objc2_app_kit::NSEventModifierFlags>) {
    use objc2_app_kit::NSEventModifierFlags as Mod;
    match action {
        MenuAction::Open => ("o", None),
        MenuAction::Clone => ("o", Some(Mod::Command | Mod::Shift)),
        MenuAction::NewWindow => ("n", None),
        MenuAction::FilterFiles => ("f", None),
        MenuAction::SelectCommittableFiles => ("a", Some(Mod::Command | Mod::Option)),
        MenuAction::CopyPath => ("c", Some(Mod::Command | Mod::Control)),
        MenuAction::CopyRelativePath => ("c", Some(Mod::Command | Mod::Shift)),
        MenuAction::Preferences => (",", None),
        MenuAction::PreviousChange => ("\u{f709}", Some(Mod::Shift)),
        MenuAction::NextChange => ("\u{f709}", Some(Mod::empty())),
        MenuAction::ReviewCreatePullRequest => ("u", Some(Mod::Control | Mod::Option)),
        MenuAction::ReviewSync => ("\u{f708}", Some(Mod::Shift)),
        MenuAction::Refresh => ("\u{f708}", Some(Mod::empty())),
        MenuAction::ShowSubdirectoryFiles => ("0", None),
        MenuAction::ShowUnversionedFiles => ("2", None),
        MenuAction::ShowIgnoredFiles => ("3", None),
        MenuAction::ShowOnlyStagedFiles => ("6", None),
        MenuAction::ShowRenameSource => ("7", None),
        MenuAction::Pull => ("\u{f72d}", None),
        MenuAction::Fetch => ("\u{f72d}", Some(Mod::Command | Mod::Shift)),
        MenuAction::Synchronize => ("y", None),
        MenuAction::Push => ("\u{f72c}", None),
        MenuAction::PushTo => ("\u{f72c}", Some(Mod::Command | Mod::Shift)),
        MenuAction::Stage => ("t", None),
        MenuAction::Unstage => ("t", Some(Mod::Command | Mod::Shift)),
        MenuAction::Ignore => ("i", None),
        MenuAction::ResolveConflict => ("v", Some(Mod::Command | Mod::Shift)),
        MenuAction::Commit => ("k", None),
        MenuAction::Reset => ("r", None),
        MenuAction::ResetAdvanced => ("r", Some(Mod::Command | Mod::Shift)),
        MenuAction::Remove => ("-", None),
        MenuAction::StashAll => ("s", None),
        MenuAction::ApplyStash => ("s", Some(Mod::Command | Mod::Shift)),
        MenuAction::SwitchBranch => ("g", None),
        MenuAction::Merge => ("m", None),
        MenuAction::CherryPick => ("m", Some(Mod::Command | Mod::Shift)),
        MenuAction::Revert => ("m", Some(Mod::Command | Mod::Option)),
        MenuAction::Rebase => ("d", None),
        MenuAction::CreateBranch => ("\u{f70a}", Some(Mod::empty())),
        MenuAction::AddTag => ("\u{f70a}", Some(Mod::Shift)),
        MenuAction::ShowChanges => ("\u{f707}", Some(Mod::empty())),
        MenuAction::ReloadHistory => ("l", None),
        // Discard (⌘Z), Delete (Del), and F2 renames omit AppKit key equivalents so
        // focused egui text fields keep standard Undo/Delete behavior on macOS.
        MenuAction::FullScreen => ("f", Some(Mod::Command | Mod::Control)),
        MenuAction::Close => ("\u{f707}", Some(Mod::Control)),
        MenuAction::Exit => ("x", Some(Mod::Option)),
        MenuAction::RepositorySettings => ("\r", Some(Mod::Option)),
        _ => ("", None),
    }
}

#[cfg(target_os = "macos")]
mod popup;
#[cfg(all(target_os = "macos", not(test)))]
pub(crate) use self::popup::popup;
#[cfg(all(target_os = "macos", test))]
use self::popup::popup_origin;

#[cfg(test)]
mod tests;
