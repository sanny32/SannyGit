use super::*;
use crate::{
    bisect::BisectState,
    models::Repository,
    theme::{InterfaceStyle, ThemeChoice},
};
use eframe::egui::{self, Context, Pos2, RawInput, Rect};

#[test]
fn bisect_dialog_and_banner_render_across_states_and_themes() {
    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);

    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        theme.apply_style(&ctx, InterfaceStyle::Modern);
        let palette = theme.palette();
        let mut app = SannyGitApp::with_theme(theme);

        // Closed dialog & no bisect state: early returns.
        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
                ..Default::default()
            },
            |ui| {
                show(ui.ctx(), &mut app);
                egui::CentralPanel::default().show(ui, |ui| {
                    banner(ui, &mut app, palette, 32.0);
                });
            },
        );
        out.textures_delta.clear();

        // Open dialog via app helper + active bisect banner (default & custom message).
        app.repository_list.repositories = vec![Repository {
            name: "demo".into(),
            path: ".".into(),
        }];
        app.repository_list.selected_repository = 0;
        app.set_view_current(true);
        app.branches.current = true;
        app.branches.branch_head_exists = true;
        app.open_bisect_start();
        assert!(app.dialogs.bisect_start.is_some());

        app.workspace.bisect = Some(BisectState {
            start: "main".into(),
            current_short: "1234567".into(),
            has_bad: true,
            good_count: 1,
        });
        app.workspace.bisect_message = None;
        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
                ..Default::default()
            },
            |ui| {
                show(ui.ctx(), &mut app);
                egui::CentralPanel::default().show(ui, |ui| {
                    banner(ui, &mut app, palette, 32.0);
                });
            },
        );
        out.textures_delta.clear();

        app.workspace.bisect_message = Some("Bisecting: 2 revisions left".into());
        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
                ..Default::default()
            },
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    banner(ui, &mut app, palette, 32.0);
                });
            },
        );
        out.textures_delta.clear();
    }
}
