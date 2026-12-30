mod avatar;
mod columns;
mod commit_files;
mod details;
pub(crate) mod dialogs;
mod menu;
mod search_results;
mod view_menu;

#[cfg(test)]
use self::{
    commit_files::{files, metadata},
    details::history_position,
};
use self::{details::details, menu::commit_menu};
#[cfg(test)]
use super::controls::{icons, popup_menu::Entry};
use super::controls::{popup_menu, tooltips::TooltipResponse};
use crate::app::SannyGitApp;
#[cfg(test)]
use crate::{app::commit_actions::CommitAction, models::RefKind};
pub(super) use details::history_contents;
use eframe::egui::{
    self, Align, Button, Label, Layout, RichText, Sense, Ui, Vec2, ViewportCommand, ViewportId,
};
use egui_extras::{Column, TableBuilder};

pub fn show(ui: &mut Ui, app: &mut SannyGitApp) {
    details(ui, app);
    dialogs::show_dialogs(ui.ctx(), app);
    rows(ui, app, false);
}

fn history_viewport(ctx: &egui::Context) -> ViewportId {
    crate::branding::dialog_viewport(ctx, "sannygit.history")
}

pub(crate) use menu::handle_journal_shortcut;
#[cfg(target_os = "macos")]
pub(crate) use menu::handle_native_journal_action;

pub(crate) fn focus_history(ctx: &egui::Context) {
    if !ctx.embed_viewports() {
        ctx.send_viewport_cmd_to(history_viewport(ctx), ViewportCommand::Focus);
    }
}

