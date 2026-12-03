//! Keyboard focus helpers for tab order and custom regions.
use eframe::egui::{Id, Rect, Response, Sense, StrokeKind, Ui, WidgetInfo};

/// Region that participates in tab order without taking pointer events from widgets
/// painted later in the same area (for example a file list body).
pub fn noninteractive_region(ui: &mut Ui, id: Id, rect: Rect, role_label: &str) -> Response {
    let label = role_label.to_owned();
    let response = ui.interact(rect, id, Sense::focusable_noninteractive());
    response
        .widget_info(move || WidgetInfo::labeled(eframe::egui::Role::ListBox, true, label.clone()));
    if response.has_focus() {
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                id,
                eframe::egui::EventFilter {
                    vertical_arrows: true,
                    ..Default::default()
                },
            );
        });
        ui.painter()
            .rect_stroke(rect, 0.0, ui.visuals().selection.stroke, StrokeKind::Inside);
    }
    response
}

#[cfg(test)]
mod tests {
    use crate::{
        app::SannyGitApp,
        theme::{install_fonts, ThemeChoice},
        ui::{changes, commit_panel, settings::window_contents},
    };
    use eframe::egui::{Context, Event, Id, Key, Modifiers, Pos2, RawInput, Rect, Vec2};

    fn tab_event(shift: bool) -> Event {
        Event::Key {
            key: Key::Tab,
            pressed: true,
            repeat: false,
            modifiers: if shift {
                Modifiers::SHIFT
            } else {
                Modifiers::NONE
            },
            physical_key: None,
        }
    }

