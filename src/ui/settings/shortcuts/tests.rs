use super::*;
use crate::theme::{InterfaceStyle, ThemeChoice};
use eframe::egui::{self, Context, KeyboardShortcut, Modifiers, Pos2, RawInput, Rect};

#[test]
fn shortcuts_page_column_math_filtering_and_conflict_banner_render() {
    // Column fitting & dragging math.
    let cols = fit_shortcut_columns(180.0, [200.0, 200.0]);
    assert!(cols[1] >= SHORTCUT_COLUMN_MIN && cols[2] >= DEFAULT_COLUMN_MIN);
    let mut stored = [120.0, 90.0];
    drag_shortcut_columns(400.0, &mut stored, 0, -20.0);
    assert!(stored[0] > 120.0);
    drag_shortcut_columns(400.0, &mut stored, 1, 15.0);
    assert!(stored[1] >= DEFAULT_COLUMN_MIN);

    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    ThemeChoice::Light.apply_style(&ctx, InterfaceStyle::Modern);
    let palette = ThemeChoice::Light.palette();

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.settings.settings_window.shortcut_filter = "commit".into();
    app.settings.settings_window.shortcut_selected = Some("local.commit".into());
    app.settings.settings_window.shortcut_pending =
        Some(KeyboardShortcut::new(Modifiers::CTRL, Key::K));
    app.settings.settings_window.shortcut_assign_text = "Ctrl+K".into();
    app.settings.settings_window.shortcut_conflict = Some(ShortcutConflict {
        command_id: "local.commit".into(),
        shortcut: KeyboardShortcut::new(Modifiers::CTRL, Key::K),
        others: vec!["branch.push".into()],
    });

    let mut out = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(760.0, 520.0))),
            ..Default::default()
        },
        |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                keyboard_shortcuts_page(ui, &mut app, palette);
            });
        },
    );
    out.textures_delta.clear();

    // Empty filter & no conflict.
    app.settings.settings_window.shortcut_filter.clear();
    app.settings.settings_window.shortcut_conflict = None;
    let mut out = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(760.0, 520.0))),
            ..Default::default()
        },
        |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                keyboard_shortcuts_page(ui, &mut app, palette);
            });
        },
    );
    out.textures_delta.clear();
}
