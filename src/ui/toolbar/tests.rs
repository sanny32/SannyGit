mod caption_tests {
    use super::super::*;
    use crate::theme::ThemeChoice;
    use eframe::egui::{self, Context, Pos2, RawInput};

    #[test]
    fn remote_tooltip_includes_the_selected_remote() {
        for locale in ["en", "ru"] {
            for operation in [
                crate::remotes::Operation::Pull,
                crate::remotes::Operation::Push,
                crate::remotes::Operation::Fetch,
                crate::remotes::Operation::Sync,
            ] {
                let text = remote_help(operation, Some("origin"));
                assert!(text.contains("origin") && !text.contains('{'), "{text}");
                let key = match operation {
                    crate::remotes::Operation::Pull => "Pull remote commits from the %{repository} into the current branch.",
                    crate::remotes::Operation::Push => "Push local commits to the %{repository}.",
                    crate::remotes::Operation::Fetch => "Fetch branches and tags from the %{repository}.",
                    crate::remotes::Operation::Sync => "Push local commits to the %{repository}, then pull possible remote changes (fast-forward only).",
                };
                assert!(crate::i18n::translate_for_test(locale, key).contains("%{repository}"));
            }
        }
    }

    #[test]
    fn toolbar_captions_fit_their_buttons_in_both_languages() {
        let left_labels = [
            "Pull",
            "Sync",
            "Push",
            "Stage",
            "Unstage",
            "Discard",
            "Save Stash",
            "Log",
            "Merge",
            "Rebase",
        ];
        let font_size = ui_font_size();
        for locale in ["en", "ru"] {
            for label in left_labels.into_iter().chain(["Settings"]) {
                let caption =
                    crate::i18n::translate_for_test(locale, toolbar_caption_key(label).unwrap());
                assert!(
                    !caption.ends_with('.'),
                    "{locale}: toolbar caption for {label:?} should not be abbreviated: {caption:?}"
                );
            }
            for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
                for style in [
                    crate::theme::InterfaceStyle::Classic,
                    crate::theme::InterfaceStyle::Modern,
                ] {
                    let ctx = Context::default();
                    crate::theme::install_fonts(&ctx);
                    egui_extras::install_image_loaders(&ctx);
                    theme.apply_style(&ctx, style);
                    let palette = style.palette(theme);
                    let modern = style == crate::theme::InterfaceStyle::Modern;
                    let height = if modern { 68.0 } else { 56.0 };
                    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 700.0));
                    let mut left_rects = Vec::new();
                    let mut settings_rect = Rect::NOTHING;
                    let mut toolbar_rect = Rect::NOTHING;
                    let mut output = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(screen),
                            ..Default::default()
                        },
                        |ui| {
                            let response = Panel::top("working_tree.v3.toolbar.test")
                                .exact_size(height)
                                .frame(Frame::new().fill(palette.header).inner_margin(Margin {
                                    left: 8,
                                    right: 8,
                                    top: 4,
                                    bottom: 4,
                                }))
                                .show(ui, |ui| {
                                    ui.horizontal_centered(|ui| {
                                        if modern {
                                            brand(ui, palette);
                                            ui.add_space(12.0);
                                        }
                                        for label in left_labels {
                                            if matches!(
                                                label,
                                                "Stage" | "Save Stash" | "Log" | "Merge"
                                            ) {
                                                ui.separator();
                                            }
                                            let caption = crate::i18n::translate_for_test(
                                                locale,
                                                toolbar_caption_key(label).unwrap(),
                                            );
                                            let width =
                                                action_button_width(ui, &caption, font_size);
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(width, TOOLBAR_BUTTON_HEIGHT),
                                                Layout::top_down(Align::Center),
                                                |ui| {
                                                    ui.set_min_width(width);
                                                    left_rects.push(
                                                        toolbar_button(
                                                            ui,
                                                            (label, font_size, Some(caption)),
                                                            true,
                                                            palette,
                                                            width,
                                                            false,
                                                            |_, _, _| {},
                                                        )
                                                        .rect,
                                                    );
                                                },
                                            );
                                        }
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                let caption = crate::i18n::translate_for_test(
                                                    locale,
                                                    toolbar_caption_key("Settings").unwrap(),
                                                );
                                                let width =
                                                    action_button_width(ui, &caption, font_size);
                                                settings_rect = toolbar_button(
                                                    ui,
                                                    ("Settings", font_size, Some(caption)),
                                                    true,
                                                    palette,
                                                    width,
                                                    false,
                                                    |_, _, _| {},
                                                )
                                                .rect;
                                            },
                                        );
                                    });
                                });
                            toolbar_rect = response.response.rect;
                        },
                    );
                    output.textures_delta.clear();

                    let mut rects = left_rects.clone();
                    rects.push(settings_rect);
                    let expected_captions: Vec<_> = left_labels
                        .into_iter()
                        .chain(["Settings"])
                        .map(|label| {
                            crate::i18n::translate_for_test(
                                locale,
                                toolbar_caption_key(label).unwrap(),
                            )
                        })
                        .collect();
                    let labels: Vec<_> = output
                        .shapes
                        .iter()
                        .filter_map(|shape| match &shape.shape {
                            egui::Shape::Text(text)
                                if expected_captions.contains(&text.galley.job.text) =>
                            {
                                Some(text)
                            }
                            _ => None,
                        })
                        .collect();
                    assert_eq!(labels.len(), rects.len());
                    for (text, button) in labels.iter().zip(&rects) {
                        let bounds = text.galley.rect.translate(text.pos.to_vec2());
                        assert!(
                            button.expand(0.5).contains_rect(bounds),
                            "{locale} {style:?}: caption {:?} overflows {button:?}: {bounds:?}",
                            text.galley.job.text
                        );
                        assert!(
                            !text.galley.elided,
                            "{locale} {style:?}: caption {:?} is truncated",
                            text.galley.job.text
                        );
                        assert!(
                            toolbar_rect.expand(0.5).contains_rect(*button),
                            "{locale} {style:?}: button {:?} overflows toolbar {toolbar_rect:?}: {button:?}",
                            text.galley.job.text
                        );
                    }
                    for pair in left_rects.windows(2) {
                        assert!(
                            pair[0].right() <= pair[1].left() + 0.5,
                            "{locale} {style:?}: adjacent toolbar buttons overlap: {:?} and {:?}",
                            pair[0],
                            pair[1]
                        );
                    }
                    let last_left = left_rects.last().unwrap();
                    assert!(
                        last_left.right() < settings_rect.left(),
                        "{locale} {style:?}: toolbar buttons reach Settings at 1100px: last={last_left:?}, settings={settings_rect:?}"
                    );
                    let has_tagline = output.shapes.iter().any(|shape| {
                        matches!(
                            &shape.shape,
                            egui::Shape::Text(text)
                                if text.galley.job.text == crate::branding::APP_TAGLINE
                        )
                    });
                    assert_eq!(
                        has_tagline, modern,
                        "{locale} {theme:?} {style:?}: unexpected toolbar tagline presence"
                    );
                }
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod menu_tests {
    use super::super::*;
    use crate::{menu::EditAction, theme::ThemeChoice};
    use eframe::egui::{self, Context, Event, Id, OutputCommand, RawInput};

    #[test]
    fn edit_menu_preserves_target_selection_and_uses_text_edit_undo_history() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            let context = Context::default();
            theme.apply(&context);
            let id = Id::unique("edit.menu.test.field");
            let mut text = "Selected text".to_owned();
            let mut frame = |action: Option<EditAction>, events: Vec<Event>| {
                let mut output = context.run_ui(
                    RawInput {
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        if action.is_none() {
                            ui.memory_mut(|memory| memory.request_focus(id));
                        }
                        remember_edit_target(ui.ctx());
                        if let Some(action) = action {
                            // Opening a menu can move focus to its buttons.
                            ui.memory_mut(|memory| memory.request_focus(Id::unique("menu.button")));
                            perform_edit(ui.ctx(), action);
                        }
                        ui.add(crate::ui::controls::singleline(&mut text).id(id));
                    },
                );
                output.textures_delta.clear();
                (text.clone(), output)
            };
            frame(None, vec![]);
            frame(Some(EditAction::SelectAll), vec![]);
            let state = egui::text_edit::TextEditState::load(&context, id).unwrap();
            assert_eq!(
                state
                    .cursor
                    .char_range()
                    .unwrap()
                    .slice_str("Selected text"),
                "Selected text"
            );
            let (value, output) = frame(Some(EditAction::Copy), vec![]);
            assert_eq!(value, "Selected text");
            assert!(output.platform_output.commands.iter().any(|command| {
                matches!(command, OutputCommand::CopyText(text) if text == "Selected text")
            }));
            assert_eq!(frame(Some(EditAction::Cut), vec![]).0, "");
            assert_eq!(frame(Some(EditAction::Undo), vec![]).0, "Selected text");
            assert_eq!(frame(Some(EditAction::Redo), vec![]).0, "");
            let (_, output) = frame(Some(EditAction::Paste), vec![]);
            assert!(output.viewport_output.values().any(|viewport| {
                viewport
                    .commands
                    .iter()
                    .any(|command| matches!(command, egui::ViewportCommand::RequestPaste))
            }));
            assert_eq!(
                frame(None, vec![Event::Paste("Pasted text".into())]).0,
                "Pasted text"
            );
        }
    }

    #[test]
    fn edit_shortcuts_use_os_conventions_and_leave_unimplemented_items_alone() {
        use egui::{Key, Modifiers};
        for (key_id, key) in [
            ("edit.undo", Key::Z),
            ("edit.cut", Key::X),
            ("edit.copy", Key::C),
            ("edit.paste", Key::V),
            ("edit.select_all", Key::A),
        ] {
            let shortcut = EditAction::from_label_key(key_id).unwrap().shortcut();
            assert_eq!(shortcut.logical_key, key);
            assert_eq!(shortcut.modifiers, Modifiers::CTRL);
        }
        let redo = EditAction::Redo.shortcut();
        assert_eq!(
            redo.logical_key,
            if cfg!(windows) { Key::Y } else { Key::Z }
        );
        assert_eq!(redo.modifiers.shift, !cfg!(windows));
        assert!(EditAction::from_label_key("Merge…").is_none());
        let context = Context::default();
        for action in [EditAction::Cut, EditAction::Paste, EditAction::SelectAll] {
            perform_edit(&context, action);
            assert!(context.memory(|memory| memory.focused()).is_none());
            assert!(context.input(|input| input.events.is_empty()));
        }
    }
}
