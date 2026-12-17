use super::*;
use crate::{
    gitflow::{FlowBranch, GitFlowConfig, GitFlowState},
    theme::{InterfaceStyle, ThemeChoice},
};
use eframe::egui::{self, Context, Pos2, RawInput, Rect};

#[test]
fn gitflow_start_finish_and_integrate_dialogs_render_all_flow_kinds() {
    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    ThemeChoice::Light.apply_style(&ctx, InterfaceStyle::Modern);

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.manager.gitflow_loaded = true;
    app.manager.gitflow_state = Some(GitFlowState {
        initialized: true,
        config: GitFlowConfig::default(),
        remotes: vec!["origin".into()],
        default_master: "main".into(),
        default_remote: "origin".into(),
        current_branch: Some("feature/demo".into()),
        has_master: true,
        has_develop: true,
        active_branches: vec![
            FlowBranch {
                kind: FlowKind::Feature,
                short_name: "demo".into(),
                full_branch: "feature/demo".into(),
                current: true,
            },
            FlowBranch {
                kind: FlowKind::Release,
                short_name: "1.0".into(),
                full_branch: "release/1.0".into(),
                current: false,
            },
            FlowBranch {
                kind: FlowKind::Hotfix,
                short_name: "1.0.1".into(),
                full_branch: "hotfix/1.0.1".into(),
                current: false,
            },
        ],
        support_bases: vec!["main".into(), "v1.0.0".into()],
    });

    let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(1024.0, 680.0));
    let render = |draw: &mut dyn FnMut(&mut egui::Ui)| {
        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            draw,
        );
        out.textures_delta.clear();
    };

    for kind in [
        FlowKind::Feature,
        FlowKind::Release,
        FlowKind::Hotfix,
        FlowKind::Support,
    ] {
        app.manager.gitflow_start_name = if kind == FlowKind::Feature {
            String::new()
        } else {
            "test-name".into()
        };
        render(&mut |ui| start_dialog(ui.ctx(), &mut app, kind));
    }

    for kind in [FlowKind::Feature, FlowKind::Release, FlowKind::Hotfix] {
        app.manager.gitflow_selected_branch = None;
        render(&mut |ui| finish_dialog(ui.ctx(), &mut app, kind));
    }

    render(&mut |ui| integrate_dialog(ui.ctx(), &mut app));
}
