use crate::{
    app::SannyGitApp,
    theme::ui_font_size,
    ui::controls::{popup_menu, tooltips::TooltipResponse},
};
use eframe::egui::{Button, FontId, Frame, Margin, Panel, Ui};
pub(super) fn menu_bar(ui: &mut Ui, app: &mut SannyGitApp) {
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
fn menu_items(ui: &mut Ui, app: &mut SannyGitApp, items: &[crate::menu::MenuItem]) {
    // Reserve the shortcut column only when the menu actually shows shortcuts;
    // menus without any shortcut stay as narrow as their labels (like SmartGit).
    let has_shortcut = items.iter().any(|item| {
        item.action.is_some_and(|action| {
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
            let enabled = item
                .action
                .is_some_and(|action| app.menu_action_enabled(action));
            let checked = item
                .action
                .and_then(|action| app.menu_action_checked(action, ui.ctx()));
            let mut button = Button::new(item.label());
            if let Some(shortcut) = item
                .action
                .and_then(|action| action.shortcut(&app.settings.preferences.shortcuts))
            {
                button = button
                    .shortcut_text(crate::shortcuts::format_shortcut_text(ui.ctx(), shortcut));
            }
            let response = ui.add_enabled(enabled, button);
            if checked == Some(true) {
                let center =
                    eframe::egui::pos2(response.rect.left() + 14.0, response.rect.center().y);
                let color = if enabled {
                    ui.visuals().text_color()
                } else {
                    ui.visuals().weak_text_color()
                };
                ui.painter().line(
                    vec![
                        eframe::egui::pos2(center.x - 4.0, center.y),
                        eframe::egui::pos2(center.x - 1.2, center.y + 3.0),
                        eframe::egui::pos2(center.x + 4.5, center.y - 3.2),
                    ],
                    eframe::egui::Stroke::new(1.5, color),
                );
            }
            if let Some(action) = item.action {
                if response.clicked() {
                    app.handle_menu_action(action, ui.ctx());
                    ui.close();
                }
                if let Some(reason) = app.review_blocker(action) {
                    response.disabled_help_text(crate::i18n::tr_key(reason));
                }
            } else {
                response.disabled_help_text(crate::i18n::tr_msg("Not implemented yet"));
            }
        }
    }
}
