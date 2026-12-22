use super::{
    change_style,
    geometry::{draft_scroll_offset, pane_scroll_height, result_row, PaneViewport},
    overlays::{
        collect_and_interact_inner_changes, collect_draft_overlays, collect_find_shapes,
        paint_whitespace, row_has_find_match, row_has_inner_changes,
    },
    pane_change, text_position, PaneEvent,
};
use crate::{
    app::conflict::{Dialog, FindState, Layout, PaneCaret},
    conflict::Comparison,
    theme::Palette,
    ui::conflict::{navigation::selected_range, working_tree_menu},
};
use eframe::egui::{self, Frame, Margin, RichText, ScrollArea, TextEdit, Ui};
pub(super) fn pane(
    ui: &mut Ui,
    dialog: &mut Dialog,
    palette: Palette,
    column: usize,
    height: f32,
    offset: f32,
    row_height: f32,
) -> PaneEvent {
    let width = ui.available_width();
    let mut event = PaneEvent::default();
    let result = if dialog.show_base {
        "Common Base"
    } else {
        "Working Tree"
    };
    let title = crate::i18n::tr_msg(["Ours", "Theirs", result][column]);
    let header = crate::ui::comparison_style::pane_header(ui, palette, &title);
    if column == 2 && !dialog.show_base {
        working_tree_menu(ui, dialog, header);
    }
    let Some(original) = &dialog.comparison else {
        return event;
    };
    let area_height = pane_scroll_height(height);
    if column == 2 {
        if let (Some(draft), Some(comparison)) = (&mut dialog.draft, &dialog.draft_comparison) {
            let start = dialog.manual_edit_start.take();
            let draft_offset = draft_scroll_offset(
                comparison,
                dialog.draft_navigation_offset.unwrap_or(offset),
                row_height,
            );
            let scrolled = ScrollArea::both()
                .id_salt("conflict.manual")
                .auto_shrink([false; 2])
                .max_height(area_height)
                .vertical_scroll_offset(draft_offset)
                .show(ui, |ui| {
                    let background = ui.painter().add(egui::Shape::Noop);
                    let editor_id = ui.make_persistent_id("conflict.manual.editor");
                    if let Some(character) = start {
                        let mut state = if dialog.manual_cursor.is_some() {
                            egui::text_edit::TextEditState::load(ui.ctx(), editor_id)
                                .unwrap_or_default()
                        } else {
                            egui::text_edit::TextEditState::default()
                        };
                        state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::one(
                                egui::text::CCursor::new(character),
                            )));
                        state.store(ui.ctx(), editor_id);
                        ui.memory_mut(|memory| memory.request_focus(editor_id));
                    }
                    let mut layout_text = |ui: &Ui, text: &dyn egui::TextBuffer, _width| {
                        let mut job = egui::text::LayoutJob::simple(
                            text.as_str().to_owned(),
                            egui::TextStyle::Monospace.resolve(ui.style()),
                            palette.text,
                            f32::INFINITY,
                        );
                        job.keep_trailing_whitespace = true;
                        for section in &mut job.sections {
                            section.format.line_height = Some(row_height);
                        }
                        ui.fonts_mut(|fonts| fonts.layout_job(job))
                    };
                    let output = TextEdit::multiline(draft)
                        .id(editor_id)
                        .background_color(egui::Color32::TRANSPARENT)
                        .margin(Margin {
                            left: 54,
                            right: 4,
                            top: 0,
                            bottom: 0,
                        })
                        .min_size(egui::vec2(width, area_height))
                        .desired_width(f32::INFINITY)
                        .code_editor()
                        .font(egui::TextStyle::Monospace)
                        .layouter(&mut layout_text)
                        .show(ui);
                    if let Some(character) = start.filter(|_| dialog.draft_selection.is_none()) {
                        let rect = output
                            .galley
                            .pos_from_cursor(egui::text::CCursor::new(character))
                            .translate(output.galley_pos.to_vec2());
                        ui.scroll_to_rect(rect, Some(egui::Align::Center));
                    }
                    let changed = output.response.changed();
                    if changed {
                        event.draft_changed = true;
                    }
                    paint_draft_changes(
                        ui,
                        palette,
                        dialog.layout,
                        dialog.show_whitespace,
                        &dialog.find,
                        comparison,
                        &output,
                        background,
                        dialog.draft_selection.as_ref(),
                    );
                    if let Some(caret) = output.cursor_range.filter(|_| output.response.has_focus())
                    {
                        let index = usize::from(caret.primary.index);
                        if changed
                            || start.is_some()
                            || dialog.manual_cursor.map(|(cursor, _)| cursor) != Some(index)
                        {
                            if start.is_none() {
                                dialog.draft_selection = None;
                            }
                            let position = text_position(draft, index);
                            dialog.manual_cursor = Some((index, position.0));
                            event.cursor_position = Some(position);
                        }
                    }
                    output.galley_pos.y
                });
            event.viewport = Some(PaneViewport {
                rect: scrolled.inner_rect,
                offset: scrolled.inner_rect.top() - scrolled.inner,
                draft: true,
            });
            let actual = scrolled.state.clamped_offset().y;
            if (actual - draft_offset).abs() > 0.5
                && (start.is_some()
                    || event.cursor_position.is_some()
                    || ui.rect_contains_pointer(scrolled.inner_rect))
            {
                let row = actual / row_height;
                let aligned = comparison
                    .result_row_boundaries
                    .partition_point(|&boundary| boundary <= row as usize)
                    .saturating_sub(1);
                event.scroll = Some((aligned as f32 + row.fract()) * row_height);
            }
            return event;
        }
    }
    let comparison = dialog.draft_comparison.as_ref().unwrap_or(original);
    let source = if column == 2 {
        &comparison.result
    } else {
        &comparison.sources[column]
    };
    let mut row_origin = None;
    let scrolled = Frame::new()
        .fill(palette.editor)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ScrollArea::both()
                .id_salt(("conflict.pane", column))
                .auto_shrink([false; 2])
                .max_height(area_height)
                .vertical_scroll_offset(offset)
                .show_rows(ui, row_height, comparison.rows.len(), |ui, rows| {
                    let selected_range = selected_range(dialog, comparison);
                    let click = ui.input(|input| {
                        input
                            .pointer
                            .interact_pos()
                            .filter(|_| input.pointer.primary_clicked())
                    });
                    row_origin = Some(ui.next_widget_position().y - rows.start as f32 * row_height);
                    for index in rows {
                        let row = &comparison.rows[index];
                        let position = ui.next_widget_position();
                        let background = egui::Rect::from_min_size(
                            position,
                            egui::vec2(width.max(ui.clip_rect().right() - position.x), row_height),
                        );
                        let change = row.lines[column]
                            .as_ref()
                            .and_then(|_| pane_change(comparison, row, dialog.layout, column));
                        let change_style = change.map(|change| change_style(palette, change));
                        let fill = if let Some((fill, _, _)) = change_style {
                            fill
                        } else if row.marker && column == 2 {
                            palette.hunk_background
                        } else {
                            palette.editor
                        };
                        if let Some(range) = selected_range.filter(|range| range.contains(&index)) {
                            let painter = ui.painter();
                            painter.rect_filled(
                                background,
                                0.0,
                                fill.lerp_to_gamma(palette.selection, 0.55),
                            );
                            painter.rect_filled(
                                egui::Rect::from_min_size(
                                    egui::pos2(ui.clip_rect().left(), position.y),
                                    egui::vec2(3.0, row_height),
                                ),
                                0.0,
                                palette.accent,
                            );
                            for (edge, y) in [
                                (range.start, background.top() + 0.5),
                                (range.end - 1, background.bottom() - 0.5),
                            ] {
                                if index == edge {
                                    painter.hline(background.x_range(), y, (1.0, palette.accent));
                                }
                            }
                        } else if change_style.is_some() || (row.marker && column == 2) {
                            ui.painter().rect_filled(background, 0.0, fill);
                        }
                        if let Some((_, mark, symbol)) = change_style {
                            ui.painter().text(
                                position + egui::vec2(7.0, row_height / 2.0),
                                egui::Align2::CENTER_CENTER,
                                symbol,
                                egui::TextStyle::Monospace.resolve(ui.style()),
                                mark,
                            );
                        }
                        let row_click = click
                            .filter(|_| ui.is_enabled() && ui.rect_contains_pointer(background));
                        if row_click.is_some() {
                            event.activated_row = Some(index);
                        }
                        ui.allocate_ui_with_layout(
                            egui::vec2(width, row_height),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                let line = row.lines[column].as_ref();
                                let number =
                                    line.map(|line| line.number.to_string()).unwrap_or_default();
                                ui.add_sized(
                                    [48.0, row_height],
                                    egui::Label::new(
                                        RichText::new(number).monospace().color(palette.muted),
                                    )
                                    .selectable(false),
                                );
                                if let Some(line) = line {
                                    let text = &source[line.span.clone()];
                                    let highlight_slot = ui.painter().add(egui::Shape::Noop);
                                    let response = ui.add(
                                        egui::Label::new(RichText::new(text).monospace())
                                            .extend()
                                            .selectable(row.conflict.is_none())
                                            .sense(if row.conflict.is_some() {
                                                egui::Sense::click()
                                            } else {
                                                egui::Sense::hover()
                                            }),
                                    );
                                    let active_caret = dialog.pane_caret.filter(|caret| {
                                        caret.column == column && caret.row == index
                                    });
                                    let needs_ws =
                                        dialog.show_whitespace && text.contains([' ', '\t']);
                                    let needs_find =
                                        row_has_find_match(&dialog.find, index, column);
                                    let needs_inner = row_has_inner_changes(
                                        comparison,
                                        dialog.layout,
                                        index,
                                        column,
                                    );
                                    if row_click.is_some()
                                        || active_caret.is_some()
                                        || needs_ws
                                        || needs_find
                                        || needs_inner
                                    {
                                        let font = egui::TextStyle::Monospace.resolve(ui.style());
                                        let galley = ui.painter().layout_no_wrap(
                                            text.to_owned(),
                                            font.clone(),
                                            palette.text,
                                        );
                                        let mut bg_shapes = Vec::new();
                                        let row_y = position.y..position.y + row_height;
                                        if needs_inner {
                                            if let Some(edit) = collect_and_interact_inner_changes(
                                                ui,
                                                &mut bg_shapes,
                                                palette,
                                                dialog,
                                                comparison,
                                                index,
                                                column,
                                                &galley,
                                                response.rect.min,
                                                row_y.clone(),
                                                &response,
                                            ) {
                                                event.inner_edit = Some(edit);
                                            }
                                        }
                                        if needs_find {
                                            collect_find_shapes(
                                                &mut bg_shapes,
                                                palette,
                                                &dialog.find,
                                                index,
                                                column,
                                                &galley,
                                                response.rect.min,
                                                row_y,
                                            );
                                        }
                                        if !bg_shapes.is_empty() {
                                            ui.painter()
                                                .set(highlight_slot, egui::Shape::Vec(bg_shapes));
                                        }
                                        if needs_ws {
                                            paint_whitespace(
                                                ui.painter(),
                                                palette,
                                                &font,
                                                text,
                                                &galley,
                                                response.rect.min,
                                                position.y + row_height / 2.0,
                                            );
                                        }
                                        if row_click.is_some() || active_caret.is_some() {
                                            let character = if let Some(pointer) = row_click {
                                                let cursor = galley.cursor_from_pos(egui::vec2(
                                                    pointer.x - response.rect.left(),
                                                    galley.size().y / 2.0,
                                                ));
                                                let character = usize::from(cursor.index);
                                                event.caret = Some(PaneCaret {
                                                    column,
                                                    row: index,
                                                    character,
                                                });
                                                event.cursor_position =
                                                    Some((line.number, character + 1));
                                                character
                                            } else {
                                                active_caret.map_or(0, |caret| caret.character)
                                            };
                                            let caret = galley
                                                .pos_from_cursor(egui::text::CCursor::new(
                                                    character,
                                                ))
                                                .translate(response.rect.min.to_vec2());
                                            ui.painter().rect_filled(
                                                egui::Rect::from_min_size(
                                                    egui::pos2(caret.left(), position.y + 2.0),
                                                    egui::vec2(1.5, row_height - 4.0),
                                                ),
                                                0.0,
                                                palette.text,
                                            );
                                        }
                                    }
                                }
                            },
                        );
                    }
                })
        })
        .inner;
    let changed = (scrolled.state.clamped_offset().y - offset).abs() > 0.5;
    event.viewport = Some(PaneViewport {
        rect: scrolled.inner_rect,
        offset: row_origin.map_or(0.0, |origin| scrolled.inner_rect.top() - origin),
        draft: false,
    });
    if changed && ui.rect_contains_pointer(scrolled.inner_rect.expand(14.0)) {
        event.scroll = Some(scrolled.state.clamped_offset().y);
    }
    event
}

