use super::controls::icons::{self, Icon};
use super::controls::popup_menu::{self, Entry};
use super::controls::tooltips::TooltipResponse;
use crate::app::commit_actions::CommitAction;
use crate::{
    app::SannyGitApp,
    models::{HistoryEdge, RefKind},
    theme::{ui_font_size, Palette, COMMIT_AVATAR_FONT_SIZE},
};
use eframe::egui::{
    self, Align, Button, CentralPanel, ComboBox, Frame, Label, Layout, Margin, Panel, RichText,
    ScrollArea, Sense, Ui, Vec2, ViewportCommand, ViewportId, Window,
};
use egui_extras::{Column, TableBuilder};

pub fn show(ui: &mut Ui, app: &mut SannyGitApp) {
    details(ui, app);
    rows(ui, app, false);
}

fn history_viewport() -> ViewportId {
    ViewportId::from_hash_of("sannygit.history")
}

pub(super) fn focus_history(ctx: &egui::Context) {
    if !ctx.embed_viewports() {
        ctx.send_viewport_cmd_to(history_viewport(), ViewportCommand::Focus);
    }
}

fn rows(ui: &mut Ui, app: &mut SannyGitApp, history_window: bool) {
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
            if let Some(action) =
                popup_menu::context(&response, palette, || commit_menu(app, original))
            {
                menu_action = Some(action);
            }
        });
    });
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

fn commit_menu(app: &SannyGitApp, index: usize) -> Vec<Entry<CommitAction>> {
    let Some(commit) = app.workspace.history.commits.get(index) else {
        return Vec::new();
    };
    let hash = commit.hash.clone();
    let message = commit.message.clone();
    let commit_id = crate::branches::is_commit_id(&hash);
    let head = !hash.is_empty() && app.branches.head_commit == hash;
    let repository_open = app
        .repository_list
        .repositories
        .get(app.repository_list.selected_repository)
        .is_some();
    let refs_ready = app.allows(crate::app::Action::RefsReady);
    let views_ready = app.allows(crate::app::Action::ViewsReady);
    let operation_ready = app.merge_allowed() && commit_id && !head;
    let reset_ready = app.ref_reset_allowed() && commit_id;
    let tracked_branch = app
        .branches
        .entries
        .iter()
        .any(|entry| entry.kind == RefKind::Local && entry.current && entry.upstream.is_some());
    let push_ready = refs_ready && commit_id && tracked_branch;
    let needs_head = "An existing HEAD and fresh repository data are required";
    let other_commit = "Select a commit other than HEAD";
    let full_id = "Refresh history to load the full commit id";
    let operation_help = if operation_ready {
        ""
    } else if !commit_id {
        full_id
    } else if head {
        other_commit
    } else {
        needs_head
    };
    let reset_help = if reset_ready {
        ""
    } else if commit_id {
        needs_head
    } else {
        full_id
    };
    vec![
        Entry::item(
            "Log",
            !app.blocks_reads() && repository_open,
            CommitAction::Log(hash.clone()),
        )
        .help("Open a repository and wait for the current operation"),
        Entry::Separator,
        Entry::item("Merge…", operation_ready, CommitAction::Merge(hash.clone()))
            .help(operation_help),
        Entry::item(
            "Rebase…",
            operation_ready,
            CommitAction::Rebase(hash.clone()),
        )
        .help(operation_help),
        Entry::item(
            "Cherry-Pick",
            operation_ready,
            CommitAction::CherryPick(hash.clone()),
        )
        .help(operation_help),
        Entry::item(
            "Revert",
            operation_ready,
            CommitAction::Revert(hash.clone()),
        )
        .help(operation_help),
        Entry::item(
            "Check Out",
            refs_ready && commit_id,
            CommitAction::Checkout(hash.clone()),
        )
        .help(if refs_ready {
            "Check out this commit as detached HEAD"
        } else if !commit_id {
            full_id
        } else {
            "Refresh the repository and wait for the current operation"
        }),
        Entry::item(
            "New Branch…",
            refs_ready && commit_id,
            CommitAction::NewBranch(hash.clone()),
        )
        .help("Create a local branch starting at this commit"),
        Entry::Separator,
        Entry::item(
            "Compare with HEAD",
            views_ready && commit_id && hash != app.branches.head_commit,
            CommitAction::CompareWithHead,
        )
        .help("Show a diff against the current branch tip"),
        Entry::item(
            "Set as Comparison Commit",
            views_ready && commit_id,
            CommitAction::SetComparison(hash.clone()),
        )
        .help("Remember this commit for a two-commit comparison"),
        Entry::item(
            "Compare with Comparison Commit",
            views_ready
                && commit_id
                && app
                    .workspace
                    .history
                    .comparison_commit
                    .as_deref()
                    .is_some_and(|base| base != hash),
            CommitAction::CompareWithComparison,
        )
        .help("Compare the selected commit with the remembered comparison commit"),
        Entry::item(
            "Clear Comparison",
            app.workspace.history.comparison_commit.is_some()
                || app.workspace.history.comparing_with.is_some(),
            CommitAction::ClearComparison,
        ),
        Entry::Separator,
        Entry::item("Reset…", reset_ready, CommitAction::Reset(hash.clone())).help(reset_help),
        Entry::item(
            "Reset Advanced…",
            reset_ready,
            CommitAction::ResetAdvanced(hash.clone()),
        )
        .help(reset_help),
        Entry::Separator,
        Entry::item("Push", push_ready, CommitAction::Push(hash.clone())).help(if push_ready {
            ""
        } else if !commit_id {
            full_id
        } else if !refs_ready {
            "Refresh the repository and wait for the current operation"
        } else {
            "The current branch must track a remote branch"
        }),
        Entry::Separator,
        Entry::item("Copy Message", true, CommitAction::CopyMessage(message)),
        Entry::item("Copy ID", true, CommitAction::CopyId(hash)),
    ]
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

fn graph(ui: &mut Ui, app: &SannyGitApp, index: usize, connected: bool, palette: Palette) {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), Sense::hover());
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    // Appending older branches must not move already visible graph nodes.
    let step = 14.0;
    if app.workspace.history.history_max_lane as f32 * step + 12.0 > rect.width() {
        response.clone().help_text(crate::i18n::tr_msg("Additional graph lanes are outside the column. Drag the graph column separator to widen it, or open Commit details to inspect all parents."));
    }
    let position = |row: usize, lane: usize| {
        eframe::egui::pos2(
            rect.left() + 8.0 + lane as f32 * step,
            rect.center().y + (row as f32 - index as f32) * 20.0,
        )
    };
    if connected {
        for HistoryEdge {
            child,
            parent,
            child_lane,
            parent_lane,
        } in &app.workspace.history.history_edges
        {
            if *child <= index && *parent >= index {
                let color = if *child_lane == 0 {
                    palette.graph_main
                } else {
                    palette.graph_branch
                };
                let bend = position(child + 1, *parent_lane);
                painter.line_segment([position(*child, *child_lane), bend], (1.25, color));
                painter.line_segment([bend, position(*parent, *parent_lane)], (1.25, color));
            }
        }
    } else {
        response.help_text(crate::i18n::tr_msg(
            "Graph connections are hidden while filtering",
        ));
    }
    let commit = &app.workspace.history.commits[index];
    painter.circle_filled(
        position(index, commit.lane),
        3.5,
        if commit.parents.is_empty() {
            palette.graph_root
        } else if commit.lane == 0 {
            palette.graph_main
        } else {
            palette.graph_branch
        },
    );
}

