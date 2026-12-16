use super::*;
use crate::{
    theme::{InterfaceStyle, ThemeChoice},
    updates::{DownloadProgress, DownloadResult, ReleaseAsset, ReleaseInfo, Version},
};
use std::path::PathBuf;

fn sample_release() -> ReleaseInfo {
    ReleaseInfo {
        version: Version::parse("1.2.0").unwrap(),
        tag_name: "v1.2.0".into(),
        name: "SannyGit 1.2.0".into(),
        body: "### Highlights\n- In-app updates".into(),
        published_at: Some("2026-12-16T10:00:00Z".into()),
        prerelease: true,
        html_url: "https://github.com/sanny32/SannyGit/releases/tag/v1.2.0".into(),
        assets: vec![
            ReleaseAsset {
                name: "sannygit-1.2.0-win64-setup.exe".into(),
                download_url: "https://example.com/setup.exe".into(),
                size: 12 * 1024 * 1024,
            },
            ReleaseAsset {
                name: "SHA256SUMS".into(),
                download_url: "https://example.com/SHA256SUMS".into(),
                size: 128,
            },
        ],
    }
}

#[test]
fn update_dialog_renders_all_states_in_both_themes() {
    let states = vec![
        UpdateDialog::checking(),
        UpdateDialog {
            state: UpdateDialogState::UpToDate {
                current: Version::parse("1.0.0").unwrap(),
                latest: Some(Version::parse("1.0.0").unwrap()),
            },
            release: None,
            downloaded: None,
            progress: None,
            auto_install_after_download: false,
        },
        UpdateDialog::available(sample_release()),
        UpdateDialog {
            state: UpdateDialogState::Downloading {
                asset_name: "sannygit-1.2.0-win64-setup.exe".into(),
            },
            release: Some(sample_release()),
            downloaded: None,
            progress: Some(DownloadProgress {
                downloaded: 6 * 1024 * 1024,
                total: Some(12 * 1024 * 1024),
            }),
            auto_install_after_download: true,
        },
        UpdateDialog {
            state: UpdateDialogState::ReadyToInstall,
            release: Some(sample_release()),
            downloaded: Some(DownloadResult {
                path: PathBuf::from("setup.exe"),
                sha256_verified: true,
                sha256_hex: "a".repeat(64),
            }),
            progress: None,
            auto_install_after_download: true,
        },
    ];

    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        theme.apply_style(&ctx, InterfaceStyle::Modern);
        for dialog in &states {
            let mut app = SannyGitApp::with_theme(theme);
            app.dialogs.update_dialog = Some(dialog.clone());
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1100.0, 700.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    show(ui.ctx(), &mut app);
                },
            );
            output.textures_delta.clear();
        }
    }
}

#[test]
fn checking_and_up_to_date_keep_identical_dialog_size() {
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    ThemeChoice::Light.apply_style(&ctx, InterfaceStyle::Modern);

    let measure = |dialog: UpdateDialog| -> egui::Vec2 {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.dialogs.update_dialog = Some(dialog);
        let id = egui::Id::unique("sannygit.updates.dialog");
        let mut size = egui::Vec2::ZERO;
        for _ in 0..3 {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1100.0, 700.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    show(ui.ctx(), &mut app);
                },
            );
            output.textures_delta.clear();
            if let Some(rect) = ctx.memory(|m| m.area_rect(id)) {
                size = rect.size();
            }
        }
        size
    };

    let checking = measure(UpdateDialog::checking());
    for latest in [None, Some(Version::parse("1.0.0").unwrap())] {
        let up_to_date = measure(UpdateDialog {
            state: UpdateDialogState::UpToDate {
                current: Version::parse("1.0.0").unwrap(),
                latest,
            },
            release: None,
            downloaded: None,
            progress: None,
            auto_install_after_download: false,
        });
        assert!(
            (checking.x - up_to_date.x).abs() <= 1.0 && (checking.y - up_to_date.y).abs() <= 1.0,
            "Dialog size changed between Checking ({checking:?}) and UpToDate ({up_to_date:?})"
        );
    }
}
