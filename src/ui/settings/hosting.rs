mod dialog;

pub(super) use dialog::show_dialog;

use super::{group, heading};
use crate::{
    app::{HostingServerDialog, HostingServerTokenDraft, SannyGitApp},
    hosting::{next_server_id, HostingProviderKind, HostingServer},
    theme::Palette,
    ui::controls::{
        dialog_style,
        icons::{self, Icon},
        selectable_row,
    },
};
use eframe::egui::{Frame, Margin, RichText, ScrollArea, Ui};

pub(super) fn provider_icon(provider: HostingProviderKind) -> Icon {
    match provider {
        HostingProviderKind::GitHub => Icon::GitHub,
        HostingProviderKind::GitLab => Icon::GitLab,
        HostingProviderKind::Bitbucket => Icon::Bitbucket,
        HostingProviderKind::Codeberg => Icon::Globe,
        HostingProviderKind::Gitea => Icon::GitFork,
        HostingProviderKind::AzureDevOps => Icon::AzureDevOps,
    }
}

pub(super) fn hosting_page(ui: &mut Ui, app: &mut SannyGitApp, palette: Palette) {
    heading(ui, &crate::i18n::tr_msg("Hosting Providers"));
    ui.label(
        RichText::new(crate::i18n::tr_msg(
            "Configure GitHub, GitLab, Bitbucket, Codeberg, Gitea/Forgejo, or self-hosted servers for Pull Requests and CI status.",
        ))
        .small()
        .color(palette.muted),
    );
    ui.add_space(6.0);

    let existing_ids: Vec<String> = app
        .settings
        .preferences
        .hosting_servers
        .iter()
        .map(|s| s.id.clone())
        .collect();

    group(
        ui,
        palette,
        &crate::i18n::tr_msg("Configured Servers"),
        |ui| {
            let window = &mut app.settings.settings_window;
            let servers = &mut window.preferences.hosting_servers;
            if let Some(sel) = window.hosting_selected {
                if sel >= servers.len() {
                    window.hosting_selected = (!servers.is_empty()).then_some(servers.len() - 1);
                }
            } else if !servers.is_empty() {
                window.hosting_selected = Some(0);
            }

            let mut open_edit: Option<usize> = None;
            ui.horizontal(|ui| {
                if ui.add(dialog_style::button("Add Server…")).clicked() {
                    let id = next_server_id(servers);
                    window.hosting_test_ok = None;
                    window.hosting_dialog = Some(HostingServerDialog {
                        editing_index: None,
                        server: HostingServer::new(id, HostingProviderKind::GitHub),
                        is_existing: false,
                        token: HostingServerTokenDraft::default(),
                    });
                }
                let selected_index = window.hosting_selected;
                if ui
                    .add_enabled(selected_index.is_some(), dialog_style::button("Edit…"))
                    .clicked()
                {
                    open_edit = selected_index;
                }
                if ui
                    .add_enabled(selected_index.is_some(), dialog_style::button("Remove"))
                    .clicked()
                {
                    if let Some(index) = selected_index {
                        let removed = servers.remove(index);
                        window.hosting_tokens.remove(&removed.id);
                        if window
                            .hosting_test_ok
                            .as_ref()
                            .is_some_and(|(id, _)| id == &removed.id)
                        {
                            window.hosting_test_ok = None;
                        }
                        window.hosting_selected = if servers.is_empty() {
                            None
                        } else {
                            Some(index.min(servers.len() - 1))
                        };
                    }
                }
            });
            ui.add_space(4.0);

            Frame::new()
                .fill(palette.panel)
                .stroke((1.0, palette.border))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(180.0);
                    ScrollArea::vertical()
                        .id_salt("preferences.hosting.list")
                        .max_height(260.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if servers.is_empty() {
                                Frame::new()
                                    .inner_margin(Margin::symmetric(10, 8))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(crate::i18n::tr_msg(
                                                "No hosting servers configured yet. Click \"Add Server…\" to connect GitHub, GitLab, Bitbucket, Codeberg, or Gitea/Forgejo.",
                                            ))
                                            .color(palette.muted),
                                        );
                                    });
                                return;
                            }
                            ui.spacing_mut().item_spacing.y = 0.0;
                            for (index, server) in servers.iter().enumerate() {
                                let selected = window.hosting_selected == Some(index);
                                let label = if server.name.trim().is_empty() {
                                    crate::i18n::tr_msg("Unnamed server")
                                } else {
                                    server.name.clone()
                                };
                                let host = server
                                    .host()
                                    .unwrap_or_else(|| server.base_url.trim().to_owned());
                                let response = selectable_row(ui, selected, 24.0, |ui| {
                                    ui.add_space(8.0);
                                    icons::paint(
                                        ui,
                                        provider_icon(server.provider),
                                        palette.text,
                                        15.0,
                                    );
                                    ui.add_space(6.0);
                                    ui.label(&label);
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(format!(
                                            "{} — {}",
                                            server.provider.label(),
                                            host
                                        ))
                                        .small()
                                        .color(palette.muted),
                                    );
                                });
                                if response.clicked() {
                                    window.hosting_selected = Some(index);
                                }
                                if response.double_clicked() {
                                    window.hosting_selected = Some(index);
                                    open_edit = Some(index);
                                }
                            }
                        });
                });

            if let Some(index) = open_edit {
                if let Some(server) = servers.get(index).cloned() {
                    let is_existing = existing_ids.iter().any(|id| id == &server.id);
                    let token = window
                        .hosting_tokens
                        .get(&server.id)
                        .cloned()
                        .unwrap_or_default();
                    window.hosting_test_ok = None;
                    window.hosting_dialog = Some(HostingServerDialog {
                        editing_index: Some(index),
                        server,
                        is_existing,
                        token,
                    });
                }
            }
        },
    );
    ui.add_space(6.0);
    ui.label(
        RichText::new(crate::i18n::tr_msg(
            "Tokens are stored in the system credential store, never in plain text settings.",
        ))
        .small()
        .color(palette.muted),
    );
}
