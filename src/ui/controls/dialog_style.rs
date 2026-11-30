//! Compact desktop dialog chrome shared by repository dialogs.
use super::icons::{self, Icon};
use crate::theme::{semibold_family, Palette, DIALOG_TITLE_FONT_SIZE};
use eframe::egui::{self, Button, Frame, Id, Margin, Modal, RichText, Ui};

/// Shared dialog chrome. Sections inside the body retain their own compact margins.
pub struct DialogScaffold<'a> {
    id: &'static str,
    width: f32,
    heading: Option<(&'a str, &'a str, Icon)>,
}

impl<'a> DialogScaffold<'a> {
    pub fn new(id: &'static str, width: f32) -> Self {
        Self {
            id,
            width,
            heading: None,
        }
    }

    pub fn header(mut self, title: &'a str, description: &'a str, icon: Icon) -> Self {
        self.heading = Some((title, description, icon));
        self
    }

    pub fn show<T>(
        self,
        ctx: &egui::Context,
        palette: Palette,
        contents: impl FnOnce(&mut Ui) -> T,
    ) -> egui::ModalResponse<T> {
        modal(ctx, palette, self.id).show(ctx, |ui| {
            ui.set_width(self.width);
            setup(ui);
            ui.spacing_mut().item_spacing.y = 0.0;
            if let Some((title, description, icon)) = self.heading {
                header_with_icon(ui, palette, title, description, icon);
            }
            contents(ui)
        })
    }
}

/// Apply only one final action after the dialog has released its state borrow.
pub enum DialogOutcome<T> {
    Open,
    Closed,
    Submitted(T),
    Reload,
}

impl<T> DialogOutcome<T> {
    pub fn from_actions(closed: bool, submitted: Option<T>, reload: bool) -> Self {
        if closed {
            Self::Closed
        } else if let Some(action) = submitted {
            Self::Submitted(action)
        } else if reload {
            Self::Reload
        } else {
            Self::Open
        }
    }
}

/// Keyboard activation shares the exact availability and action of a dialog button.
pub trait DialogResponse {
    fn dialog_accept(self) -> bool;
    fn dialog_cancel(self) -> bool;
    fn dialog_close(self) -> bool;
}

impl DialogResponse for egui::Response {
    fn dialog_accept(self) -> bool {
        keyboard_action(&self, &[egui::Key::Enter]) || self.clicked()
    }

    fn dialog_cancel(self) -> bool {
        keyboard_action(&self, &[egui::Key::Escape]) || self.clicked()
    }

    fn dialog_close(self) -> bool {
        keyboard_action(&self, &[egui::Key::Escape, egui::Key::Enter]) || self.clicked()
    }
}

fn keyboard_action(response: &egui::Response, keys: &[egui::Key]) -> bool {
    let ctx = &response.ctx;
    if !response.enabled()
        || ctx.memory(|memory| {
            memory
                .top_modal_layer()
                .is_some_and(|layer| layer != response.layer_id)
        })
        || ctx
            .data(|data| data.get_temp::<bool>(response.layer_id.id.with("dialog.popup")))
            .unwrap_or(false)
    {
        return false;
    }
    let enter_allowed = ctx.memory(|memory| memory.focused()).is_none_or(|id| {
        !ctx.data(|data| {
            data.get_temp::<bool>(id.with("dialog.multiline"))
                .unwrap_or(false)
        }) && (id == response.id || egui::TextEdit::load_state(ctx, id).is_some())
    });
    ctx.input_mut(|input| {
        let mut activated = false;
        input.events.retain(|event| {
            if let egui::Event::Key {
                key,
                pressed: true,
                repeat,
                modifiers,
                ..
            } = event
            {
                if keys.contains(key)
                    && modifiers.is_none()
                    && (*key != egui::Key::Enter || enter_allowed)
                {
                    activated |= !repeat;
                    return false;
                }
            }
            true
        });
        activated
    })
}

/// Multiline editors keep Enter for inserting a newline.
pub fn preserve_multiline_enter(response: &egui::Response) {
    response
        .ctx
        .data_mut(|data| data.insert_temp(response.id.with("dialog.multiline"), true));
}

