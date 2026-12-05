use crate::{models::DiffPreview, theme::Palette, ui::controls::popup_menu};
use eframe::egui::{
    self, text::CCursor, text_selection::TextCursorState, Color32, Id, Label, PointerButton, Popup,
    Pos2, Rect, Response, Sense, Ui,
};
use std::ops::Range;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Selection {
    view: Id,
    column: usize,
    anchor: (usize, usize),
    cursor: (usize, usize),
    dragging: bool,
    last_seen: u64,
    menu_row: Option<usize>,
}

impl Selection {
    fn endpoints(self) -> Range<(usize, usize)> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }

    fn chars(self, row: usize, len: usize) -> Option<Range<usize>> {
        let range = self.endpoints();
        if range.is_empty() || !(range.start.0..=range.end.0).contains(&row) {
            return None;
        }
        let start = if row == range.start.0 {
            range.start.1
        } else {
            0
        };
        let end = if row == range.end.0 { range.end.1 } else { len };
        Some(start.min(len)..end.min(len))
    }
}

fn state_id(ctx: &egui::Context) -> Id {
    Id::unique(("diff text selection", ctx.viewport_id()))
}

pub(in crate::ui) fn has_selection(ctx: &egui::Context) -> bool {
    let id = state_id(ctx);
    ctx.data(|data| data.get_temp::<Selection>(id))
        .is_some_and(|selection| !selection.endpoints().is_empty() && active(ctx, selection))
}

fn active(ctx: &egui::Context, selection: Selection) -> bool {
    ctx.cumulative_pass_nr().saturating_sub(selection.last_seen) <= 1
}

pub(super) struct TextSelection<'a> {
    state: Option<Selection>,
    view: Id,
    preview: &'a DiffPreview,
    paired: bool,
    pointer: Option<Pos2>,
    pressed: bool,
    released: bool,
    copy: bool,
    hit: bool,
    menu: Option<Response>,
}

impl<'a> TextSelection<'a> {
    pub(super) fn new(ui: &Ui, view: Id, preview: &'a DiffPreview, paired: bool) -> Self {
        let view = view.with(preview.lines.as_ptr() as usize);
        let id = state_id(ui.ctx());
        let state = ui.data(|data| data.get_temp::<Selection>(id));
        let (pointer, pressed, released, copy, escape) = ui.input(|input| {
            (
                input.pointer.interact_pos(),
                input.pointer.button_pressed(PointerButton::Primary),
                input.pointer.button_released(PointerButton::Primary),
                input
                    .events
                    .iter()
                    .any(|event| matches!(event, egui::Event::Copy)),
                input.key_pressed(egui::Key::Escape),
            )
        });
        Self {
            state: state.filter(|selection| {
                selection.view == view
                    && active(ui.ctx(), *selection)
                    && (!escape || Popup::is_any_open(ui.ctx()))
            }),
            view,
            preview,
            paired,
            pointer,
            pressed,
            released,
            copy,
            hit: false,
            menu: None,
        }
    }

