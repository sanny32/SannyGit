use super::*;
use crate::{
    theme::ThemeChoice,
    updates::{
        DownloadProgress, DownloadResult, ReleaseAsset, ReleaseInfo, UpdateCheckOutcome, Version,
    },
};
use std::path::PathBuf;

fn sample_release(version: &str) -> ReleaseInfo {
    ReleaseInfo {
        version: Version::parse(version).unwrap(),
        tag_name: format!("v{version}"),
        name: format!("SannyGit {version}"),
        body: "Release notes".into(),
        published_at: Some("2026-12-16T10:00:00Z".into()),
        prerelease: false,
        html_url: format!("https://github.com/sanny32/SannyGit/releases/tag/v{version}"),
        assets: vec![ReleaseAsset {
            name: "SHA256SUMS".into(),
            download_url: "https://example.com/SHA256SUMS".into(),
            size: 128,
        }],
    }
}

#[test]
fn updates_check_download_and_lifecycle_flow() {
    let translated = translate_update_error("updates.error.network");
    assert!(!translated.is_empty());
    assert_eq!(translate_update_error("plain failure"), "plain failure");

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let release = sample_release("2.0.0");

    // Automatic check for skipped version does not populate available_update.
    app.settings.preferences.skipped_update_version = "2.0.0".into();
    app.handle_check_result(
        false,
        Ok(UpdateCheckOutcome::UpdateAvailable {
            current: Version::parse("1.0.0").unwrap(),
            release: Box::new(release.clone()),
        }),
    );
    assert!(app.available_update().is_none());

    // Manual check for the same version populates both available_update and dialog.
    app.dialogs.update_dialog = Some(UpdateDialog::checking());
    app.handle_check_result(
        true,
        Ok(UpdateCheckOutcome::UpdateAvailable {
            current: Version::parse("1.0.0").unwrap(),
            release: Box::new(release.clone()),
        }),
    );
    assert_eq!(
        app.available_update().map(|r| r.tag_name.as_str()),
        Some("v2.0.0")
    );
    assert_eq!(
        app.dialogs.update_dialog.as_ref().unwrap().state,
        UpdateDialogState::Available
    );

    // open_available_update_dialog reopens directly to Available.
    app.dialogs.update_dialog = None;
    app.open_available_update_dialog();
    assert_eq!(
        app.dialogs.update_dialog.as_ref().unwrap().state,
        UpdateDialogState::Available
    );

    // Skip available update persists skipped_update_version and clears dialog + badge.
    app.skip_available_update();
    assert_eq!(app.settings.preferences.skipped_update_version, "2.0.0");
    assert!(app.available_update().is_none());
    assert!(app.dialogs.update_dialog.is_none());

    // UpToDate outcome updates manual checking dialog.
    app.dialogs.update_dialog = Some(UpdateDialog::checking());
    app.handle_check_result(
        true,
        Ok(UpdateCheckOutcome::UpToDate {
            current: Version::parse("1.0.0").unwrap(),
            latest: Some(Version::parse("1.0.0").unwrap()),
        }),
    );
    assert!(matches!(
        app.dialogs.update_dialog.as_ref().unwrap().state,
        UpdateDialogState::UpToDate { .. }
    ));

    // Error on manual check closes checking dialog and reports error.
    app.dialogs.update_dialog = Some(UpdateDialog::checking());
    app.handle_check_result(true, Err("network down".into()));
    assert!(app.dialogs.update_dialog.is_none());
    assert_eq!(app.workspace.error.as_deref(), Some("network down"));

    // Error on background (non-manual) check does not set workspace.error.
    app.workspace.error = None;
    app.handle_check_result(false, Err("background timeout".into()));
    assert!(app.workspace.error.is_none());

    let ctx = egui::Context::default();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let release = sample_release("2.1.0");

    // Auto update check guards (dev build / disabled / already checked).
    app.settings.preferences.check_for_updates_automatically = false;
    app.maybe_start_auto_update_check(&ctx);
    assert!(app.tasks.auto_update_checked);
    // Second call returns immediately.
    app.maybe_start_auto_update_check(&ctx);

    // Successful download without auto_install transitions dialog to ReadyToInstall.
    app.dialogs.update_dialog = Some(UpdateDialog {
        state: UpdateDialogState::Downloading {
            asset_name: "setup.exe".into(),
        },
        release: Some(release.clone()),
        downloaded: None,
        progress: Some(DownloadProgress {
            downloaded: 50,
            total: Some(100),
        }),
        auto_install_after_download: false,
    });
    app.handle_download_result(
        &ctx,
        false,
        Ok(DownloadResult {
            path: PathBuf::from("nonexistent-installer.exe"),
            sha256_verified: true,
            sha256_hex: "a".repeat(64),
        }),
    );
    let dialog = app.dialogs.update_dialog.as_ref().unwrap();
    assert_eq!(dialog.state, UpdateDialogState::ReadyToInstall);
    assert!(dialog.progress.is_none());
    assert!(dialog.downloaded.is_some());

    // Attempting to install a nonexistent file reports an error cleanly.
    app.workspace.error = None;
    app.install_downloaded_update(&ctx);
    assert!(app.workspace.error.is_some());

    // Cancelled download resets state to Available without reporting an error.
    app.workspace.error = None;
    app.handle_download_result(&ctx, true, Err("cancelled".into()));
    assert_eq!(
        app.dialogs.update_dialog.as_ref().unwrap().state,
        UpdateDialogState::Available
    );
    assert!(app.workspace.error.is_none());

    // Failed download resets state to Available and reports error.
    app.handle_download_result(&ctx, false, Err("checksum mismatch".into()));
    assert_eq!(
        app.dialogs.update_dialog.as_ref().unwrap().state,
        UpdateDialogState::Available
    );
    assert_eq!(app.workspace.error.as_deref(), Some("checksum mismatch"));

    // Invalid URL on open_update_release_page reports error.
    app.workspace.error = None;
    app.open_update_release_page("javascript:alert(1)");
    assert!(app.workspace.error.is_some());

    // Close dialog & poll_updates with no active workers.
    app.close_update_dialog();
    assert!(app.dialogs.update_dialog.is_none());
    app.install_downloaded_update(&ctx);
    app.start_update_download(&ctx, false);
    app.poll_updates(&ctx);

    // Poll progress + finished + disconnected download channels and check worker errors.
    let (tx, rx) = std::sync::mpsc::channel();
    app.dialogs.update_dialog = Some(UpdateDialog::available(release.clone()));
    app.tasks.update_download_worker = Some(rx.into());
    tx.send(DownloadMessage::Progress(DownloadProgress {
        downloaded: 42,
        total: Some(100),
    }))
    .unwrap();
    tx.send(DownloadMessage::Finished {
        cancelled: false,
        result: Ok(DownloadResult {
            path: PathBuf::from("installer.exe"),
            sha256_verified: true,
            sha256_hex: "b".repeat(64),
        }),
    })
    .unwrap();
    app.poll_updates(&ctx);
    assert_eq!(
        app.dialogs.update_dialog.as_ref().unwrap().state,
        UpdateDialogState::ReadyToInstall
    );

    let (tx, rx) = std::sync::mpsc::channel::<DownloadMessage>();
    app.tasks.update_download_worker = Some(rx.into());
    drop(tx);
    app.poll_updates(&ctx);
    assert_eq!(
        app.dialogs.update_dialog.as_ref().unwrap().state,
        UpdateDialogState::Available
    );

    // Disconnected check worker closes checking dialog and reports error.
    app.dialogs.update_dialog = Some(UpdateDialog::checking());
    let (tx, rx) = std::sync::mpsc::channel::<CheckMessage>();
    app.tasks.update_check_worker = Some(rx.into());
    drop(tx);
    app.poll_updates(&ctx);
    assert!(app.dialogs.update_dialog.is_none());
    assert!(app.workspace.error.is_some());
}
