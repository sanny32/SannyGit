use crate::{
    app::SannyGitApp,
    ui::controls::{menu_rows, popup_menu, tooltips::TooltipResponse},
};
use eframe::egui::{Frame, Margin, Panel, Ui};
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
                    style.override_font_id = Some(eframe::egui::TextStyle::Body.resolve(style));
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
    menu_rows::metrics(ui);
    for item in items {
        if item.separator {
            menu_rows::separator(ui);
        } else if !item.children.is_empty() {
            menu_rows::submenu(ui, &item.label(), |ui| {
                menu_items(ui, app, item.children);
            });
        } else {
            let enabled = item
                .action
                .is_some_and(|action| app.menu_action_enabled(action));
            let checked = item
                .action
                .and_then(|action| app.menu_action_checked(action, ui.ctx()));
            let shortcut = item
                .action
                .and_then(|action| action.shortcut(&app.settings.preferences.shortcuts));
            let response = if item.external {
                menu_rows::external_row(
                    ui,
                    &item.label(),
                    enabled,
                    checked == Some(true),
                    shortcut.as_ref(),
                )
            } else {
                menu_rows::row(
                    ui,
                    &item.label(),
                    enabled,
                    checked == Some(true),
                    shortcut.as_ref(),
                )
            };
            if let Some(action) = item.action {
                if response.clicked() {
                    app.handle_menu_action(action, ui.ctx());
                    ui.close();
                }
                if let Some(reason) = app.review_blocker(action) {
                    response.disabled_help_text(crate::i18n::tr_key(reason));
                }
            }
        }
    }
}

#[cfg(all(test, not(target_os = "macos")))]
mod tests {
    use super::*;
    use crate::theme::ThemeChoice;
    use eframe::egui::{self, Context, Pos2, RawInput, Rect};

    #[test]
    fn menu_bar_and_all_menu_items_render_cleanly() {
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        ThemeChoice::Light.apply(&ctx);
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1024.0, 640.0))),
                ..Default::default()
            },
            |ui| {
                menu_bar(ui, &mut app);
                egui::CentralPanel::default().show(ui, |ui| {
                    for menu in crate::menu::MENUS {
                        menu_items(ui, &mut app, menu.items);
                    }
                });
            },
        );
        out.textures_delta.clear();
    }
}