fn rows(ui: &mut Ui, app: &mut SannyGitApp, history_window: bool) {
    if history_window {
        menu::handle_shortcut(ui.ctx(), app, true);
    }
    if !app.modal_dialog_open()
        && !egui::Popup::is_any_open(ui.ctx())
        && ui
            .ctx()
            .memory(|m| m.focused() == Some(menu::focus_id(history_window)))
    {
        let reveal_shortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::G);
        if ui.input_mut(|input| input.consume_shortcut(&reveal_shortcut)) {
            app.open_reveal_commit();
        }
    }
    let palette = app.palette();
    ui.spacing_mut().item_spacing.y = 0.0;
    let wide = ui.available_width() >= 580.0;
    let header = super::header(ui, 28.0, palette, |ui| {
        ui.spacing_mut().interact_size.y = 20.0;
        let title = if history_window {
            None
        } else {
            let rect = ui.heading(crate::i18n::tr_msg("Journal")).rect;
            ui.add_space(8.0);
            Some(rect)
        };
        let search_width = (ui.available_width() - 360.0).clamp(60.0, 240.0);
        let search = ui.add_enabled(
            !app.workspace.history.commits.is_empty(),
            crate::ui::controls::singleline(&mut app.workspace.history.journal_filter)
                .min_size(Vec2::ZERO)
                .hint_text(crate::i18n::tr_msg("Search commits…"))
                .desired_width(search_width)
                .margin(Vec2::new(5.0, 2.0)),
        );
        ui.spacing_mut().interact_size.y = search.rect.height();
        ui.spacing_mut().button_padding.y = 2.0;
        let filter_non_empty = !app.workspace.history.journal_filter.trim().is_empty();
        if !filter_non_empty && app.history_search.active_query.is_some() {
            app.clear_history_search();
        }
        if filter_non_empty {
            let enter_pressed = search.lost_focus()
                && ui.input(|input| input.key_pressed(eframe::egui::Key::Enter));
            if enter_pressed
                || ui
                    .add_enabled(
                        !app.history_search.loading,
                        Button::new(crate::i18n::tr_msg("Search Git")),
                    )
                    .help_text(crate::i18n::tr_msg(
                        "Search the full Git commit history (beyond loaded commits)",
                    ))
                    .clicked()
            {
                app.search_full_history();
            }
        }
        dialogs::scope_controls(ui, app, search.rect.height());
        if ui
            .add_enabled(
                !app.blocks_reads()
                    && app
                        .repository_list
                        .repositories
                        .get(app.repository_list.selected_repository)
                        .is_some(),
                Button::new(crate::i18n::tr_msg("Reload")),
            )
            .clicked()
        {
            app.reload_history();
        }
        let cancelling = app.history_cancellable();
        let response = ui.add_enabled(
            cancelling || app.history_can_load_more(),
            Button::new(crate::i18n::tr_msg(if cancelling { "Cancel" } else { "More" }))
                .min_size(Vec2::new(60.0, search.rect.height())),
        ).help_text(crate::i18n::tr_msg(if cancelling {
            "Cancel history loading; keep existing rows, selection and scroll position."
        } else {
            "Load up to 500 more commits from the same snapshot. Search covers loaded commits only."
        })).disabled_help_text(crate::i18n::tr_msg(if app.history_at_limit() {
            "The 10,000-commit safety limit is reached. Search covers loaded commits only."
        } else { "No more history is available yet; wait for loading or use Reload." }));
        if response.clicked() && ui.ctx().current_pass_index() == 0 {
            if cancelling {
                app.cancel_history();
            } else {
                app.load_more_history();
            }
        }
        let (status, help, color) = if app.workspace.history.history_error.is_some() {
            (
                crate::i18n::tr_msg("History unavailable"),
                crate::i18n::tr_msg("Reload to retry; displayed rows are from the previous load."),
                palette.muted,
            )
        } else if app.workspace.history.history_loading {
            (
                crate::i18n::tr_msg("Loading…"),
                crate::i18n::tr_msg("Loading history; existing rows remain available."),
                palette.muted,
            )
        } else if let Some(notice) = app.history_notice() {
            (
                crate::i18n::tr_msg("Cancelled"),
                crate::i18n::tr_msg(notice),
                palette.muted,
            )
        } else {
            (
                if app.history_at_limit() {
                    crate::i18n::tr_args(
                        "%{count} (limit)",
                        &[("count", &app.workspace.history.commits.len().to_string())],
                    )
                } else if app.workspace.history.history_truncated {
                    crate::i18n::tr_args(
                        "%{count}+ loaded",
                        &[("count", &app.workspace.history.commits.len().to_string())],
                    )
                } else {
                    crate::i18n::tr_args(
                        "%{count} commits",
                        &[("count", &app.workspace.history.commits.len().to_string())],
                    )
                },
                crate::i18n::tr_msg("500 commits per page; 10,000 loaded commits maximum. Search applies to loaded history only. More retains existing rows; Reload updates the snapshot."),
                palette.muted,
            )
        };
        // One clipped status in the header keeps controls, rows and scroll IDs
        // stationary during loading, errors and retries, including narrow panels.
        let remaining = ui.available_size();
        ui.allocate_ui_with_layout(remaining, Layout::right_to_left(Align::Center), |ui| {
            view_menu::show(ui, app);
            super::controls::dialog_style::text_line(
                ui,
                RichText::new(status).small().color(color),
                20.0,
            )
            .help_text(help);
        });
        title
    });
    if let Some(title) = header.inner {
        super::panel_focus_underline(ui, header.response.rect, title, palette);
    }
    let restore = if history_window {
        None
    } else {
        app.take_history_scroll()
    };
    if app.workspace.history.commits.is_empty() {
        return;
    }
    if app
        .history_search
        .matches_filter(&app.workspace.history.journal_filter)
    {
        search_results::show(ui, app, palette);
        return;
    }
    let filter = app.workspace.history.journal_filter.trim().to_lowercase();
    let commits = &app.workspace.history.commits;
    // Without a filter, the table row is already the commit index.
    let filtered = (!filter.is_empty()).then(|| {
        commits
            .iter()
            .enumerate()
            .filter_map(|(index, commit)| commit.matches(&filter).then_some(index))
            .collect::<Vec<_>>()
    });
    let row_count = filtered.as_ref().map_or(commits.len(), Vec::len);
    if row_count == 0 {
        return;
    }
    let commit_index = |row: usize| filtered.as_ref().map_or(row, |indices| indices[row]);
    let find_row = |hash: &str| (0..row_count).find(|&row| commits[commit_index(row)].hash == hash);
    let mut selected = None;
    let mut open_details = false;
    let mut menu_action = None;
    let date_width = ui
        .painter()
        .layout_no_wrap(
            format!(
                "{} {}",
                app.settings.preferences.date_format.label(),
                app.settings.preferences.time_format.label()
            ),
            eframe::egui::TextStyle::Body.resolve(ui.style()),
            palette.muted,
        )
        .size()
        .x
        + 8.0;
    // Table row backgrounds expand into cell spacing; keep them inside the panel.
    ui.shrink_clip_rect(ui.available_rect_before_wrap());
    let offset = restore.and_then(|(hash, offset)| find_row(&hash).map(|index| (index, offset)));
    if offset.is_some() {
        ui.style_mut().scroll_animation = eframe::egui::style::ScrollAnimation::none();
    }
    let reveal = if !app.history_reload_pending() {
        app.workspace.history.reveal_commit.take().or_else(|| {
            history_window.then(|| {
                ui.data_mut(|data| data.remove_temp::<String>(egui::Id::unique("history.reveal")))
            })?
        })
    } else {
        None
    };
    let widths_id = egui::Id::unique(("journal.commits.column_widths", history_window));
    let graph_label_min = (ui.fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(
                crate::i18n::tr_msg(columns::Kind::Graph.title()),
                egui::TextStyle::Body.resolve(ui.style()),
                palette.text,
            )
            .size()
            .x
    }) + super::controls::TABLE_CELL_PADDING * 2.0
        + 4.0)
        .ceil()
        .max(46.0);
    let defaults = [
        if history_window {
            56.0_f32.max(graph_label_min)
        } else if wide {
            70.0_f32.max(graph_label_min)
        } else {
            56.0_f32.max(graph_label_min)
        },
        if wide { 100.0 } else { 70.0 },
        date_width.clamp(116.0, 170.0),
        72.0,
    ];
    let [mut graph_width, mut author_width, mut date_column_width, mut hash_width] = ui
        .data_mut(|data| data.get_persisted::<[f32; 4]>(widths_id))
        .unwrap_or(defaults);
    let graph_range = graph_label_min..=240.0;
    graph_width = graph_width.clamp(*graph_range.start(), *graph_range.end());
    author_width = author_width.clamp(50.0, 260.0);
    date_column_width = date_column_width.clamp(96.0, 240.0);
    hash_width = hash_width.clamp(48.0, 200.0);
    let drag_id = dialogs::commit_drag_id();
    let mut dragged_commit: Option<(String, String)> = ui.data(|data| data.get_temp(drag_id));
    let mut commit_drop: Option<(String, String)> = None;
    let pointer_released = ui.input(|input| input.pointer.any_released());
    let columns = columns::visible(&app.settings.preferences);
    let mut table = TableBuilder::new(ui)
        .id_salt("journal.commits")
        .striped(true)
        .sense(Sense::click_and_drag())
        .cell_layout(Layout::left_to_right(Align::Center))
        .min_scrolled_height(0.0);
    for kind in &columns {
        table = table.column(match kind {
            columns::Kind::Graph => Column::initial(graph_width).clip(true),
            columns::Kind::Message => Column::remainder().at_least(80.0).clip(true),
            columns::Kind::Author => Column::initial(author_width).clip(true),
            columns::Kind::Date => Column::initial(date_column_width).clip(true),
            columns::Kind::Hash => Column::initial(hash_width).clip(true),
        });
    }
    if let Some((row, _)) = offset {
        table = table.scroll_to_row(row, Some(Align::Min));
    }
    if let Some(hash) = reveal {
        if let Some(index) = find_row(&hash) {
            table = table.scroll_to_row(index, Some(Align::Center));
        }
    }
    let mut resize = None;
    let table = table.header(24.0, |mut header| {
        for (index, kind) in columns.iter().enumerate() {
            header.col(|ui| {
                let has_splitter = index + 1 < columns.len();
                let pad = super::controls::TABLE_CELL_PADDING;
                let right_pad = if has_splitter { pad + 1.0 } else { pad };
                let text_width = (ui.available_width() - pad - right_pad).max(0.0);
                ui.add_space(pad);
                ui.allocate_ui_with_layout(
                    Vec2::new(text_width, ui.available_height()),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.add(Label::new(crate::i18n::tr_msg(kind.title())).truncate());
                    },
                );
                if has_splitter {
                    if let Some(delta) = super::controls::table_header_cell_splitter(
                        ui,
                        ("journal.commits.resize", index),
                        palette,
                    ) {
                        resize = Some((index, delta));
                    }
                }
            });
        }
    });
    let output = table.body(|mut body| {
        if let Some((_, within_row)) = offset {
            body.ui_mut().scroll_with_delta_animation(
                Vec2::new(0.0, -within_row),
                eframe::egui::style::ScrollAnimation::none(),
            );
        }
        // The table row handles selection, including clicks on cell text.
        body.ui_mut().style_mut().interaction.selectable_labels = false;
        let row_painter = body.ui_mut().painter().clone();
        body.rows(20.0, row_count, |mut row| {
            let original = commit_index(row.index());
            let commit = &commits[original];
            row.set_selected(app.workspace.history.selected_commit.as_ref() == Some(&commit.hash));
            for kind in &columns {
                row.col(|ui| {
                    ui.add_space(super::controls::TABLE_CELL_PADDING);
                    columns::cell(ui, app, *kind, original, filter.is_empty(), palette);
                });
            }
            let response = row.response();
            if response.double_clicked() {
                selected = Some(commit.hash.clone());
                open_details = true;
            } else if response.clicked() || response.secondary_clicked() {
                selected = Some(commit.hash.clone());
            }
            if app.merge_allowed() && response.drag_started_by(egui::PointerButton::Primary) {
                let short = commit.hash.get(..8).unwrap_or(&commit.hash);
                let label = format!("{short} {}", commit.subject());
                dragged_commit = Some((commit.hash.clone(), label));
            }
            if let Some((ref src_hash, _)) = dragged_commit {
                if src_hash != &commit.hash && response.hovered() {
                    row_painter.rect_stroke(
                        response.rect,
                        2.0,
                        (1.5, palette.accent),
                        egui::StrokeKind::Inside,
                    );
                    if pointer_released {
                        commit_drop = Some((src_hash.clone(), commit.hash.clone()));
                    }
                }
            }
            if let Some(action) = popup_menu::context(&response, palette, || {
                commit_menu(app, original, history_window)
            }) {
                menu_action = Some(action);
            }
        });
    });
    dialogs::finish_commit_drag(ui, palette, dragged_commit, pointer_released);
    let focus = ui.interact(
        output.inner_rect,
        menu::focus_id(history_window),
        Sense::focusable_noninteractive(),
    );
    focus.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::ListBox,
            true,
            crate::i18n::tr_msg(if history_window { "Graph" } else { "Journal" }),
        )
    });
    if selected.is_some() {
        focus.request_focus();
    }
    if let Some((index, delta)) = resize {
        let mut widths = columns::Widths {
            graph: graph_width,
            author: author_width,
            date: date_column_width,
            hash: hash_width,
        };
        columns::apply_resize(index, delta, &columns, &mut widths, graph_range);
        graph_width = widths.graph;
        author_width = widths.author;
        date_column_width = widths.date;
        hash_width = widths.hash;
        ui.data_mut(|data| {
            data.insert_persisted(
                widths_id,
                [graph_width, author_width, date_column_width, hash_width],
            );
        });
    }
    if offset.is_some() {
        // Resolve the anchor after the new content bounds are known. Rendering
        // another pass prevents the old scroll physics from pulling it back.
        ui.ctx()
            .request_discard("restore history viewport after reload");
    }
    let offset = output.state.unclamped_offset().y.max(0.0);
    let first_row = (offset / 20.0).floor() as usize;
    if !history_window && first_row < row_count {
        let hash = commits[commit_index(first_row)].hash.clone();
        app.remember_history_scroll(hash, offset % 20.0);
    }
    if let Some(hash) = selected {
        if open_details && !history_window {
            app.close_tag_log();
        }
        let details_open = app.workspace.history.commit_details_open;
        if open_details && !details_open {
            ui.data_mut(|data| data.insert_temp(egui::Id::unique("history.reveal"), hash.clone()));
        }
        app.select_commit(hash);
        app.workspace.history.commit_details_open = details_open || open_details;
    }
    if let Some((src, dst)) = commit_drop {
        dialogs::handle_commit_drop(app, src, dst);
    }
    if let Some(action) = menu_action {
        if let Some(hash) = app.apply_commit_action(ui.ctx(), action, history_window) {
            ui.data_mut(|data| {
                data.insert_temp(egui::Id::unique("history.reveal"), hash);
            });
            focus_history(ui.ctx());
        }
    }
}

#[cfg(test)]
mod tests;
