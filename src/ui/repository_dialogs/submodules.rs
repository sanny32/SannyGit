use crate::{
    app::SannyGitApp,
    menu::MenuAction,
    submodules::{Submodule, SubmoduleStatus},
    theme::{Palette, CONTROL_HEIGHT},
    ui::controls::{
        dialog_style::{self as style, DialogResponse},
        popup_menu, table_header_splitter, table_resize_style,
        tooltips::TooltipResponse,
        TABLE_CELL_PADDING,
    },
};
use eframe::egui::{self, Align, Button, Frame, Label, Layout, Rect, RichText, Sense, Ui, Vec2};
use egui_extras::{Column, TableBuilder};

const DIALOG_WIDTH: f32 = 680.0;
const SECTION_MARGIN_X: i8 = 14;
const TABLE_WIDTH: f32 = DIALOG_WIDTH - (SECTION_MARGIN_X as f32) * 2.0 - 2.0;
const HEADER_HEIGHT: f32 = 24.0;
const ROW_HEIGHT: f32 = 22.0;
const BODY_HEIGHT: f32 = 160.0;
const TABLE_HEIGHT: f32 = HEADER_HEIGHT + BODY_HEIGHT;
const COLUMN_SPACING: f32 = 4.0;
const DEFAULT_COLUMNS: [f32; 4] = [130.0, 88.0, 156.0, 74.0];
const COLUMN_RANGES: [(f32, f32); 4] =
    [(90.0, 300.0), (76.0, 160.0), (110.0, 300.0), (64.0, 120.0)];
const MIN_URL_WIDTH: f32 = 120.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum RowAction {
    Open,
    Command(MenuAction),
}

struct TableOutcome {
    selected: Option<String>,
    open: bool,
    action: Option<MenuAction>,
}

pub(super) fn submodules_dialog(ctx: &egui::Context, app: &mut SannyGitApp) {
    if app.manager.submodule_form.action.is_some() {
        super::submodule_forms::show(ctx, app);
        return;
    }
    let palette = app.palette();
    let busy = app.busy();
    let popup_was_open = egui::Popup::is_any_open(ctx);
    let mut table_outcome = TableOutcome {
        selected: None,
        open: false,
        action: None,
    };
    let mut button_open = false;
    let mut button_action = None;
    let mut close = false;

    let response = style::modal(ctx, palette, "repository.submodules").show(ctx, |ui| {
        ui.set_width(DIALOG_WIDTH);
        style::setup(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        style::header(
            ui,
            palette,
            "Submodules",
            "Select a submodule, then choose an operation.",
        );
        style::section(
            ui,
            palette.header,
            egui::Margin::symmetric(SECTION_MARGIN_X, 10),
            |ui| {
            table_outcome = submodule_table(ui, app, palette, busy);
            let selected_now = table_outcome
                .selected
                .as_deref()
                .or(app.manager.selected_submodule.as_deref())
                .is_some();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.spacing_mut().button_padding = Vec2::new(10.0, 4.0);
                let open_help = if busy {
                    "Wait for the current operation to finish."
                } else {
                    "Select a submodule first"
                };
                if ui
                    .add_enabled(!busy && selected_now, action_button("Open"))
                    .disabled_help_text(crate::i18n::tr_msg(open_help))
                    .clicked()
                {
                    button_open = true;
                }
                for (label, command) in [
                    ("Add…", MenuAction::SubmoduleAdd),
                    ("Initialize…", MenuAction::SubmoduleInitialize),
                    ("Synchronize…", MenuAction::SubmoduleSynchronize),
                ] {
                    if ui
                        .add_enabled(app.menu_action_enabled(command), action_button(label))
                        .clicked()
                    {
                        button_action = Some(command);
                    }
                }
                let more_enabled = app.menu_action_enabled(MenuAction::Submodules);
                if let Some(command) = popup_menu::labeled_button(
                    ui,
                    palette,
                    "More",
                    more_enabled,
                    Vec2::new(0.0, CONTROL_HEIGHT),
                    busy.then_some("Wait for the current operation to finish."),
                    || more_menu(app),
                ) {
                    button_action = Some(command);
                }
            });
            ui.label(
                RichText::new(crate::i18n::tr_msg(
                    "Fetch and Pull do not recurse into submodules. Use Update to check out recorded commits; open a submodule to fetch or pull its branch.",
                ))
                .color(palette.muted),
            );
        });
        style::section(ui, palette.header, egui::Margin::symmetric(14, 10), |ui| {
            style::button_row(ui, |ui| {
                close = ui
                    .add_enabled(!busy, style::button("Close"))
                    .dialog_cancel();
            });
        });
    });

    if let Some(path) = table_outcome.selected {
        app.manager.selected_submodule = Some(path);
    }
    let open = button_open || table_outcome.open;
    let action = button_action.or(table_outcome.action);
    if open {
        if let (Some(root), Some(path)) = (
            app.repository_list
                .repositories
                .get(app.repository_list.selected_repository),
            app.manager.selected_submodule.as_deref(),
        ) {
            let path = std::path::Path::new(&root.path)
                .join(path)
                .to_string_lossy()
                .into_owned();
            app.run_repository_job(crate::app::RepositoryJob::AddOrCreate {
                path,
                group: app.manager.preferences.selected_group.clone(),
            });
        }
    } else if !busy && (close || (!popup_was_open && response.should_close())) {
        app.manager.dialog = None;
    } else if let Some(action) = action {
        app.open_submodule_form(action);
    }
}

