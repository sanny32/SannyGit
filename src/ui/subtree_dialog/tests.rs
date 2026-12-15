use eframe::egui::{self, Context};

use super::show;
use crate::{
    app::{SannyGitApp, SubtreeDialogKind},
    subtree::{SubtreeContext, SubtreeInfo},
    theme::ThemeChoice,
};

#[test]
fn all_five_subtree_dialogs_render_in_both_themes_with_smartgit_defaults() {
    let kinds = [
        SubtreeDialogKind::Add,
        SubtreeDialogKind::Merge,
        SubtreeDialogKind::Split,
        SubtreeDialogKind::Reset,
        SubtreeDialogKind::Push,
    ];
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for kind in kinds {
            let ctx = Context::default();
            let mut app = SannyGitApp::with_theme(theme);
            app.manager.subtree_loaded = true;
            app.manager.subtree_context = SubtreeContext {
                subtrees: vec![SubtreeInfo {
                    prefix: "libs/shared".into(),
                    last_split: Some("0123456789abcdef".into()),
                }],
                remotes: vec!["origin".into()],
                branches: vec!["main".into(), "shared-subtree".into()],
            };
            app.manager.subtree_form.kind = kind;
            app.manager.subtree_form.rejoin = kind == SubtreeDialogKind::Split;

            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1100.0, 700.0),
                )),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                show(ui.ctx(), &mut app, kind);
            });
            output.textures_delta.clear();
            assert_eq!(app.manager.subtree_form.kind, kind);
        }
    }
}
