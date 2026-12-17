use super::{text_selection::TextSelection, DiffClicks, DisplayOptions, LineClick};
use crate::diff_edit::Fragment;
use crate::models::{DiffLine, DiffLineEnding, DiffLineKind};
use eframe::egui::{
    epaint::text::ByteRangeExt, Align, Frame, Label, Layout, Margin, RichText, ScrollArea,
    TextWrapMode, Ui, Vec2,
};
use egui_extras::syntax_highlighting::{self, CodeTheme};
use std::collections::BTreeSet;

pub fn render_preview(
    ui: &mut Ui,
    preview: &crate::models::DiffPreview,
    palette: crate::theme::Palette,
    id: &str,
) {
    let _ = render_preview_with(
        ui,
        preview,
        palette,
        id,
        None,
        None,
        DisplayOptions::default(),
    );
}

pub(super) fn render_preview_with(
    ui: &mut Ui,
    preview: &crate::models::DiffPreview,
    palette: crate::theme::Palette,
    id: &str,
    selection: Option<&BTreeSet<usize>>,
    fragment: Option<&Fragment>,
    display: DisplayOptions,
) -> DiffClicks {
    let mut clicks = DiffClicks {
        fragment: fragment.cloned(),
        ..Default::default()
    };
    let code_theme = DiffHighlighting::new(ui, id);
    ui.spacing_mut().item_spacing.y = 0.0;
    let height = display.row_height(ui);
    ui.spacing_mut().interact_size.y = height;
    let width = ui.available_width().max(display.code_width(ui, preview));
    let visible = display.rows(
        preview.lines.len(),
        preview.section_split.as_ref().map(|split| split.line),
    );
    let mut text_selection = selection.is_none().then(|| {
        TextSelection::new(
            ui,
            ui.scope_id().with((id, display.section, false)),
            preview,
            false,
        )
    });
    ScrollArea::both()
        .id_salt(("diff_lines", id, display.section))
        .auto_shrink([false, false])
        .show_rows(ui, height, visible.len(), |ui, rows| {
            ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
            ui.set_min_width(width);
            for index in visible.start + rows.start..visible.start + rows.end {
                let line = &preview.lines[index];
                let click = selection.map(|selected| LineClick {
                    index,
                    selected: selected.contains(&index),
                    clicks: &mut clicks,
                    lines: &preview.lines,
                });
                let ending = if display.line_endings {
                    preview.line_endings[index]
                } else {
                    None
                };
                show_line(
                    ui,
                    (line, ending),
                    palette,
                    &code_theme,
                    (width, false),
                    click,
                    text_selection
                        .as_mut()
                        .map(|selection| (selection, index, 0)),
                );
            }
        });
    if let Some(selection) = text_selection {
        selection.finish(ui, palette);
    }
    clicks
}

pub fn render_side_by_side(
    ui: &mut Ui,
    preview: &crate::models::DiffPreview,
    palette: crate::theme::Palette,
    id: &str,
) {
    let _ = render_side_by_side_with(
        ui,
        preview,
        palette,
        id,
        None,
        None,
        DisplayOptions::default(),
    );
}

