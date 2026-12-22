use super::rows::{index_checkbox, set_scope, toggle_collapsed, ui_line};
use crate::{
    app::SannyGitApp,
    models::ChangeKind,
    preferences::ChangesScope,
    theme::Palette,
    ui::controls::{
        icons::{self, Icon},
        tooltips::TooltipResponse,
    },
};
use eframe::egui::{Id, Rect, Ui, Vec2};
use egui_extras::TableRow;

pub(super) struct DirectoryCheckboxState {
    pub checked: bool,
    pub indeterminate: bool,
    pub toggle_staged: bool,
    pub toggleable: Vec<usize>,
    pub all_conflicted: bool,
}

pub(super) fn checkbox_state(
    app: &SannyGitApp,
    files: &[usize],
    scope: ChangesScope,
) -> DirectoryCheckboxState {
    let non_conflicted: Vec<usize> = files
        .iter()
        .copied()
        .filter(|&index| {
            app.workspace
                .changes
                .get(index)
                .is_some_and(|change| change.kind != ChangeKind::Conflicted)
        })
        .collect();
    let all_conflicted = !files.is_empty() && non_conflicted.is_empty();
    let checked_count = non_conflicted
        .iter()
        .filter(|&&index| match scope {
            ChangesScope::All => app.workspace.changes[index].staged,
            ChangesScope::Staged => true,
            ChangesScope::Unstaged => false,
        })
        .count();
    let checked = !non_conflicted.is_empty() && checked_count == non_conflicted.len();
    let indeterminate = checked_count > 0 && checked_count < non_conflicted.len();
    let toggle_staged = !checked;
    let toggleable = non_conflicted
        .into_iter()
        .filter(|&index| app.staging_allowed(index, toggle_staged))
        .collect();
    DirectoryCheckboxState {
        checked,
        indeterminate,
        toggle_staged,
        toggleable,
        all_conflicted,
    }
}

pub(super) struct DirectoryRowOptions<'a> {
    pub key: &'a str,
    pub label: &'a str,
    pub files: &'a [usize],
    pub scope: ChangesScope,
    pub expanded: bool,
    pub operations_enabled: bool,
    pub row_height: f32,
    pub table_clip: Rect,
    pub collapsed_id: Id,
    pub list_region_id: Id,
    pub click_id: Id,
    pub frame: u64,
    pub palette: Palette,
}

