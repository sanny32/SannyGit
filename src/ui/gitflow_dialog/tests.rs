use super::*;
use crate::{
    app::RepositoryDialog as Dialog,
    gitflow::FlowBranch,
    theme::{install_fonts, ThemeChoice},
};

fn sample_state(mode: GitFlowMode) -> GitFlowState {
    GitFlowState {
        initialized: true,
        config: GitFlowConfig {
            mode,
            master: "master".into(),
            develop: if mode == GitFlowMode::Light {
                "master".into()
            } else {
                "develop".into()
            },
            remote: "origin".into(),
            version_tag_prefix: "v".into(),
            ..GitFlowConfig::default()
        },
        remotes: vec!["origin".into()],
        default_master: "master".into(),
        default_remote: "origin".into(),
        current_branch: Some("feature/login".into()),
        has_master: true,
        has_develop: true,
        active_branches: vec![
            FlowBranch {
                kind: FlowKind::Feature,
                short_name: "login".into(),
                full_branch: "feature/login".into(),
                current: true,
            },
            FlowBranch {
                kind: FlowKind::Release,
                short_name: "1.2.0".into(),
                full_branch: "release/1.2.0".into(),
                current: false,
            },
            FlowBranch {
                kind: FlowKind::Hotfix,
                short_name: "1.2.1".into(),
                full_branch: "hotfix/1.2.1".into(),
                current: false,
            },
        ],
        support_bases: vec!["master".into(), "v1.0.0".into()],
    }
}

#[test]
fn configure_dialog_keeps_identical_size_between_light_and_full_modes_and_fits_both_themes() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
            let ctx = egui::Context::default();
            install_fonts(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.manager.dialog = Some(Dialog::GitFlow(GitFlowDialogKind::Configure));
            app.manager.gitflow_loaded = true;
            let state = sample_state(GitFlowMode::Light);
            app.manager.gitflow_config_draft = state.config.clone();
            app.manager.gitflow_state = Some(state);

            let mut light_rect = None;
            let mut full_rect = None;

            for mode in [GitFlowMode::Light, GitFlowMode::Full] {
                app.manager.gitflow_config_draft.mode = mode;
                for frame in 0..4 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| show(ui.ctx(), &mut app, GitFlowDialogKind::Configure),
                    );
                    output.textures_delta.clear();
                    if frame == 3 {
                        let labels: &[&str] = match mode {
                            GitFlowMode::Light => &[
                                "Git-Flow Type:",
                                "Main Development Branch:",
                                "Prefix for Feature Branches:",
                                "Remote:",
                            ],
                            GitFlowMode::Full => &[
                                "Git-Flow Type:",
                                "Develop Branch:",
                                "Master Branch:",
                                "Remote:",
                                "Feature Branches:",
                                "Release Branches:",
                                "Hot-Fix Branches:",
                                "Support Branches:",
                                "Version Tags:",
                            ],
                        };
                        for label in labels {
                            let text = output
                                .shapes
                                .iter()
                                .find_map(|shape| match &shape.shape {
                                    egui::Shape::Text(text) if text.galley.job.text == *label => {
                                        Some(text)
                                    }
                                    _ => None,
                                })
                                .unwrap_or_else(|| panic!("Missing {label}"));
                            assert_eq!(
                                text.galley.rows.len(),
                                1,
                                "Wrapped {label} in {mode:?} {theme:?} {size:?}"
                            );
                        }
                    }
                }
                let rect = ctx
                    .memory(|memory| {
                        memory.area_rect(egui::Id::unique("repository.git_flow.configure"))
                    })
                    .unwrap();
                assert!(
                    egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect),
                    "{theme:?} {size:?} {mode:?}: {rect:?}"
                );
                assert!(rect.width() <= 560.0, "{rect:?}");
                match mode {
                    GitFlowMode::Light => light_rect = Some(rect),
                    GitFlowMode::Full => full_rect = Some(rect),
                }
            }
            assert_eq!(
                light_rect.unwrap().size(),
                full_rect.unwrap().size(),
                "Configure dialog resized between Light and Full modes ({theme:?} {size:?})"
            );

            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    events: vec![egui::Event::Key {
                        key: egui::Key::Escape,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    ..Default::default()
                },
                |ui| show(ui.ctx(), &mut app, GitFlowDialogKind::Configure),
            );
            output.textures_delta.clear();
            assert!(app.manager.dialog.is_none());
        }
    }
}

#[test]
fn action_dialogs_fit_both_themes_and_close_on_escape() {
    let kinds = [
        (GitFlowDialogKind::Overview, "repository.git_flow.overview"),
        (
            GitFlowDialogKind::Start(FlowKind::Feature),
            "repository.git_flow.start",
        ),
        (
            GitFlowDialogKind::Start(FlowKind::Support),
            "repository.git_flow.start",
        ),
        (
            GitFlowDialogKind::IntegrateDevelop,
            "repository.git_flow.integrate",
        ),
        (
            GitFlowDialogKind::Finish(FlowKind::Release),
            "repository.git_flow.finish",
        ),
    ];

    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let size = egui::vec2(1100.0, 700.0);
        for (kind, modal_id) in kinds {
            let ctx = egui::Context::default();
            install_fonts(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            let state = sample_state(GitFlowMode::Full);
            app.manager.dialog = Some(Dialog::GitFlow(kind));
            app.manager.gitflow_loaded = true;
            app.manager.gitflow_config_draft = state.config.clone();
            app.manager.gitflow_support_base = "master".into();
            app.manager.gitflow_selected_branch = Some("release/1.2.0".into());
            app.manager.gitflow_state = Some(state);

            for _ in 0..3 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        ..Default::default()
                    },
                    |ui| show(ui.ctx(), &mut app, kind),
                );
                output.textures_delta.clear();
            }
            let rect = ctx
                .memory(|memory| memory.area_rect(egui::Id::unique(modal_id)))
                .unwrap();
            assert!(
                egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect),
                "{kind:?} {theme:?}: {rect:?}"
            );

            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    events: vec![egui::Event::Key {
                        key: egui::Key::Escape,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    ..Default::default()
                },
                |ui| show(ui.ctx(), &mut app, kind),
            );
            output.textures_delta.clear();
            assert!(app.manager.dialog.is_none());
        }
    }
}