pub(super) fn render_side_by_side_with(
    ui: &mut Ui,
    preview: &crate::models::DiffPreview,
    palette: crate::theme::Palette,
    id: &str,
    selection: Option<&BTreeSet<usize>>,
    fragment: Option<&Fragment>,
    display: DisplayOptions,
) -> DiffClicks {
    let mut clicks = DiffClicks {
        fragment: fragment.cloned(),
        ..Default::default()
    };
    let height = display.row_height(ui);
    ui.spacing_mut().interact_size.y = height;
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    let code_theme = DiffHighlighting::new(ui, id);
    let code_width = display.code_width(ui, preview);
    let available = (ui.available_width() - ui.spacing().scroll.allocated_width() - 4.0).max(0.0);
    let split_id = ui.scope_id().with("diff.side.split");
    let mut ratio = ui
        .data_mut(|data| data.get_persisted::<f32>(split_id))
        .unwrap_or(0.5);
    let viewport = ui.available_rect_before_wrap();
    let origin = viewport.min;
    let minimum = 120.0_f32.min(available / 2.0);
    let mut left_width = (available * ratio).clamp(minimum, (available - minimum).max(minimum));
    let mut divider = eframe::egui::Rect::from_min_size(
        origin + Vec2::new(left_width, 0.0),
        Vec2::new(4.0, ui.available_height()),
    );
    let response = ui.interact(
        divider.expand2(Vec2::new(3.0, 0.0)),
        split_id,
        eframe::egui::Sense::click_and_drag(),
    );
    if response.dragged() {
        if let Some(pointer) = response.interact_pointer_pos() {
            left_width =
                (pointer.x - origin.x - 2.0).clamp(minimum, (available - minimum).max(minimum));
            ratio = if available > 0.0 {
                left_width / available
            } else {
                0.5
            };
            ui.data_mut(|data| data.insert_persisted(split_id, ratio));
            divider = divider.translate(Vec2::new(origin.x + left_width - divider.left(), 0.0));
        }
    }
    if response.hovered() || response.dragged() {
        ui.ctx()
            .set_cursor_icon(eframe::egui::CursorIcon::ResizeColumn);
    }
    let side_widths = [left_width, available - left_width];
    let code_widths = side_widths.map(|width| width.max(code_width));
    ui.painter().rect_filled(divider, 0, palette.border);
    ui.painter().line_segment(
        [divider.center_top(), divider.center_bottom()],
        (1.0, palette.muted),
    );
    let horizontal_id = ui
        .scope_id()
        .with(("diff.side.horizontal", id, display.section));
    let mut horizontal = ui
        .data_mut(|data| data.get_temp::<[f32; 2]>(horizontal_id))
        .unwrap_or([0.0; 2]);
    for side in 0..2 {
        let max_offset = (code_widths[side] - side_widths[side]).max(0.0);
        horizontal[side] = horizontal[side].clamp(0.0, max_offset);
    }
    // One vertical viewport keeps old and new lines aligned within each section.
    let visible = display.rows(
        preview.side_by_side.len(),
        preview.section_split.as_ref().map(|split| split.paired_row),
    );
    let mut text_selection = selection.is_none().then(|| {
        TextSelection::new(
            ui,
            ui.scope_id().with((id, display.section, true)),
            preview,
            true,
        )
    });
    ScrollArea::vertical()
        .id_salt(("diff_sides", id, display.section))
        .auto_shrink([false, false])
        .show_rows(ui, height, visible.len(), |ui, rows| {
            for row_index in visible.start + rows.start..visible.start + rows.end {
                let row = preview.side_by_side[row_index];
                ui.horizontal(|ui| {
                    for side in 0..2 {
                        if side == 1 {
                            ui.add_space(4.0);
                        }
                        let (rect, _) = ui.allocate_exact_size(
                            Vec2::new(side_widths[side], height),
                            eframe::egui::Sense::hover(),
                        );
                        if let Some(index) = row[side] {
                            let mut child = ui.new_child(
                                eframe::egui::UiBuilder::new()
                                    .max_rect(eframe::egui::Rect::from_min_size(
                                        rect.min - Vec2::new(horizontal[side], 0.0),
                                        Vec2::new(code_widths[side], height),
                                    ))
                                    .layout(Layout::top_down(Align::Min)),
                            );
                            child.set_clip_rect(rect.intersect(ui.clip_rect()));
                            let click = selection.map(|selected| LineClick {
                                index,
                                selected: selected.contains(&index),
                                clicks: &mut clicks,
                                lines: &preview.lines,
                            });
                            let ending = if display.line_endings {
                                preview.line_endings[index]
                            } else {
                                None
                            };
                            show_line(
                                &mut child,
                                (&preview.lines[index], ending),
                                palette,
                                &code_theme,
                                (code_widths[side], side == 0),
                                click,
                                text_selection
                                    .as_mut()
                                    .map(|selection| (selection, row_index, side)),
                            );
                        } else {
                            ui.painter().rect_filled(rect, 0, palette.panel_alt);
                        }
                    }
                });
            }
        });
    if let Some(selection) = text_selection {
        selection.finish(ui, palette);
    }
    // Overlay horizontal scrollbars at the bottom only when a side overflows,
    // so diff rows extend to the bottom edge without reserving an empty strip.
    let bar_height = 14.0_f32.min(viewport.height());
    if bar_height > 0.0 {
        let mut updated = horizontal;
        for side in 0..2 {
            if code_widths[side] <= side_widths[side] {
                updated[side] = 0.0;
                continue;
            }
            let left = viewport.left() + if side == 0 { 0.0 } else { left_width + 4.0 };
            let bar_rect = eframe::egui::Rect::from_min_size(
                eframe::egui::pos2(left, viewport.bottom() - bar_height),
                Vec2::new(side_widths[side], bar_height),
            );
            let mut overlay = ui.new_child(
                eframe::egui::UiBuilder::new()
                    .max_rect(bar_rect)
                    .layout(Layout::top_down(Align::Min)),
            );
            overlay.set_clip_rect(bar_rect.intersect(ui.clip_rect()));
            let output = ScrollArea::horizontal()
                .id_salt(("diff_side_horizontal", id, display.section, side))
                .scroll_bar_visibility(
                    eframe::egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                )
                .auto_shrink([false, false])
                .max_height(bar_height)
                .show(&mut overlay, |ui| {
                    ui.allocate_exact_size(
                        Vec2::new(code_widths[side], 1.0),
                        eframe::egui::Sense::hover(),
                    );
                });
            updated[side] = output.state.clamped_offset().x;
        }
        if updated != horizontal {
            ui.data_mut(|data| data.insert_temp(horizontal_id, updated));
            ui.ctx().request_repaint();
        }
    }
    clicks
}
struct DiffHighlighting<'a> {
    theme: CodeTheme,
    language: &'a str,
}