pub fn frame(ctx: &egui::Context, palette: Palette) -> Frame {
    Frame::window(&ctx.global_style())
        .fill(palette.header)
        .stroke((1.0, palette.border))
        .corner_radius(8)
        .inner_margin(1)
}

pub fn modal(ctx: &egui::Context, palette: Palette, id: &'static str) -> Modal {
    let id = Id::unique(id);
    let offset_id = id.with("header_offset");
    let drag_origin_id = id.with("header_drag_origin");
    let drag_delta = if ctx.is_being_dragged(id.with("header_drag")) {
        ctx.input(|input| {
            input
                .pointer
                .total_drag_delta()
                .filter(|_| input.pointer.primary_down())
        })
    } else {
        None
    };
    let area = ctx.memory(|memory| memory.area_rect(id));
    let bounds = ctx.content_rect();
    let offset = ctx.data_mut(|data| {
        let offset = data.get_temp::<egui::Vec2>(offset_id).unwrap_or_default();
        if let (Some(delta), Some(area)) = (drag_delta, area) {
            // A fixed origin prevents pixel rounding from discarding small pointer movements.
            let start = *data.get_temp_mut_or(drag_origin_id, area.center() - bounds.center());
            let limit = ((bounds.size() - area.size()) / 2.0).max(egui::Vec2::ZERO);
            let offset = (start + delta).clamp(-limit, limit);
            data.insert_temp(offset_id, offset);
            offset
        } else {
            data.remove::<egui::Vec2>(drag_origin_id);
            offset
        }
    });
    Modal::new(id)
        .area(Modal::default_area(id).anchor(egui::Align2::CENTER_CENTER, offset))
        .frame(frame(ctx, palette))
        .backdrop_color(egui::Color32::TRANSPARENT)
}

pub fn prepare_keyboard(ui: &mut Ui) {
    let popup_open = egui::Popup::is_any_open(ui.ctx());
    ui.data_mut(|data| data.insert_temp(ui.layer_id().id.with("dialog.popup"), popup_open));
}

pub fn setup(ui: &mut Ui) {
    prepare_keyboard(ui);
    ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
    ui.spacing_mut().button_padding = egui::vec2(12.0, 4.0);
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
}

pub fn section(ui: &mut Ui, fill: egui::Color32, margin: Margin, contents: impl FnOnce(&mut Ui)) {
    let width = ui.available_width();
    Frame::new()
        .fill(fill)
        .corner_radius(7)
        .inner_margin(margin)
        .show(ui, |ui| {
            ui.set_width(width - margin.sum().x);
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                // Section spacing must not inherit the gapless outer dialog layout.
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                contents(ui);
            });
        });
}

/// Keep action rows compact when the preceding dialog content shrinks.
pub fn button_row(ui: &mut Ui, contents: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 28.0),
        egui::Layout::right_to_left(egui::Align::Center),
        contents,
    );
}

pub fn header(ui: &mut Ui, palette: Palette, title: &str, description: &str) -> egui::Rect {
    header_with_icon(ui, palette, title, description, Icon::Repository)
}

