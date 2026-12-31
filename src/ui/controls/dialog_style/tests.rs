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
fn dialog_keyboard_navigation_and_modal_focus() {
    shared_dialog_tabs_in_both_directions_without_focusing_disabled_or_background_buttons();
    dialog_keys_respect_availability_text_editors_and_popups();
    only_top_modal_handles_keyboard_actions();
    click_outside_a_dialog_does_not_dismiss_it();
}

#[test]
fn dialog_layout_headers_footers_and_buttons() {
    sections_restore_control_gaps_and_shrink_with_their_content();
    text_lines_keep_short_and_long_messages_left_aligned_in_a_fixed_row();
    header_height_depends_on_content_not_available_space();
    primary_button_highlights_on_hover_and_press_without_affecting_disabled_or_neighbor_buttons();
    dialog_footer_uses_white_in_light_theme_and_supports_custom_fill();
    dialog_header_uses_white_in_light_theme_and_supports_custom_fill();
}

#[test]
fn dialog_dragging_and_top_modal_cursor() {
    dragging_header_text_moves_the_modal();
    only_top_modal_header_shows_move_cursor_when_dragged();
}

fn shared_dialog_tabs_in_both_directions_without_focusing_disabled_or_background_buttons() {
    let ctx = egui::Context::default();
    let mut ids = [Id::NULL; 4];
    let mut frame = |events| {
        ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                ids[0] = ui.button("Background").id;
                DialogScaffold::new("focus.test", 250.0).show(
                    ui.ctx(),
                    ThemeChoice::Light.palette(),
                    |ui| {
                        ids[1] = ui.button("First").id;
                        ids[2] = ui.add_enabled(false, Button::new("Disabled")).id;
                        ids[3] = ui.button("Last").id;
                    },
                );
            },
        )
        .textures_delta
        .clear();
        ids
    };
    frame(Vec::new());
    let ids = frame(Vec::new());
    ctx.memory_mut(|memory| memory.request_focus(ids[1]));
    frame(vec![key_event(
        egui::Key::Tab,
        false,
        egui::Modifiers::NONE,
    )]);
    assert_eq!(ctx.memory(|memory| memory.focused()), Some(ids[3]));
    frame(vec![key_event(
        egui::Key::Tab,
        false,
        egui::Modifiers::SHIFT,
    )]);
    frame(Vec::new());
    assert_eq!(ctx.memory(|memory| memory.focused()), Some(ids[1]));
    for _ in 0..4 {
        frame(vec![key_event(
            egui::Key::Tab,
            false,
            egui::Modifiers::NONE,
        )]);
        let focused = ctx.memory(|memory| memory.focused());
        assert!(focused.is_none() || focused == Some(ids[1]) || focused == Some(ids[3]));
    }
}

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
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| {
                            modal(ui.ctx(), theme.palette(), "spacing.dialog").show(
                                ui.ctx(),
                                |ui| {
                                    ui.set_width(540.0);
                                    setup(ui);
                                    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                                    section(ui, theme.palette().header, Margin::same(18), |ui| {
                                        controls[0] =
                                            ui.label(crate::i18n::tr_msg("Group name")).rect;
                                        controls[1] =
                                            ui.add(crate::ui::controls::singleline(&mut text)).rect;
                                        controls[2] = ui.add(button("Add Group")).rect;
                                        if expanded {
                                            ui.add_space(100.0);
                                        }
                                    });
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
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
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
                                    actions.1 =
                                        ui.add_enabled(enabled, button("Cancel")).dialog_cancel();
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
        (header_rect, output.platform_output.cursor_icon)
    };
    let (_, cursor) = render(vec![]);
    assert_eq!(cursor, egui::CursorIcon::Default);
    let (initial, cursor) = render(vec![]);
    assert_eq!(cursor, egui::CursorIcon::Default);
    let start = initial.min + egui::vec2(32.0, 24.0);

    // Hovering without press keeps the default cursor.
    let (hovered, cursor) = render(vec![egui::Event::PointerMoved(start)]);
    assert_eq!(hovered, initial);
    assert_eq!(cursor, egui::CursorIcon::Default);

    // Secondary button press neither moves the modal nor switches to the move cursor.
    let (secondary, cursor) = render(vec![egui::Event::PointerButton {
        pos: start,
        button: egui::PointerButton::Secondary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    }]);
    assert_eq!(secondary, initial);
    assert_eq!(cursor, egui::CursorIcon::Default);
    let (secondary_moved, cursor) = render(vec![egui::Event::PointerMoved(
        start + egui::vec2(12.0, 8.0),
    )]);
    assert_eq!(secondary_moved, initial);
    assert_eq!(cursor, egui::CursorIcon::Default);
    let (_, cursor) = render(vec![
        egui::Event::PointerButton {
            pos: start + egui::vec2(12.0, 8.0),
            button: egui::PointerButton::Secondary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        },
        egui::Event::PointerMoved(start),
    ]);
    assert_eq!(cursor, egui::CursorIcon::Default);

    // Primary press and drag show the omnidirectional move cursor and move the modal.
    let (_, cursor) = render(vec![
        egui::Event::PointerMoved(start),
        egui::Event::PointerButton {
            pos: start,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
    ]);
    assert_eq!(cursor, egui::CursorIcon::Move);

    let mut last_pos = start;
    for step in 1..=24 {
        let delta = egui::vec2(0.375, 0.25) * step as f32;
        last_pos = start + delta;
        let (moved, cursor) = render(vec![egui::Event::PointerMoved(last_pos)]);
        assert_eq!(cursor, egui::CursorIcon::Move);
        assert!((moved.min - initial.min - delta).length() < 1.0);
        assert_eq!(moved.size(), initial.size());
    }

    // Leaving and re-entering the viewport mid-drag keeps the drag origin intact.
    let (while_gone, _) = render(vec![egui::Event::PointerGone]);
    assert!((while_gone.min - initial.min - (last_pos - start)).length() < 1.0);
    let resume_delta = egui::vec2(30.0, 18.0);
    last_pos = start + resume_delta;
    let (resumed, cursor) = render(vec![egui::Event::PointerMoved(last_pos)]);
    assert_eq!(cursor, egui::CursorIcon::Move);
    assert!((resumed.min - initial.min - resume_delta).length() < 1.0);

    // Releasing the primary button restores the default cursor.
    let (_, cursor) = render(vec![egui::Event::PointerButton {
        pos: last_pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    }]);
    assert_eq!(cursor, egui::CursorIcon::Default);
}

fn only_top_modal_header_shows_move_cursor_when_dragged() {
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    let palette = ThemeChoice::Light.palette();
    let render = |events| {
        let mut headers = [egui::Rect::NOTHING; 2];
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
                modal(ui.ctx(), palette, "drag.bottom").show(ui.ctx(), |ui| {
                    ui.set_width(700.0);
                    headers[0] = header(ui, palette, "Bottom modal", "Underlying dialog.");
                });
                modal(ui.ctx(), palette, "drag.top").show(ui.ctx(), |ui| {
                    ui.set_width(360.0);
                    headers[1] = header(ui, palette, "Top modal", "Active dialog.");
                });
            },
        );
        output.textures_delta.clear();
        (headers, output.platform_output.cursor_icon)
    };
    render(vec![]);
    let ([bottom_header, top_header], cursor) = render(vec![]);
    assert_eq!(cursor, egui::CursorIcon::Default);

    // A point inside the wider bottom header that lies outside the top modal.
    let bottom_only = egui::pos2(bottom_header.left() + 16.0, bottom_header.center().y);
    assert!(bottom_header.contains(bottom_only));
    assert!(!top_header.contains(bottom_only));

    let ([after_bottom_press, _], cursor) = render(vec![
        egui::Event::PointerMoved(bottom_only),
        egui::Event::PointerButton {
            pos: bottom_only,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
    ]);
    assert_eq!(cursor, egui::CursorIcon::Default);
    assert_eq!(after_bottom_press, bottom_header);
    render(vec![egui::Event::PointerButton {
        pos: bottom_only,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    }]);

    // Dragging the top modal's header shows Move and restores Default on release.
    let top_point = top_header.center();
    let (_, cursor) = render(vec![
        egui::Event::PointerMoved(top_point),
        egui::Event::PointerButton {
            pos: top_point,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
    ]);
    assert_eq!(cursor, egui::CursorIcon::Move);
    let (_, cursor) = render(vec![egui::Event::PointerButton {
        pos: top_point,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    }]);
    assert_eq!(cursor, egui::CursorIcon::Default);
}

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

fn primary_button_highlights_on_hover_and_press_without_affecting_disabled_or_neighbor_buttons() {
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
                                primary_rect = ui.add_enabled(enabled, primary("OK", palette)).rect;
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

fn dialog_footer_uses_white_in_light_theme_and_supports_custom_fill() {
    let light = crate::theme::InterfaceStyle::Modern.palette(ThemeChoice::Light);
    assert_eq!(light.dialog_footer, egui::Color32::WHITE);
    let classic_light = crate::theme::InterfaceStyle::Classic.palette(ThemeChoice::Light);
    assert_eq!(classic_light.dialog_footer, egui::Color32::WHITE);

    let custom = egui::Color32::from_rgb(240, 244, 248);
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    ThemeChoice::Light.apply(&ctx);
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(520.0, 200.0),
            )),
            ..Default::default()
        },
        |ui| {
            ui.set_width(480.0);
            DialogFooter::new(light).fill(custom).show(ui, |ui| {
                let _ = ui.add(primary("Save", light));
                let _ = ui.add(button("Cancel"));
            });
        },
    );
    output.textures_delta.clear();
    let has_custom_fill = output.shapes.iter().any(|clipped| {
        matches!(
            &clipped.shape,
            egui::Shape::Rect(rect) if rect.fill == custom
        )
    });
    assert!(
        has_custom_fill,
        "DialogFooter should paint its configured fill color"
    );
}

