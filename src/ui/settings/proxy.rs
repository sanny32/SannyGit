use super::{form_label, group, heading, subtitle};
use crate::{app::SannyGitApp, preferences::ProxyMode, theme::Palette, ui::controls::singleline};
use eframe::egui::{self, RichText, Ui};

pub(super) fn proxy_page(ui: &mut Ui, app: &mut SannyGitApp, palette: Palette) {
    heading(ui, &crate::i18n::tr_msg("Proxy"));
    subtitle(
        ui,
        palette,
        "Configure HTTP and HTTPS proxy settings for Git network operations.",
    );
    let proxy = &mut app.settings.settings_window.preferences.proxy;
    group(ui, palette, &crate::i18n::tr_msg("Network Proxy"), |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        for mode in [ProxyMode::System, ProxyMode::None, ProxyMode::Manual] {
            ui.radio_value(&mut proxy.mode, mode, crate::i18n::tr_msg(mode.label()));
        }
        ui.add_space(6.0);
        let manual = proxy.mode == ProxyMode::Manual;
        ui.add_enabled_ui(manual, |ui| {
            egui::Grid::new("preferences.proxy.grid")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    form_label(ui, &crate::i18n::tr_msg("HTTP proxy:"));
                    ui.add(
                        singleline(&mut proxy.http_proxy)
                            .hint_text("http://proxy.example.com:8080")
                            .desired_width(320.0),
                    );
                    ui.end_row();

                    form_label(ui, &crate::i18n::tr_msg("HTTPS proxy:"));
                    ui.add(
                        singleline(&mut proxy.https_proxy)
                            .hint_text("http://proxy.example.com:8080")
                            .desired_width(320.0),
                    );
                    ui.end_row();

                    form_label(ui, &crate::i18n::tr_msg("No proxy for:"));
                    ui.add(
                        singleline(&mut proxy.no_proxy)
                            .hint_text("localhost,127.0.0.1,.local")
                            .desired_width(320.0),
                    );
                    ui.end_row();
                });
        });
        ui.add_space(4.0);
        ui.label(
            RichText::new(crate::i18n::tr_msg(
                "Applies to Git network commands (fetch, pull, push, clone). Leave empty to inherit or skip.",
            ))
            .small()
            .color(palette.muted),
        );
    });
}