pub fn header_with_icon(
    ui: &mut Ui,
    palette: Palette,
    title: &str,
    description: &str,
    icon: Icon,
) -> egui::Rect {
    let title = crate::i18n::tr_msg(title);
    let description = crate::i18n::tr_msg(description);
    let width = ui.available_width();
    let rect = Frame::new()
        .fill(palette.panel)
        .corner_radius(egui::CornerRadius {
            nw: 7,
            ne: 7,
            sw: 0,
            se: 0,
        })
        .inner_margin(18)
        .show(ui, |ui| {
            ui.set_width(width - 36.0);
            ui.spacing_mut().item_spacing = egui::vec2(16.0, 6.0);
            let origin = ui.next_widget_position();
            let content_width = ui.available_width();
            let warning = icon == Icon::Warning;
            let text_origin = if warning {
                origin + egui::vec2(64.0, 0.0)
            } else {
                origin
            };
            let mut text = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(egui::Rect::from_min_size(
                        text_origin,
                        egui::vec2(content_width - 64.0, 0.0),
                    ))
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            text.add(
                egui::Label::new(
                    RichText::new(title)
                        .size(DIALOG_TITLE_FONT_SIZE)
                        .family(semibold_family()),
                )
                .selectable(false),
            );
            text.add(egui::Label::new(description).wrap().selectable(false));
            // Size the row from its text. A fixed 48px floor left a gap under a
            // title and one description line and pushed the action button down.
            let height = text.min_rect().height();
            let (content_rect, _) =
                ui.allocate_exact_size(egui::vec2(content_width, height), egui::Sense::hover());
            let icon_rect = egui::Rect::from_center_size(
                egui::pos2(
                    if warning {
                        content_rect.left() + 24.0
                    } else {
                        content_rect.right() - 24.0
                    },
                    content_rect.center().y,
                ),
                egui::Vec2::splat(48.0),
            );
            let color = if warning {
                palette.warning
            } else {
                palette.accent
            };
            icons::image(icon, color, 48.0).paint_at(ui, icon_rect);
        })
        .response
        .rect;
    let layer = ui.layer_id();
    if ui.ctx().memory(|memory| memory.top_modal_layer()) == Some(layer) {
        ui.interact(rect, layer.id.with("header_drag"), egui::Sense::drag())
            .on_hover_and_drag_cursor(egui::CursorIcon::Default);
    }
    rect
}

/// Reserve a stable row while keeping short or truncated text left-aligned.
pub fn text_line(ui: &mut Ui, text: impl Into<egui::WidgetText>, height: f32) -> egui::Response {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), height),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.add(
                egui::Label::new(text)
                    .truncate()
                    .show_tooltip_when_elided(false),
            )
        },
    )
    .inner
}

pub fn button(label: &str) -> Button<'static> {
    Button::new(crate::i18n::tr_msg(label)).min_size(egui::vec2(82.0, 28.0))
}

#[must_use]
pub struct PrimaryButton {
    label: String,
    palette: Palette,
}

impl egui::Widget for PrimaryButton {
    fn ui(self, ui: &mut Ui) -> egui::Response {
        let original = ui.visuals().widgets.clone();
        let corner_radius = original.inactive.corner_radius;
        {
            let widgets = &mut ui.visuals_mut().widgets;
            for (state, color) in [
                (&mut widgets.noninteractive, self.palette.accent),
                (&mut widgets.inactive, self.palette.accent),
                (&mut widgets.hovered, self.palette.accent_hover),
                (&mut widgets.active, self.palette.accent_active),
            ] {
                state.weak_bg_fill = color;
                state.bg_fill = color;
                state.bg_stroke = egui::Stroke::new(1.0, color);
                state.corner_radius = corner_radius;
            }
        }
        let response = ui.add(
            Button::new(RichText::new(self.label).color(self.palette.on_accent))
                .min_size(egui::vec2(82.0, 28.0)),
        );
        ui.visuals_mut().widgets = original;
        response
    }
}