fn dialog_header_uses_white_in_light_theme_and_supports_custom_fill() {
    let light = crate::theme::InterfaceStyle::Modern.palette(ThemeChoice::Light);
    assert_eq!(light.dialog_header, egui::Color32::WHITE);
    let classic_light = crate::theme::InterfaceStyle::Classic.palette(ThemeChoice::Light);
    assert_eq!(classic_light.dialog_header, egui::Color32::WHITE);

    let custom = egui::Color32::from_rgb(235, 240, 248);
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    ThemeChoice::Light.apply(&ctx);
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(520.0, 200.0),
            )),
            ..Default::default()
        },
        |ui| {
            ui.set_width(480.0);
            DialogHeader::new(light, "Title", "Description")
                .fill(custom)
                .show(ui);
        },
    );
    output.textures_delta.clear();
    let has_custom_fill = output.shapes.iter().any(|clipped| {
        matches!(
            &clipped.shape,
            egui::Shape::Rect(rect) if rect.fill == custom
        )
    });
    assert!(
        has_custom_fill,
        "DialogHeader should paint its configured fill color"
    );
}

fn click_outside_a_dialog_does_not_dismiss_it() {
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    let palette = ThemeChoice::Light.palette();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1100.0, 700.0));
    let mut frame = 0u32;
    let mut render = |events: Vec<egui::Event>| {
        let mut dismissed_now = false;
        let mut backdrop_clicked = false;
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                time: Some(f64::from(frame) * 0.1),
                ..Default::default()
            },
            |ui| {
                let response =
                    DialogScaffold::new("dismiss.outside", 280.0).show(ui.ctx(), palette, |ui| {
                        ui.label("Configure Review");
                    });
                dismissed_now = dismissed(&response);
                backdrop_clicked = response.backdrop_response.clicked();
            },
        );
        output.textures_delta.clear();
        frame += 1;
        (dismissed_now, backdrop_clicked)
    };

    let (dismissed_now, backdrop_clicked) = render(vec![]);
    assert!(!dismissed_now);
    assert!(!backdrop_clicked);
    let dialog = ctx
        .memory(|memory| memory.area_rect(Id::unique("dismiss.outside")))
        .unwrap();
    let outside = egui::pos2(screen.right() - 8.0, screen.bottom() - 8.0);
    assert!(
        screen.contains(outside) && !dialog.contains(outside),
        "{outside:?} {dialog:?}"
    );

    let press = |pressed| egui::Event::PointerButton {
        pos: outside,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    render(vec![egui::Event::PointerMoved(outside)]);
    let (dismissed_now, _) = render(vec![egui::Event::PointerMoved(outside), press(true)]);
    assert!(!dismissed_now);
    let (dismissed_now, backdrop_clicked) =
        render(vec![egui::Event::PointerMoved(outside), press(false)]);
    assert!(backdrop_clicked);
    assert!(!dismissed_now);

    let (dismissed_now, _) = render(vec![key_event(
        egui::Key::Escape,
        false,
        egui::Modifiers::NONE,
    )]);
    assert!(dismissed_now);
}

