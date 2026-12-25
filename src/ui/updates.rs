//! Modal Software Update dialog.

use super::controls::{
    dialog_style::{self, DialogResponse, DialogScaffold},
    icons::Icon,
    tooltips::TooltipResponse,
};
use crate::{
    app::{
        updates::{UpdateDialog, UpdateDialogState},
        SannyGitApp,
    },
    i18n,
    theme::{semibold_family, Palette},
    updates::{self, format_size},
};
use eframe::egui::{
    self, Align, CursorIcon, Frame, Label, Layout, Margin, ProgressBar, RichText, ScrollArea,
    Sense, Ui,
};

const COMPACT_WIDTH: f32 = 420.0;
const COMPACT_BODY_HEIGHT: f32 = 88.0;
const RELEASE_WIDTH: f32 = 540.0;

enum DialogAction {
    Close,
    CancelDownload,
    CheckAgain,
    DownloadAndInstall,
    InstallNow,
    OpenReleasePage(String),
    SkipVersion,
}

pub fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let Some(snapshot) = app.dialogs.update_dialog.clone() else {
        return;
    };
    let palette = app.palette();
    let busy = app.busy();
    let date_format = app.settings.preferences.date_format;
    let title = i18n::tr_key("updates.dialog_title");
    let description = i18n::tr_key("updates.dialog_description");

    let compact = matches!(
        snapshot.state,
        UpdateDialogState::Checking | UpdateDialogState::UpToDate { .. }
    );
    let width = if compact {
        COMPACT_WIDTH
    } else {
        RELEASE_WIDTH
    };
    let section_margin = if compact {
        Margin::symmetric(18, 16)
    } else {
        Margin::symmetric(18, 12)
    };

    let mut action: Option<DialogAction> = None;
    let modal = DialogScaffold::new("sannygit.updates.dialog", width)
        .header(&title, &description, Icon::Pull)
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.header, section_margin, |ui| {
                render_body(ui, &snapshot, palette, date_format);
            });
            dialog_style::footer(ui, palette, |ui| {
                action = render_footer(ui, &snapshot, palette, busy);
            });
        });

    if action.is_none() && dialog_style::dismissed(&modal) {
        action = Some(DialogAction::Close);
    }

    if let Some(action) = action {
        match action {
            DialogAction::Close => app.close_update_dialog(),
            DialogAction::CancelDownload => app.cancel_update_download(),
            DialogAction::CheckAgain => app.open_check_for_updates(ctx),
            DialogAction::DownloadAndInstall => app.start_update_download(ctx, true),
            DialogAction::InstallNow => app.install_downloaded_update(ctx),
            DialogAction::OpenReleasePage(url) => app.open_update_release_page(&url),
            DialogAction::SkipVersion => app.skip_available_update(),
        }
    }
}

fn render_body(
    ui: &mut Ui,
    dialog: &UpdateDialog,
    palette: Palette,
    date_format: crate::preferences::DateFormat,
) {
    ui.spacing_mut().item_spacing.y = 6.0;
    match &dialog.state {
        UpdateDialogState::Checking => {
            let size = egui::vec2(ui.available_width(), COMPACT_BODY_HEIGHT);
            ui.allocate_ui_with_layout(size, Layout::top_down(Align::Center), |ui| {
                ui.set_min_size(size);
                ui.add_space(6.0);
                ui.add(crate::ui::controls::spinner::Spinner::new().size(18.0));
                ui.label(RichText::new(i18n::tr_key("updates.checking")).family(semibold_family()));
                ui.label(
                    RichText::new(i18n::tr_args(
                        "updates.current_version",
                        &[("version", crate::branding::APP_VERSION)],
                    ))
                    .color(palette.muted),
                );
            });
        }
        UpdateDialogState::UpToDate { current, latest } => {
            let extra_lines = usize::from(latest.is_some()) + usize::from(updates::is_dev_build());
            let top_pad = match extra_lines {
                0 => 20.0,
                1 => 8.0,
                _ => 0.0,
            };
            let size = egui::vec2(ui.available_width(), COMPACT_BODY_HEIGHT);
            ui.allocate_ui_with_layout(size, Layout::top_down(Align::Center), |ui| {
                ui.set_min_size(size);
                if top_pad > 0.0 {
                    ui.add_space(top_pad);
                }
                ui.label(
                    RichText::new(i18n::tr_key("updates.up_to_date")).family(semibold_family()),
                );
                ui.label(
                    RichText::new(i18n::tr_args(
                        "updates.current_version",
                        &[("version", &current.to_string())],
                    ))
                    .color(palette.muted),
                );
                if let Some(latest) = latest {
                    ui.label(
                        RichText::new(i18n::tr_args(
                            "updates.latest_version",
                            &[("version", &latest.to_string())],
                        ))
                        .color(palette.muted),
                    );
                }
                if updates::is_dev_build() {
                    let note = i18n::tr_key("updates.dev_build_note");
                    ui.add(
                        Label::new(RichText::new(&note).small().color(palette.muted))
                            .truncate()
                            .show_tooltip_when_elided(false),
                    )
                    .help_text(&note);
                }
            });
        }
        UpdateDialogState::Available
        | UpdateDialogState::Downloading { .. }
        | UpdateDialogState::ReadyToInstall => {
            if let Some(release) = &dialog.release {
                render_release_details(ui, dialog, release, palette, date_format);
            }
        }
    }
}

