use super::*;
use crate::{models::Repository, theme::ThemeChoice};

#[test]
fn submodules_dialog_renders_all_statuses_menus_and_empty_loading_states() {
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    ThemeChoice::Light.apply(&ctx);

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories.push(Repository {
        name: "demo".into(),
        path: "/repo".into(),
    });
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);

    let render = |app: &mut SannyGitApp| {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1000.0, 680.0),
                )),
                ..Default::default()
            },
            |ui| submodules_dialog(ui.ctx(), app),
        );
        out.textures_delta.clear();
    };

    // 1. Loading state
    app.manager.submodules_loaded = false;
    render(&mut app);

    // 2. Empty loaded state
    app.manager.submodules_loaded = true;
    render(&mut app);

    // 3. Populated with all 4 SubmoduleStatus variants + selection
    app.manager.submodules = [
        ("libs/clean", SubmoduleStatus::Clean, Some("v1.0")),
        ("libs/uninit", SubmoduleStatus::Uninitialized, None),
        ("libs/mod", SubmoduleStatus::Modified, Some("main-2")),
        ("libs/conf", SubmoduleStatus::MergeConflict, None),
    ]
    .into_iter()
    .map(|(path, status, describe)| Submodule {
        path: path.into(),
        commit: "abcdef1234567890".into(),
        describe: describe.map(str::to_owned),
        url: Some(format!("https://example.com/{path}.git")),
        branch: Some("main".into()),
        status,
    })
    .collect();
    app.manager.selected_submodule = Some("libs/clean".into());
    render(&mut app);

    // 4. Exercise menu builders
    assert!(!more_menu(&app).is_empty());
    assert!(!row_menu(&app, false).is_empty());
    assert!(!row_menu(&app, true).is_empty());
}
