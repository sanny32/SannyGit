use super::*;
use crate::{models::Repository, theme::ThemeChoice};

#[test]
fn submodule_action_renders_closed_and_open_commit_and_history_dialogs() {
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    ThemeChoice::Light.apply(&ctx);

    let mut parent = SannyGitApp::with_theme(ThemeChoice::Light);
    let render = |parent: &mut SannyGitApp| {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1200.0, 760.0),
                )),
                ..Default::default()
            },
            |ui| show(ui, parent),
        );
        out.textures_delta.clear();
    };

    // No active submodule session: early return.
    render(&mut parent);

    // Active submodule session with commit dialog and history window open.
    let mut sub_app = SannyGitApp::with_theme(ThemeChoice::Light);
    sub_app.repository_list.repositories.push(Repository {
        name: "sub".into(),
        path: "/repo/sub".into(),
    });
    sub_app.repository_list.selected_repository = 0;
    sub_app.set_view_current(true);
    sub_app.workspace.history.commit_details_open = true;
    parent.set_test_submodule_action(sub_app, true);
    render(&mut parent);
}