fn render_release_details(
    ui: &mut Ui,
    dialog: &UpdateDialog,
    release: &updates::ReleaseInfo,
    palette: Palette,
    date_format: crate::preferences::DateFormat,
) {
    let version = release.version.to_string();
    ui.spacing_mut().item_spacing.y = 8.0;
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(i18n::tr_args(
                "updates.available_title",
                &[("version", &version)],
            ))
            .size(18.0)
            .family(semibold_family()),
        );
        if release.prerelease {
            Frame::new()
                .fill(palette.warning_background)
                .stroke((1.0, palette.warning))
                .corner_radius(4)
                .inner_margin(Margin::symmetric(6, 1))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(i18n::tr_key("updates.prerelease_badge"))
                            .small()
                            .color(palette.warning),
                    );
                });
        }
    });

    let current_text = i18n::tr_args(
        "updates.current_version",
        &[("version", env!("CARGO_PKG_VERSION"))],
    );
    let version_response = ui.label(RichText::new(current_text).color(palette.muted));
    if let Some(published) = release.published_at.as_deref() {
        let date_str = format_published_date(published, date_format);
        version_response.help_text(i18n::tr_args(
            "updates.published_on",
            &[("date", &date_str)],
        ));
    }

    ui.add_space(4.0);
    ui.label(RichText::new(i18n::tr_key("updates.release_notes")).family(semibold_family()));
    Frame::new()
        .fill(palette.editor)
        .stroke((1.0, palette.border))
        .corner_radius(6)
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ScrollArea::vertical()
                .id_salt("sannygit.updates.release_notes")
                .min_scrolled_height(150.0)
                .max_height(150.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let body = release.body.trim();
                    if body.is_empty() {
                        ui.label(
                            RichText::new(i18n::tr_key("updates.no_release_notes"))
                                .color(palette.muted),
                        );
                    } else {
                        ui.label(body);
                    }
                });
        });

    // Reserved compact status/download area so state transitions never resize the dialog.
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 30.0),
        Layout::top_down(Align::Min),
        |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            match &dialog.state {
                UpdateDialogState::Downloading { asset_name } => {
                    let (label, fraction) = match &dialog.progress {
                        Some(progress) => match progress.total {
                            Some(total) if total > 0 => (
                                i18n::tr_args(
                                    "updates.downloading_progress",
                                    &[
                                        ("name", asset_name),
                                        ("downloaded", &format_size(progress.downloaded)),
                                        ("total", &format_size(total)),
                                    ],
                                ),
                                (progress.downloaded as f32 / total as f32).clamp(0.0, 1.0),
                            ),
                            _ => (
                                i18n::tr_args(
                                    "updates.downloading_unknown_total",
                                    &[
                                        ("name", asset_name),
                                        ("downloaded", &format_size(progress.downloaded)),
                                    ],
                                ),
                                0.0,
                            ),
                        },
                        None => (
                            i18n::tr_args("updates.downloading", &[("name", asset_name)]),
                            0.0,
                        ),
                    };
                    dialog_style::text_line(ui, RichText::new(label).small(), 16.0);
                    ui.add(ProgressBar::new(fraction).desired_height(8.0));
                }
                UpdateDialogState::ReadyToInstall => {
                    let verified = dialog
                        .downloaded
                        .as_ref()
                        .is_some_and(|d| d.sha256_verified);
                    let key = if verified {
                        "updates.downloaded_verified"
                    } else {
                        "updates.downloaded_unverified"
                    };
                    dialog_style::text_line(
                        ui,
                        RichText::new(i18n::tr_key(key)).color(palette.status_added),
                        24.0,
                    );
                }
                _ => {
                    if let Some(asset) = release.platform_asset() {
                        let size_text = i18n::tr_args(
                            "updates.download_size",
                            &[("size", &format_size(asset.size))],
                        );
                        let checksum_note = if release.checksum_asset().is_some() {
                            i18n::tr_key("updates.checksum_available")
                        } else {
                            i18n::tr_key("updates.checksum_unavailable")
                        };
                        let tooltip = format!(
                            "{}\n{checksum_note}",
                            i18n::tr_args(
                                "updates.package_label",
                                &[("name", &asset.name), ("size", &format_size(asset.size))],
                            )
                        );
                        dialog_style::text_line(
                            ui,
                            RichText::new(size_text).color(palette.muted),
                            24.0,
                        )
                        .help_text(tooltip);
                    } else {
                        ui.label(
                            RichText::new(i18n::tr_key("updates.no_platform_asset"))
                                .small()
                                .color(palette.muted),
                        );
                    }
                }
            }
        },
    );
}

