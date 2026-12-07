#[cfg(not(test))]
use super::*;

// AppKit tracks a popup in its native event loop and returns after selection or
// cancellation. Keep its target alive for that entire interval.
#[cfg(not(test))]
define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = std::cell::Cell<Option<usize>>]
    struct PopupHandler;
    unsafe impl NSObjectProtocol for PopupHandler {}
    impl PopupHandler {
        #[unsafe(method(selectPopupItem:))]
        fn select_popup_item(&self, sender: &NSMenuItem) {
            self.ivars().set(usize::try_from(sender.tag()).ok());
        }
    }
);

#[cfg(not(test))]
pub(crate) fn popup<T: Clone>(entries: &[crate::ui::PopupMenuEntry<T>]) -> Option<T> {
    if entries.is_empty() {
        return None;
    }
    let marker = MainThreadMarker::new()?;
    let allocated = PopupHandler::alloc(marker).set_ivars(std::cell::Cell::new(None));
    // SAFETY: NSObject initializes the allocated subclass on the main thread.
    let handler: Retained<PopupHandler> = unsafe { msg_send![super(allocated), init] };
    let mut actions = Vec::new();
    let menu = popup_items(marker, entries, &handler, &mut actions);
    let pointer = objc2_app_kit::NSEvent::mouseLocation();
    let screen = objc2_app_kit::NSScreen::screens(marker)
        .iter()
        .find(|screen| {
            let frame = screen.frame();
            pointer.x >= frame.origin.x
                && pointer.x < frame.origin.x + frame.size.width
                && pointer.y >= frame.origin.y
                && pointer.y < frame.origin.y + frame.size.height
        });
    let origin = screen.map_or(pointer, |screen| {
        popup_origin(pointer, menu.size(), screen.visibleFrame())
    });
    menu.popUpMenuPositioningItem_atLocation_inView(None, origin, None);
    handler
        .ivars()
        .get()
        .and_then(|index| actions.get(index).cloned())
}

pub(super) fn popup_origin(
    pointer: objc2_foundation::NSPoint,
    menu: objc2_foundation::NSSize,
    visible: objc2_foundation::NSRect,
) -> objc2_foundation::NSPoint {
    // Leave room for AppKit's menu padding around the content frame.
    const INSET: f64 = 8.0;
    let left = visible.origin.x + INSET;
    let right = visible.origin.x + visible.size.width - INSET;
    let bottom = visible.origin.y + INSET;
    let top = visible.origin.y + visible.size.height - INSET;
    let y = if pointer.y - menu.height < bottom {
        pointer.y + menu.height
    } else {
        pointer.y
    };
    objc2_foundation::NSPoint::new(
        pointer.x.min(right - menu.width).max(left),
        y.max(bottom + menu.height).min(top),
    )
}

#[cfg(not(test))]
fn popup_items<T: Clone>(
    marker: MainThreadMarker,
    entries: &[crate::ui::PopupMenuEntry<T>],
    handler: &PopupHandler,
    actions: &mut Vec<T>,
) -> Retained<NSMenu> {
    use crate::ui::PopupMenuEntry as Entry;
    let menu = NSMenu::initWithTitle(NSMenu::alloc(marker), &NSString::from_str(""));
    menu.setAutoenablesItems(false);
    for entry in entries {
        let item = match entry {
            Entry::Separator => NSMenuItem::separatorItem(marker),
            Entry::Submenu { label, entries } => {
                let item = NSMenuItem::new(marker);
                item.setTitle(&NSString::from_str(label));
                item.setSubmenu(Some(&popup_items(marker, entries, handler, actions)));
                item
            }
            Entry::Item {
                label,
                enabled,
                checked,
                action,
                help,
                shortcut,
            } => {
                // SAFETY: PopupHandler implements this selector with NSMenuItem's action ABI.
                let item = unsafe {
                    NSMenuItem::initWithTitle_action_keyEquivalent(
                        NSMenuItem::alloc(marker),
                        &NSString::from_str(label),
                        Some(sel!(selectPopupItem:)),
                        &NSString::from_str(""),
                    )
                };
                if let Some(shortcut) = shortcut {
                    use eframe::egui::Key;
                    use objc2_app_kit::NSEventModifierFlags as Flags;
                    let key = match shortcut.logical_key {
                        Key::ArrowUp => "\u{f700}".into(),
                        Key::F2 => "\u{f705}".into(),
                        Key::F7 => "\u{f70a}".into(),
                        key => key.name().to_ascii_lowercase(),
                    };
                    let mut modifiers = Flags::empty();
                    if shortcut.modifiers.command {
                        modifiers |= Flags::Command;
                    }
                    if shortcut.modifiers.ctrl {
                        modifiers |= Flags::Control;
                    }
                    if shortcut.modifiers.alt {
                        modifiers |= Flags::Option;
                    }
                    if shortcut.modifiers.shift {
                        modifiers |= Flags::Shift;
                    }
                    item.setKeyEquivalent(&NSString::from_str(&key));
                    item.setKeyEquivalentModifierMask(modifiers);
                }
                item.setTag(actions.len() as isize);
                actions.push(action.clone());
                item.setEnabled(*enabled);
                if *checked {
                    item.setState(1);
                }
                if !help.is_empty() {
                    item.setToolTip(Some(&NSString::from_str(help)));
                }
                // SAFETY: popup retains the handler until native tracking finishes.
                unsafe {
                    item.setTarget(Some(handler));
                }
                item
            }
        };
        menu.addItem(&item);
    }
    menu
}
