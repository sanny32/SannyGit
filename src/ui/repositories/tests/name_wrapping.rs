use super::*;

#[test]
fn project_name_is_never_truncated_with_long_branches_or_long_names() {
    use crate::theme::{InterfaceStyle, ThemeChoice};

    let medium_name = "my-project-frontend";
    let long_branch = "feature/implement-comprehensive-authentication-flow";
    let long_name = "enterprise-analytics-platform-data-pipeline-worker-service";

    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for show_path in [false, true] {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            theme.apply_style(&ctx, InterfaceStyle::Modern);
            let palette = InterfaceStyle::Modern.palette(theme);

            // 1. Medium name + very long branch at narrow width: full project name fits on one
            //    line while the branch yields space instead of truncating the project name.
            let medium_repo = crate::models::Repository {
                name: medium_name.into(),
                path: "/repos/my-project-frontend".into(),
            };
            let mut highlighted = None;
            let mut requested = None;
            let mut move_to = None;
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(220.0, 200.0))),
                    ..Default::default()
                },
                |ui| {
                    let h = repository_row_height(ui, show_path);
                    repository_row(
                        ui,
                        0,
                        &medium_repo,
                        Some(long_branch),
                        Icon::Repository,
                        0,
                        false,
                        false,
                        None,
                        &mut highlighted,
                        palette,
                        &[],
                        &Default::default(),
                        &mut requested,
                        &mut move_to,
                        h,
                        &[],
                        false,
                        show_path,
                        None,
                    );
                },
            );
            output.textures_delta.clear();
            let rendered_medium = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    eframe::egui::Shape::Text(t) if t.galley.job.text == medium_name => Some(t),
                    _ => None,
                })
                .expect("medium project name should be painted");
            assert!(
                !rendered_medium.galley.elided,
                "Project name must not be truncated by a long branch ({theme:?}, show_path={show_path})"
            );
            assert_eq!(rendered_medium.galley.rows.len(), 1);

            // 2. Very long project name in a narrow sidebar: wraps across multiple lines so the
            //    entire name remains visible without elision.
            let long_repo = crate::models::Repository {
                name: long_name.into(),
                path: "/repos/enterprise-analytics".into(),
            };
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(210.0, 240.0))),
                    ..Default::default()
                },
                |ui| {
                    let h = repository_row_height(ui, show_path);
                    repository_row(
                        ui,
                        0,
                        &long_repo,
                        Some("main"),
                        Icon::Repository,
                        0,
                        false,
                        false,
                        None,
                        &mut highlighted,
                        palette,
                        &[],
                        &Default::default(),
                        &mut requested,
                        &mut move_to,
                        h,
                        &[],
                        false,
                        show_path,
                        None,
                    );
                },
            );
            output.textures_delta.clear();
            let rendered_long = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    eframe::egui::Shape::Text(t) if t.galley.job.text == long_name => Some(t),
                    _ => None,
                })
                .expect("long project name should be painted");
            assert!(
                !rendered_long.galley.elided,
                "Long project name must not be truncated ({theme:?}, show_path={show_path})"
            );
            assert!(
                rendered_long.galley.rows.len() > 1,
                "Long project name should wrap across multiple lines at 210px width"
            );
            let branch_label = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    eframe::egui::Shape::Text(t) if t.galley.job.text == "(main)" => Some(t),
                    _ => None,
                })
                .expect("branch label should still appear below wrapped project name");
            assert!(
                branch_label.pos.y >= rendered_long.pos.y + rendered_long.galley.size().y - 0.5,
                "Branch label should sit below wrapped name without overlap"
            );
        }
    }
}