#[test]
fn classic_dialog_sections_expose_one_flat_background() {
    use crate::theme::InterfaceStyle;
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for style in [InterfaceStyle::Classic, InterfaceStyle::Modern] {
            let ctx = egui::Context::default();
            let palette = style.palette(theme);
            let classic = style == InterfaceStyle::Classic;
            let background = match (style, theme) {
                (InterfaceStyle::Classic, ThemeChoice::Light) => palette.panel_alt,
                (InterfaceStyle::Classic, ThemeChoice::Dark) => palette.panel,
                (InterfaceStyle::Modern, _) => palette.header,
            };
            assert_eq!(frame(&ctx, palette).fill, background);
            let mut frames = Vec::new();
            let mut output = ctx.run_ui(Default::default(), |ui| {
                modal(ui.ctx(), palette, "dialog.surface").show(ui.ctx(), |ui| {
                    frames.clear();
                    for fill in [palette.header, palette.panel] {
                        section(ui, fill, Margin::same(18), |ui| {
                            let section = ui
                                .stack()
                                .iter()
                                .find(|node| node.kind() == Some(egui::UiKind::Frame))
                                .unwrap();
                            frames.push((section.frame().fill, section.frame().corner_radius));
                        });
                    }
                });
            });
            output.textures_delta.clear();
            let expected = [palette.header, palette.panel].map(|fill| {
                (
                    if classic {
                        egui::Color32::TRANSPARENT
                    } else {
                        fill
                    },
                    egui::CornerRadius::same(palette.panel_radius),
                )
            });
            assert_eq!(frames, expected);
        }
    }
}
