use super::{DiffClicks, LineClick};
use crate::diff_edit::Fragment;
use crate::models::{DiffLine, DiffLineEnding, DiffLineKind};
use eframe::egui::{
    epaint::text::ByteRangeExt, Align, Frame, Label, Layout, Margin, RichText, ScrollArea,
    TextWrapMode, Ui, Vec2,
};
use egui_extras::syntax_highlighting::{self, CodeTheme};
use std::collections::BTreeSet;
use std::ops::Range;

#[derive(Clone, Copy, Default)]
pub(super) enum Section {
    #[default]
    Combined,
    Index,
    WorkingTree,
}

#[derive(Clone, Copy, Default)]
pub(super) struct DisplayOptions {
    pub compact: bool,
    pub line_endings: bool,
    pub section: Section,
}

impl DisplayOptions {
    fn rows(self, len: usize, boundary: Option<usize>) -> Range<usize> {
        match (self.section, boundary) {
            (Section::Index, Some(boundary)) => 1..boundary,
            (Section::WorkingTree, Some(boundary)) => boundary + 1..len,
            _ => 0..len,
        }
    }

    fn row_height(self, ui: &Ui) -> f32 {
        let minimum = if self.compact { 14.0 } else { 18.0 };
        ui.text_style_height(&eframe::egui::TextStyle::Monospace)
            .ceil()
            .max(minimum)
    }

    fn code_width(self, ui: &mut Ui, preview: &crate::models::DiffPreview) -> f32 {
        let font = eframe::egui::TextStyle::Monospace.resolve(ui.style());
        let glyph_width = ui.fonts_mut(|fonts| fonts.glyph_width(&font, 'M'));
        let columns = preview.max_columns + if self.line_endings { 8 } else { 0 };
        columns as f32 * glyph_width + 72.0
    }
}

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
    ScrollArea::both()
        .id_salt(("diff_lines", id))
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
                    width,
                    false,
                    click,
                );
            }
        });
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
    let origin = ui.available_rect_before_wrap().min;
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
    let mut horizontal = [0.0; 2];
    // Keep both horizontal bars at the bottom, independent of the visible rows.
    eframe::egui::Panel::bottom(ui.scope_id().with(("diff.side.bars", id)))
        .exact_size(18.0)
        .frame(Frame::NONE)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                for (side, offset) in horizontal.iter_mut().enumerate() {
                    if side == 1 {
                        ui.add_space(4.0);
                    }
                    ui.allocate_ui_with_layout(
                        Vec2::new(side_widths[side], 18.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            let output = ScrollArea::horizontal()
                                .id_salt(("diff_side_horizontal", id, side))
                                .scroll_bar_visibility(
                                    eframe::egui::scroll_area::ScrollBarVisibility::AlwaysVisible,
                                )
                                .auto_shrink([false, false])
                                .max_height(18.0)
                                .show(ui, |ui| {
                                    ui.allocate_exact_size(
                                        Vec2::new(code_widths[side], 1.0),
                                        eframe::egui::Sense::hover(),
                                    );
                                });
                            *offset = output.state.clamped_offset().x;
                        },
                    );
                }
            });
        });
    // One vertical viewport keeps old and new lines aligned within each section.
    let visible = display.rows(
        preview.side_by_side.len(),
        preview.section_split.as_ref().map(|split| split.paired_row),
    );
    ScrollArea::vertical()
        .id_salt(("diff_sides", id))
        .auto_shrink([false, false])
        .show_rows(ui, height, visible.len(), |ui, rows| {
            for row in &preview.side_by_side[visible.start + rows.start..visible.start + rows.end] {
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
                                code_widths[side],
                                side == 0,
                                click,
                            );
                        } else {
                            ui.painter().rect_filled(rect, 0, palette.panel_alt);
                        }
                    }
                });
            }
        });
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
    width: f32,
    old_side: bool,
    click: Option<LineClick<'_>>,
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
    // Stroke stays inside the row. `Frame::stroke` grows the outer rect and
    // pushes every following line down when selection toggles.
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
                    ui.add(Label::new(job).wrap_mode(TextWrapMode::Extend));
                } else if selectable && line.kind != DiffLineKind::Hunk && !line.text.is_empty() {
                    let font = eframe::egui::TextStyle::Monospace.resolve(ui.style());
                    let galley = ui.painter().layout_no_wrap(line.text.clone(), font, color);
                    let (rect, _) =
                        ui.allocate_exact_size(galley.size(), eframe::egui::Sense::hover());
                    text = Some((rect, galley));
                } else {
                    ui.add(
                        Label::new(RichText::new(&line.text).monospace().color(color))
                            .wrap_mode(TextWrapMode::Extend),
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
