//! Renders full-repository Git history search results inside Journal.
use crate::{app::SannyGitApp, theme::Palette};
use eframe::egui::{self, Button, Label, RichText, Sense, Ui};
use egui_extras::{Column, TableBuilder};

pub(super) fn show(ui: &mut Ui, app: &mut SannyGitApp, palette: Palette) {
    let mut open_hash = None;
    let mut select_hash = None;
    let mut clear = false;
    super::super::header(ui, 24.0, palette, |ui| {
        ui.spacing_mut().interact_size.y = 18.0;
        if app.history_search.loading {
            crate::ui::controls::spinner::show(ui);
            ui.label(
                RichText::new(crate::i18n::tr_msg("Searching full Git history…"))
                    .small()
                    .color(palette.muted),
            );
        } else if let Some(error) = app.history_search.error.as_deref() {
            ui.label(
                RichText::new(error)
                    .small()
                    .color(ui.visuals().error_fg_color),
            );
        } else {
            ui.label(
                RichText::new(crate::i18n::tr_args(
                    "Full Git history: %{count} matches",
                    &[("count", &app.history_search.results.len().to_string())],
                ))
                .small()
                .color(palette.muted),
            );
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(Button::new(crate::i18n::tr_msg("Back to graph")).small())
                .clicked()
            {
                clear = true;
            }
        });
    });
    if clear {
        app.clear_history_search();
        return;
    }
    if app.history_search.loading || app.history_search.results.is_empty() {
        return;
    }
    let count = app.history_search.results.len();
    TableBuilder::new(ui)
        .id_salt("journal.full_search.table")
        .striped(true)
        .sense(Sense::click())
        .column(Column::exact(72.0))
        .column(Column::remainder().at_least(160.0))
        .column(Column::initial(130.0).at_least(80.0))
        .column(Column::initial(130.0).at_least(90.0))
        .body(|body| {
            body.rows(22.0, count, |mut row| {
                let commit = &app.history_search.results[row.index()];
                let selected =
                    app.workspace.history.selected_commit.as_deref() == Some(commit.hash.as_str());
                row.set_selected(selected);
                row.col(|ui| {
                    let short = &commit.hash[..commit.hash.len().min(7)];
                    ui.add(
                        Label::new(RichText::new(short).monospace().color(palette.muted))
                            .truncate()
                            .selectable(false),
                    );
                });
                row.col(|ui| {
                    ui.add(
                        Label::new(RichText::new(commit.subject()).color(palette.text))
                            .truncate()
                            .selectable(false),
                    );
                });
                row.col(|ui| {
                    ui.add(
                        Label::new(RichText::new(&commit.author).color(palette.muted))
                            .truncate()
                            .selectable(false),
                    );
                });
                row.col(|ui| {
                    let date = app.settings.preferences.commit_date(&commit.date);
                    ui.add(
                        Label::new(RichText::new(date).color(palette.muted))
                            .truncate()
                            .selectable(false),
                    );
                });
                let response = row.response();
                if response.double_clicked() {
                    open_hash = Some(commit.hash.clone());
                } else if response.clicked() {
                    select_hash = Some(commit.hash.clone());
                }
            });
        });
    if let Some(hash) = open_hash {
        app.open_commit_history(&hash);
    } else if let Some(hash) = select_hash {
        app.select_commit(hash);
    }
}
