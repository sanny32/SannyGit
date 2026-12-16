//! Application-layer orchestration for checking, downloading, verifying, and
//! handing off SannyGit updates.

use std::sync::atomic::Ordering;

use eframe::egui::{self, ViewportCommand};

use super::{tasks::TaskHandle, SannyGitApp};
use crate::{
    logging::{self, Category, Event, Level, Outcome},
    updates::{
        self, DownloadProgress, DownloadResult, ReleaseInfo, UpdateCheckOutcome, Version,
        AUTO_CHECK_INTERVAL_SECS,
    },
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum UpdateDialogState {
    Checking,
    UpToDate {
        current: Version,
        latest: Option<Version>,
    },
    Available,
    Downloading {
        asset_name: String,
    },
    ReadyToInstall,
}

#[derive(Clone, Debug)]
pub(crate) struct UpdateDialog {
    pub(crate) state: UpdateDialogState,
    pub(crate) release: Option<ReleaseInfo>,
    pub(crate) downloaded: Option<DownloadResult>,
    pub(crate) progress: Option<DownloadProgress>,
    pub(crate) auto_install_after_download: bool,
}

impl UpdateDialog {
    pub(crate) fn checking() -> Self {
        Self {
            state: UpdateDialogState::Checking,
            release: None,
            downloaded: None,
            progress: None,
            auto_install_after_download: false,
        }
    }

    pub(crate) fn available(release: ReleaseInfo) -> Self {
        Self {
            state: UpdateDialogState::Available,
            release: Some(release),
            downloaded: None,
            progress: None,
            auto_install_after_download: false,
        }
    }
}

pub(super) struct CheckMessage {
    pub(super) manual: bool,
    pub(super) result: Result<UpdateCheckOutcome, String>,
}

pub(super) enum DownloadMessage {
    Progress(DownloadProgress),
    Finished {
        cancelled: bool,
        result: Result<DownloadResult, String>,
    },
}

fn now_unix_secs() -> i64 {
    chrono::Utc::now().timestamp()
}

fn translate_update_error(error: &str) -> String {
    if error.starts_with("updates.error.") {
        crate::i18n::tr_key(error)
    } else {
        error.to_owned()
    }
}

impl SannyGitApp {
    fn report_error(&mut self, message: String) {
        self.workspace.error = Some(message);
        self.workspace.error_dialogs.reopen_source("application");
    }

    /// Runs an opt-in background update check once per session when due.
    pub(super) fn maybe_start_auto_update_check(&mut self, ctx: &egui::Context) {
        if self.tasks.auto_update_checked {
            return;
        }
        self.tasks.auto_update_checked = true;
        if updates::is_dev_build() {
            logging::emit(
                Event::new(Level::Debug, Category::App, "updates.auto_check_skipped")
                    .outcome(Outcome::Ok)
                    .field("reason", "dev_build"),
            );
            return;
        }
        if !self.settings.preferences.check_for_updates_automatically {
            return;
        }
        let now = now_unix_secs();
        let last = self.settings.preferences.last_update_check_unix;
        if last > 0 && now.saturating_sub(last) < AUTO_CHECK_INTERVAL_SECS {
            return;
        }
        self.start_update_check(ctx, false);
    }

    /// Opens the Software Update dialog and starts a manual check (or shows an
    /// already-known available update if opened from the status bar badge).
    pub(crate) fn open_check_for_updates(&mut self, ctx: &egui::Context) {
        if self.dialogs.update_dialog.is_none() {
            self.dialogs.update_dialog = Some(UpdateDialog::checking());
        } else if let Some(dialog) = &mut self.dialogs.update_dialog {
            if !matches!(
                dialog.state,
                UpdateDialogState::Checking | UpdateDialogState::Downloading { .. }
            ) {
                dialog.state = UpdateDialogState::Checking;
                dialog.progress = None;
                dialog.downloaded = None;
            }
        }
        if self.tasks.update_check_worker.is_none() && self.tasks.update_download_worker.is_none() {
            self.start_update_check(ctx, true);
        }
    }

    /// Opens the Update dialog directly to the already-discovered release.
    pub(crate) fn open_available_update_dialog(&mut self) {
        if let Some(release) = self.tasks.available_update.clone() {
            self.dialogs.update_dialog = Some(UpdateDialog::available(release));
        }
    }

    pub(crate) fn available_update(&self) -> Option<&ReleaseInfo> {
        self.tasks.available_update.as_ref()
    }

    fn start_update_check(&mut self, ctx: &egui::Context, manual: bool) {
        let include_prerelease = self.settings.preferences.include_prerelease_updates;
        let current = updates::current_version();
        let api_url = std::env::var("SANNYGIT_UPDATE_API_URL").ok();
        logging::emit(
            Event::new(Level::Info, Category::App, "updates.check_started")
                .outcome(Outcome::Ok)
                .field("manual", manual)
                .field("prerelease", include_prerelease),
        );
        match TaskHandle::spawn(
            "sannygit-update-check",
            Some(ctx.clone()),
            None,
            move |_cancel| {
                let result =
                    updates::check_for_updates(current, include_prerelease, api_url.as_deref());
                CheckMessage { manual, result }
            },
        ) {
            Ok(handle) => {
                self.tasks.update_check_worker = Some(handle);
            }
            Err(error) => {
                let message = format!("Failed to start update check: {error}");
                logging::emit(
                    Event::new(Level::Warn, Category::App, "updates.check_failed")
                        .outcome(Outcome::Err)
                        .detail(&message),
                );
                if manual {
                    self.dialogs.update_dialog = None;
                    self.report_error(message);
                }
            }
        }
    }

    pub(crate) fn start_update_download(&mut self, ctx: &egui::Context, auto_install: bool) {
        if self.tasks.update_download_worker.is_some() {
            return;
        }
        let Some(dialog) = self.dialogs.update_dialog.as_mut() else {
            return;
        };
        let Some(release) = dialog.release.as_ref() else {
            return;
        };
        let Some(asset) = release.platform_asset().cloned() else {
            let url = release.html_url.clone();
            self.open_update_release_page(&url);
            return;
        };
        let checksum_asset = release.checksum_asset().cloned();
        let asset_name = asset.name.clone();
        dialog.state = UpdateDialogState::Downloading {
            asset_name: asset_name.clone(),
        };
        dialog.progress = Some(DownloadProgress {
            downloaded: 0,
            total: (asset.size > 0).then_some(asset.size),
        });
        dialog.downloaded = None;
        dialog.auto_install_after_download = auto_install;

        let destination_dir = updates::download_directory();
        let repaint = ctx.clone();
        logging::emit(
            Event::new(Level::Info, Category::App, "updates.download_started")
                .outcome(Outcome::Ok)
                .field("asset", &asset_name),
        );
        match TaskHandle::spawn_channel(
            "sannygit-update-download",
            Some(ctx.clone()),
            None,
            true,
            move |sender, cancel| {
                let result = updates::download_and_verify(
                    &asset,
                    checksum_asset.as_ref(),
                    &destination_dir,
                    &cancel,
                    |progress| {
                        let _ = sender.send(DownloadMessage::Progress(progress));
                        repaint.request_repaint();
                    },
                );
                let cancelled = cancel.load(Ordering::Relaxed);
                let _ = sender.send(DownloadMessage::Finished { cancelled, result });
            },
        ) {
            Ok(handle) => {
                self.tasks.update_download_worker = Some(handle);
            }
            Err(error) => {
                let message = format!("Failed to start update download: {error}");
                if let Some(dialog) = self.dialogs.update_dialog.as_mut() {
                    dialog.state = UpdateDialogState::Available;
                    dialog.progress = None;
                }
                self.report_error(message);
            }
        }
    }

    pub(crate) fn cancel_update_download(&mut self) {
        if let Some(worker) = &self.tasks.update_download_worker {
            worker.cancel();
        }
    }

    pub(crate) fn close_update_dialog(&mut self) {
        self.cancel_update_download();
        self.dialogs.update_dialog = None;
    }

    pub(crate) fn install_downloaded_update(&mut self, ctx: &egui::Context) {
        if self.busy() {
            return;
        }
        let Some(path) = self
            .dialogs
            .update_dialog
            .as_ref()
            .and_then(|dialog| dialog.downloaded.as_ref())
            .map(|downloaded| downloaded.path.clone())
        else {
            return;
        };
        match updates::launch_installer(&path) {
            Ok(hand_off) => {
                logging::emit(
                    Event::new(Level::Info, Category::App, "updates.installer_launched")
                        .outcome(Outcome::Ok)
                        .field("exit_app", hand_off.should_exit_app),
                );
                self.workspace.status = hand_off.message;
                self.dialogs.update_dialog = None;
                self.tasks.available_update = None;
                if hand_off.should_exit_app {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
            Err(error) => {
                logging::emit(
                    Event::new(Level::Warn, Category::App, "updates.installer_failed")
                        .outcome(Outcome::Err)
                        .detail(&error),
                );
                self.report_error(error);
            }
        }
    }

    pub(crate) fn skip_available_update(&mut self) {
        let version = self
            .dialogs
            .update_dialog
            .as_ref()
            .and_then(|dialog| dialog.release.as_ref())
            .map(|release| release.version.to_string());
        if let Some(version) = version {
            self.settings.preferences.skipped_update_version = version;
        }
        self.tasks.available_update = None;
        self.dialogs.update_dialog = None;
    }

    pub(crate) fn open_update_release_page(&mut self, url: &str) {
        if let Err(error) = updates::open_release_page(url) {
            self.report_error(translate_update_error(&error));
        }
    }

    pub(super) fn poll_updates(&mut self, ctx: &egui::Context) {
        if let Some(result) = TaskHandle::poll(&mut self.tasks.update_check_worker) {
            match result {
                Ok(CheckMessage { manual, result }) => self.handle_check_result(manual, result),
                Err(error) => {
                    logging::emit(
                        Event::new(Level::Warn, Category::App, "updates.check_failed")
                            .outcome(Outcome::Err)
                            .detail(&error),
                    );
                    if self
                        .dialogs
                        .update_dialog
                        .as_ref()
                        .is_some_and(|d| d.state == UpdateDialogState::Checking)
                    {
                        self.dialogs.update_dialog = None;
                        self.report_error(error);
                    }
                }
            }
        }

        let mut finished = None;
        let mut disconnected = false;
        if let Some(worker) = self.tasks.update_download_worker.as_ref() {
            loop {
                match worker.poll_next() {
                    Some(Ok(DownloadMessage::Progress(progress))) => {
                        if let Some(dialog) = self.dialogs.update_dialog.as_mut() {
                            dialog.progress = Some(progress);
                        }
                    }
                    Some(Ok(DownloadMessage::Finished { cancelled, result })) => {
                        finished = Some((cancelled, result));
                        break;
                    }
                    Some(Err(())) => {
                        disconnected = true;
                        break;
                    }
                    None => break,
                }
            }
        }
        if let Some((cancelled, result)) = finished {
            self.tasks.update_download_worker = None;
            self.handle_download_result(ctx, cancelled, result);
        } else if disconnected {
            self.tasks.update_download_worker = None;
            if let Some(dialog) = self.dialogs.update_dialog.as_mut() {
                dialog.state = UpdateDialogState::Available;
                dialog.progress = None;
            }
        }
    }

    fn handle_check_result(&mut self, manual: bool, result: Result<UpdateCheckOutcome, String>) {
        match result {
            Ok(UpdateCheckOutcome::UpdateAvailable { release, .. }) => {
                let version_text = release.version.to_string();
                self.settings.preferences.last_update_check_unix = now_unix_secs();
                logging::emit(
                    Event::new(Level::Info, Category::App, "updates.check_complete")
                        .outcome(Outcome::Ok)
                        .field("status", "available")
                        .field("version", &version_text),
                );
                let skipped =
                    !manual && self.settings.preferences.skipped_update_version == version_text;
                if !skipped {
                    self.tasks.available_update = Some((*release).clone());
                }
                if manual {
                    if let Some(dialog) = self.dialogs.update_dialog.as_mut() {
                        dialog.release = Some(*release);
                        dialog.state = UpdateDialogState::Available;
                    }
                }
            }
            Ok(UpdateCheckOutcome::UpToDate { current, latest }) => {
                self.settings.preferences.last_update_check_unix = now_unix_secs();
                self.tasks.available_update = None;
                logging::emit(
                    Event::new(Level::Info, Category::App, "updates.check_complete")
                        .outcome(Outcome::Ok)
                        .field("status", "up_to_date"),
                );
                if manual {
                    if let Some(dialog) = self.dialogs.update_dialog.as_mut() {
                        dialog.release = None;
                        dialog.state = UpdateDialogState::UpToDate { current, latest };
                    }
                }
            }
            Err(error) => {
                let message = translate_update_error(&error);
                logging::emit(
                    Event::new(Level::Warn, Category::App, "updates.check_failed")
                        .outcome(Outcome::Err)
                        .detail(&message),
                );
                if manual {
                    if self
                        .dialogs
                        .update_dialog
                        .as_ref()
                        .is_some_and(|d| d.state == UpdateDialogState::Checking)
                    {
                        self.dialogs.update_dialog = None;
                    }
                    self.report_error(message);
                }
            }
        }
    }

    fn handle_download_result(
        &mut self,
        ctx: &egui::Context,
        cancelled: bool,
        result: Result<DownloadResult, String>,
    ) {
        match result {
            Ok(downloaded) => {
                logging::emit(
                    Event::new(Level::Info, Category::App, "updates.download_complete")
                        .outcome(Outcome::Ok)
                        .field("sha256_verified", downloaded.sha256_verified),
                );
                let auto_install = if let Some(dialog) = self.dialogs.update_dialog.as_mut() {
                    dialog.downloaded = Some(downloaded);
                    dialog.state = UpdateDialogState::ReadyToInstall;
                    dialog.progress = None;
                    dialog.auto_install_after_download
                } else {
                    false
                };
                if auto_install && !self.busy() {
                    self.install_downloaded_update(ctx);
                }
            }
            Err(error) => {
                let message = translate_update_error(&error);
                if let Some(dialog) = self.dialogs.update_dialog.as_mut() {
                    dialog.state = UpdateDialogState::Available;
                    dialog.progress = None;
                }
                if cancelled {
                    logging::emit(
                        Event::new(Level::Info, Category::App, "updates.download_cancelled")
                            .outcome(Outcome::Cancelled),
                    );
                } else {
                    logging::emit(
                        Event::new(Level::Warn, Category::App, "updates.download_failed")
                            .outcome(Outcome::Err)
                            .detail(&message),
                    );
                    self.report_error(message);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
