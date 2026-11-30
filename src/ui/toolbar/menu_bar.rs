use crate::{
    app::SannyGitApp,
    theme::ui_font_size,
    ui::controls::{popup_menu, tooltips::TooltipResponse},
};
use eframe::egui::{Button, FontId, Frame, Margin, Panel, Ui};
pub(super) fn menu_bar(ui: &mut Ui, app: &mut SannyGitApp) {
    remember_edit_target(ui.ctx());
    let palette = app.palette();
    Panel::top("working_tree.menu")
        .exact_size(30.0)
        .frame(Frame::new().fill(palette.header).inner_margin(Margin {
            left: 8,
            right: 8,
            top: 3,
            bottom: 3,
        }))
        .show(ui, |ui| {
            // MenuBar creates its horizontal layout before applying its own style.
            ui.spacing_mut().interact_size.y = 24.0;
            eframe::egui::MenuBar::new()
                .config(popup_menu::config(palette))
                .style(|style: &mut eframe::egui::Style| {
                    eframe::egui::containers::menu::menu_style(style);
                    style.spacing.item_spacing.x = 0.0;
                    style.spacing.button_padding.x = 8.0;
                    style.spacing.interact_size.y = 24.0;
                    style.override_font_id = Some(FontId::proportional(ui_font_size()));
                })
                .ui(ui, |ui| {
                    for menu in crate::menu::MENUS {
                        ui.menu_button(menu.title(), |ui| {
                            menu_items(ui, app, menu.items);
                        });
                    }
                });
        });
}

#[cfg(not(target_os = "macos"))]
pub(super) fn remember_edit_target(context: &eframe::egui::Context) {
    let key = eframe::egui::Id::unique("menu.edit.target");
    if context.text_edit_focused() {
        if let Some(target) = context.memory(|memory| memory.focused()) {
            context.data_mut(|data| data.insert_temp(key, target));
        }
    } else if !eframe::egui::Popup::is_any_open(context) {
        context.data_mut(|data| data.remove::<eframe::egui::Id>(key));
    }
}

#[cfg(not(target_os = "macos"))]
pub(super) fn edit_target(context: &eframe::egui::Context) -> Option<eframe::egui::Id> {
    context.data(|data| data.get_temp(eframe::egui::Id::unique("menu.edit.target")))
}

#[cfg(not(target_os = "macos"))]
pub(super) fn perform_edit(context: &eframe::egui::Context, action: crate::menu::EditAction) {
    let Some(target) = edit_target(context) else {
        return;
    };
    // Clicking a menu item must not redirect the edit away from the original field.
    context.memory_mut(|memory| memory.request_focus(target));
    if let Some(event) = action.event() {
        context.input_mut(|input| input.events.push(event));
    } else {
        context.send_viewport_cmd(eframe::egui::ViewportCommand::RequestPaste);
    }
    context.request_repaint();
}

#[cfg(not(target_os = "macos"))]
fn menu_items(ui: &mut Ui, app: &mut SannyGitApp, items: &[crate::menu::MenuItem]) {
    // Reserve the shortcut column only when the menu actually shows shortcuts;
    // menus without any shortcut stay as narrow as their labels (like SmartGit).
    let has_shortcut = items.iter().any(|item| {
        item.edit_action.is_some()
            || item.action.is_some_and(|action| {
                action
                    .shortcut(&app.settings.preferences.shortcuts)
                    .is_some()
            })
    });
    if has_shortcut {
        ui.set_min_width(280.0);
    }
    for item in items {
        if item.separator {
            popup_menu::separator(ui);
        } else if !item.children.is_empty() {
            popup_menu::submenu(ui, &item.label(), |ui| {
                menu_items(ui, app, item.children);
            });
        } else {
            if let Some(edit) = item.edit_action {
                let target = edit_target(ui.ctx());
                let has_selection = target
                    .and_then(|id| eframe::egui::text_edit::TextEditState::load(ui.ctx(), id))
                    .and_then(|state| state.cursor.char_range())
                    .is_some_and(|range| !range.is_empty());
                let enabled = target.is_some()
                    && (!matches!(
                        edit,
                        crate::menu::EditAction::Cut | crate::menu::EditAction::Copy
                    ) || has_selection);
                if ui
                    .add_enabled(
                        enabled,
                        Button::new(item.label())
                            .shortcut_text(ui.ctx().format_shortcut(&edit.shortcut())),
                    )
                    .disabled_help_text(crate::i18n::tr_msg(
                        "Focus a text field; Cut and Copy require selected text",
                    ))
                    .clicked()
                {
                    perform_edit(ui.ctx(), edit);
                    ui.close();
                }
                continue;
            }
            let enabled = item
                .action
                .is_some_and(|action| app.menu_action_enabled(action));
            let mut button = Button::new(item.label());
            if let Some(shortcut) = item
                .action
                .and_then(|action| action.shortcut(&app.settings.preferences.shortcuts))
            {
                button = button.shortcut_text(ui.ctx().format_shortcut(&shortcut));
            }
            let response = ui.add_enabled(enabled, button);
            if let Some(action) = item.action {
                if response.clicked() {
                    app.handle_menu_action(action, ui.ctx());
                    ui.close();
                }
            } else {
                response.disabled_help_text(crate::i18n::tr_msg("Not implemented yet"));
            }
        }
    }
}