    pub(super) fn label(
        &mut self,
        ui: &mut Ui,
        label: Label,
        row: usize,
        column: usize,
        color: Color32,
    ) {
        let (pos, galley, response) = label.sense(Sense::click_and_drag()).layout_in_ui(ui);
        let response = response.on_hover_cursor(egui::CursorIcon::Text);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Label, ui.is_enabled(), galley.text())
        });

        if let Some(pointer) = self
            .pointer
            .filter(|pointer| response.contains_pointer() && ui.clip_rect().contains(*pointer))
        {
            let at = galley.cursor_from_pos(pointer - pos);
            let point = (row, usize::from(at.index));
            let multi_click = response.double_clicked() || response.triple_clicked();
            if self.pressed || multi_click {
                self.hit = true;
                let mut anchor = self
                    .state
                    .filter(|state| {
                        state.column == column && ui.input(|input| input.modifiers.shift)
                    })
                    .map_or(point, |state| state.anchor);
                let mut cursor = point;
                if multi_click {
                    let mut state = TextCursorState::default();
                    state.pointer_interaction(ui, &response, at, &galley, false);
                    if let Some(range) = state.char_range() {
                        anchor = (row, usize::from(range.secondary.index));
                        cursor = (row, usize::from(range.primary.index));
                    }
                }
                self.state = Some(Selection {
                    view: self.view,
                    column,
                    anchor,
                    cursor,
                    dragging: self.pressed,
                    last_seen: ui.ctx().cumulative_pass_nr(),
                    menu_row: None,
                });
            } else if let Some(state) = self
                .state
                .as_mut()
                .filter(|state| state.dragging && state.column == column)
            {
                state.cursor = point;
            }
        }

        if let Some(state) = self.state.as_mut().filter(|state| state.column == column) {
            if let Some(chars) = state
                .chars(row, galley.text().chars().count())
                .filter(|r| !r.is_empty())
            {
                let cursor_rect = |index| galley.pos_from_cursor(CCursor::new(index));
                let bounds = Rect::from_min_max(
                    pos + cursor_rect(chars.start).min.to_vec2(),
                    pos + cursor_rect(chars.end).max.to_vec2(),
                );
                ui.painter()
                    .rect_filled(bounds, 0.0, ui.visuals().selection.bg_fill);
                if response.secondary_clicked()
                    && self
                        .pointer
                        .is_some_and(|pointer| bounds.intersect(ui.clip_rect()).contains(pointer))
                {
                    state.menu_row = Some(row);
                }
            }
            if state.menu_row == Some(row) {
                if response.secondary_clicked()
                    || Popup::is_id_open(ui.ctx(), Popup::default_response_id(&response))
                {
                    self.menu = Some(response);
                } else {
                    state.menu_row = None;
                }
            }
        }
        ui.painter().galley(pos, galley, color);
    }

    pub(super) fn finish(mut self, ui: &Ui, palette: Palette) {
        let id = state_id(ui.ctx());
        if let Some(state) = self.state.as_mut() {
            state.dragging &= !self.released;
            state.last_seen = ui.ctx().cumulative_pass_nr();
            let menu_open = self.menu.as_ref().is_some_and(|response| {
                Popup::is_id_open(ui.ctx(), Popup::default_response_id(response))
            });
            if self.pressed && !self.hit && !menu_open {
                self.state = None;
            }
        }
        if let Some(state) = self.state {
            let from_menu = self.menu.as_ref().is_some_and(|response| {
                popup_menu::context(response, palette, || {
                    vec![popup_menu::Entry::item("Copy", true, ())]
                })
                .is_some()
            });
            if self.copy || from_menu {
                let range = state.endpoints();
                if !range.is_empty() {
                    let text = (range.start.0..=range.end.0)
                        .filter_map(|row| {
                            let index = if self.paired {
                                self.preview.side_by_side.get(row)?[state.column]?
                            } else {
                                row
                            };
                            let line = &self.preview.lines.get(index)?.text;
                            let chars = state.chars(row, line.chars().count())?;
                            Some(
                                line.chars()
                                    .skip(chars.start)
                                    .take(chars.len())
                                    .collect::<String>(),
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n");
                    if !text.is_empty() {
                        ui.ctx().copy_text(text);
                    }
                }
            }
        }
        let repaint = ui.data_mut(|data| {
            if let Some(state) = self.state {
                let cursor_changed = data
                    .get_temp::<Selection>(id)
                    .is_some_and(|previous| previous.cursor != state.cursor);
                data.insert_temp(id, state);
                cursor_changed
            } else if data
                .get_temp::<Selection>(id)
                .is_some_and(|state| state.view == self.view)
            {
                data.remove::<Selection>(id);
                true
            } else {
                false
            }
        });
        if repaint {
            ui.ctx().request_repaint();
        }
    }
}
