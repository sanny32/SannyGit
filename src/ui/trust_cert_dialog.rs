//! Modal dialog for inspecting and trusting a server's SSL certificate in local Git config.
use super::controls::{
    dialog_style::{self, DialogResponse},
    icons::Icon,
    tooltips::TooltipResponse,
};
use crate::app::{
    ssl_cert::{TrustCertState, TrustCertTarget},
    SannyGitApp,
};
use eframe::egui::{self, Align, Context, Frame, Label, Layout, Margin, RichText, ScrollArea};

pub(super) fn show(ctx: &Context, app: &mut SannyGitApp) {
    let Some(dialog) = app.trust_cert.as_ref() else {
        return;
    };
    let origin = dialog.origin.clone();
    let is_clone = matches!(dialog.target, TrustCertTarget::Clone { .. });
    let state = dialog.state.clone();
    let can_trust = matches!(state, TrustCertState::Loaded { .. }) && !app.busy();
    let palette = app.palette();

    let mut confirm = false;
    let mut import_pem = false;
    let mut cancel = false;

    dialog_style::DialogScaffold::new("ssl.trust_certificate", 540.0)
        .above_dialogs()
        .header(
            "Trust SSL Certificate",
            "Inspect the server certificate before trusting it in Git.",
            Icon::Warning,
        )
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.header, Margin::same(18), |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.add(
                    Label::new(crate::i18n::tr_msg(if is_clone {
                        "Saves the certificate PEM bundle and configures http.<origin>.sslCAInfo for cloning and in the cloned repository's local Git config."
                    } else {
                        "Saves the certificate PEM bundle and configures http.<origin>.sslCAInfo in this repository's local Git config."
                    }))
                    .wrap(),
                );
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(crate::i18n::tr_msg("Server:"))
                            .color(palette.muted),
                    );
                    ui.add(
                        Label::new(RichText::new(&origin.git_origin).strong())
                            .truncate()
                            .selectable(true),
                    );
                });

                Frame::new()
                    .fill(palette.panel)
                    .stroke((1.0, palette.border))
                    .inner_margin(12)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.set_min_height(155.0);
                        match &state {
                            TrustCertState::Loading => {
                                ui.horizontal(|ui| {
                                    crate::ui::controls::spinner::show(ui);
                                    ui.label(format!(
                                        "{} {}",
                                        crate::i18n::tr_msg("Fetching certificate from"),
                                        origin.display_host()
                                    ));
                                });
                            }
                            TrustCertState::Failed(error) => {
                                ui.add(
                                    Label::new(
                                        RichText::new(error).color(palette.warning),
                                    )
                                    .wrap()
                                    .selectable(true),
                                );
                                ui.add_space(6.0);
                                ui.add(
                                    Label::new(
                                        RichText::new(crate::i18n::tr_msg(
                                            "You can import a PEM/CRT certificate file instead.",
                                        ))
                                        .color(palette.muted),
                                    )
                                    .wrap(),
                                );
                            }
                            TrustCertState::Loaded {
                                info,
                                imported_path,
                            } => {
                                ScrollArea::vertical()
                                    .id_salt("ssl.trust_certificate.details")
                                    .max_height(175.0)
                                    .auto_shrink([false, true])
                                    .show(ui, |ui| {
                                        ui.spacing_mut().item_spacing.y = 6.0;
                                        if let Some(path) = imported_path {
                                            let name = path
                                                .file_name()
                                                .map(|s| s.to_string_lossy().into_owned())
                                                .unwrap_or_else(|| path.display().to_string());
                                            cert_row(
                                                ui,
                                                palette.muted,
                                                "File:",
                                                name,
                                                Some(&path.display().to_string()),
                                            );
                                        }
                                        let subject = if info.subject.is_empty() {
                                            crate::i18n::tr_msg("(not specified)")
                                        } else {
                                            info.subject.clone()
                                        };
                                        cert_row(ui, palette.muted, "Subject:", subject, None);
                                        let mut issuer = if info.issuer.is_empty() {
                                            crate::i18n::tr_msg("(not specified)")
                                        } else {
                                            info.issuer.clone()
                                        };
                                        if info.self_signed {
                                            issuer.push(' ');
                                            issuer.push_str(&crate::i18n::tr_msg("(self-signed)"));
                                        }
                                        cert_row(ui, palette.muted, "Issuer:", issuer, None);
                                        if !info.not_before.is_empty() || !info.not_after.is_empty()
                                        {
                                            let validity = format!(
                                                "{} — {}",
                                                info.not_before, info.not_after
                                            );
                                            cert_row(ui, palette.muted, "Valid:", validity, None);
                                        }
                                        cert_row(
                                            ui,
                                            palette.muted,
                                            "Chain:",
                                            info.chain_len.to_string(),
                                            None,
                                        );
                                        let formatted_fp =
                                            format_fingerprint(&info.sha256_fingerprint);
                                        cert_row(
                                            ui,
                                            palette.muted,
                                            "SHA-256:",
                                            RichText::new(formatted_fp).monospace(),
                                            None,
                                        );
                                    });
                            }
                        }
                    });
            });

            dialog_style::DialogFooter::new(palette)
                .fill(palette.header)
                .show_with_left(
                    ui,
                    |ui| {
                        if ui
                            .add(dialog_style::button("Import PEM/CRT…"))
                            .help_text(crate::i18n::tr_msg(
                                "Choose a local PEM or CRT certificate file to trust instead.",
                            ))
                            .clicked()
                        {
                            import_pem = true;
                        }
                    },
                    |ui| {
                        if ui
                            .add_enabled(
                                can_trust,
                                dialog_style::primary("Trust Certificate", palette),
                            )
                            .help_text(crate::i18n::tr_msg(
                                "Saves the certificate and sets http.<origin>.sslCAInfo in local Git config.",
                            ))
                            .clicked()
                        {
                            confirm = true;
                        }
                        if ui.add(dialog_style::button("Cancel")).dialog_cancel() {
                            cancel = true;
                        }
                    },
                );
        });

    if confirm {
        app.confirm_trust_cert();
    } else if import_pem {
        app.import_trust_cert_pem();
    } else if cancel {
        app.dismiss_trust_cert();
    }
}

const CERT_LABEL_WIDTH: f32 = 84.0;

fn cert_row(
    ui: &mut egui::Ui,
    muted: egui::Color32,
    label: &str,
    value: impl Into<egui::WidgetText>,
    tooltip: Option<&str>,
) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        ui.allocate_ui_with_layout(
            egui::vec2(CERT_LABEL_WIDTH, 0.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(CERT_LABEL_WIDTH);
                ui.add(Label::new(RichText::new(crate::i18n::tr_msg(label)).color(muted)).extend());
            },
        );
        let response = ui.add(Label::new(value).wrap().selectable(true));
        if let Some(tip) = tooltip {
            response.help_text(tip);
        }
    });
}

fn format_fingerprint(fp: &str) -> String {
    let octets: Vec<&str> = fp.split(':').collect();
    if octets.len() == 32 {
        format!("{}\n{}", octets[..16].join(":"), octets[16..].join(":"))
    } else {
        fp.to_owned()
    }
}