pub fn primary(label: &str, palette: Palette) -> PrimaryButton {
    PrimaryButton {
        label: crate::i18n::tr_msg(label),
        palette,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{install_fonts, ThemeChoice};

    fn key_event(key: egui::Key, repeat: bool, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat,
            modifiers,
        }
    }

    #[test]
    fn sections_restore_control_gaps_and_shrink_with_their_content() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = egui::Context::default();
                install_fonts(&ctx);
                theme.apply(&ctx);
                let mut text = String::new();
                let mut compact_height = None;
                for expanded in [false, true, false] {
                    let mut controls = [egui::Rect::NOTHING; 3];
                    let mut actions = egui::Rect::NOTHING;
                    for _ in 0..4 {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    size,
                                )),
                                ..Default::default()
                            },
                            |ui| {
                                modal(ui.ctx(), theme.palette(), "spacing.dialog").show(
                                    ui.ctx(),
                                    |ui| {
                                        ui.set_width(540.0);
                                        setup(ui);
                                        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                                        section(
                                            ui,
                                            theme.palette().header,
                                            Margin::same(18),
                                            |ui| {
                                                controls[0] = ui
                                                    .label(crate::i18n::tr_msg("Group name"))
                                                    .rect;
                                                controls[1] = ui
                                                    .add(crate::ui::controls::singleline(&mut text))
                                                    .rect;
                                                controls[2] = ui.add(button("Add Group")).rect;
                                                if expanded {
                                                    ui.add_space(100.0);
                                                }
                                            },
                                        );
                                        section(
                                            ui,
                                            theme.palette().header,
                                            Margin::symmetric(18, 10),
                                            |ui| {
                                                button_row(ui, |ui| {
                                                    actions = ui.add(button("Close")).rect;
                                                });
                                            },
                                        );
                                    },
                                );
                            },
                        );
                        output.textures_delta.clear();
                    }
                    for pair in controls.windows(2) {
                        assert!((pair[1].top() - pair[0].bottom() - 8.0).abs() < 0.1);
                    }
                    assert!((actions.height() - 28.0).abs() < 0.1);
                    let rect = ctx
                        .memory(|memory| memory.area_rect(Id::unique("spacing.dialog")))
                        .unwrap();
                    assert!(egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect));
                    if expanded {
                        assert!(rect.height() >= compact_height.unwrap() + 100.0);
                    } else if let Some(height) = compact_height {
                        assert_eq!(
                            rect.height(),
                            height,
                            "Dialog retained empty space after shrinking"
                        );
                    } else {
                        compact_height = Some(rect.height());
                    }
                }
            }
        }
    }

    #[test]
    fn text_lines_keep_short_and_long_messages_left_aligned_in_a_fixed_row() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            let ctx = egui::Context::default();
            install_fonts(&ctx);
            theme.apply(&ctx);
            let mut rows = Vec::new();
            for message in ["", "Loading…", &"Long status ".repeat(100)] {
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                    ui.set_width(400.0);
                    let origin = ui.cursor().min;
                    let response = text_line(ui, message, 26.0);
                    if !message.is_empty() {
                        assert!((response.rect.left() - origin.x).abs() < 0.1);
                    }
                    rows.push(ui.cursor().min.y - origin.y);
                });
                output.textures_delta.clear();
            }
            assert!(rows.windows(2).all(|pair| (pair[0] - pair[1]).abs() < 0.1));
        }
    }

    #[test]
    fn dialog_keys_respect_availability_text_editors_and_popups() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                for multiline in [false, true] {
                    let ctx = egui::Context::default();
                    install_fonts(&ctx);
                    theme.apply(&ctx);
                    let editor_id = Id::unique("keyboard.editor");
                    let mut text = String::new();
                    let mut render = |mut events: Vec<egui::Event>, enabled, popup| {
                        let releases = events
                            .iter()
                            .filter_map(|event| {
                                if let egui::Event::Key { key, modifiers, .. } = event {
                                    Some(egui::Event::Key {
                                        key: *key,
                                        physical_key: None,
                                        pressed: false,
                                        repeat: false,
                                        modifiers: *modifiers,
                                    })
                                } else {
                                    None
                                }
                            })
                            .collect::<Vec<_>>();
                        events.extend(releases);
                        let mut actions = (false, false);
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    size,
                                )),
                                events,
                                ..Default::default()
                            },
                            |ui| {
                                modal(ui.ctx(), theme.palette(), "keyboard.dialog").show(
                                    ui.ctx(),
                                    |ui| {
                                        if popup {
                                            egui::Popup::open_id(
                                                ui.ctx(),
                                                Id::unique("keyboard.popup"),
                                            );
                                        }
                                        setup(ui);
                                        let editor = if multiline {
                                            egui::TextEdit::multiline(&mut text)
                                        } else {
                                            crate::ui::controls::singleline(&mut text)
                                        };
                                        let response = ui.add(editor.id(editor_id));
                                        if multiline {
                                            preserve_multiline_enter(&response);
                                        }
                                        actions.0 =
                                            ui.add_enabled(enabled, button("OK")).dialog_accept();
                                        actions.1 = ui
                                            .add_enabled(enabled, button("Cancel"))
                                            .dialog_cancel();
                                    },
                                );
                            },
                        );
                        output.textures_delta.clear();
                        actions
                    };
                    for _ in 0..3 {
                        render(vec![], true, false);
                    }
                    for key in [egui::Key::Enter, egui::Key::Escape] {
                        let event = || key_event(key, false, egui::Modifiers::NONE);
                        assert_eq!(render(vec![event()], false, false), (false, false));
                        ctx.input_mut(|input| {
                            input.keys_down.insert(key);
                        });
                        assert_eq!(
                            render(
                                vec![key_event(key, true, egui::Modifiers::NONE)],
                                true,
                                false
                            ),
                            (false, false)
                        );
                        assert_eq!(
                            render(
                                vec![key_event(key, false, egui::Modifiers::COMMAND)],
                                true,
                                false
                            ),
                            (false, false)
                        );
                        ctx.memory_mut(|memory| memory.request_focus(editor_id));
                        let expected = if key == egui::Key::Escape {
                            (false, true)
                        } else {
                            (!multiline, false)
                        };
                        assert_eq!(render(vec![event()], true, false), expected);
                        assert_eq!(render(vec![event()], true, true), (false, false));
                        egui::Popup::close_all(&ctx);
                    }
                    drop(render);
                    assert_eq!(text.contains('\n'), multiline);
                }
            }
        }
    }

    #[test]
    fn only_top_modal_handles_keyboard_actions() {
        let ctx = egui::Context::default();
        let mut actions = [false; 2];
        for frame in 0..4 {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events: if frame == 3 {
                        vec![key_event(egui::Key::Enter, false, egui::Modifiers::NONE)]
                    } else {
                        vec![]
                    },
                    ..Default::default()
                },
                |ui| {
                    for (index, id) in ["keyboard.bottom", "keyboard.top"].into_iter().enumerate() {
                        modal(ui.ctx(), ThemeChoice::Light.palette(), id).show(ui.ctx(), |ui| {
                            setup(ui);
                            actions[index] = ui.add(button("OK")).dialog_close();
                        });
                    }
                },
            );
            output.textures_delta.clear();
        }
        assert_eq!(actions, [false, true]);
    }

    #[test]
    fn dragging_header_text_moves_the_modal() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let palette = ThemeChoice::Light.palette();
        let id = "drag.dialog";
        let render = |events| {
            let mut header_rect = egui::Rect::NOTHING;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1100.0, 700.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    modal(ui.ctx(), palette, id).show(ui.ctx(), |ui| {
                        ui.set_width(500.0);
                        header_rect = header(ui, palette, "Add tag", "Enter a tag name.");
                    });
                },
            );
            output.textures_delta.clear();
            assert_eq!(
                output.platform_output.cursor_icon,
                egui::CursorIcon::Default
            );
            header_rect
        };
        render(vec![]);
        let initial = render(vec![]);
        let start = initial.min + egui::vec2(32.0, 24.0);
        render(vec![
            egui::Event::PointerMoved(start),
            egui::Event::PointerButton {
                pos: start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        for step in 1..=24 {
            let delta = egui::vec2(0.375, 0.25) * step as f32;
            let moved = render(vec![egui::Event::PointerMoved(start + delta)]);
            assert!((moved.min - initial.min - delta).length() < 1.0);
            assert_eq!(moved.size(), initial.size());
        }
    }

    #[test]
    fn header_height_depends_on_content_not_available_space() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            let ctx = egui::Context::default();
            install_fonts(&ctx);
            theme.apply(&ctx);
            let mut heights = Vec::new();
            for height in [300.0, 700.0, 1024.0] {
                let mut rect = egui::Rect::NOTHING;
                for _ in 0..3 {
                    let mut output = ctx.run_ui(egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1100.0, height))),
                        ..Default::default()
                    }, |ui| {
                        ui.set_width(560.0);
                        setup(ui);
                        rect = header(ui, theme.palette(), "Add existing or create new repository",
                            "Specify the local Git repository to open. To create a new repository, specify an empty directory.");
                    });
                    output.textures_delta.clear();
                }
                assert!(
                    rect.height() <= 112.0,
                    "Header has excess padding: {rect:?}"
                );
                heights.push(rect.height());
            }
            assert!(
                heights.windows(2).all(|h| (h[0] - h[1]).abs() < 1.0),
                "Header height changed: {heights:?}"
            );
        }
    }

    #[test]
    fn primary_button_highlights_on_hover_and_press_without_affecting_disabled_or_neighbor_buttons()
    {
        use crate::theme::InterfaceStyle;

        fn rect_style(
            output: &egui::FullOutput,
            target: egui::Rect,
        ) -> (egui::Color32, egui::Color32, egui::CornerRadius) {
            output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(rect)
                        if (rect.rect.min - target.min).length() < 1.5
                            && (rect.rect.max - target.max).length() < 1.5 =>
                    {
                        Some((rect.fill, rect.stroke.color, rect.corner_radius))
                    }
                    _ => None,
                })
                .expect("primary button rect missing")
        }

        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for interface in [InterfaceStyle::Classic, InterfaceStyle::Modern] {
                let palette = interface.palette(theme);
                assert_ne!(palette.accent, palette.accent_hover);
                assert_ne!(palette.accent, palette.accent_active);
                assert_ne!(palette.accent_hover, palette.accent_active);

                let ctx = egui::Context::default();
                install_fonts(&ctx);
                theme.apply_style(&ctx, interface);

                let render = |events: Vec<egui::Event>, enabled: bool| {
                    let mut primary_rect = egui::Rect::NOTHING;
                    let mut neighbor_rect = egui::Rect::NOTHING;
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(400.0, 200.0),
                            )),
                            events,
                            ..Default::default()
                        },
                        |ui| {
                            egui::CentralPanel::default().show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    primary_rect =
                                        ui.add_enabled(enabled, primary("OK", palette)).rect;
                                    neighbor_rect = ui.add(button("Cancel")).rect;
                                });
                            });
                        },
                    );
                    output.textures_delta.clear();
                    (output, primary_rect, neighbor_rect)
                };

                let (_, rect, _) = render(vec![], true);
                let (idle_output, _, neighbor_rect) = render(vec![], true);
                let (idle_fill, idle_stroke, idle_radius) = rect_style(&idle_output, rect);
                assert_eq!(idle_fill, palette.accent);
                assert_eq!(idle_stroke, palette.accent);

                let (neighbor_fill, neighbor_stroke, _) = rect_style(&idle_output, neighbor_rect);
                assert_eq!(neighbor_fill, palette.panel_alt);
                assert_eq!(neighbor_stroke, palette.border);

                let center = rect.center();
                render(vec![egui::Event::PointerMoved(center)], true);
                let (hover_output, _, _) = render(vec![egui::Event::PointerMoved(center)], true);
                let (hover_fill, hover_stroke, hover_radius) = rect_style(&hover_output, rect);
                assert_eq!(hover_fill, palette.accent_hover);
                assert_eq!(hover_stroke, palette.accent_hover);
                assert_eq!(hover_radius, idle_radius);

                render(
                    vec![
                        egui::Event::PointerMoved(center),
                        egui::Event::PointerButton {
                            pos: center,
                            button: egui::PointerButton::Primary,
                            pressed: true,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    true,
                );
                let (active_output, _, _) = render(vec![], true);
                let (active_fill, active_stroke, active_radius) = rect_style(&active_output, rect);
                assert_eq!(active_fill, palette.accent_active);
                assert_eq!(active_stroke, palette.accent_active);
                assert_eq!(active_radius, idle_radius);

                render(
                    vec![egui::Event::PointerButton {
                        pos: center,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    true,
                );

                // Disabled primary button stays dimmed accent even under pointer hover/press.
                render(vec![egui::Event::PointerMoved(egui::Pos2::ZERO)], false);
                let (disabled_idle, _, _) = render(vec![], false);
                let (disabled_idle_fill, _, _) = rect_style(&disabled_idle, rect);
                render(vec![egui::Event::PointerMoved(center)], false);
                let (disabled_hover, _, _) = render(vec![], false);
                let (disabled_hover_fill, _, _) = rect_style(&disabled_hover, rect);
                assert_eq!(disabled_hover_fill, disabled_idle_fill);
                assert_ne!(disabled_hover_fill, palette.accent_hover);
                assert_ne!(disabled_hover_fill, palette.accent_active);
            }
        }
    }
}