fn submodule_table(ui: &mut Ui, app: &SannyGitApp, palette: Palette, busy: bool) -> TableOutcome {
    let mut outcome = TableOutcome {
        selected: None,
        open: false,
        action: None,
    };
    let table_width = TABLE_WIDTH;
    Frame::new()
        .fill(ui.visuals().text_edit_bg_color())
        .stroke((1.0, palette.border))
        .inner_margin(0)
        .show(ui, |ui| {
            let (table_rect, _) =
                ui.allocate_exact_size(Vec2::new(table_width, TABLE_HEIGHT), Sense::hover());
            ui.scope_builder(egui::UiBuilder::new().max_rect(table_rect), |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(COLUMN_SPACING, 0.0);
                let header_rect =
                    Rect::from_min_size(table_rect.min, Vec2::new(table_width, HEADER_HEIGHT));
                let mut table_clip = ui.clip_rect();
                table_clip.min.x = table_clip.min.x.max(header_rect.left());
                table_clip.max.x = table_clip.max.x.min(header_rect.right());
                ui.shrink_clip_rect(table_clip);
                ui.painter().rect_filled(header_rect, 0.0, palette.header);
                table_resize_style(ui);

                let columns_id = egui::Id::unique("submodules.table.columns.v1");
                let mut columns = ui
                    .data_mut(|data| data.get_persisted::<[f32; 4]>(columns_id))
                    .unwrap_or(DEFAULT_COLUMNS);
                let mut separator_xs = Vec::with_capacity(4);
                TableBuilder::new(ui)
                    .id_salt("submodules.table.v2")
                    .vscroll(true)
                    .auto_shrink([false, false])
                    .resizable(false)
                    .striped(true)
                    .sense(Sense::click())
                    .cell_layout(Layout::left_to_right(Align::Center))
                    .column(Column::exact(columns[0]).clip(true))
                    .column(Column::exact(columns[1]).clip(true))
                    .column(Column::exact(columns[2]).clip(true))
                    .column(Column::exact(columns[3]).clip(true))
                    .column(Column::remainder().at_least(MIN_URL_WIDTH).clip(true))
                    .min_scrolled_height(BODY_HEIGHT)
                    .max_scroll_height(BODY_HEIGHT)
                    .header(HEADER_HEIGHT, |mut header| {
                        let titles = ["Path", "Status", "Branch / State", "Commit", "URL"];
                        for (index, title) in titles.iter().enumerate() {
                            header.col(|ui| {
                                ui.add_space(TABLE_CELL_PADDING);
                                let label = crate::i18n::tr_msg(title);
                                ui.add(Label::new(&label).truncate().selectable(false))
                                    .help_text(label);
                                if index + 1 < titles.len() {
                                    separator_xs.push(ui.max_rect().right() + COLUMN_SPACING * 0.5);
                                }
                            });
                        }
                    })
                    .body(|mut body| {
                        let body_ui = body.ui_mut();
                        body_ui.style_mut().interaction.selectable_labels = false;
                        if !app.manager.submodules_loaded || app.manager.submodules.is_empty() {
                            let message = if !app.manager.submodules_loaded {
                                crate::i18n::tr_msg("Loading submodules…")
                            } else {
                                crate::i18n::tr_msg("No submodules registered in this repository.")
                            };
                            body_ui.allocate_ui_with_layout(
                                Vec2::new(table_width, BODY_HEIGHT),
                                Layout::centered_and_justified(egui::Direction::TopDown),
                                |ui| {
                                    ui.add(
                                        Label::new(RichText::new(message).color(palette.muted))
                                            .wrap()
                                            .selectable(false),
                                    );
                                },
                            );
                        } else {
                            body.rows(ROW_HEIGHT, app.manager.submodules.len(), |mut row| {
                                let entry = &app.manager.submodules[row.index()];
                                row.set_selected(
                                    app.manager.selected_submodule.as_deref()
                                        == Some(entry.path.as_str()),
                                );
                                row.col(|ui| {
                                    cell_label(ui, RichText::new(&entry.path).color(palette.text));
                                });
                                row.col(|ui| {
                                    cell_label(
                                        ui,
                                        RichText::new(crate::i18n::tr_msg(entry.status.label()))
                                            .color(status_color(entry.status, palette)),
                                    );
                                });
                                row.col(|ui| {
                                    let (text, color) = match format_branch_state(entry) {
                                        Some(state) => (state, palette.text),
                                        None => ("—".to_owned(), palette.muted),
                                    };
                                    cell_label(ui, RichText::new(text).color(color));
                                });
                                row.col(|ui| {
                                    cell_label(
                                        ui,
                                        RichText::new(entry.short_commit())
                                            .monospace()
                                            .color(palette.muted),
                                    );
                                });
                                row.col(|ui| {
                                    let url = entry
                                        .url
                                        .as_deref()
                                        .map(str::trim)
                                        .filter(|value| !value.is_empty())
                                        .unwrap_or("—");
                                    cell_label(ui, RichText::new(url).color(palette.muted));
                                });
                                let response = row.response();
                                if response.clicked() || response.secondary_clicked() {
                                    outcome.selected = Some(entry.path.clone());
                                }
                                if response.double_clicked() && !busy {
                                    outcome.selected = Some(entry.path.clone());
                                    outcome.open = true;
                                }
                                if let Some(row_action) =
                                    popup_menu::context(&response, palette, || row_menu(app, busy))
                                {
                                    outcome.selected = Some(entry.path.clone());
                                    match row_action {
                                        RowAction::Open => outcome.open = true,
                                        RowAction::Command(command) => {
                                            outcome.action = Some(command)
                                        }
                                    }
                                }
                                response.help_text(row_tooltip(entry));
                            });
                        }
                    });

                crate::ui::header_separator(ui, header_rect, palette);
                let mut resized = false;
                for (index, x) in separator_xs.into_iter().enumerate() {
                    if let Some(delta) = table_header_splitter(
                        ui,
                        ("submodules.table.resize", index),
                        x,
                        header_rect,
                        palette,
                    ) {
                        let others: f32 = columns
                            .iter()
                            .enumerate()
                            .filter(|&(i, _)| i != index)
                            .map(|(_, width)| *width)
                            .sum();
                        let (min_width, max_bound) = COLUMN_RANGES[index];
                        let max_width =
                            (table_width - COLUMN_SPACING * 4.0 - MIN_URL_WIDTH - others)
                                .min(max_bound)
                                .max(min_width);
                        columns[index] = (columns[index] + delta).clamp(min_width, max_width);
                        resized = true;
                    }
                }
                if resized {
                    ui.data_mut(|data| data.insert_persisted(columns_id, columns));
                }
            });
        });
    outcome
}

