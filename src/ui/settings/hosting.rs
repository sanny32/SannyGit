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
        table_header_divider, TABLE_HEADER_HEIGHT,
    },
};
use eframe::egui::{
    self, Align, Frame, Label, Layout, Margin, RichText, ScrollArea, Sense, Stroke, Ui, UiBuilder,
};

const ROW_HEIGHT: f32 = 26.0;
const COL_SPACING: f32 = 8.0;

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
            let buttons_height = 28.0 + ui.spacing().item_spacing.y + 8.0;
            let table_height = (ui.available_height() - buttons_height).max(120.0);

            Frame::new()
                .fill(palette.panel)
                .stroke((1.0, palette.border))
                .inner_margin(0)
                .show(ui, |ui| {
                    let total_width = ui.available_width();
                    ui.set_width(total_width);
                    ui.set_min_height(table_height);
                    ui.set_max_height(table_height);
                    ui.spacing_mut().item_spacing.y = 0.0;

                    let cols = hosting_column_widths((total_width - 16.0).max(200.0));
                    hosting_table_header(ui, &cols, palette);

                    let list_height = ui.available_height().max(40.0);
                    ScrollArea::vertical()
                        .id_salt("preferences.hosting.list")
                        .min_scrolled_height(list_height)
                        .max_height(list_height)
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
                                let response = hosting_table_row(
                                    ui,
                                    server,
                                    index,
                                    selected,
                                    &cols,
                                    palette,
                                );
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

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.add(dialog_style::button("Add Server…")).clicked() {
                    let id = next_server_id(servers);
                    window.hosting_test_ok = None;
                    window.hosting_dialog = Some(HostingServerDialog {
                        editing_index: None,
                        server: HostingServer::new(id, HostingProviderKind::GitHub),
                        has_saved_token: false,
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

            if let Some(index) = open_edit {
                if let Some(server) = servers.get(index).cloned() {
                    let is_existing = existing_ids.iter().any(|id| id == &server.id);
                    let has_saved_token = is_existing
                        && crate::hosting::load_server_token(&server.id)
                            .ok()
                            .flatten()
                            .is_some();
                    let token = window
                        .hosting_tokens
                        .get(&server.id)
                        .cloned()
                        .unwrap_or_default();
                    window.hosting_test_ok = None;
                    window.hosting_dialog = Some(HostingServerDialog {
                        editing_index: Some(index),
                        server,
                        has_saved_token,
                        token,
                    });
                }
            }
        },
    );
}

fn hosting_column_widths(inner_width: f32) -> [f32; 4] {
    let usable = (inner_width - COL_SPACING * 3.0).max(160.0);
    let provider = (usable * 0.24).clamp(110.0, 150.0);
    let name = (usable * 0.22).clamp(80.0, 150.0);
    let username = (usable * 0.20).clamp(70.0, 130.0);
    let url = (usable - provider - name - username).max(90.0);
    [provider, name, url, username]
}

fn column_rects(inner: egui::Rect, widths: &[f32; 4]) -> [egui::Rect; 4] {
    let mut x = inner.left();
    let mut out = [egui::Rect::NOTHING; 4];
    for (i, &w) in widths.iter().enumerate() {
        let right = if i == 3 {
            inner.right()
        } else {
            (x + w).min(inner.right())
        };
        out[i] = egui::Rect::from_min_max(
            egui::pos2(x, inner.top()),
            egui::pos2(right.max(x), inner.bottom()),
        );
        x += w + COL_SPACING;
    }
    out
}

fn hosting_table_header(ui: &mut Ui, widths: &[f32; 4], palette: Palette) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), TABLE_HEADER_HEIGHT),
        Sense::hover(),
    );
    ui.painter().rect_filled(rect, 0.0, palette.header);
    let inner = rect.shrink2(egui::vec2(8.0, 0.0));
    let rects = column_rects(inner, widths);
    let labels = ["Provider:", "Name:", "Server URL:", "Username:"];
    for (i, key) in labels.into_iter().enumerate() {
        let caption = crate::i18n::tr_msg(key).trim_end_matches(':').to_owned();
        place_cell(ui, rects[i], |ui| {
            ui.add(
                Label::new(RichText::new(caption).small().strong().color(palette.muted))
                    .truncate()
                    .selectable(false),
            );
        });
        if i + 1 < labels.len() {
            table_header_divider(ui, rects[i].right() + COL_SPACING * 0.5, rect, palette);
        }
    }
    ui.painter().hline(
        rect.left()..=rect.right(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, palette.border),
    );
}

fn hosting_table_row(
    ui: &mut Ui,
    server: &HostingServer,
    index: usize,
    selected: bool,
    widths: &[f32; 4],
    palette: Palette,
) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    let bg = if selected {
        palette.selection
    } else if response.hovered() {
        palette.hover
    } else if index % 2 == 1 {
        palette.panel_alt
    } else {
        palette.panel
    };
    ui.painter().rect_filled(rect, 0.0, bg);

    let inner = rect.shrink2(egui::vec2(8.0, 0.0));
    let rects = column_rects(inner, widths);

    // Provider (icon + label)
    place_cell(ui, rects[0], |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        icons::paint(ui, provider_icon(server.provider), palette.text, 14.0);
        ui.add(
            Label::new(RichText::new(server.provider.label()).color(palette.text))
                .truncate()
                .show_tooltip_when_elided(true)
                .selectable(false),
        );
    });

    // Name
    let name = if server.name.trim().is_empty() {
        crate::i18n::tr_msg("Unnamed server")
    } else {
        server.name.clone()
    };
    place_cell(ui, rects[1], |ui| {
        ui.add(
            Label::new(RichText::new(name).color(palette.text))
                .truncate()
                .show_tooltip_when_elided(true)
                .selectable(false),
        );
    });

    // Server URL
    let url = server
        .host()
        .unwrap_or_else(|| server.base_url.trim().to_owned());
    place_cell(ui, rects[2], |ui| {
        ui.add(
            Label::new(RichText::new(url).color(palette.muted))
                .truncate()
                .show_tooltip_when_elided(true)
                .selectable(false),
        );
    });

    // Username
    let user_trimmed = server.username.trim();
    let (user_text, user_color) = if user_trimmed.is_empty() {
        ("—", palette.muted)
    } else {
        (user_trimmed, palette.text)
    };
    place_cell(ui, rects[3], |ui| {
        ui.add(
            Label::new(RichText::new(user_text).color(user_color))
                .truncate()
                .show_tooltip_when_elided(true)
                .selectable(false),
        );
    });

    response
}

fn place_cell(ui: &mut Ui, rect: egui::Rect, contents: impl FnOnce(&mut Ui)) {
    let mut cell = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    cell.set_clip_rect(rect.intersect(ui.clip_rect()));
    contents(&mut cell);
}
