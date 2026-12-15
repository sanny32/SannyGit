use super::{icons, tooltips::TooltipResponse};
use crate::theme::{Palette, CONTROL_HEIGHT};
use eframe::egui::{self, Align2, Frame, Id, Popup, Rect, Response, Sense, StrokeKind, Ui};

pub struct TrailingAction<'a> {
    pub icon: icons::Icon,
    pub enabled: bool,
    pub tooltip: &'a str,
    pub disabled_tooltip: &'a str,
}

pub struct ComboConfig<'a> {
    pub empty_text: &'a str,
    pub editable: bool,
    pub action: Option<TrailingAction<'a>>,
}

pub struct ComboOutcome {
    pub response: Response,
    pub action_clicked: bool,
}

fn field_border(palette: Palette, focused: bool, hovered: bool) -> egui::Color32 {
    if focused || hovered {
        palette.accent
    } else {
        palette.border
    }
}

/// Editable text with a full-width dropdown. Use a distinct id for each control.
pub fn show(
    ui: &mut Ui,
    id: Id,
    value: &mut String,
    options: &[String],
    width: f32,
    palette: Palette,
    empty_text: &str,
) -> Response {
    show_with_action(
        ui,
        id,
        value,
        options,
        width,
        palette,
        ComboConfig {
            empty_text,
            editable: true,
            action: None,
        },
    )
    .response
}

