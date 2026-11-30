use super::*;
use crate::{
    app::RepositoryDialog as Dialog,
    lfs::{LfsOverview, LfsTrackRule},
    theme::{install_fonts, ThemeChoice},
};

#[test]
fn install_dialog_fits_both_themes_stays_stable_and_closes_on_escape() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
            let ctx = egui::Context::default();
            install_fonts(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.manager.dialog = Some(Dialog::Lfs(LfsDialogKind::Install));
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            let mut baseline = None;

            for (loaded, overview) in [
                (false, None),
                (
                    true,
                    Some(LfsOverview {
                        installed: false,
                        ..Default::default()
                    }),
                ),
                (
                    true,
                    Some(LfsOverview {
                        installed: true,
                        version: Some("git-lfs/3.5.1 (GitHub; darwin arm64)".into()),
                        filter_configured: true,
                        repo_configured: true,
                        ..Default::default()
                    }),
                ),
            ] {
                app.manager.lfs_loaded = loaded;
                app.manager.lfs_overview = overview;
                for _ in 0..4 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(screen),
                            ..Default::default()
                        },
                        |ui| show(ui.ctx(), &mut app, LfsDialogKind::Install),
                    );
                    output.textures_delta.clear();
                }
                let rect = ctx
                    .memory(|memory| memory.area_rect(egui::Id::unique("local.lfs.install")))
                    .unwrap();
                assert!(screen.contains_rect(rect), "{theme:?} {size:?}: {rect:?}");
                if let Some(expected) = baseline {
                    assert_eq!(rect.size(), expected, "{theme:?} {size:?}");
                } else {
                    baseline = Some(rect.size());
                }
            }

            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events: vec![egui::Event::Key {
                        key: egui::Key::Escape,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    ..Default::default()
                },
                |ui| show(ui.ctx(), &mut app, LfsDialogKind::Install),
            );
            output.textures_delta.clear();
            assert!(app.manager.dialog.is_none());
        }
    }
}

#[test]
fn track_dialog_fits_both_themes_stays_stable_and_closes_on_escape() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
            let ctx = egui::Context::default();
            install_fonts(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.manager.dialog = Some(Dialog::Lfs(LfsDialogKind::Track));
            app.manager.lfs_track_paths = vec!["assets/hero.psd".into()];
            app.manager.lfs_track_extension = Some("*.psd".into());
            app.manager.lfs_track_mode = LfsTrackMode::Extension;
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            let mut baseline = None;

            for (loaded, overview) in [
                (false, None),
                (
                    true,
                    Some(LfsOverview {
                        installed: true,
                        repo_configured: true,
                        tracked_patterns: vec![LfsTrackRule {
                            pattern: "*.psd".into(),
                            source: ".gitattributes".into(),
                            lockable: true,
                        }],
                        ..Default::default()
                    }),
                ),
            ] {
                app.manager.lfs_loaded = loaded;
                app.manager.lfs_overview = overview;
                for mode in [
                    LfsTrackMode::Extension,
                    LfsTrackMode::SelectedPaths,
                    LfsTrackMode::Custom,
                ] {
                    app.manager.lfs_track_mode = mode;
                    for _ in 0..4 {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(screen),
                                ..Default::default()
                            },
                            |ui| show(ui.ctx(), &mut app, LfsDialogKind::Track),
                        );
                        output.textures_delta.clear();
                    }
                    let rect = ctx
                        .memory(|memory| memory.area_rect(egui::Id::unique("local.lfs.track")))
                        .unwrap();
                    assert!(screen.contains_rect(rect), "{theme:?} {size:?}: {rect:?}");
                    if let Some(expected) = baseline {
                        assert_eq!(rect.size(), expected, "{theme:?} {size:?} {mode:?}");
                    } else {
                        baseline = Some(rect.size());
                    }
                }
            }

            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events: vec![egui::Event::Key {
                        key: egui::Key::Escape,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    ..Default::default()
                },
                |ui| show(ui.ctx(), &mut app, LfsDialogKind::Track),
            );
            output.textures_delta.clear();
            assert!(app.manager.dialog.is_none());
        }
    }
}

#[test]
fn prune_dialog_fits_both_themes_stays_stable_and_closes_on_escape() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
            let ctx = egui::Context::default();
            install_fonts(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.manager.dialog = Some(Dialog::Lfs(LfsDialogKind::Prune));
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            let mut baseline = None;

            for (loaded, preview) in [
                (false, None),
                (true, Some(String::new())),
                (
                    true,
                    Some(
                        "4 local objects, 2 retained, done.\n2 files would be pruned (12.5 MB)"
                            .into(),
                    ),
                ),
            ] {
                app.manager.lfs_prune_loaded = loaded;
                app.manager.lfs_prune_preview = preview;
                for _ in 0..4 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(screen),
                            ..Default::default()
                        },
                        |ui| show(ui.ctx(), &mut app, LfsDialogKind::Prune),
                    );
                    output.textures_delta.clear();
                }
                let rect = ctx
                    .memory(|memory| memory.area_rect(egui::Id::unique("local.lfs.prune")))
                    .unwrap();
                assert!(screen.contains_rect(rect), "{theme:?} {size:?}: {rect:?}");
                if let Some(expected) = baseline {
                    assert_eq!(rect.size(), expected, "{theme:?} {size:?}");
                } else {
                    baseline = Some(rect.size());
                }
            }

            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events: vec![egui::Event::Key {
                        key: egui::Key::Escape,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    ..Default::default()
                },
                |ui| show(ui.ctx(), &mut app, LfsDialogKind::Prune),
            );
            output.textures_delta.clear();
            assert!(app.manager.dialog.is_none());
        }
    }
}
