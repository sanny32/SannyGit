mod commit_files;
mod details;
mod menu;

#[cfg(test)]
use self::{
    commit_files::{files, metadata},
    details::{history_contents, history_position},
};
use self::{
    details::{details, graph},
    menu::commit_menu,
};
#[cfg(test)]
use super::controls::{icons, popup_menu::Entry};
use super::controls::{popup_menu, tooltips::TooltipResponse};
#[cfg(test)]
use crate::{app::commit_actions::CommitAction, models::RefKind};
use crate::{app::SannyGitApp, theme::ui_font_size};
use eframe::egui::{
    self, Align, Button, ComboBox, Label, Layout, RichText, Sense, Ui, Vec2, ViewportCommand,
    ViewportId,
};
use egui_extras::{Column, TableBuilder};

pub fn show(ui: &mut Ui, app: &mut SannyGitApp) {
    details(ui, app);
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
    let palette = app.palette();
    ui.spacing_mut().item_spacing.y = 0.0;
    let wide = ui.available_width() >= 580.0;
    super::header(ui, 28.0, palette, |ui| {
        ui.spacing_mut().interact_size.y = 20.0;
        if history_window {
            ui.label(crate::i18n::tr_msg("Graph"));
        } else {
            ui.heading(crate::i18n::tr_msg("Journal"));
        }
        ui.add_space(8.0);
        let search_width = (ui.available_width() - 360.0).clamp(60.0, 240.0);
        let search = ui.add_enabled(
            !app.workspace.history.commits.is_empty(),
            crate::ui::controls::singleline(&mut app.workspace.history.journal_filter)
                .min_size(Vec2::ZERO)
                .hint_text(crate::i18n::tr_msg("Search loaded commits…"))
                .desired_width(search_width)
                .margin(Vec2::new(5.0, 2.0)),
        );
        ui.spacing_mut().interact_size.y = search.rect.height();
        ui.spacing_mut().button_padding.y = 2.0;
        let mut all = app.workspace.history.history_all_branches;
        if let Some(tag) = app.workspace.history.ref_name() {
            let scope = format!("HEAD + {tag}");
            ui.add_sized([110.0, search.rect.height()], Label::new(&scope).truncate())
                .help_text(scope);
        } else {
            ui.add_enabled_ui(!app.blocks_reads(), |ui| {
                ComboBox::from_id_salt("journal.scope")
                    .width(100.0)
                    .selected_text(crate::i18n::tr_msg(if all {
                        "All branches"
                    } else {
                        "Current branch"
                    }))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut all, false, crate::i18n::tr_msg("Current branch"));
                        ui.selectable_value(&mut all, true, crate::i18n::tr_msg("All branches"));
                    });
            });
        }
        if all != app.workspace.history.history_all_branches {
            app.workspace.history.history_all_branches = all;
            app.reload_history();
        }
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
        super::controls::dialog_style::text_line(
            ui,
            RichText::new(status).small().color(color),
            20.0,
        )
        .help_text(help);
    });
    let restore = if history_window {
        None
    } else {
        app.take_history_scroll()
    };
    if app.workspace.history.commits.is_empty() {
        return;
    }
    let filter = app.workspace.history.journal_filter.trim().to_lowercase();
    let visible: Vec<_> = app
        .workspace
        .history
        .commits
        .iter()
        .enumerate()
        .filter(|(_, c)| c.matches(&filter))
        .collect();
    if visible.is_empty() {
        return;
    }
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
            eframe::egui::FontId::proportional(ui_font_size()),
            palette.muted,
        )
        .size()
        .x
        + 8.0;
    // Table row backgrounds expand into cell spacing; keep them inside the panel.
    ui.shrink_clip_rect(ui.available_rect_before_wrap());
    let offset = restore.and_then(|(hash, offset)| {
        visible
            .iter()
            .position(|(_, commit)| commit.hash == hash)
            .map(|index| (index, offset))
    });
    if offset.is_some() {
        ui.style_mut().scroll_animation = eframe::egui::style::ScrollAnimation::none();
    }
    let reveal = if history_window && !app.history_reload_pending() {
        app.workspace.history.reveal_commit.take().or_else(|| {
            ui.data_mut(|data| data.remove_temp::<String>(egui::Id::unique("history.reveal")))
        })
    } else {
        None
    };
    let widths_id = egui::Id::unique(("journal.commits.column_widths", history_window));
    let defaults = [
        if history_window {
            42.0
        } else if wide {
            70.0
        } else {
            46.0
        },
        if wide { 100.0 } else { 70.0 },
        date_width.clamp(116.0, 170.0),
        72.0,
    ];
    let [mut graph_width, mut author_width, mut date_column_width, mut hash_width] = ui
        .data_mut(|data| data.get_persisted::<[f32; 4]>(widths_id))
        .unwrap_or(defaults);
    let graph_range = if history_window {
        28.0..=240.0
    } else {
        46.0..=240.0
    };
    graph_width = graph_width.clamp(*graph_range.start(), *graph_range.end());
    author_width = author_width.clamp(50.0, 260.0);
    date_column_width = date_column_width.clamp(96.0, 240.0);
    hash_width = hash_width.clamp(48.0, 200.0);
    let mut table = TableBuilder::new(ui)
        .id_salt("journal.commits")
        .striped(true)
        .sense(Sense::click())
        .cell_layout(Layout::left_to_right(Align::Center))
        .column(Column::initial(graph_width).clip(true))
        .column(Column::remainder().at_least(80.0))
        .column(Column::initial(author_width).clip(true))
        .column(Column::initial(date_column_width).clip(true))
        .min_scrolled_height(0.0);
    if !history_window {
        table = table.column(Column::initial(hash_width).clip(true));
    }
    if let Some((row, _)) = offset {
        table = table.scroll_to_row(row, Some(Align::Min));
    }
    if let Some(hash) = reveal {
        if let Some(index) = visible.iter().position(|(_, commit)| commit.hash == hash) {
            table = table.scroll_to_row(index, Some(Align::Center));
        }
    }
    let mut resize = None;
    let table = table.header(24.0, |mut header| {
        let columns: &[&str] = if history_window {
            &["Graph", "Message", "Author", "Date"]
        } else {
            &["Graph", "Message", "Author", "Date", "Hash"]
        };
        for (index, title) in columns.iter().enumerate() {
            header.col(|ui| {
                ui.add_space(super::controls::TABLE_CELL_PADDING);
                ui.label(*title);
                if index + 1 < columns.len() {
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
        body.rows(20.0, visible.len(), |mut row| {
            let (original, commit) = visible[row.index()];
            row.set_selected(app.workspace.history.selected_commit.as_ref() == Some(&commit.hash));
            row.col(|ui| {
                ui.add_space(super::controls::TABLE_CELL_PADDING);
                graph(ui, app, original, filter.is_empty(), palette);
            });
            row.col(|ui| {
                ui.add_space(super::controls::TABLE_CELL_PADDING);
                ui.add(Label::new(commit.subject()).show_tooltip_when_elided(false))
                    .help_text(&commit.message);
            });
            row.col(|ui| {
                ui.add_space(super::controls::TABLE_CELL_PADDING);
                ui.add(
                    Label::new(RichText::new(&commit.author).color(palette.muted))
                        .show_tooltip_when_elided(false),
                )
                .help_text(&commit.email);
            });
            row.col(|ui| {
                ui.add_space(super::controls::TABLE_CELL_PADDING);
                let date = app.settings.preferences.commit_date(&commit.date);
                ui.add(
                    Label::new(RichText::new(date).color(palette.muted))
                        .show_tooltip_when_elided(false),
                )
                .help_text(&commit.date);
            });
            if !history_window {
                row.col(|ui| {
                    ui.add_space(super::controls::TABLE_CELL_PADDING);
                    ui.add(
                        Label::new(
                            RichText::new(commit.hash.get(..8).unwrap_or(&commit.hash))
                                .monospace()
                                .color(palette.muted),
                        )
                        .show_tooltip_when_elided(false),
                    )
                    .help_text(&commit.hash);
                });
            }
            let response = row.response();
            if response.double_clicked() {
                selected = Some(commit.hash.clone());
                open_details = true;
            } else if response.clicked() || response.secondary_clicked() {
                selected = Some(commit.hash.clone());
            }
            if let Some(action) = popup_menu::context(&response, palette, || {
                commit_menu(app, original, history_window)
            }) {
                menu_action = Some(action);
            }
        });
    });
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
        match index {
            0 => {
                graph_width = (graph_width + delta).clamp(*graph_range.start(), *graph_range.end())
            }
            1 => author_width = (author_width - delta).clamp(50.0, 260.0),
            2 => {
                let delta = pair_drag_delta(
                    author_width,
                    date_column_width,
                    50.0..=260.0,
                    96.0..=240.0,
                    delta,
                );
                author_width += delta;
                date_column_width -= delta;
            }
            3 => {
                let delta = pair_drag_delta(
                    date_column_width,
                    hash_width,
                    96.0..=240.0,
                    48.0..=200.0,
                    delta,
                );
                date_column_width += delta;
                hash_width -= delta;
            }
            _ => {}
        }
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
    let anchor = visible
        .get((offset / 20.0).floor() as usize)
        .map(|(_, commit)| commit.hash.clone());
    if !history_window {
        if let Some(hash) = anchor {
            app.remember_history_scroll(hash, offset % 20.0);
        }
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
    if let Some(action) = menu_action {
        if let Some(hash) = app.apply_commit_action(ui.ctx(), action, history_window) {
            ui.data_mut(|data| {
                data.insert_temp(egui::Id::unique("history.reveal"), hash);
            });
            focus_history(ui.ctx());
        }
    }
}

fn pair_drag_delta(
    left: f32,
    right: f32,
    left_range: std::ops::RangeInclusive<f32>,
    right_range: std::ops::RangeInclusive<f32>,
    delta: f32,
) -> f32 {
    // Dragging a divider moves the boundary: the left column grows by the
    // returned delta and the right column shrinks by the same amount.
    let min = (*left_range.start() - left).max(right - *right_range.end());
    let max = (*left_range.end() - left).min(right - *right_range.start());
    if min > max {
        0.0
    } else {
        delta.clamp(min, max)
    }
}

#[cfg(test)]
mod tests;
