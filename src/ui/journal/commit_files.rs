use crate::{
    app::SannyGitApp,
    theme::COMMIT_AVATAR_FONT_SIZE,
    ui::controls::{
        icons::{self, Icon},
        tooltips::TooltipResponse,
    },
};
use eframe::egui::{
    self, Align, Button, Frame, Label, Layout, RichText, ScrollArea, Sense, Ui, Vec2,
};
use egui_extras::{Column, TableBuilder};
pub(super) fn metadata(ui: &mut Ui, app: &SannyGitApp) {
    let palette = app.palette();
    let Some(commit) = app
        .workspace
        .history
        .commits
        .iter()
        .find(|commit| Some(&commit.hash) == app.workspace.history.selected_commit.as_ref())
    else {
        return;
    };
    Frame::new().inner_margin(8).show(ui, |ui| {
        ScrollArea::vertical()
            .id_salt("history.metadata.scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
                ui.horizontal_top(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
                    ui.painter().rect_filled(rect, 0, palette.accent);
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        commit
                            .author
                            .chars()
                            .next()
                            .unwrap_or('?')
                            .to_uppercase()
                            .to_string(),
                        egui::FontId::proportional(COMMIT_AVATAR_FONT_SIZE),
                        palette.on_accent,
                    );
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr_msg("Commit"));
                            ui.monospace(commit.hash.get(..8).unwrap_or(&commit.hash))
                                .help_text(&commit.hash);
                            if icons::button(ui, Icon::Copy, "Copy full commit hash").clicked() {
                                ui.ctx().copy_text(commit.hash.clone());
                            }
                        });
                        ui.label(crate::i18n::tr_args(
                            "by %{author}",
                            &[("author", &commit.author)],
                        ))
                        .help_text(&commit.email);
                        ui.label(app.settings.preferences.commit_date(&commit.date))
                            .help_text(&commit.date);
                        let parents = commit
                            .parents
                            .iter()
                            .map(|hash| hash.get(..8).unwrap_or(hash))
                            .collect::<Vec<_>>();
                        ui.add(
                            Label::new(if parents.is_empty() {
                                crate::i18n::tr_msg("Parent: none (root or shallow boundary)")
                            } else {
                                crate::i18n::tr_args(
                                    "Parent: %{parents}",
                                    &[("parents", &parents.join(", "))],
                                )
                            })
                            .wrap(),
                        )
                        .help_text(commit.parents.join("\n"));
                    });
                });
                ui.add_space(10.0);
                ui.add(
                    Label::new(RichText::new(&commit.message).strong())
                        .wrap()
                        .selectable(true),
                );
                if commit.parents.len() > 1 {
                    ui.label(
                        RichText::new(crate::i18n::tr_msg("Merge changes against first parent"))
                            .color(palette.muted),
                    );
                }
                let mut refs = app
                    .branches
                    .entries
                    .iter()
                    .filter(|reference| reference.hash == commit.hash)
                    .map(|reference| reference.name.as_str())
                    .collect::<Vec<_>>();
                if let Some(tag) = app.workspace.history.ref_name().filter(|tag| {
                    app.workspace.history.tag_commit() == Some(commit.hash.as_str())
                        && !refs.contains(tag)
                }) {
                    refs.push(tag);
                }
                if !refs.is_empty() {
                    ui.add_space(8.0);
                    ui.add(
                        Label::new(crate::i18n::tr_args(
                            "Refs: %{refs}",
                            &[("refs", &refs.join(", "))],
                        ))
                        .wrap()
                        .selectable(true),
                    );
                }
            });
    });
}