fn details(ui: &mut Ui, app: &mut SannyGitApp) {
    let shown_id = egui::Id::unique("history.viewport_shown");
    let geometry_id = egui::Id::unique("history.viewport_geometry");
    let view = app.history_window();
    if !view.commit_details_open || (view.selected_commit.is_none() && view.tag.is_none()) {
        ui.data_mut(|data| data.remove::<bool>(shown_id));
        return;
    }
    let default_name = crate::i18n::tr_msg("Repository");
    let name = app
        .repository_list
        .repositories
        .get(app.repository_list.selected_repository)
        .map_or(default_name.as_str(), |repository| repository.name.as_str());
    let history_title = view.ref_name().map_or_else(
        || crate::i18n::tr_msg("History"),
        |tag| crate::i18n::tr_args("Log: %{tag}", &[("tag", tag)]),
    );
    let title = crate::i18n::tr_args(
        "SannyGit — %{name} — %{history}",
        &[("name", name), ("history", &history_title)],
    );
    let ctx = ui.ctx().clone();
    if ctx.embed_viewports() {
        let mut open = true;
        Window::new(view.ref_name().map_or_else(
            || crate::i18n::tr_msg("Repository history"),
            |_| history_title.clone(),
        ))
        .id(egui::Id::unique("journal.details"))
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .collapsible(false)
        .open(&mut open)
        .default_size([1000.0, 600.0])
        .min_size([900.0, 540.0])
        .max_size(ctx.content_rect().size() - Vec2::splat(40.0))
        .show(&ctx, |ui| {
            app.with_history_window(|app| history_contents(ui, app))
        });
        if !open {
            app.close_history_window();
        }
        return;
    }
    let mut builder = crate::theme::native_viewport()
        .with_title(&title)
        .with_min_inner_size([1100.0, 700.0])
        .with_decorations(true);
    // Changes to the builder's geometry become native move and resize commands.
    if !ui.data(|data| data.get_temp::<bool>(shown_id).unwrap_or(false)) {
        let saved_geometry =
            ctx.data_mut(|data| data.get_persisted::<HistoryViewportGeometry>(geometry_id));
        let size = saved_geometry.map_or(Vec2::new(1200.0, 800.0), |geometry| {
            geometry.inner_size.max(Vec2::new(1100.0, 700.0))
        });
        builder = builder.with_inner_size(size);
        let position = ctx.input(|input| {
            let viewport = input.viewport();
            viewport
                .outer_rect
                .map(|outer| history_position(outer, viewport.inner_rect, size))
        });
        if let Some(position) = position {
            builder = builder.with_position(position);
        }
    }
    ctx.show_viewport_immediate(history_viewport(), builder, |ui, _class| {
        if ui.input(|input| input.viewport().close_requested()) {
            #[cfg(target_os = "windows")]
            crate::native_window::cancel_first_presentation(ui.ctx());
            app.close_history_window();
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        remember_viewport_geometry(ui, geometry_id);
        crate::theme::paint_native_background(ui, app.palette());
        #[cfg(target_os = "windows")]
        if let Err(error) = crate::native_window::finish_first_presentation(ui.ctx()) {
            app.workspace.error = Some(error.to_string());
        }
        app.with_history_window(|app| history_contents(ui, app));
        super::show_errors(ui, app);
        // Immediate viewport commands run after painting and swapping.
        if !ui.data(|data| data.get_temp::<bool>(shown_id).unwrap_or(false)) {
            ui.data_mut(|data| data.insert_temp(shown_id, true));
            #[cfg(target_os = "windows")]
            if let Err(error) = crate::native_window::prepare_child_presentation(ui.ctx(), &title) {
                app.workspace.error = Some(error.to_string());
            }
            ui.ctx().send_viewport_cmd(ViewportCommand::Visible(true));
        }
    });
}

/// Size of the native history window, restored from egui's persisted memory.
#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
struct HistoryViewportGeometry {
    inner_size: Vec2,
}

fn remember_viewport_geometry(ui: &mut Ui, geometry_id: egui::Id) {
    let geometry = ui.input(|input| {
        let viewport = input.viewport();
        if viewport.maximized.unwrap_or(false) {
            return None;
        }
        Some(HistoryViewportGeometry {
            inner_size: viewport.inner_rect?.size(),
        })
    });
    let Some(geometry) = geometry else {
        return;
    };
    ui.data_mut(|data| {
        if data.get_persisted::<HistoryViewportGeometry>(geometry_id) != Some(geometry) {
            data.insert_persisted(geometry_id, geometry);
        }
    });
}

fn history_position(outer: egui::Rect, inner: Option<egui::Rect>, size: Vec2) -> egui::Pos2 {
    let decorations = inner.map_or(Vec2::ZERO, |inner| {
        (outer.size() - inner.size()).max(Vec2::ZERO)
    });
    outer.center() - (size + decorations) / 2.0
}

fn history_contents(ui: &mut Ui, app: &mut SannyGitApp) {
    Frame::new()
        .fill(app.palette().background)
        .inner_margin(2)
        .show(ui, |ui| {
            ui.take_available_space();
            history_panels(ui, app);
        });
}

fn history_panels(ui: &mut Ui, app: &mut SannyGitApp) {
    let palette = app.palette();
    let mode_id = egui::Id::unique("history.diff.side_by_side");
    let mut side_by_side = ui
        .data_mut(|data| data.get_persisted::<bool>(mode_id))
        .unwrap_or(true);
    let panel_frame = || super::panel_frame(palette).corner_radius(0);
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.spacing_mut().button_padding = Vec2::new(6.0, 3.0);
    Panel::top("history.header")
        .frame(Frame::new().fill(palette.panel))
        .show(ui, |ui| {
            let title = app.workspace.history.ref_name().map_or_else(
                || crate::i18n::tr_msg("Repository history"),
                |tag| crate::i18n::tr_args("Log: %{tag}", &[("tag", tag)]),
            );
            super::controls::dialog_style::header(
                ui,
                palette,
                &title,
                &crate::i18n::tr_msg("Browse commits, changed files and their diffs."),
            );
        });
    Panel::bottom("history.diff")
        .resizable(true)
        .default_size(240.0)
        .size_range(120.0..=(ui.available_height() - 300.0).max(120.0))
        .frame(panel_frame().outer_margin(Margin {
            top: 2,
            ..Margin::ZERO
        }))
        .show(ui, |ui| {
            ui.take_available_space();
            super::header(ui, 28.0, palette, |ui| {
                ui.spacing_mut().interact_size.y = 20.0;
                ui.spacing_mut().button_padding = Vec2::new(6.0, 1.0);
                if app.workspace.history.comparing_with.is_some() {
                    ui.label(crate::i18n::tr_msg("Comparison"));
                    if ui.small_button(crate::i18n::tr_msg("Clear")).clicked() {
                        app.clear_commit_comparison();
                    }
                    let from = app
                        .workspace
                        .history
                        .comparing_with
                        .as_deref()
                        .map(|hash| hash.get(..8).unwrap_or(hash))
                        .unwrap_or("?");
                    let to = app
                        .workspace
                        .history
                        .selected_commit
                        .as_deref()
                        .map(|hash| hash.get(..8).unwrap_or(hash))
                        .unwrap_or("?");
                    ui.add(Label::new(format!("{from} → {to}")).truncate())
                        .help_text(crate::i18n::tr_msg(
                            "Unified diff from the first commit to the second",
                        ));
                } else {
                    ui.label(crate::i18n::tr_msg("Changes"));
                    ui.selectable_value(&mut side_by_side, false, crate::i18n::tr_msg("Unified"));
                    ui.selectable_value(
                        &mut side_by_side,
                        true,
                        crate::i18n::tr_msg("Side by Side"),
                    );
                    let select_file = crate::i18n::tr_msg("Select a file");
                    let path = app
                        .workspace
                        .history
                        .selected_commit_file
                        .as_deref()
                        .unwrap_or(&select_file);
                    ui.add(Label::new(path).truncate()).help_text(path);
                }
                if let Some(preview) = &app.workspace.history.commit_preview {
                    ui.label(
                        RichText::new(format!("+{}", preview.added)).color(palette.added_text),
                    );
                    ui.label(
                        RichText::new(format!("−{}", preview.removed)).color(palette.removed_text),
                    );
                }
            });
            if let Some(preview) = &app.workspace.history.commit_preview {
                let id = format!(
                    "history:{:?}:{:?}",
                    app.workspace.history.selected_commit,
                    app.workspace.history.selected_commit_file
                );
                if side_by_side {
                    super::diff_view::render_side_by_side(ui, preview, palette, &id);
                } else {
                    super::diff_view::render_preview(ui, preview, palette, &id);
                }
            }
        });
    ui.data_mut(|data| data.insert_persisted(mode_id, side_by_side));
    Panel::right("history.inspector")
        .resizable(true)
        .default_size(360.0)
        .size_range(280.0..=(ui.available_width() - 560.0).max(280.0))
        .frame(panel_frame().outer_margin(Margin {
            left: 2,
            ..Margin::ZERO
        }))
        .show(ui, |ui| {
            ui.take_available_space();
            Panel::top("history.metadata")
                .resizable(true)
                .default_size(240.0)
                .size_range(180.0..=(ui.available_height() - 110.0).max(180.0))
                .frame(Frame::NONE)
                .show(ui, |ui| {
                    ui.take_available_space();
                    super::header(ui, 28.0, palette, |ui| {
                        ui.label(crate::i18n::tr_msg("Commit"));
                    });
                    metadata(ui, app);
                });
            CentralPanel::default()
                .frame(Frame::NONE)
                .show(ui, |ui| files(ui, app));
        });
    CentralPanel::default().frame(panel_frame()).show(ui, |ui| {
        ui.push_id("history.graph", |ui| rows(ui, app, true));
    });
}

fn metadata(ui: &mut Ui, app: &SannyGitApp) {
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

fn files(ui: &mut Ui, app: &mut SannyGitApp) {
    let palette = app.palette();
    let filter_id = ui.scope_id().with("history.files.filter");
    let mut filter = ui.data_mut(|data| data.get_temp::<String>(filter_id).unwrap_or_default());
    let mut retry = false;
    super::header(ui, 28.0, palette, |ui| {
        ui.spacing_mut().interact_size.y = 20.0;
        ui.spacing_mut().button_padding = Vec2::new(6.0, 1.0);
        ui.label(crate::i18n::tr_msg("Files"));
        ui.add(
            super::controls::singleline(&mut filter)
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
    super::controls::table_resize_style(ui);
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
                    ui.add_space(super::controls::TABLE_CELL_PADDING);
                    ui.add(Label::new(crate::i18n::tr_msg(title)).truncate())
                        .help_text(crate::i18n::tr_msg(title));
                    if index + 1 < 3 {
                        super::controls::table_header_separator(ui, palette);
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
                    ui.add_space(super::controls::TABLE_CELL_PADDING);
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
                    ui.add_space(super::controls::TABLE_CELL_PADDING);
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
                    ui.add_space(super::controls::TABLE_CELL_PADDING);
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
#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{install_fonts, ThemeChoice};
    use eframe::egui::{self, Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect};

    #[test]
    fn history_is_centered_over_the_parent_including_native_decorations() {
        let outer = Rect::from_min_size(egui::pos2(200.0, 100.0), Vec2::new(1536.0, 1024.0));
        let inner = Rect::from_min_size(egui::pos2(208.0, 130.0), Vec2::new(1520.0, 986.0));
        assert_eq!(
            history_position(outer, Some(inner), Vec2::new(1200.0, 800.0)),
            egui::pos2(360.0, 193.0)
        );
        let outer = Rect::from_min_size(egui::pos2(-1920.0, 0.0), Vec2::new(1600.0, 900.0));
        assert_eq!(
            history_position(outer, None, Vec2::new(1400.0, 900.0)),
            egui::pos2(-1820.0, 0.0)
        );
    }

    #[test]
    fn file_columns_resize_and_keep_widths_when_the_commit_changes() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            let ctx = Context::default();
            install_fonts(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            let render = |app: &mut SannyGitApp, events| {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(500.0, 280.0))),
                        events,
                        ..Default::default()
                    },
                    |ui| files(ui, app),
                );
                output.textures_delta.clear();
                output
            };
            let column_x = |output: &egui::FullOutput| {
                output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.job.text == "Modification" => {
                            Some(text.pos.x)
                        }
                        _ => None,
                    })
                    .unwrap()
            };
            for _ in 0..3 {
                render(&mut app, vec![]);
            }
            let output = render(&mut app, vec![]);
            let before = column_x(&output);
            let pointer = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::LineSegment { points, .. }
                        if (points[0].x - points[1].x).abs() < 0.1 =>
                    {
                        Some((points[0] + points[1].to_vec2()) * 0.5)
                    }
                    _ => None,
                })
                .unwrap();
            render(&mut app, vec![Event::PointerMoved(pointer)]);
            render(
                &mut app,
                vec![Event::PointerButton {
                    pos: pointer,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                }],
            );
            let moved = pointer + Vec2::new(24.0, 0.0);
            for _ in 0..3 {
                render(&mut app, vec![Event::PointerMoved(moved)]);
            }
            render(
                &mut app,
                vec![Event::PointerButton {
                    pos: moved,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                }],
            );
            let after = column_x(&render(&mut app, vec![]));
            assert!(
                after > before + 16.0,
                "Column did not resize: {before} -> {after}"
            );
            app.workspace.history.selected_commit = Some("another commit".into());
            assert_eq!(column_x(&render(&mut app, vec![])), after);
        }
    }

    #[test]
    fn copy_icon_copies_the_full_commit_hash() {
        let ctx = Context::default();
        install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.workspace.history.commits = crate::mock_data::commits();
        let hash = app.workspace.history.commits[0].hash.clone();
        app.select_commit(hash.clone());
        let render = |events| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(360.0, 240.0))),
                    events,
                    ..Default::default()
                },
                |ui| metadata(ui, &app),
            );
            output.textures_delta.clear();
            output
        };
        let output = render(vec![]);
        let pointer = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text)
                    if text.galley.job.text == hash.get(..8).unwrap_or(&hash) =>
                {
                    Some(egui::pos2(
                        text.pos.x + text.galley.size().x + 8.0 + icons::BUTTON_SIZE / 2.0,
                        text.pos.y + text.galley.size().y / 2.0,
                    ))
                }
                _ => None,
            })
            .unwrap();
        render(vec![
            Event::PointerMoved(pointer),
            Event::PointerButton {
                pos: pointer,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ]);
        let output = render(vec![Event::PointerButton {
            pos: pointer,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }]);
        assert!(output.platform_output.commands.iter().any(
            |command| matches!(command, egui::OutputCommand::CopyText(text) if text == &hash)
        ));
    }

    #[test]
    fn file_table_selects_from_each_column_and_filters_without_losing_selection() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for (label, occurrence) in [("app.rs", 0), ("Modified", 1), ("crates/sannygit/src", 1)]
            {
                let ctx = Context::default();
                install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                app.workspace.history.commit_files = Some(
                    crate::mock_data::changes()
                        .into_iter()
                        .take(2)
                        .map(|file| crate::history::CommitFile {
                            status: "M".into(),
                            path: file.path,
                            original_path: None,
                        })
                        .collect(),
                );
                let selected = app.workspace.history.commit_files.as_ref().unwrap()[1]
                    .path
                    .clone();
                let render = |app: &mut SannyGitApp, events| {
                    let mut output = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(
                                Pos2::ZERO,
                                Vec2::new(450.0, 250.0),
                            )),
                            events,
                            ..Default::default()
                        },
                        |ui| files(ui, app),
                    );
                    output.textures_delta.clear();
                    output
                };
                let position = |output: &egui::FullOutput, label: &str, occurrence| {
                    output
                        .shapes
                        .iter()
                        .filter_map(|shape| match &shape.shape {
                            egui::Shape::Text(text) if text.galley.job.text == label => {
                                Some(text.pos + text.galley.size() / 2.0)
                            }
                            _ => None,
                        })
                        .nth(occurrence)
                        .unwrap()
                };
                for _ in 0..3 {
                    render(&mut app, vec![]);
                }
                let pointer = position(&render(&mut app, vec![]), label, occurrence);
                for pressed in [true, false] {
                    render(
                        &mut app,
                        vec![
                            Event::PointerMoved(pointer),
                            Event::PointerButton {
                                pos: pointer,
                                button: PointerButton::Primary,
                                pressed,
                                modifiers: Modifiers::NONE,
                            },
                        ],
                    );
                }
                assert_eq!(
                    app.workspace.history.selected_commit_file.as_ref(),
                    Some(&selected),
                    "{theme:?}: {label}"
                );
                let pointer = position(&render(&mut app, vec![]), "File filter", 0);
                for pressed in [true, false] {
                    render(
                        &mut app,
                        vec![
                            Event::PointerMoved(pointer),
                            Event::PointerButton {
                                pos: pointer,
                                button: PointerButton::Primary,
                                pressed,
                                modifiers: Modifiers::NONE,
                            },
                        ],
                    );
                }
                render(&mut app, vec![Event::Text("app.rs".into())]);
                let output = render(&mut app, vec![]);
                assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == "main.rs")));
                assert_eq!(
                    app.workspace.history.selected_commit_file.as_ref(),
                    Some(&selected)
                );
                assert_eq!(
                    app.workspace.history.commit_files.as_ref().unwrap().len(),
                    2
                );
            }
        }
    }

    #[test]
    fn commit_details_geometry_is_stable_across_file_loading_errors_and_retry() {
        use crate::theme::InterfaceStyle;
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for style in [InterfaceStyle::Classic, InterfaceStyle::Modern] {
                for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                    let ctx = Context::default();
                    install_fonts(&ctx);
                    theme.apply(&ctx);
                    let mut app = SannyGitApp::with_theme(theme);
                    app.settings.interface_style = style;
                    app.workspace.history.commits = crate::mock_data::commits();
                    app.select_commit(app.workspace.history.commits[0].hash.clone());
                    let render = |app: &mut SannyGitApp| {
                        let mut output = ctx.run_ui(
                            RawInput {
                                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                                ..Default::default()
                            },
                            |ui| details(ui, app),
                        );
                        output.textures_delta.clear();
                        output
                    };
                    let mut baseline = None;
                    for stage in 0..6 {
                        match stage {
                            1 => {
                                app.workspace.history.commit_preview_error =
                                    Some("Long diagnostic ".repeat(100))
                            }
                            2 => {
                                app.retry_commit_preview();
                                app.workspace.history.commit_files =
                                    Some(vec![crate::history::CommitFile {
                                        status: "A".into(),
                                        path: "file.txt".into(),
                                        original_path: None,
                                    }]);
                                app.workspace.history.selected_commit_file =
                                    Some("file.txt".into());
                            }
                            3 => {
                                app.workspace.history.commit_preview = Some(
                                    crate::models::DiffPreview::new(&"+preview line\n".repeat(500)),
                                )
                            }
                            4 => {
                                app.workspace.history.commit_preview = None;
                                app.workspace.history.commit_preview_error =
                                    Some("File diff limit ".repeat(100));
                            }
                            5 => app.retry_commit_preview(),
                            _ => {}
                        }
                        for _ in 0..5 {
                            render(&mut app);
                        }
                        let output = render(&mut app);
                        let rect = egui::AreaState::load(&ctx, egui::Id::unique("journal.details"))
                            .unwrap()
                            .rect();
                        if let Some(before) = baseline {
                            assert_eq!(rect, before, "stage {stage}: {theme:?} {style:?} {size:?}");
                        } else {
                            baseline = Some(rect);
                        }
                        assert!(rect.width() <= size.x && rect.height() <= size.y);
                        assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text.contains("Long diagnostic") || text.galley.job.text.contains("File diff limit"))));
                        if stage >= 2 {
                            assert_eq!(
                                app.workspace.history.selected_commit_file.as_deref(),
                                Some("file.txt")
                            );
                            assert_eq!(
                                app.workspace.history.commit_files.as_ref().unwrap().len(),
                                1
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn appending_and_cancelling_keep_scrolled_rows_graph_nodes_and_selection_stationary() {
        use crate::theme::InterfaceStyle;
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for style in [InterfaceStyle::Classic, InterfaceStyle::Modern] {
                for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                    let ctx = Context::default();
                    install_fonts(&ctx);
                    egui_extras::install_image_loaders(&ctx);
                    theme.apply(&ctx);
                    let mut app = SannyGitApp::with_theme(theme);
                    app.settings.interface_style = style;
                    app.repository_list.repositories = crate::mock_data::repositories();
                    app.repository_list.selected_repository = 0;
                    app.set_view_current(true);
                    let mut commits = crate::mock_data::long_history();
                    let tail = commits.split_off(60);
                    app.workspace.history.commits = commits;
                    app.workspace.history.history_max_lane = 1;
                    app.workspace.history.selected_commit =
                        Some(app.workspace.history.commits[20].hash.clone());
                    let selected = app.workspace.history.selected_commit.clone();
                    let mut time = 0.0;
                    let mut render = |app: &mut SannyGitApp, events| {
                        time += 0.1;
                        let mut output = ctx.run_ui(
                            RawInput {
                                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                                time: Some(time),
                                events,
                                ..Default::default()
                            },
                            |ui| crate::ui::show(ui, app),
                        );
                        output.textures_delta.clear();
                        output
                    };
                    let rows = |output: &egui::FullOutput| {
                        output
                            .shapes
                            .iter()
                            .filter_map(|shape| match &shape.shape {
                                egui::Shape::Text(text)
                                    if text.galley.job.text.starts_with("History ")
                                        && text.galley.job.text.contains(':') =>
                                {
                                    Some((text.galley.job.text.clone(), text.pos))
                                }
                                _ => None,
                            })
                            .collect::<Vec<_>>()
                    };
                    let nodes = |output: &egui::FullOutput| {
                        output
                            .shapes
                            .iter()
                            .filter_map(|shape| match &shape.shape {
                                egui::Shape::Circle(circle)
                                    if circle.radius == 3.5
                                        && shape.clip_rect.contains(circle.center) =>
                                {
                                    Some(circle.center)
                                }
                                _ => None,
                            })
                            .collect::<Vec<_>>()
                    };
                    for _ in 0..4 {
                        render(&mut app, vec![]);
                    }
                    let initial = render(&mut app, vec![]);
                    let pointer = rows(&initial)[0].1;
                    render(
                        &mut app,
                        vec![
                            Event::PointerMoved(pointer),
                            Event::MouseWheel {
                                unit: egui::MouseWheelUnit::Point,
                                delta: egui::vec2(0.0, -10000.0),
                                phase: egui::TouchPhase::Move,
                                source: egui::MouseWheelSource::Wheel,
                                modifiers: Modifiers::NONE,
                            },
                        ],
                    );
                    render(&mut app, vec![Event::PointerMoved(Pos2::ZERO)]);
                    for _ in 0..12 {
                        render(&mut app, vec![]);
                    }
                    let before = render(&mut app, vec![]);
                    let baseline = rows(&before);
                    let graph = nodes(&before);
                    assert_ne!(baseline, rows(&initial));
                    assert!(!graph.is_empty());
                    app.reload_history();
                    for _ in 0..3 {
                        let output = render(&mut app, vec![]);
                        assert_eq!(rows(&output), baseline);
                        assert_eq!(nodes(&output), graph);
                    }
                    app.cancel_history();
                    let output = render(&mut app, vec![]);
                    assert_eq!(rows(&output), baseline);
                    app.workspace.history.commits.extend(tail);
                    app.workspace.history.history_max_lane = 6;
                    for _ in 0..3 {
                        let output = render(&mut app, vec![]);
                        assert_eq!(
                            rows(&output),
                            baseline,
                            "Rows moved after append: {theme:?} {style:?} {size:?}"
                        );
                        assert_eq!(
                            nodes(&output),
                            graph,
                            "Graph nodes moved when later lanes were added"
                        );
                        assert_eq!(app.workspace.history.selected_commit, selected);
                    }
                }
            }
        }
    }

    #[test]
    fn history_status_preserves_rows_controls_scroll_and_selection() {
        use crate::theme::InterfaceStyle;
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for style in [InterfaceStyle::Classic, InterfaceStyle::Modern] {
                for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                    let context = Context::default();
                    install_fonts(&context);
                    egui_extras::install_image_loaders(&context);
                    theme.apply(&context);
                    let mut app = SannyGitApp::with_theme(theme);
                    app.settings.interface_style = style;
                    app.repository_list.repositories = crate::mock_data::repositories();
                    app.repository_list.selected_repository = 0;
                    app.workspace.history.commits = crate::mock_data::long_history();
                    app.workspace.history.selected_commit =
                        Some(app.workspace.history.commits[10].hash.clone());
                    let selected = app.workspace.history.selected_commit.clone();
                    let mut time = 0.0;
                    let mut render = |app: &mut SannyGitApp, events| {
                        time += 0.1;
                        let mut output = context.run_ui(
                            RawInput {
                                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                                time: Some(time),
                                events,
                                ..Default::default()
                            },
                            |ui| crate::ui::show(ui, app),
                        );
                        output.textures_delta.clear();
                        output
                    };
                    for _ in 0..4 {
                        render(&mut app, vec![]);
                    }
                    let positions = |output: &egui::FullOutput| {
                        output
                            .shapes
                            .iter()
                            .filter_map(|shape| match &shape.shape {
                                egui::Shape::Text(text)
                                    if (text.galley.job.text.starts_with("History ")
                                        && text.galley.job.text.contains(':'))
                                        || [
                                            "Journal",
                                            "Reload",
                                            "Current branch",
                                            "Message",
                                            "Author",
                                            "Date",
                                            "Hash",
                                        ]
                                        .contains(&text.galley.job.text.as_str()) =>
                                {
                                    Some((text.galley.job.text.clone(), text.pos))
                                }
                                _ => None,
                            })
                            .collect::<Vec<_>>()
                    };
                    let initial = render(&mut app, vec![]);
                    let initial_positions = positions(&initial);
                    let pointer = initial_positions
                        .iter()
                        .find(|(label, _)| label.starts_with("History "))
                        .unwrap()
                        .1;
                    render(
                        &mut app,
                        vec![
                            Event::PointerMoved(pointer),
                            Event::MouseWheel {
                                unit: egui::MouseWheelUnit::Point,
                                phase: egui::TouchPhase::Move,
                                source: egui::MouseWheelSource::Wheel,
                                delta: egui::vec2(0.0, -240.0),
                                modifiers: Modifiers::NONE,
                            },
                        ],
                    );
                    render(&mut app, vec![Event::PointerMoved(Pos2::ZERO)]);
                    for _ in 0..12 {
                        render(&mut app, vec![]);
                    }
                    let baseline = positions(&render(&mut app, vec![]));
                    assert_ne!(
                        baseline, initial_positions,
                        "History did not scroll: {theme:?} {style:?} {size:?}"
                    );
                    assert!(baseline
                        .iter()
                        .any(|(label, _)| label.starts_with("History ")));
                    for stage in 0..5 {
                        match stage {
                            0 => app.workspace.history.history_loading = true,
                            1 => {
                                app.workspace.history.history_loading = false;
                                app.workspace.history.history_error =
                                    Some("Cannot read history. ".repeat(100));
                            }
                            2 => app.reload_history(),
                            3 => {
                                app.workspace.history.history_loading = false;
                                app.workspace.history.history_error =
                                    Some("History reload cancelled".into());
                            }
                            _ => {
                                app.workspace.history.history_error = None;
                            }
                        }
                        for _ in 0..3 {
                            let output = render(&mut app, vec![]);
                            let after = positions(&output);
                            assert_eq!(after.len(), baseline.len());
                            for ((label, position), (before_label, before_position)) in
                                after.iter().zip(&baseline)
                            {
                                assert_eq!(label, before_label);
                                assert!((*position - *before_position).length() < 1.0,
                                    "History moved at stage {stage}: {theme:?} {style:?} {size:?}: {label} {before_position:?} -> {position:?}");
                            }
                            assert_eq!(app.workspace.history.selected_commit, selected);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn single_click_selects_and_double_click_opens_history() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for label in [
                "Improve diff view highlighting",
                "SaNNy",
                "2 hours ago",
                "a1b2c3d",
            ] {
                let context = Context::default();
                install_fonts(&context);
                theme.apply(&context);
                let mut app = SannyGitApp::with_theme(theme);
                app.workspace.history.commits = crate::mock_data::commits();
                let render = |app: &mut SannyGitApp, events| {
                    context.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(
                                Pos2::ZERO,
                                Vec2::new(900.0, 300.0),
                            )),
                            events,
                            ..Default::default()
                        },
                        |ui| show(ui, app),
                    )
                };
                let mut output = render(&mut app, Vec::new());
                let position = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.job.text == label => {
                            Some(text.galley.rect.translate(text.pos.to_vec2()).center())
                        }
                        _ => None,
                    })
                    .expect("Commit cell is missing");
                output.textures_delta.clear();
                for pressed in [true, false] {
                    let mut output = render(
                        &mut app,
                        vec![
                            Event::PointerMoved(position),
                            Event::PointerButton {
                                pos: position,
                                button: PointerButton::Primary,
                                pressed,
                                modifiers: Modifiers::NONE,
                            },
                        ],
                    );
                    output.textures_delta.clear();
                }
                assert_eq!(
                    app.workspace.history.selected_commit.as_deref(),
                    Some("a1b2c3d"),
                    "Click on {label} in {theme:?}"
                );
                assert!(!app.workspace.history.commit_details_open);
                for pressed in [true, false] {
                    let mut output = render(
                        &mut app,
                        vec![
                            Event::PointerMoved(position),
                            Event::PointerButton {
                                pos: position,
                                button: PointerButton::Primary,
                                pressed,
                                modifiers: Modifiers::NONE,
                            },
                        ],
                    );
                    output.textures_delta.clear();
                }
                assert!(
                    app.workspace.history.commit_details_open,
                    "Double click on {label} in {theme:?}"
                );
                assert_eq!(
                    app.workspace.history.selected_commit.as_deref(),
                    Some("a1b2c3d")
                );
            }
        }
    }

    #[test]
    fn history_diff_view_mode_is_persisted() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            let ctx = Context::default();
            install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.workspace.history.commits = crate::mock_data::commits();
            app.workspace.history.selected_commit =
                Some(app.workspace.history.commits[0].hash.clone());
            app.workspace.history.commit_preview =
                Some(crate::models::DiffPreview::new("@@ -1 +1 @@\n-old\n+new\n"));
            let render = |app: &mut SannyGitApp, events| {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            Pos2::ZERO,
                            Vec2::new(1400.0, 900.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| history_contents(ui, app),
                );
                output.textures_delta.clear();
                output
            };
            let mode_id = egui::Id::unique("history.diff.side_by_side");
            // The side-by-side divider only exists in the split view; a saved
            // Unified mode must render without it after a restart.
            let divider_fill = app.palette().border;
            let has_split_divider = |output: &egui::FullOutput| {
                output.shapes.iter().any(|shape| {
                    matches!(&shape.shape, egui::Shape::Rect(rect)
                        if rect.fill == divider_fill && rect.rect.height() > 100.0)
                })
            };
            let click = |app: &mut SannyGitApp, label: &str| {
                let pointer = render(app, vec![])
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.job.text == label => {
                            Some(text.galley.rect.translate(text.pos.to_vec2()).center())
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("Missing {label} toggle in {theme:?}"));
                for pressed in [true, false] {
                    render(
                        app,
                        vec![
                            Event::PointerMoved(pointer),
                            Event::PointerButton {
                                pos: pointer,
                                button: PointerButton::Primary,
                                pressed,
                                modifiers: Modifiers::NONE,
                            },
                        ],
                    );
                }
            };
            for _ in 0..3 {
                render(&mut app, vec![]);
            }
            assert_eq!(
                ctx.data_mut(|data| data.get_persisted::<bool>(mode_id)),
                Some(true),
                "Default mode is not persisted in {theme:?}"
            );
            assert!(has_split_divider(&render(&mut app, vec![])));
            click(&mut app, "Unified");
            assert_eq!(
                ctx.data_mut(|data| data.get_persisted::<bool>(mode_id)),
                Some(false),
                "Unified mode is not persisted in {theme:?}"
            );
            assert!(!has_split_divider(&render(&mut app, vec![])));
            click(&mut app, "Side by Side");
            assert_eq!(
                ctx.data_mut(|data| data.get_persisted::<bool>(mode_id)),
                Some(true),
                "Side by Side mode is not persisted in {theme:?}"
            );
            assert!(has_split_divider(&render(&mut app, vec![])));
            // A restored session picks the saved mode up before any click.
            click(&mut app, "Unified");
            let restored = crate::test_support::restart_memory(&ctx);
            let restored_ctx = Context::default();
            install_fonts(&restored_ctx);
            theme.apply(&restored_ctx);
            restored_ctx.memory_mut(|memory| *memory = restored);
            let mut output = restored_ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
                    ..Default::default()
                },
                |ui| history_contents(ui, &mut app),
            );
            output.textures_delta.clear();
            assert!(
                !output.shapes.iter().any(|shape| {
                    matches!(&shape.shape, egui::Shape::Rect(rect)
                        if rect.fill == divider_fill && rect.rect.height() > 100.0)
                }),
                "Restored session did not keep Unified mode in {theme:?}"
            );
        }
    }

    fn menu_item(entries: &[Entry<CommitAction>], label: &str) -> (bool, CommitAction) {
        entries
            .iter()
            .find_map(|entry| match entry {
                Entry::Item {
                    label: item,
                    enabled,
                    action,
                    ..
                } if item == label => Some((*enabled, action.clone())),
                _ => None,
            })
            .unwrap_or_else(|| panic!("Missing menu item {label}"))
    }

    fn sample_commit(hash: &str, message: &str) -> crate::models::Commit {
        crate::models::Commit::new(
            message,
            "Sam",
            "sam@example.invalid",
            "2026-01-01T00:00:00Z",
            hash,
            Vec::new(),
            0,
        )
    }

    #[test]
    fn commit_menu_limits_head_operations_and_pushes_the_current_branch() {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        let head = "aa".repeat(20);
        let other = "bb".repeat(20);
        app.repository_list
            .repositories
            .push(crate::models::Repository {
                name: "Repo".into(),
                path: "/repo".into(),
            });
        app.repository_list.selected_repository = 0;
        app.set_view_current(true);
        app.branches.current = true;
        app.branches.branch_head_exists = true;
        app.branches.head_commit.clone_from(&head);
        app.workspace.history.commits = vec![
            sample_commit(&head, "Head"),
            sample_commit(&other, "Other\n\nbody"),
        ];
        app.branches.entries = vec![
            crate::models::BranchRef {
                name: "topic".into(),
                full_name: "refs/heads/topic".into(),
                hash: other.clone(),
                upstream: None,
                upstream_remote: None,
                upstream_delta: None,
                upstream_gone: false,
                worktree_path: None,
                tag_subject: None,
                current: false,
                kind: RefKind::Local,
            },
            crate::models::BranchRef {
                name: "copy".into(),
                full_name: "refs/heads/copy".into(),
                hash: other.clone(),
                upstream: None,
                upstream_remote: None,
                upstream_delta: None,
                upstream_gone: false,
                worktree_path: None,
                tag_subject: None,
                current: false,
                kind: RefKind::Local,
            },
        ];
        let ambiguous = commit_menu(&app, 1);
        assert!(!menu_item(&ambiguous, "Push").0);
        assert!(menu_item(&ambiguous, "Merge…").0);
        app.branches.entries[0].current = true;
        assert!(!menu_item(&commit_menu(&app, 1), "Push").0);
        app.branches.entries[0].hash.clone_from(&head);
        app.branches.entries[0].upstream = Some("origin/main".into());
        let menu = commit_menu(&app, 1);
        assert!(menu_item(&menu, "Log").0);
        assert!(menu_item(&menu, "Merge…").0);
        assert!(menu_item(&menu, "Rebase…").0);
        assert!(menu_item(&menu, "Reset…").0);
        assert!(menu_item(&menu, "Reset Advanced…").0);
        assert!(matches!(
            menu_item(&menu, "Push").1,
            CommitAction::Push(hash) if hash == other
        ));
        assert!(matches!(
            menu_item(&menu, "Copy Message").1,
            CommitAction::CopyMessage(message) if message == "Other\n\nbody"
        ));
        assert!(matches!(
            menu_item(&menu, "Copy ID").1,
            CommitAction::CopyId(hash) if hash == other
        ));
        let head_menu = commit_menu(&app, 0);
        assert!(!menu_item(&head_menu, "Merge…").0);
        assert!(!menu_item(&head_menu, "Rebase…").0);
        assert!(!menu_item(&head_menu, "Cherry-Pick").0);
        assert!(!menu_item(&head_menu, "Revert").0);
        assert!(menu_item(&head_menu, "Push").0);
        assert!(menu_item(&head_menu, "Reset…").0);
        assert!(menu_item(&head_menu, "Copy ID").0);
    }

    #[test]
    fn journal_context_menu_lists_commit_commands_and_copies_the_id() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            let ctx = Context::default();
            install_fonts(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.workspace.history.commits = crate::mock_data::commits();
            let hash = app.workspace.history.commits[0].hash.clone();
            let subject = app.workspace.history.commits[0].subject().to_owned();
            let render = |app: &mut SannyGitApp, events| {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            Pos2::ZERO,
                            Vec2::new(1100.0, 700.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| rows(ui, app, false),
                );
                output.textures_delta.clear();
                output
            };
            let position = |output: &egui::FullOutput, label: &str| {
                output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.job.text == label => {
                            Some(text.pos + text.galley.size() / 2.0)
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("Missing {label} in {theme:?}"))
            };
            for _ in 0..3 {
                render(&mut app, vec![]);
            }
            let output = render(&mut app, vec![]);
            let pointer = position(&output, &subject);
            for pressed in [true, false] {
                render(
                    &mut app,
                    vec![
                        Event::PointerMoved(pointer),
                        Event::PointerButton {
                            pos: pointer,
                            button: PointerButton::Secondary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
            for _ in 0..3 {
                render(&mut app, vec![]);
            }
            let output = render(&mut app, vec![]);
            for item in [
                "Log",
                "Merge…",
                "Rebase…",
                "Cherry-Pick",
                "Revert",
                "Reset…",
                "Reset Advanced…",
                "Push",
                "Copy Message",
                "Copy ID",
            ] {
                position(&output, item);
            }
            let copy_at = position(&output, "Copy ID");
            render(&mut app, vec![Event::PointerMoved(copy_at)]);
            let mut copied = false;
            for pressed in [true, false] {
                let output = render(
                    &mut app,
                    vec![Event::PointerButton {
                        pos: copy_at,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    }],
                );
                copied |= output.platform_output.commands.iter().any(|command| {
                    matches!(command, egui::OutputCommand::CopyText(text) if text == &hash)
                });
            }
            assert!(copied, "Copy ID did not copy {hash} in {theme:?}");
            assert_eq!(
                app.workspace.history.selected_commit.as_deref(),
                Some(hash.as_str())
            );
        }
    }

    #[test]
    fn commit_columns_resize_and_keep_their_widths() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            let ctx = Context::default();
            install_fonts(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.workspace.history.commits = crate::mock_data::commits();
            let render = |app: &mut SannyGitApp, events| {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 420.0))),
                        events,
                        ..Default::default()
                    },
                    |ui| rows(ui, app, false),
                );
                output.textures_delta.clear();
                output
            };
            let header_x = |output: &egui::FullOutput, label: &str| {
                output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.job.text == label => {
                            Some(text.pos.x)
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("Missing {label} header in {theme:?}"))
            };
            let separator = |output: &egui::FullOutput, left_of: f32| {
                output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::LineSegment { points, .. }
                            if (points[0].x - points[1].x).abs() < 0.1
                                && points[0].x < left_of
                                && left_of - points[0].x < 24.0 =>
                        {
                            Some((points[0] + points[1].to_vec2()) * 0.5)
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("Missing separator left of {left_of} in {theme:?}"))
            };
            let drag = |app: &mut SannyGitApp, from: Pos2, delta: f32| {
                render(app, vec![Event::PointerMoved(from)]);
                render(
                    app,
                    vec![Event::PointerButton {
                        pos: from,
                        button: PointerButton::Primary,
                        pressed: true,
                        modifiers: Modifiers::NONE,
                    }],
                );
                let moved = from + Vec2::new(delta, 0.0);
                for _ in 0..3 {
                    render(app, vec![Event::PointerMoved(moved)]);
                }
                render(
                    app,
                    vec![Event::PointerButton {
                        pos: moved,
                        button: PointerButton::Primary,
                        pressed: false,
                        modifiers: Modifiers::NONE,
                    }],
                );
            };
            for _ in 0..3 {
                render(&mut app, vec![]);
            }
            let output = render(&mut app, vec![]);
            let author = header_x(&output, "Author");
            let date = header_x(&output, "Date");
            let hash = header_x(&output, "Hash");
            let author_separator = separator(&output, date);

            // Dragging the Author/Date divider moves the boundary right:
            // Author keeps its label position, Date moves right, Hash stays.
            drag(&mut app, author_separator, 24.0);
            let output = render(&mut app, vec![]);
            assert!((header_x(&output, "Author") - author).abs() < 1.0);
            assert!(header_x(&output, "Date") > date + 12.0);
            assert!((header_x(&output, "Hash") - hash).abs() < 1.0);

            // Dragging the Date/Hash divider moves Hash right and keeps Date.
            let output = render(&mut app, vec![]);
            let date_before = header_x(&output, "Date");
            let hash_before = header_x(&output, "Hash");
            let date_separator = separator(&output, hash_before);
            drag(&mut app, date_separator, 24.0);
            let output = render(&mut app, vec![]);
            assert!((header_x(&output, "Date") - date_before).abs() < 1.0);
            assert!(header_x(&output, "Hash") > hash_before + 12.0);

            // Dragging the Message/Author divider resizes Author against the
            // flexible Message column.
            let output = render(&mut app, vec![]);
            let author_before = header_x(&output, "Author");
            let date_before = header_x(&output, "Date");
            let message_separator = separator(&output, author_before);
            drag(&mut app, message_separator, 20.0);
            let output = render(&mut app, vec![]);
            assert!(header_x(&output, "Author") > author_before + 8.0);
            assert!((header_x(&output, "Date") - date_before).abs() < 1.0);

            // Widths persist across renders and commit changes.
            let expected = (
                header_x(&output, "Author"),
                header_x(&output, "Date"),
                header_x(&output, "Hash"),
            );
            app.workspace.history.selected_commit =
                Some(app.workspace.history.commits[1].hash.clone());
            for _ in 0..3 {
                let output = render(&mut app, vec![]);
                assert_eq!(
                    (
                        header_x(&output, "Author"),
                        header_x(&output, "Date"),
                        header_x(&output, "Hash"),
                    ),
                    expected
                );
            }
        }
    }
}
