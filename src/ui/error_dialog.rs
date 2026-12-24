//! Application modal error dialog with bounded Git details and explicit trust recovery.
use super::controls::{
    dialog_style::{self, DialogResponse},
    icons::{self, Icon},
    tooltips::TooltipResponse,
};
use crate::app::SannyGitApp;
use crate::git::diagnostics::{
    recovery::{self, Recovery},
    DETAILS_SEPARATOR, SWITCH_DETAILS_SEPARATOR,
};
use crate::llm::{PROVIDER_DETAILS_SEPARATOR, PROVIDER_LOG_SEPARATOR};
use eframe::egui::{self, Frame, Label, Margin, RichText, ScrollArea, Ui};

const DIALOG_MIN_WIDTH: f32 = 460.0;
const DIALOG_MAX_WIDTH: f32 = 760.0;
/// Horizontal chrome: section (36) + frame (18) + inline copy icon/gap (34) + scrollbar (18).
const CHROME_HORIZONTAL: f32 = 106.0;
const CHROME_HORIZONTAL_NO_COPY: f32 = 72.0;
const MAX_MEASURED_LINES: usize = 200;

fn fit_dialog_width(ctx: &egui::Context, details: Option<(&str, bool)>) -> f32 {
    let max_width = (ctx.content_rect().width() - 48.0).clamp(DIALOG_MIN_WIDTH, DIALOG_MAX_WIDTH);
    let Some((text, copyable)) = details else {
        return DIALOG_MIN_WIDTH;
    };
    let font_id = egui::TextStyle::Monospace.resolve(&ctx.global_style());
    let max_line_width = ctx.fonts_mut(|fonts| {
        let mut max_width = 0.0_f32;
        for line in text.lines().take(MAX_MEASURED_LINES) {
            let width = fonts
                .layout_no_wrap(line.to_owned(), font_id.clone(), egui::Color32::WHITE)
                .size()
                .x;
            max_width = max_width.max(width);
        }
        max_width
    });
    let chrome = if copyable {
        CHROME_HORIZONTAL
    } else {
        CHROME_HORIZONTAL_NO_COPY
    };
    (max_line_width + chrome).clamp(DIALOG_MIN_WIDTH, max_width)
}

