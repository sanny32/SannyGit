use super::*;
use crate::{
    repository::RepositoryGroup,
    theme::{InterfaceStyle, ThemeChoice},
};
use eframe::egui::{self, Context, Pos2, RawInput, Rect};

fn run_frame(ctx: &Context, draw: impl FnMut(&mut egui::Ui)) {
    let mut output = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            ..Default::default()
        },
        draw,
    );
    output.textures_delta.clear();
}

#[test]
fn repository_bookmark_and_worktree_dialogs_render_all_states() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        theme.apply_style(&ctx, InterfaceStyle::Modern);

        let mut app = SannyGitApp::with_theme(theme);

        // 1. Add worktree: empty branches -> unavailable modal.
        app.manager.worktree_branches.clear();
        run_frame(&ctx, |ui| add_worktree_dialog(ui.ctx(), &mut app));

        // 2. Add worktree: populated branches (both empty and selected branch).
        app.manager.worktree_branches = vec!["main".into(), "feature/a".into()];
        app.manager.worktree_branch.clear();
        app.manager.destination = "/tmp/wt".into();
        run_frame(&ctx, |ui| add_worktree_dialog(ui.ctx(), &mut app));
        app.manager.worktree_branch = "feature/a".into();
        run_frame(&ctx, |ui| add_worktree_dialog(ui.ctx(), &mut app));

        // 3. Remove repository dialog: missing path clears dialog, present path renders modal.
        app.manager.repository_to_remove = None;
        run_frame(&ctx, |ui| remove_repository_dialog(ui.ctx(), &mut app));
        app.manager.repository_to_remove = Some("/tmp/my-repo".into());
        run_frame(&ctx, |ui| remove_repository_dialog(ui.ctx(), &mut app));

        // 4. Rename repository dialog.
        app.manager.bookmark_name = "My Repo".into();
        run_frame(&ctx, |ui| rename_repository_dialog(ui.ctx(), &mut app));

        // 5. Rename group dialog.
        app.manager.group_name = "Work".into();
        run_frame(&ctx, |ui| rename_group_dialog(ui.ctx(), &mut app));

        // 6. Delete group dialog.
        app.manager.group_rename_from = Some("Work".into());
        run_frame(&ctx, |ui| delete_group_dialog(ui.ctx(), &mut app));

        // 7. Group picker (ungrouped + selected group).
        let groups = vec![
            RepositoryGroup {
                name: "Work".into(),
                paths: vec![],
            },
            RepositoryGroup {
                name: "Personal".into(),
                paths: vec![],
            },
        ];
        let mut selected = None;
        run_frame(&ctx, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                group_picker(ui, &groups, &mut selected);
            });
        });
        selected = Some("Work".into());
        run_frame(&ctx, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                group_picker(ui, &groups, &mut selected);
            });
        });
    }
}