impl<'a> DiffHighlighting<'a> {
    fn new(ui: &Ui, path: &'a str) -> Self {
        Self {
            theme: CodeTheme::from_style(ui.style()),
            language: std::path::Path::new(path)
                .extension()
                .and_then(|extension| extension.to_str())
                .unwrap_or("txt"),
        }
    }
}

fn show_line(
    ui: &mut Ui,
    (line, ending): (&DiffLine, Option<DiffLineEnding>),
    palette: crate::theme::Palette,
    code_theme: &DiffHighlighting<'_>,
    (width, old_side): (f32, bool),
    click: Option<LineClick<'_>>,
    text_selection: Option<(&mut TextSelection<'_>, usize, usize)>,
) {
    let height = ui.spacing().interact_size.y;
    let fill = match line.kind {
        DiffLineKind::Added => palette.added_background,
        DiffLineKind::Removed => palette.removed_background,
        DiffLineKind::Hunk => palette.hunk_background,
        _ => palette.panel,
    };
    let color = match line.kind {
        DiffLineKind::Added => palette.added_text,
        DiffLineKind::Removed => palette.removed_text,
        DiffLineKind::Header | DiffLineKind::Hunk => palette.accent,
        DiffLineKind::Context => palette.text,
    };
    let marker = match line.kind {
        DiffLineKind::Added => "+",
        DiffLineKind::Removed => "-",
        _ => " ",
    };

    let selectable = click.is_some()
        && matches!(
            line.kind,
            DiffLineKind::Added | DiffLineKind::Removed | DiffLineKind::Hunk
        );
    let selected = selectable && click.as_ref().is_some_and(|click| click.selected);
    let line_index = click.as_ref().map(|click| click.index);
    // The accent outline marks a selected diff line. Character ranges use the
    // neutral caret highlight instead. Stroke stays inside the row.
    // `Frame::stroke` grows the outer rect and pushes every following line
    // down when selection toggles.
    let mut text = None;
    let response = Frame::new()
        .fill(if selected {
            palette.accent.gamma_multiply(0.16)
        } else {
            fill
        })
        .inner_margin(Margin::symmetric(4, 0))
        .show(ui, |ui| {
            ui.set_min_width(width - 8.0);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ui.horizontal(|ui| {
                // The reference uses one gutter: old numbers on removals and
                // new numbers on additions and unchanged lines.
                let number = (if old_side {
                    line.old_line
                } else {
                    line.new_line.or(line.old_line)
                })
                .map(|n| n.to_string())
                .unwrap_or_default();
                ui.add_sized(
                    [32.0, height],
                    Label::new(RichText::new(number).monospace().color(palette.muted)),
                );
                ui.add_sized(
                    [16.0, height],
                    Label::new(RichText::new(marker).monospace().color(color)),
                );
                if line.kind == DiffLineKind::Context {
                    let mut job = syntax_highlighting::highlight(
                        ui.ctx(),
                        ui.style(),
                        &code_theme.theme,
                        &line.text,
                        code_theme.language,
                    );
                    for section in &mut job.sections {
                        let token = section.byte_range.slice(&job.text);
                        section.format.color = if matches!(
                            token,
                            "fn" | "pub"
                                | "impl"
                                | "let"
                                | "mut"
                                | "if"
                                | "else"
                                | "Some"
                                | "self"
                                | "Self"
                        ) {
                            palette.accent
                        } else if token.starts_with('"') {
                            palette.modified
                        } else if token.starts_with("//") {
                            palette.muted
                        } else {
                            palette.text
                        };
                    }
                    show_text(ui, Label::new(job), text_selection, color);
                } else if selectable && line.kind != DiffLineKind::Hunk && !line.text.is_empty() {
                    let font = eframe::egui::TextStyle::Monospace.resolve(ui.style());
                    let galley = ui.painter().layout_no_wrap(line.text.clone(), font, color);
                    let (rect, _) =
                        ui.allocate_exact_size(galley.size(), eframe::egui::Sense::hover());
                    text = Some((rect, galley));
                } else {
                    show_text(
                        ui,
                        Label::new(RichText::new(&line.text).monospace().color(color)),
                        text_selection,
                        color,
                    );
                }
                if let Some(ending) = ending {
                    let label = match ending {
                        DiffLineEnding::Lf => "LF",
                        DiffLineEnding::CrLf => "CRLF",
                        DiffLineEnding::None => "No EOL",
                    };
                    ui.add_space(8.0);
                    ui.add(
                        Label::new(
                            RichText::new(crate::i18n::tr_msg(label))
                                .monospace()
                                .color(palette.muted),
                        )
                        .wrap_mode(TextWrapMode::Extend),
                    );
                }
            });
        })
        .response;
    if selected {
        ui.painter().rect_stroke(
            response.rect,
            0.0,
            eframe::egui::Stroke::new(1.0, palette.accent),
            eframe::egui::StrokeKind::Inside,
        );
    }
    let response = if selectable {
        ui.interact(
            response.rect,
            ui.scope_id().with(("diff.line", line_index, old_side)),
            eframe::egui::Sense::click(),
        )
    } else {
        response
    };
    if let Some(click) = click {
        let text_clicked = text.is_some_and(|(rect, galley)| {
            super::fragment::show(ui, galley, rect, click.index, &mut click.clicks.fragment)
        });
        if selectable && (response.clicked() || text_clicked) {
            if line.kind == DiffLineKind::Hunk {
                click
                    .clicks
                    .hunks
                    .push(crate::diff_edit::hunk_changes(click.lines, click.index));
            } else {
                click
                    .clicks
                    .lines
                    .push((click.index, ui.input(|input| input.modifiers.shift)));
            }
        }
    }
}

pub(super) fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn show_text(
    ui: &mut Ui,
    label: Label,
    selection: Option<(&mut TextSelection<'_>, usize, usize)>,
    color: eframe::egui::Color32,
) {
    let label = label.selectable(false).wrap_mode(TextWrapMode::Extend);
    if let Some((selection, row, column)) = selection {
        selection.label(ui, label, row, column, color);
    } else {
        ui.add(label);
    }
}