pub(super) fn files(ui: &mut Ui, app: &mut SannyGitApp) {
    let palette = app.palette();
    let filter_id = ui.scope_id().with("history.files.filter");
    let mut filter = ui.data_mut(|data| data.get_temp::<String>(filter_id).unwrap_or_default());
    let mut retry = false;
    crate::ui::header(ui, 28.0, palette, |ui| {
        ui.spacing_mut().interact_size.y = 20.0;
        ui.spacing_mut().button_padding = Vec2::new(6.0, 1.0);
        ui.label(crate::i18n::tr_msg("Files"));
        ui.add(
            crate::ui::controls::singleline(&mut filter)
                .hint_text(crate::i18n::tr_msg("File filter"))
                .desired_width(100.0)
                .min_size(Vec2::ZERO)
                .margin(Vec2::new(5.0, 2.0)),
        );
        retry = ui
            .add_enabled(
                app.workspace.history.commit_preview_error.is_some() && !app.blocks_reads(),
                Button::new(crate::i18n::tr_msg("Retry")),
            )
            .clicked();
        let status = if app.workspace.history.commit_preview_error.is_some() {
            crate::i18n::tr_msg("Preview unavailable")
        } else if app.workspace.history.selected_commit.is_none() {
            crate::i18n::tr_msg("Select a commit")
        } else if let Some(files) = &app.workspace.history.commit_files {
            if files.is_empty() {
                crate::i18n::tr_msg("No changed files")
            } else if app.workspace.history.commit_preview.is_none() {
                crate::i18n::tr_msg("Loading file diff…")
            } else {
                String::new()
            }
        } else {
            crate::i18n::tr_msg("Loading files…")
        };
        ui.add(Label::new(RichText::new(status).color(palette.muted)).truncate());
    });
    ui.data_mut(|data| data.insert_temp(filter_id, filter.clone()));
    let query = filter.trim().to_lowercase();
    let files = app
        .workspace
        .history
        .commit_files
        .iter()
        .flatten()
        .filter(|file| query.is_empty() || file.path.to_lowercase().contains(&query))
        .collect::<Vec<_>>();
    let mut selected = None;
    ui.spacing_mut().item_spacing.x = 8.0;
    crate::ui::controls::table_resize_style(ui);
    TableBuilder::new(ui)
        .id_salt("history.files")
        .resizable(true)
        .sense(Sense::click())
        .cell_layout(Layout::left_to_right(Align::Center))
        .column(Column::initial(160.0).range(70.0..=600.0).resizable(true))
        .column(Column::initial(100.0).range(65.0..=300.0).resizable(true))
        .column(Column::remainder().at_least(50.0))
        .min_scrolled_height(0.0)
        .header(24.0, |mut header| {
            for (index, title) in ["Name", "Modification", "Relative Directory"]
                .iter()
                .enumerate()
            {
                header.col(|ui| {
                    ui.add_space(crate::ui::controls::TABLE_CELL_PADDING);
                    ui.add(Label::new(crate::i18n::tr_msg(title)).truncate())
                        .help_text(crate::i18n::tr_msg(title));
                    if index + 1 < 3 {
                        crate::ui::controls::table_header_separator(ui, palette);
                    }
                });
            }
        })
        .body(|body| {
            body.rows(22.0, files.len(), |mut row| {
                let file = files[row.index()];
                let (directory, name) = file.path.rsplit_once('/').unwrap_or(("", &file.path));
                row.set_selected(
                    app.workspace.history.selected_commit_file.as_ref() == Some(&file.path),
                );
                row.col(|ui| {
                    ui.add_space(crate::ui::controls::TABLE_CELL_PADDING);
                    ui.add(icons::image(
                        Icon::for_file(&file.path),
                        palette.muted,
                        14.0,
                    ));
                    ui.add(
                        Label::new(name.escape_debug().to_string())
                            .truncate()
                            .selectable(false),
                    );
                });
                row.col(|ui| {
                    ui.add_space(crate::ui::controls::TABLE_CELL_PADDING);
                    let status = crate::i18n::tr_msg(match file.status.as_bytes().first() {
                        Some(b'A') => "Added",
                        Some(b'D') => "Deleted",
                        Some(b'M') => "Modified",
                        Some(b'R') => "Renamed",
                        Some(b'C') => "Copied",
                        Some(b'T') => "Type changed",
                        _ => file.status.as_str(),
                    });
                    ui.add(
                        Label::new(RichText::new(status).color(palette.muted))
                            .truncate()
                            .selectable(false),
                    );
                });
                row.col(|ui| {
                    ui.add_space(crate::ui::controls::TABLE_CELL_PADDING);
                    ui.add(
                        Label::new(
                            RichText::new(directory.escape_debug().to_string())
                                .color(palette.muted),
                        )
                        .truncate()
                        .selectable(false),
                    );
                });
                let response = row.response();
                if response.clicked() {
                    selected = Some(file.path.clone());
                }
                response.help_text(if let Some(source) = &file.original_path {
                    format!("{} → {}", source.escape_debug(), file.path.escape_debug())
                } else {
                    file.path.escape_debug().to_string()
                });
            });
        });
    if let Some(path) = selected {
        app.select_commit_file(path);
    }
    if retry {
        app.retry_commit_preview();
    }
}