fn action_button(label: &str) -> Button<'static> {
    Button::new(crate::i18n::tr_msg(label)).min_size(Vec2::new(0.0, CONTROL_HEIGHT))
}

fn cell_label(ui: &mut Ui, text: RichText) {
    ui.add_space(TABLE_CELL_PADDING);
    ui.add(
        Label::new(text)
            .truncate()
            .selectable(false)
            .show_tooltip_when_elided(false),
    );
}

fn status_color(status: SubmoduleStatus, palette: Palette) -> egui::Color32 {
    match status {
        SubmoduleStatus::Clean => palette.text,
        SubmoduleStatus::Uninitialized => palette.muted,
        SubmoduleStatus::Modified => palette.modified,
        SubmoduleStatus::MergeConflict => palette.removed_text,
    }
}

pub(super) fn format_branch_state(entry: &Submodule) -> Option<String> {
    let branch = entry
        .branch
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let describe = entry
        .describe
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    match (branch, describe) {
        (Some(branch), Some(describe)) => {
            if describe == branch || describe.strip_prefix("heads/") == Some(branch) {
                Some(branch.to_owned())
            } else {
                Some(format!("{branch} · {describe}"))
            }
        }
        (Some(branch), None) => Some(branch.to_owned()),
        (None, Some(describe)) => Some(describe.to_owned()),
        (None, None) => None,
    }
}