/// Show errors above every other dialog in the active viewport.
pub(super) fn show(ui: &mut Ui, app: &mut SannyGitApp) {
    app.collect_errors();
    let palette = app.palette();
    let Some(error) = app.workspace.error_dialogs.pending.front().cloned() else {
        return;
    };
    let log_index = error.find(PROVIDER_LOG_SEPARATOR);
    let separator = [
        DETAILS_SEPARATOR,
        SWITCH_DETAILS_SEPARATOR,
        PROVIDER_DETAILS_SEPARATOR,
    ]
    .into_iter()
    .filter_map(|separator| error.find(separator).map(|index| (index, separator)))
    .min_by_key(|(index, _)| *index);
    // A parsed provider message keeps its payload for the log only.
    let (summary, details) = if log_index
        .is_some_and(|index| separator.is_none_or(|(detail_index, _)| index < detail_index))
    {
        (&error[..log_index.unwrap_or(0)], None)
    } else {
        separator.map_or((error.as_str(), None), |(index, marker)| {
            (
                &error[..index],
                Some(error[index + marker.len()..].trim_end()),
            )
        })
    };
    let switch_details = separator.is_some_and(|(_, marker)| marker == SWITCH_DETAILS_SEPARATOR);
    let provider_details =
        separator.is_some_and(|(_, marker)| marker == PROVIDER_DETAILS_SEPARATOR);
    let can_trust_repo_ssl = app.can_trust_repository_ssl_cert();
    let recovery = (!switch_details)
        .then(|| recovery::for_error(&error))
        .flatten()
        .filter(|item| !matches!(item, Recovery::SslCertificate(_)) || can_trust_repo_ssl);
    let summary = match summary.split_once('\n') {
        Some((first, rest)) => format!("{}\n{rest}", crate::i18n::tr_msg(first)),
        None => crate::i18n::tr_msg(summary),
    };
    let busy = app.busy();
    let details_open = &mut app.workspace.error_dialogs.switch_details_open;
    let details_shown = details.map(|details| {
        let copyable = details != "Git produced no output." && !details.trim().is_empty();
        let shown = if details == "Git produced no output." {
            crate::i18n::tr_msg(details)
        } else {
            details.to_owned()
        };
        (shown, copyable)
    });
    let visible_details = details_shown
        .as_ref()
        .filter(|_| !switch_details || *details_open)
        .map(|(shown, copyable)| (shown.as_str(), *copyable));
    let dialog_width = fit_dialog_width(ui.ctx(), visible_details);
    let mut dismiss = false;
    let mut trust = None;
    let mut trust_cert_url = None;
    dialog_style::DialogScaffold::new("application.error", dialog_width)
        .above_dialogs()
        .header(
            "Attention required",
            "The operation could not be completed.",
            Icon::Warning,
        )
        .show(ui.ctx(), palette, |ui| {
            dialog_style::section(ui, palette.header, Margin::same(18), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ScrollArea::vertical()
                    .id_salt("application.error.message")
                    .max_height(if details.is_some() { 110.0 } else { 240.0 })
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.add(Label::new(&summary).wrap().selectable(true));
                    });
                if let Some(recovery) = recovery.as_ref() {
                    ui.add_space(12.0);
                    let advice = match recovery {
                        Recovery::IndexLocked => "Let the other Git operation finish, then refresh and try again. If the lock persists, check which Git process is using the repository.",
                        Recovery::IndexPermissionDenied => "Check that your account can write to the Git directory shown below, then try again.",
                        Recovery::IndexDiskFull => "Free space on the drive containing the Git directory, then try again.",
                        Recovery::TrustRepository(_) => "If you trust this repository, Try fix adds the directory below to Git's global safe.directory list and opens it.",
                        Recovery::SslCertificate(_) => "If you trust this self-hosted server, you can inspect and trust its SSL certificate in this repository's local Git config.",
                    };
                    ui.add(Label::new(crate::i18n::tr_msg(advice)).wrap());
                    if let Recovery::TrustRepository(directory) = recovery {
                        ui.add(Label::new(directory).truncate().selectable(true));
                    }
                }
                if let Some((shown, copyable)) = details_shown {
                    ui.add_space(12.0);
                    let title = if provider_details {
                        String::new()
                    } else {
                        crate::i18n::tr_msg("Git details")
                    };
                    let show_details = |ui: &mut Ui| {
                        ui.add_space(4.0);
                        Frame::new()
                            .fill(palette.panel)
                            .stroke((1.0, palette.border))
                            .inner_margin(8)
                            .show(ui, |ui| {
                                let btn_size = 26.0_f32;
                                let row_height =
                                    ui.text_style_height(&eframe::egui::TextStyle::Monospace);
                                let top_align = if copyable {
                                    ((btn_size - row_height) * 0.5).max(0.0)
                                } else {
                                    0.0
                                };
                                let output = ScrollArea::vertical()
                                    .id_salt("application.error.details")
                                    .min_scrolled_height(200.0)
                                    .max_height(200.0)
                                    .auto_shrink([false, true])
                                    .show(ui, |ui| {
                                        if top_align > 0.0 {
                                            ui.add_space(top_align);
                                        }
                                        let content_width = (ui.available_width()
                                            - if copyable { btn_size + 6.0 } else { 0.0 })
                                        .max(80.0);
                                        ui.set_width(content_width);
                                        let text = RichText::new(&shown).monospace();
                                        ui.add(Label::new(text).wrap().selectable(true));
                                    });
                                if copyable {
                                    let v_scrolling =
                                        output.content_size.y > output.inner_rect.height() + 1.0;
                                    let right_inset = if v_scrolling {
                                        ui.spacing().scroll.bar_width
                                            + ui.spacing().scroll.bar_outer_margin
                                            + 6.0
                                    } else {
                                        0.0
                                    };
                                    let copy_rect = eframe::egui::Rect::from_min_size(
                                        eframe::egui::pos2(
                                            output.inner_rect.right() - right_inset - btn_size,
                                            output.inner_rect.top(),
                                        ),
                                        eframe::egui::vec2(btn_size, btn_size),
                                    );
                                    ui.painter().rect_filled(
                                        copy_rect,
                                        ui.visuals().widgets.inactive.corner_radius,
                                        palette.panel,
                                    );
                                    let clicked = ui
                                        .scope_builder(
                                            eframe::egui::UiBuilder::new().max_rect(copy_rect),
                                            |ui| {
                                                icons::button(ui, Icon::Copy, "Copy details")
                                                    .on_hover_cursor(
                                                        eframe::egui::CursorIcon::Default,
                                                    )
                                                    .clicked()
                                            },
                                        )
                                        .inner;
                                    if clicked {
                                        ui.ctx().copy_text(shown.clone());
                                    }
                                }
                            });
                    };
                    if switch_details {
                        let open = *details_open;
                        let response = super::controls::section_header(title)
                            .id_salt("application.error.switch_details")
                            .open(Some(open))
                            .show(ui, show_details);
                        if response.header_response.clicked() {
                            *details_open = !open;
                            ui.ctx().request_repaint();
                        }
                    } else {
                        if !provider_details {
                            ui.label(title);
                        }
                        show_details(ui);
                    }
                }
            });
            dialog_style::DialogFooter::new(palette)
                .fill(palette.header)
                .show(ui, |ui| {
                if let Some(Recovery::TrustRepository(directory)) = recovery.as_ref() {
                    if ui
                        .add_enabled(!busy, dialog_style::primary("Try fix", palette))
                        .help_text(crate::i18n::tr_msg(
                            "Add this directory to Git's global safe.directory list and open it.",
                        ))
                        .clicked()
                    {
                        trust = Some(directory.clone());
                    }
                    if ui.add(dialog_style::button("Cancel")).dialog_cancel() {
                        dismiss = true;
                    }
                } else if let Some(Recovery::SslCertificate(url)) = recovery.as_ref() {
                    if ui
                        .add_enabled(
                            !busy,
                            dialog_style::primary("Trust Certificate…", palette),
                        )
                        .help_text(crate::i18n::tr_msg(
                            "Inspect the server's SSL certificate and trust it in this repository's local Git config.",
                        ))
                        .clicked()
                    {
                        trust_cert_url = Some(url.clone());
                    }
                    if ui.add(dialog_style::button("Cancel")).dialog_cancel() {
                        dismiss = true;
                    }
                } else if ui.add(dialog_style::primary("OK", palette)).dialog_close() {
                    dismiss = true;
                }
            });
        });
    if let Some(directory) = trust {
        app.trust_repository(directory);
    } else if let Some(url) = trust_cert_url {
        app.open_trust_cert_for_repository(&url, ui.ctx());
    } else if dismiss {
        app.dismiss_error();
    }
}

#[cfg(test)]
mod tests;