fn render_footer(
    ui: &mut Ui,
    dialog: &UpdateDialog,
    palette: Palette,
    busy: bool,
) -> Option<DialogAction> {
    let mut action = None;
    match &dialog.state {
        UpdateDialogState::Checking => {
            if ui.add(dialog_style::button("Cancel")).dialog_cancel() {
                action = Some(DialogAction::Close);
            }
        }
        UpdateDialogState::UpToDate { .. } => {
            if ui
                .add(dialog_style::primary("Close", palette))
                .dialog_close()
            {
                action = Some(DialogAction::Close);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                if ui
                    .add(dialog_style::button(&i18n::tr_key("updates.check_again")))
                    .clicked()
                {
                    action = Some(DialogAction::CheckAgain);
                }
            });
        }
        UpdateDialogState::Downloading { .. } => {
            if ui.add(dialog_style::button("Cancel")).dialog_cancel() {
                action = Some(DialogAction::CancelDownload);
            }
        }
        UpdateDialogState::Available => {
            let release = dialog.release.as_ref();
            let has_asset = release.and_then(|r| r.platform_asset()).is_some();
            if has_asset {
                let primary_label = if cfg!(target_os = "linux") {
                    i18n::tr_key("updates.download_package")
                } else {
                    i18n::tr_key("updates.download_and_install")
                };
                let response = ui
                    .add_enabled(!busy, dialog_style::primary(&primary_label, palette))
                    .disabled_help_text(i18n::tr_key("updates.busy_tooltip"));
                if response.dialog_accept() {
                    action = Some(DialogAction::DownloadAndInstall);
                }
            } else if let Some(release) = release {
                if ui
                    .add(dialog_style::primary(
                        &i18n::tr_key("updates.open_release_page"),
                        palette,
                    ))
                    .dialog_accept()
                {
                    action = Some(DialogAction::OpenReleasePage(release.html_url.clone()));
                }
            }
            if ui
                .add(dialog_style::button(&i18n::tr_key("updates.later")))
                .dialog_cancel()
            {
                action = Some(DialogAction::Close);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                if footer_link(ui, &i18n::tr_key("updates.skip_version"), palette) {
                    action = Some(DialogAction::SkipVersion);
                }
                if has_asset {
                    if let Some(release) = release {
                        if footer_link(ui, &i18n::tr_key("updates.release_page_link"), palette) {
                            action = Some(DialogAction::OpenReleasePage(release.html_url.clone()));
                        }
                    }
                }
            });
        }
        UpdateDialogState::ReadyToInstall => {
            let response = ui
                .add_enabled(
                    !busy,
                    dialog_style::primary(&i18n::tr_key("updates.install_now"), palette),
                )
                .disabled_help_text(i18n::tr_key("updates.busy_tooltip"));
            if response.dialog_accept() {
                action = Some(DialogAction::InstallNow);
            }
            if ui.add(dialog_style::button("Close")).dialog_cancel() {
                action = Some(DialogAction::Close);
            }
        }
    }
    action
}

fn footer_link(ui: &mut Ui, label: &str, palette: Palette) -> bool {
    let response = ui
        .add(
            Label::new(RichText::new(label).color(palette.accent))
                .selectable(false)
                .sense(Sense::CLICK),
        )
        .on_hover_cursor(CursorIcon::PointingHand);
    if response.hovered() {
        let rect = response.rect;
        ui.painter().line_segment(
            [
                egui::pos2(rect.left(), rect.bottom()),
                egui::pos2(rect.right(), rect.bottom()),
            ],
            (1.0, palette.accent),
        );
    }
    response.clicked()
}

fn format_published_date(raw: &str, format: crate::preferences::DateFormat) -> String {
    chrono::DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.format(format.pattern()).to_string())
        .unwrap_or_else(|_| raw.split('T').next().unwrap_or(raw).to_owned())
}

#[cfg(test)]
mod tests;