/// Editable text with a full-width dropdown and an optional trailing icon button
/// inside the field (left of the dropdown arrow).
pub fn show_with_action(
    ui: &mut Ui,
    id: Id,
    value: &mut String,
    options: &[String],
    width: f32,
    palette: Palette,
    config: ComboConfig<'_>,
) -> ComboOutcome {
    let ComboConfig {
        empty_text,
        editable,
        action,
    } = config;
    let edit_id = id.with("editor");
    let focused = ui.memory(|memory| memory.has_focus(edit_id));
    let height = ui.spacing().interact_size.y.max(CONTROL_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), Sense::hover());
    ui.painter().rect(
        rect,
        4,
        palette.editor,
        egui::Stroke::NONE,
        StrokeKind::Inside,
    );
    let icon_width = ui.spacing().icon_width;
    let right_padding = ui.spacing().button_padding.x;
    let button_rect = Rect::from_min_max(
        egui::pos2(rect.right() - icon_width - 2.0 * right_padding, rect.top()),
        rect.max,
    );
    let (editor_right, action_rect) = if action.is_some() {
        let side = (height - 4.0).max(18.0);
        let right = button_rect.left() - 2.0;
        let action_rect = Rect::from_center_size(
            egui::pos2(right - side * 0.5, rect.center().y),
            egui::vec2(side, side),
        );
        (action_rect.left() - 4.0, Some(action_rect))
    } else {
        (button_rect.left() - 4.0, None)
    };
    // Match the theme's editor minimum: a shorter inset rect expands
    // downward and shifts the text below the center, especially at Retina scale.
    let editor_rect = Rect::from_min_max(
        rect.min + egui::vec2(6.0, 0.0),
        egui::pos2(editor_right.max(rect.min.x + 12.0), rect.bottom()),
    );
    let editor = ui
        .scope_builder(egui::UiBuilder::new().max_rect(editor_rect), |ui| {
            if !editable {
                ui.disable();
            }
            ui.add_sized(
                editor_rect.size(),
                crate::ui::controls::singleline(value)
                    .id(edit_id)
                    .frame(Frame::NONE)
                    .margin(0)
                    .min_size(editor_rect.size())
                    .align(Align2::LEFT_CENTER)
                    .text_color(palette.text),
            )
        })
        .inner;
    let mut action_clicked = false;
    let mut action_hovered = false;
    if let (Some(action), Some(action_rect)) = (action, action_rect) {
        // Subtle divider between the trailing action and the dropdown arrow.
        ui.painter().line_segment(
            [
                egui::pos2(button_rect.left(), rect.top() + 5.0),
                egui::pos2(button_rect.left(), rect.bottom() - 5.0),
            ],
            (1.0, palette.border),
        );
        let sense = if action.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let action_response = ui
            .interact(action_rect, id.with("action"), sense)
            .help_text(if action.enabled {
                action.tooltip
            } else {
                action.disabled_tooltip
            });
        action_hovered = action_response.hovered();
        if action.enabled && (action_response.hovered() || action_response.has_focus()) {
            ui.painter()
                .rect_filled(action_rect, 3.0, ui.visuals().widgets.hovered.weak_bg_fill);
        }
        let color = if action.enabled {
            if action_response.hovered() {
                palette.accent
            } else {
                palette.text
            }
        } else {
            palette.muted
        };
        let icon_rect = Rect::from_center_size(action_rect.center(), egui::Vec2::splat(14.0));
        let painter = ui.painter().clone();
        icons::paint_at(ui, &painter, action.icon, color, icon_rect, 0.0);
        if action.enabled && action_response.clicked() {
            action_clicked = true;
        }
    }
    // The editor and arrow form a single stop in the Tab order.
    let button = ui.interact(
        button_rect,
        id.with("arrow"),
        if editable {
            Sense::CLICK
        } else {
            Sense::hover()
        },
    );
    if editable && button.clicked() {
        editor.request_focus();
    }
    // Match egui's standard ComboBox icon geometry and interaction color.
    let visuals = ui.style().interact(&button);
    let icon_rect = Rect::from_center_size(
        egui::pos2(
            rect.right() - right_padding - icon_width / 2.0,
            rect.center().y,
        ),
        egui::Vec2::splat(icon_width),
    )
    .expand(visuals.expansion);
    let triangle_rect = Rect::from_center_size(
        icon_rect.center(),
        egui::vec2(icon_rect.width() * 0.7, icon_rect.height() * 0.45),
    );
    ui.painter().add(egui::Shape::rotated_triangle(
        triangle_rect,
        0.0,
        visuals.fg_stroke.color,
    ));
    let editor_changed = editor.changed();
    let mut response = response.union(button).union(editor);
    let border = field_border(palette, focused, response.hovered() || action_hovered);
    ui.painter()
        .rect_stroke(rect, 4, (1.0, border), StrokeKind::Inside);
    if editor_changed {
        response.mark_changed();
    }
    let popup_id = id.with("popup");
    // Let egui move focus normally while dismissing the dropdown.
    if !editable || ui.input(|input| input.key_pressed(egui::Key::Tab)) {
        Popup::close_id(ui.ctx(), popup_id);
    } else if focused
        && ui.input_mut(|input| input.consume_key(egui::Modifiers::ALT, egui::Key::ArrowDown))
    {
        Popup::open_id(ui.ctx(), popup_id);
    }
    if editable {
        Popup::menu(&response).id(popup_id).width(width).show(|ui| {
            ui.set_min_width((width - 16.0).max(120.0));
            if options.is_empty() {
                ui.add_enabled(false, egui::Label::new(crate::i18n::tr_msg(empty_text)));
            }
            egui::ScrollArea::vertical()
                .max_height(220.0)
                .show(ui, |ui| {
                    for option in options {
                        if ui.selectable_label(*value == *option, option).clicked() {
                            if *value != *option {
                                value.clone_from(option);
                                response.mark_changed();
                            }
                            ui.close();
                        }
                    }
                });
        });
    }
    // `put` advances to the inset editor; keep following controls outside the
    // entire field, including its dropdown arrow.
    ui.advance_cursor_after_rect(rect);
    ComboOutcome {
        response,
        action_clicked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Pos2, RawInput, Vec2};

    #[test]
    fn tab_closes_dropdown_and_moves_focus() {
        for modifiers in [egui::Modifiers::NONE, egui::Modifiers::SHIFT] {
            let ctx = Context::default();
            let id = Id::unique("tab.combo");
            let popup_id = id.with("popup");
            let mut value = String::new();
            let mut target = None;
            let mut draw = |ui: &mut Ui| {
                let before = ui.button("Before");
                show(
                    ui,
                    id,
                    &mut value,
                    &[],
                    200.0,
                    crate::theme::ThemeChoice::Light.palette(),
                    "No options",
                );
                let after = ui.text_edit_multiline(&mut String::new());
                target = Some(if modifiers.shift { before.id } else { after.id });
            };
            ctx.run_ui(RawInput::default(), &mut draw)
                .textures_delta
                .clear();
            ctx.memory_mut(|memory| memory.request_focus(id.with("editor")));
            Popup::open_id(&ctx, popup_id);
            ctx.run_ui(RawInput::default(), &mut draw)
                .textures_delta
                .clear();
            assert!(Popup::is_id_open(&ctx, popup_id));

            ctx.run_ui(
                RawInput {
                    events: vec![egui::Event::Key {
                        key: egui::Key::Tab,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers,
                    }],
                    ..Default::default()
                },
                &mut draw,
            )
            .textures_delta
            .clear();
            assert!(!Popup::is_id_open(&ctx, popup_id));
            if modifiers.shift {
                // egui applies backward focus on the next frame.
                ctx.run_ui(RawInput::default(), &mut draw)
                    .textures_delta
                    .clear();
            }
            assert_eq!(ctx.memory(|memory| memory.focused()), target);
        }
    }

    #[test]
    fn input_heights_match_in_panels_and_dialogs() {
        for theme in [
            crate::theme::ThemeChoice::Light,
            crate::theme::ThemeChoice::Dark,
        ] {
            for interface in [
                crate::theme::InterfaceStyle::Classic,
                crate::theme::InterfaceStyle::Modern,
            ] {
                for dialog in [false, true] {
                    let ctx = Context::default();
                    crate::theme::install_fonts(&ctx);
                    theme.apply_style(&ctx, interface);
                    let mut value = "HH:mm".to_owned();
                    let mut editable_value = "Editable text".to_owned();
                    for _ in 0..3 {
                        let mut fields = Vec::new();
                        let mut output = ctx.run_ui(RawInput::default(), |ui| {
                            if dialog {
                                super::super::dialog_style::setup(ui);
                            }
                            let edit = ui.add(crate::ui::controls::singleline(&mut value));
                            let hint = ui.scope(|ui| {
                                ui.spacing_mut().interact_size.y = 20.0;
                                ui.add(crate::ui::controls::singleline(&mut String::new())
                                    .min_size(Vec2::ZERO)
                                    .hint_text("Search loaded commits…")
                                    .margin(Vec2::new(5.0, 2.0)))
                            }).inner;
                            let combo = egui::ComboBox::from_id_salt("height.combo")
                                .selected_text("yyyy-MM-dd")
                                .show_ui(ui, |ui| { ui.label(crate::i18n::tr_msg("Example")); })
                                .response;
                            let editable = show(ui, Id::unique("height.editable"), &mut editable_value, &[], 180.0, theme.palette(), "No options");
                            for (label, response) in [("HH:mm", edit), ("yyyy-MM-dd", combo), ("Editable text", editable)] {
                                assert!((response.rect.height() - CONTROL_HEIGHT).abs() < 0.1,
                                    "Unexpected input height: {:?}, {theme:?}, {interface:?}, dialog={dialog}", response.rect);
                                fields.push((label, response.rect));
                            }
                            fields.push(("Search loaded commits…", hint.rect));
                        });
                        for (label, rect) in fields {
                            let text_rect = output
                                .shapes
                                .iter()
                                .find_map(|shape| match &shape.shape {
                                    egui::Shape::Text(text) if text.galley.job.text == label => {
                                        #[cfg(target_os = "windows")]
                                        assert!(
                                            (text
                                                .galley
                                                .mesh_bounds
                                                .translate(text.pos.to_vec2())
                                                .center()
                                                .y
                                                - rect.center().y)
                                                .abs()
                                                <= 1.5,
                                            "Visible {label} glyphs are off-center"
                                        );
                                        Some(text.galley.rect.translate(text.pos.to_vec2()))
                                    }
                                    _ => None,
                                })
                                .expect("Input text is missing");
                            assert!((text_rect.center().y - rect.center().y).abs() <= 0.5,
                                "{label} is off-center: field={rect:?}, text={text_rect:?}, {theme:?}, {interface:?}, dialog={dialog}");
                        }
                        output.textures_delta.clear();
                    }
                }
            }
        }
    }

    #[test]
    fn text_is_vertically_centered() {
        for theme in [
            crate::theme::ThemeChoice::Light,
            crate::theme::ThemeChoice::Dark,
        ] {
            for size in [Vec2::new(1100.0, 700.0), Vec2::new(1536.0, 1024.0)] {
                for scale in [1.0, 2.0] {
                    let ctx = Context::default();
                    ctx.set_pixels_per_point(scale);
                    crate::theme::install_fonts(&ctx);
                    egui_extras::install_image_loaders(&ctx);
                    theme.apply(&ctx);
                    let mut value = "v1.0.0-b1".to_owned();
                    for frame in 0..3 {
                        let mut output = ctx.run_ui(
                            RawInput {
                                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                                ..Default::default()
                            },
                            |ui| {
                                super::super::dialog_style::setup(ui);
                                show(
                                    ui,
                                    Id::unique("test.combo"),
                                    &mut value,
                                    &[],
                                    400.0,
                                    theme.palette(),
                                    "No options",
                                );
                            },
                        );
                        output.textures_delta.clear();
                        if frame == 2 {
                            let field = output
                                .shapes
                                .iter()
                                .find_map(|shape| match &shape.shape {
                                    eframe::egui::Shape::Rect(rect)
                                        if (rect.rect.height() - CONTROL_HEIGHT).abs() < 0.1
                                            && rect.rect.width() > 300.0 =>
                                    {
                                        Some(rect.rect)
                                    }
                                    _ => None,
                                })
                                .expect("Combo box field missing");
                            let text = output
                                .shapes
                                .iter()
                                .find_map(|shape| match &shape.shape {
                                    eframe::egui::Shape::Text(text)
                                        if text.galley.job.text == "v1.0.0-b1" =>
                                    {
                                        // Alignment uses the line box; visible glyph
                                        // bounds vary with the platform's font.
                                        Some(text.galley.rect.translate(text.pos.to_vec2()))
                                    }
                                    _ => None,
                                })
                                .expect("Combo box text missing");
                            assert!(
                                (text.center().y - field.center().y).abs() <= 0.5,
                                "Combo box text is off-center: field={field:?}, text={text:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}
