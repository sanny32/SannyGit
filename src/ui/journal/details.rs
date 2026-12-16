use super::{
    commit_files::{files, metadata},
    history_viewport, rows,
};
use crate::{
    app::SannyGitApp,
    models::{HistoryEdge, RefKind},
    theme::Palette,
    ui::controls::tooltips::TooltipResponse,
};
use eframe::egui::{
    self, CentralPanel, Frame, Label, Margin, Panel, RichText, Sense, Ui, Vec2, ViewportCommand,
    Window,
};
pub(super) fn graph(
    ui: &mut Ui,
    app: &SannyGitApp,
    index: usize,
    connected: bool,
    palette: Palette,
) {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), Sense::hover());
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    // Appending older branches must not move already visible graph nodes.
    let step = 14.0;
    let help = if !connected {
        Some(crate::i18n::tr_msg(
            "Graph connections are hidden while filtering",
        ))
    } else if app.workspace.history.history_max_lane as f32 * step + 12.0 > rect.width() {
        Some(crate::i18n::tr_msg("Additional graph lanes are outside the column. Drag the graph column separator to widen it, or open Commit details to inspect all parents."))
    } else {
        None
    };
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
    if let Some(text) = help {
        response.help_text(text);
    }
}

pub(super) fn branch_badges(ui: &mut Ui, app: &SannyGitApp, hash: &str) {
    if !app.settings.preferences.journal_show_branch_labels {
        return;
    }
    let labels = commit_labels(app, hash);
    let font = eframe::egui::FontId::proportional(11.0);
    for label in labels {
        let galley = ui.painter().layout_no_wrap(
            label.name.clone(),
            font.clone(),
            eframe::egui::Color32::WHITE,
        );
        let width = galley.size().x + 10.0;
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 16.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, eframe::egui::CornerRadius::same(3), label.fill);
        ui.painter().galley(
            eframe::egui::pos2(rect.left() + 5.0, rect.center().y - galley.size().y * 0.5),
            galley,
            eframe::egui::Color32::WHITE,
        );
        response.help_text(label.tip);
    }
}

struct BranchBadge {
    name: String,
    tip: String,
    fill: eframe::egui::Color32,
}

fn commit_labels(app: &SannyGitApp, hash: &str) -> Vec<BranchBadge> {
    let mut labels: Vec<(u8, BranchBadge)> = app
        .branches
        .entries
        .iter()
        .filter(|entry| entry.hash == hash)
        .map(|entry| {
            (
                match entry.kind {
                    RefKind::Remote => 0,
                    RefKind::Local if entry.current => 1,
                    RefKind::Local => 2,
                    RefKind::Tag => 3,
                },
                BranchBadge {
                    name: entry.name.clone(),
                    tip: entry.full_name.clone(),
                    fill: badge_fill(entry.kind, app.palette()),
                },
            )
        })
        .collect();
    if labels.is_empty() && app.branches.head_commit == hash {
        labels.push((
            1,
            BranchBadge {
                name: "HEAD".to_owned(),
                tip: "HEAD".to_owned(),
                fill: app.palette().accent,
            },
        ));
    }
    labels.sort_by(|left, right| {
        left.0
            .cmp(&right.0)
            .then_with(|| left.1.name.cmp(&right.1.name))
    });
    labels.into_iter().map(|(_, badge)| badge).collect()
}

fn badge_fill(kind: RefKind, palette: Palette) -> eframe::egui::Color32 {
    match kind {
        RefKind::Remote => eframe::egui::Color32::from_rgb(32, 145, 78),
        RefKind::Local => palette.accent,
        RefKind::Tag => eframe::egui::Color32::from_rgb(176, 98, 18),
    }
}

pub(super) fn details(ui: &mut Ui, app: &mut SannyGitApp) {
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
    ctx.show_viewport_immediate(history_viewport(&ctx), builder, |ui, _class| {
        if ui.input(|input| input.viewport().close_requested()) {
            // The backend clears this viewport after the callback. Paint the
            // theme color, but leave the window up so the owner is not uncovered
            // before its own frame is presented.
            crate::theme::paint_native_background(ui, app.palette());
            #[cfg(target_os = "windows")]
            crate::native_window::cancel_first_presentation(ui.ctx());
            if app
                .dialogs
                .edit_message
                .as_ref()
                .is_some_and(|dialog| dialog.visible && dialog.viewport == ui.ctx().viewport_id())
            {
                app.dialogs.edit_message = None;
            }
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
        crate::ui::edit_message::show(ui.ctx(), app);
        crate::ui::edit_author::show(ui.ctx(), app);
        crate::ui::interactive_rebase::show(ui.ctx(), app);
        crate::ui::show_errors(ui, app);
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

pub(super) fn history_position(
    outer: egui::Rect,
    inner: Option<egui::Rect>,
    size: Vec2,
) -> egui::Pos2 {
    let decorations = inner.map_or(Vec2::ZERO, |inner| {
        (outer.size() - inner.size()).max(Vec2::ZERO)
    });
    outer.center() - (size + decorations) / 2.0
}

pub(in crate::ui) fn history_contents(ui: &mut Ui, app: &mut SannyGitApp) {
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
    let panel_frame = || crate::ui::panel_frame(palette).corner_radius(0);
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
            crate::ui::controls::dialog_style::header(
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
            crate::ui::header(ui, 28.0, palette, |ui| {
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
                    crate::ui::diff_view::render_side_by_side(ui, preview, palette, &id);
                } else {
                    crate::ui::diff_view::render_preview(ui, preview, palette, &id);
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
                    crate::ui::header(ui, 28.0, palette, |ui| {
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