fn row_tooltip(entry: &Submodule) -> String {
    let mut lines = vec![
        entry.path.clone(),
        crate::i18n::tr_args(
            "Status: %{status}",
            &[("status", &crate::i18n::tr_msg(entry.status.label()))],
        ),
    ];
    if let Some(state) = format_branch_state(entry) {
        lines.push(crate::i18n::tr_args(
            "Branch / State: %{state}",
            &[("state", &state)],
        ));
    }
    if !entry.commit.is_empty() {
        lines.push(crate::i18n::tr_args(
            "Commit: %{commit}",
            &[("commit", entry.commit.as_str())],
        ));
    }
    if let Some(url) = entry
        .url
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        lines.push(crate::i18n::tr_args("URL: %{url}", &[("url", url)]));
    }
    lines.join("\n")
}

pub(super) fn more_menu(app: &SannyGitApp) -> Vec<popup_menu::Entry<MenuAction>> {
    use popup_menu::Entry as E;
    let need_selection = "Select a submodule first";
    vec![
        E::item(
            "Reset…",
            app.menu_action_enabled(MenuAction::SubmoduleReset),
            MenuAction::SubmoduleReset,
        )
        .help(need_selection),
        E::Separator,
        E::item(
            "Deactivate…",
            app.menu_action_enabled(MenuAction::SubmoduleDeactivate),
            MenuAction::SubmoduleDeactivate,
        )
        .help(need_selection),
        E::item(
            "Deinit…",
            app.menu_action_enabled(MenuAction::SubmoduleDeinit),
            MenuAction::SubmoduleDeinit,
        )
        .help(need_selection),
        E::item(
            "Unregister…",
            app.menu_action_enabled(MenuAction::SubmoduleUnregister),
            MenuAction::SubmoduleUnregister,
        )
        .help(need_selection),
    ]
}

fn row_menu(app: &SannyGitApp, busy: bool) -> Vec<popup_menu::Entry<RowAction>> {
    use popup_menu::Entry as E;
    let repo_ready = app.menu_action_enabled(MenuAction::Submodules);
    vec![
        E::item("Open", !busy, RowAction::Open),
        E::Separator,
        E::item(
            "Initialize…",
            app.menu_action_enabled(MenuAction::SubmoduleInitialize),
            RowAction::Command(MenuAction::SubmoduleInitialize),
        ),
        E::item(
            "Synchronize…",
            app.menu_action_enabled(MenuAction::SubmoduleSynchronize),
            RowAction::Command(MenuAction::SubmoduleSynchronize),
        ),
        E::item(
            "Reset…",
            repo_ready,
            RowAction::Command(MenuAction::SubmoduleReset),
        ),
        E::Separator,
        E::item(
            "Deactivate…",
            repo_ready,
            RowAction::Command(MenuAction::SubmoduleDeactivate),
        ),
        E::item(
            "Deinit…",
            repo_ready,
            RowAction::Command(MenuAction::SubmoduleDeinit),
        ),
        E::item(
            "Unregister…",
            repo_ready,
            RowAction::Command(MenuAction::SubmoduleUnregister),
        ),
    ]
}