pub(super) fn show(
    mut row: TableRow<'_, '_>,
    app: &mut SannyGitApp,
    options: DirectoryRowOptions<'_>,
    click_handled: &mut bool,
) -> Option<(Vec<usize>, bool)> {
    let DirectoryRowOptions {
        key,
        label,
        files,
        scope,
        expanded,
        operations_enabled,
        row_height,
        table_clip,
        collapsed_id,
        list_region_id,
        click_id,
        frame,
        palette,
    } = options;
    row.set_selected(false);
    let mut row_rect = Rect::NOTHING;
    let mut index_left = 0.0;
    let mut file_right = 0.0;
    let mut checkbox_clicked = false;
    let mut staging_request = None;

    row.col(|ui| {
        row_rect = ui.max_rect();
        index_left = row_rect.left();
        if files.is_empty() {
            return;
        }
        ui.spacing_mut().interact_size.y = row_height;
        let state = checkbox_state(app, files, scope);
        let can_toggle = !state.toggleable.is_empty();
        let mut checked = state.checked;
        let count_text = state.toggleable.len().to_string();
        let tooltip = if state.all_conflicted {
            crate::i18n::tr_msg("Double-click the file to open Conflict Solver")
        } else if !operations_enabled {
            crate::i18n::tr_msg("Wait for the current operation or refresh the repository")
        } else if !can_toggle && state.checked && app.workspace.merging {
            crate::i18n::tr_msg("Use Discard to restore the pre-merge version of this file")
        } else if can_toggle {
            let key = if state.toggle_staged {
                "Stage files in %{folder} (%{count})"
            } else {
                "Unstage files in %{folder} (%{count})"
            };
            crate::i18n::tr_args(key, &[("folder", label), ("count", &count_text)])
        } else {
            String::new()
        };
        let checkbox_center_x = index_left + 25.0;
        let mut response = index_checkbox(
            ui,
            row_rect,
            checkbox_center_x,
            can_toggle,
            &mut checked,
            state.indeterminate,
        );
        if !tooltip.is_empty() {
            response = response.help_text(&tooltip).disabled_help_text(&tooltip);
        }
        checkbox_clicked = response.clicked() || response.changed();
        if response.changed() && !*click_handled {
            staging_request = Some((state.toggleable, state.toggle_staged));
            response
                .ctx
                .data_mut(|data| data.insert_temp(click_id, frame));
            *click_handled = true;
        }
    });
    row.col(|ui| {
        file_right = ui.max_rect().right();
        row_rect = row_rect.union(ui.max_rect());
    });
    let mut chevron = Rect::NOTHING;
    row.col(|ui| {
        row_rect = row_rect.union(ui.max_rect());
        chevron = paint_directory_header(
            ui, row_rect, index_left, file_right, table_clip, label, expanded, palette,
        );
    });
    let response = row.response();
    ui_line(&response, row_rect, table_clip, palette);
    let chevron_hit = Rect::from_min_max(
        eframe::egui::pos2(row_rect.left(), row_rect.top()),
        eframe::egui::pos2(chevron.right() + 2.0, row_rect.bottom()),
    );
    if response.clicked() && !*click_handled && !checkbox_clicked {
        let toggle = response
            .interact_pointer_pos()
            .is_some_and(|pos| chevron_hit.contains(pos));
        if toggle || files.is_empty() {
            toggle_collapsed(&response.ctx, collapsed_id, key);
        } else {
            app.clear_submodule_file_selection();
            app.workspace.selection.paths = files
                .iter()
                .map(|&index| app.workspace.changes[index].path.clone())
                .collect();
            app.diff_closed = false;
            app.workspace.selection.active = files.first().copied().unwrap_or(usize::MAX);
            app.workspace.selection.anchor = app
                .workspace
                .changes
                .get(app.workspace.selection.active)
                .map(|change| change.path.clone());
            set_scope(app, scope);
            app.workspace.clear_diff_selection();
            response.ctx.memory_mut(|memory| {
                memory.request_focus(list_region_id);
            });
        }
        response
            .ctx
            .data_mut(|data| data.insert_temp(click_id, frame));
        *click_handled = true;
    }
    staging_request
}

/// Paint the directory chevron at the left edge, then folder icon and label after the checkbox.
///
/// Table cells clip to their own column, so this paints on the row layer instead.
#[allow(clippy::too_many_arguments)]
fn paint_directory_header(
    ui: &Ui,
    row: Rect,
    index_left: f32,
    file_right: f32,
    clip: Rect,
    label: &str,
    expanded: bool,
    palette: Palette,
) -> Rect {
    let painter = ui.ctx().layer_painter(ui.layer_id()).with_clip_rect(clip);
    let icon = 14.0;
    let center_y = row.center().y;
    let chevron = Rect::from_center_size(
        eframe::egui::pos2(index_left + 2.0 + icon * 0.5, center_y),
        Vec2::splat(icon),
    );
    if ui.input(|input| {
        input
            .pointer
            .hover_pos()
            .is_some_and(|pos| chevron.expand(2.0).contains(pos))
    }) {
        painter.rect_filled(chevron.expand(2.0), 3.0, palette.hover);
    }
    let angle = if expanded {
        0.0
    } else {
        -std::f32::consts::FRAC_PI_2
    };
    icons::paint_at(ui, &painter, Icon::Chevron, palette.text, chevron, angle);
    let folder = Rect::from_center_size(
        eframe::egui::pos2(index_left + 40.0 + 8.0, center_y),
        Vec2::splat(16.0),
    );
    icons::paint_at(ui, &painter, Icon::Folder, palette.muted, folder, 0.0);
    let text_x = folder.right() + 4.0;
    let mut job = eframe::egui::text::LayoutJob {
        wrap: eframe::egui::text::TextWrapping::truncate_at_width((file_right - text_x).max(1.0)),
        ..Default::default()
    };
    job.append(
        label,
        0.0,
        eframe::egui::TextFormat {
            font_id: eframe::egui::TextStyle::Heading.resolve(ui.style()),
            color: palette.text,
            ..Default::default()
        },
    );
    let galley = painter.layout_job(job);
    painter.galley(
        eframe::egui::pos2(text_x, center_y - galley.size().y * 0.5),
        galley,
        palette.text,
    );
    chevron
}