    #[test]
    fn toolbar_tabs_past_disabled_actions_and_back() {
        let ctx = Context::default();
        let theme = ThemeChoice::Light;
        theme.apply(&ctx);
        let frame = |events| {
            let mut ids = Vec::new();
            ctx.run_ui(
                RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.horizontal(|ui| {
                        for (label, enabled) in
                            [("First", true), ("Disabled", false), ("Last", true)]
                        {
                            let response = crate::ui::toolbar::toolbar_button(
                                ui,
                                (label, 11.0, None),
                                enabled,
                                theme.palette(),
                                55.0,
                                false,
                                |_, _, _| {},
                            );
                            ids.push(response.id);
                        }
                    });
                },
            )
            .textures_delta
            .clear();
            ids
        };
        frame(Vec::new());
        let ids = frame(vec![tab_event(false)]);
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(ids[0]));
        frame(vec![tab_event(false)]);
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(ids[2]));
        frame(vec![tab_event(true)]);
        frame(Vec::new());
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(ids[0]));
    }

    #[test]
    fn tab_moves_through_commit_panel_fields() {
        crate::i18n::activate_english();
        let ctx = Context::default();
        ctx.enable_accesskit();
        install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        ThemeChoice::Light.apply(&ctx);
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.repository_list.repositories = crate::mock_data::repositories();
        app.repository_list.selected_repository = 0;
        app.workspace.changes = crate::mock_data::changes();

        let mut seen = Vec::new();
        for step in 0..12 {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(520.0, 360.0))),
                    events: if step > 0 {
                        vec![tab_event(false)]
                    } else {
                        Vec::new()
                    },
                    ..Default::default()
                },
                |ui| {
                    ui.set_min_size(Vec2::new(520.0, 360.0));
                    commit_panel::show(ui, &mut app);
                },
            );
            output.textures_delta.clear();
            if let Some(id) = ctx.memory(|memory| memory.focused()) {
                if seen.last() != Some(&id) {
                    seen.push(id);
                }
            }
        }
        assert!(
            seen.iter().any(|id| *id == Id::unique("commit.message")),
            "Tab order should reach the commit message editor, saw {seen:?}"
        );
        assert!(
            seen.len() >= 3,
            "Commit panel should expose multiple tab stops: {seen:?}"
        );
    }

    #[test]
    fn tab_reaches_files_list_region_and_arrow_keys_move_selection() {
        crate::i18n::activate_english();
        let ctx = Context::default();
        ctx.enable_accesskit();
        install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        ThemeChoice::Light.apply(&ctx);
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.repository_list.repositories = crate::mock_data::repositories();
        app.repository_list.selected_repository = 0;
        app.workspace.changes = crate::mock_data::changes();
        app.workspace.selection.active = 0;

        let list_region_id = Id::unique("files.list.region");
        let mut reached_list = false;
        for step in 0..24 {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(720.0, 480.0))),
                    events: if step > 0 {
                        vec![tab_event(false)]
                    } else {
                        Vec::new()
                    },
                    ..Default::default()
                },
                |ui| {
                    ui.set_min_size(Vec2::new(720.0, 480.0));
                    changes::show(ui, &mut app);
                },
            );
            output.textures_delta.clear();
            if ctx.memory(|memory| memory.focused()) == Some(list_region_id) {
                reached_list = true;
                break;
            }
        }
        assert!(reached_list, "Tab should reach the files list region");

        let active_before = app.workspace.selection.active;
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(720.0, 480.0))),
                events: vec![Event::Key {
                    key: Key::ArrowDown,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                    physical_key: None,
                }],
                ..Default::default()
            },
            |ui| changes::show(ui, &mut app),
        );
        output.textures_delta.clear();
        assert_ne!(
            app.workspace.selection.active, active_before,
            "Arrow keys should move selection while the list region owns focus"
        );

        for events in [vec![tab_event(true)], Vec::new()] {
            ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(720.0, 480.0))),
                    events,
                    ..Default::default()
                },
                |ui| changes::show(ui, &mut app),
            )
            .textures_delta
            .clear();
        }
        assert!(!ctx.memory(|memory| memory.has_focus(list_region_id)));
    }

    #[test]
    fn settings_git_page_exposes_multiple_tab_stops() {
        use crate::app::SettingsPage;

        crate::i18n::activate_english();
        let ctx = Context::default();
        ctx.enable_accesskit();
        install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        ThemeChoice::Light.apply(&ctx);
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.settings.settings_window.page = SettingsPage::Git;

        let mut seen = Vec::new();
        for step in 0..16 {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(740.0, 420.0))),
                    events: if step > 0 {
                        vec![tab_event(false)]
                    } else {
                        Vec::new()
                    },
                    ..Default::default()
                },
                |ui| window_contents(ui, &mut app),
            );
            output.textures_delta.clear();
            if let Some(id) = ctx.memory(|memory| memory.focused()) {
                if seen.last() != Some(&id) {
                    seen.push(id);
                }
            }
        }
        assert!(
            seen.len() >= 2,
            "Settings Git page should expose multiple tab stops: {seen:?}"
        );
    }

    #[test]
    fn clone_wizard_keeps_keyboard_focus_on_modal_controls() {
        use crate::menu::MenuAction;

        crate::i18n::activate_english();
        let ctx = Context::default();
        ctx.enable_accesskit();
        install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        ThemeChoice::Light.apply(&ctx);
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.handle_menu_action(MenuAction::Clone, &ctx);

        let mut modal_layer = None;
        for _ in 0..10 {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0))),
                    ..Default::default()
                },
                |ui| {
                    ui.add_enabled_ui(!app.modal_dialog_open(), |_| {});
                    crate::ui::clone_dialog::show(ui.ctx(), &mut app);
                },
            );
            output.textures_delta.clear();
            modal_layer = ctx.memory(|memory| memory.top_modal_layer());
            if modal_layer.is_some() {
                break;
            }
        }
        assert!(
            modal_layer.is_some(),
            "Clone wizard should register a modal layer"
        );

        let mut saw_focus = false;
        for step in 0..8 {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0))),
                    events: if step > 0 {
                        vec![tab_event(false)]
                    } else {
                        Vec::new()
                    },
                    ..Default::default()
                },
                |ui| crate::ui::clone_dialog::show(ui.ctx(), &mut app),
            );
            output.textures_delta.clear();
            if ctx.memory(|memory| memory.focused()).is_some() {
                saw_focus = true;
                break;
            }
        }
        assert!(
            saw_focus,
            "Tab should focus an interactive control in the clone wizard"
        );
        assert!(
            ctx.memory(|memory| memory.top_modal_layer()).is_some(),
            "Focus should stay inside the modal layer while the wizard is open"
        );
    }
}