#[allow(clippy::too_many_arguments)]
fn paint_draft_changes(
    ui: &Ui,
    palette: Palette,
    layout: Layout,
    show_whitespace: bool,
    find: &FindState,
    comparison: &Comparison,
    editor: &egui::text_edit::TextEditOutput,
    background: egui::layers::ShapeIdx,
    selection: Option<&std::ops::Range<usize>>,
) {
    let bounds = editor.response.rect.intersect(ui.clip_rect());
    let mut shapes = vec![egui::Shape::rect_filled(bounds, 0.0, palette.editor)];
    let rows = &editor.galley.rows;
    let y = editor.galley_pos.y;
    let first = rows.partition_point(|row| y + row.rect().bottom() <= bounds.top());
    let gutter = egui::Rect::from_min_max(
        bounds.min,
        egui::pos2(bounds.left() + 48.0, bounds.bottom()),
    )
    .intersect(bounds);
    let gutter_painter = ui.painter().with_clip_rect(gutter);
    gutter_painter.rect_filled(gutter, 0.0, palette.panel_alt);
    let font = egui::TextStyle::Monospace.resolve(ui.style());
    let first_aligned = comparison
        .result_row_boundaries
        .partition_point(|&number| number < first);
    let mut lines = comparison.rows[first_aligned.min(comparison.rows.len())..]
        .iter()
        .filter(|row| row.lines[2].is_some());
    let selected_lines = selection
        .map(|range| result_row(comparison, range.start)..result_row(comparison, range.end));
    for (index, row) in rows.iter().enumerate().skip(first) {
        let rect = row.rect().translate(editor.galley_pos.to_vec2());
        if rect.top() >= bounds.bottom() {
            break;
        }
        gutter_painter.text(
            egui::pos2(gutter.right() - 7.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            (index + 1).to_string(),
            font.clone(),
            palette.muted,
        );
        let Some(line) = lines.next() else { continue };
        let change = pane_change(comparison, line, layout, 2);
        let fill = change
            .map(|change| change_style(palette, change).0)
            .or_else(|| line.marker.then_some(palette.hunk_background));
        let selected = selected_lines
            .as_ref()
            .is_some_and(|range| range.contains(&index));
        if selected || fill.is_some() {
            let fill = if selected {
                fill.unwrap_or(palette.editor)
                    .lerp_to_gamma(palette.selection, 0.55)
            } else {
                fill.unwrap_or(palette.editor)
            };
            let band = egui::Rect::from_x_y_ranges(bounds.x_range(), rect.y_range());
            shapes.push(egui::Shape::rect_filled(band.intersect(bounds), 0.0, fill));
        }
    }
    if let Some(range) = selected_lines {
        let boundary_y = |index: usize| {
            rows.get(index).map_or_else(
                || rows.last().map_or(0.0, |row| row.rect().bottom()),
                |row| row.rect().top(),
            ) + y
        };
        for edge in [range.start, range.end] {
            let edge_y = boundary_y(edge);
            if bounds.y_range().contains(edge_y) {
                shapes.push(egui::Shape::hline(
                    bounds.x_range(),
                    edge_y,
                    (1.0, palette.accent),
                ));
            }
        }
    }
    collect_draft_overlays(
        ui,
        &mut shapes,
        palette,
        layout,
        show_whitespace,
        find,
        comparison,
        editor,
        first,
    );
    ui.painter().set(background, egui::Shape::Vec(shapes));
}
