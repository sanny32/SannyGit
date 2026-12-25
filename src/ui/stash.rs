use super::controls::dialog_style::DialogResponse;
use super::controls::{
    dialog_style,
    file_table::{self, Columns},
    tooltips::TooltipResponse,
};
use crate::app::{ai_assistant::AssistantKind, stash::Action, SannyGitApp};
use eframe::egui::{self, Align, Button, Layout, RichText, ScrollArea, TextEdit};

mod entry_table;

pub fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let allowed = app.stash_allowed();
    let busy = app.busy();
    let palette = app.palette();
    let generating_desc = app.ai_assistant.is_running(AssistantKind::StashDescription);
    let desc_blocker = app.ai_stash_description_blocker();
    let Some(dialog) = app.dialogs.stash_dialog.as_mut() else {
        return;
    };
    let mut close = false;
    let mut load_files = false;
    let mut action = None;
    let mut reload = false;
    let mut generate_desc = false;
    let mut cancel_desc = false;
    let managing = dialog.managing;
    let modal_id = if managing {
        "stash.manage.dialog"
    } else {
        "stash.dialog"
    };
    dialog_style::DialogScaffold::new(modal_id, if managing { 680.0 } else { 500.0 }).header(if managing { "Saved Stashes" } else { "Save Stash" }, if managing { "Apply keeps the stash. Pop removes it after a successful apply." } else { "Save staged and unstaged changes for later." }, super::controls::icons::Icon::Stash).show(ctx, palette, |ui| {
        dialog_style::section(ui, palette.header, egui::Margin::symmetric(14, 10), |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            if !managing {
                if !dialog.paths.is_empty() {
                    ui.label(crate::i18n::tr_msg("Selected files:"));
                    file_table::show(ui, palette, Columns::Path, 92.0, dialog.paths.len(), |index| {
                        (dialog.paths[index].as_str(), None)
                    });
                }
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr_msg("Message:"));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if generating_desc {
                            if ui
                                .add(Button::new(crate::i18n::tr_msg("Cancel")))
                                .help_text(crate::i18n::tr_msg("Cancel AI stash description"))
                                .clicked()
                            {
                                cancel_desc = true;
                            }
                            crate::ui::controls::spinner::show(ui);
                        } else {
                            let button = ui.add_enabled(
                                !busy && desc_blocker.is_none(),
                                Button::image_and_text(
                                    super::controls::icons::image(
                                        super::controls::icons::Icon::Sparkles,
                                        palette.text,
                                        14.0,
                                    ),
                                    crate::i18n::tr_msg("AI Description"),
                                )
                                .gap(4.0),
                            );
                            let response = if let Some(reason) = desc_blocker {
                                button.disabled_help_text(crate::i18n::tr_msg(reason))
                            } else {
                                button.help_text(crate::i18n::tr_msg(
                                    "Generate a concise stash description using AI",
                                ))
                            };
                            generate_desc = response.clicked();
                        }
                    });
                });
                message_editor(ui, &mut dialog.message, !busy);
                ui.add_enabled(
                    !busy,
                    egui::Checkbox::new(
                        &mut dialog.include_untracked,
                        crate::i18n::tr_msg("Include untracked files"),
                    ),
                );
            } else {
                ui.horizontal(|ui| {
                    ui.strong(crate::i18n::tr_msg("Saved stashes"));
                    if ui.add_enabled(!busy, Button::new(crate::i18n::tr_msg("Reload list"))).clicked() { reload = true; }
                });
                if let Some(selected) = entry_table::show(ui, dialog, palette, !busy)
                    .filter(|&selected| dialog.selected != Some(selected))
                {
                    dialog.selected = Some(selected);
                    dialog.rename_message = dialog.entries[selected].message.clone();
                    dialog.invalidate_entry_files();
                    dialog.error = None;
                    load_files = dialog.entries_current;
                }
                if dialog.selected.is_some() {
                    const FILES_HEIGHT: f32 = 92.0;
                    let paths = dialog.entry_files.as_deref().unwrap_or_default();
                    ui.scope(|ui| {
                        ui.set_min_height(FILES_HEIGHT);
                        file_table::show(ui, palette, Columns::FileAndRelativePath, FILES_HEIGHT, paths.len(), |index| {
                            (paths[index].as_str(), None)
                        });
                    });
                }
                let selected_ready = allowed && dialog.entries_current && dialog.selected_entry().is_some();
                let entry_ready = selected_ready && dialog.entry_files.is_some();
                ui.horizontal(|ui| {
                    if ui.add_enabled(entry_ready, Button::new(crate::i18n::tr_msg("Apply"))).disabled_help_text(crate::i18n::tr_msg("Select a stash. Applying requires a clean working tree.")).clicked() { action = Some(Action::Apply); }
                    if ui.add_enabled(entry_ready, Button::new(crate::i18n::tr_msg("Pop"))).help_text(crate::i18n::tr_msg("Apply and then remove this entry. Conflicts or apply errors retain the entry.")).clicked() { action = Some(Action::Pop); }
                    if ui.add_enabled(entry_ready && dialog.confirm_drop, Button::new(crate::i18n::tr_msg("Drop"))).disabled_help_text(crate::i18n::tr_msg("Confirm deletion below.")).clicked() { action = Some(Action::Drop); }
                });
                ui.add_enabled(
                    !busy,
                    egui::Checkbox::new(
                        &mut dialog.restore_index,
                        crate::i18n::tr_msg("Restore staged state"),
                    ),
                )
                    .help_text(crate::i18n::tr_msg("Restore the original staging state with git stash apply --index. Uncheck to apply tracked contents as unstaged changes."));
                let confirmation = dialog.selected_entry().zip(dialog.selected).map_or_else(
                    || crate::i18n::tr_msg("Select a stash to confirm deletion"),
                    |(entry, index)| {
                        crate::i18n::tr_args(
                            "Confirm deleting stash@{%{index}}: %{message}",
                            &[("index", &index.to_string()), ("message", &entry.message)],
                        )
                    },
                );
                ui.scope(|ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    ui.add_enabled(entry_ready, egui::Checkbox::new(&mut dialog.confirm_drop, &confirmation)).help_text(confirmation);
                });
                let rename_ready = entry_ready
                    && !dialog.rename_message.trim().is_empty()
                    && dialog
                        .selected_entry()
                        .is_some_and(|entry| entry.message != dialog.rename_message);
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr_msg("Rename:"));
                    let width = (ui.available_width() - 88.0).max(80.0);
                    let response = ui.add_enabled(
                        selected_ready,
                        crate::ui::controls::singleline(&mut dialog.rename_message).desired_width(width),
                    );
                    if dialog.focus_rename && selected_ready {
                        response.request_focus();
                        dialog.focus_rename = false;
                    }
                    if ui
                        .add_enabled(rename_ready, Button::new(crate::i18n::tr_msg("Rename")))
                        .help_text(crate::i18n::tr_msg("Store this message on the selected stash"))
                        .clicked()
                    {
                        action = Some(Action::Rename);
                    }
                });
            }
            let message = crate::i18n::tr_msg(&dialog.status);
            let color = palette.muted;
            super::controls::dialog_style::text_line(ui, RichText::new(&message).color(color), 26.0).help_text(&message);
        });
        dialog_style::footer(ui, palette, |ui| {
            if ui
                .add_enabled(
                    !busy,
                    dialog_style::button(if managing { "Close" } else { "Cancel" }),
                )
                .disabled_help_text(crate::i18n::tr_msg("Wait for the current operation to finish."))
                .dialog_cancel()
            {
                close = true;
            }
            if !managing
                && ui
                    .add_enabled(allowed, dialog_style::primary("Save Stash", palette))
                    .dialog_accept()
            {
                action = Some(Action::Save);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                if ui
                    .add_enabled(
                        !busy,
                        Button::new(crate::i18n::tr_msg(if managing {
                            "Save new stash…"
                        } else {
                            "Saved stashes…"
                        })),
                    )
                    .clicked()
                {
                    dialog.managing = !managing;
                    dialog.invalidate_entry_files();
                    dialog.status = if dialog.managing {
                        "Select a saved stash."
                    } else {
                        ""
                    }
                    .into();
                    reload = dialog.managing;
                }
            });
        });
    });
    if close {
        if generating_desc {
            app.cancel_ai_assistant();
        }
        app.dialogs.stash_dialog = None;
    } else if cancel_desc {
        app.cancel_ai_assistant();
    } else if generate_desc {
        app.start_ai_stash_description();
    }
    if reload {
        app.reload_stashes();
    }
    if load_files {
        app.load_selected_stash_files();
    }
    if let Some(action) = action {
        app.run_stash(action);
    }
}

fn message_editor(ui: &mut egui::Ui, message: &mut String, enabled: bool) -> egui::Response {
    // Keep the input border outside the scrolling text so it remains fully visible.
    let frame = egui::Frame::new()
        .fill(ui.visuals().text_edit_bg_color())
        .corner_radius(ui.visuals().widgets.inactive.corner_radius)
        .inner_margin(4)
        .show(ui, |ui| {
            ScrollArea::vertical()
                .id_salt("stash.message.scroll")
                .min_scrolled_height(118.0)
                .max_height(118.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_enabled(
                        enabled,
                        TextEdit::multiline(message)
                            .id(egui::Id::unique("stash.message"))
                            .frame(egui::Frame::NONE)
                            .desired_width(f32::INFINITY)
                            .desired_rows(1)
                            .min_size(egui::vec2(0.0, 118.0))
                            .hint_text(crate::i18n::tr_msg("Optional stash message")),
                    )
                })
                .inner
        });
    dialog_style::preserve_multiline_enter(&frame.inner);
    let visuals = ui.style().interact(&frame.inner);
    ui.painter().rect_stroke(
        frame.response.rect,
        visuals.corner_radius,
        visuals.bg_stroke,
        egui::StrokeKind::Inside,
    );
    frame.response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{install_fonts, InterfaceStyle, ThemeChoice};

    #[test]
    fn message_border_is_not_clipped_with_empty_or_scrolling_text() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            let ctx = egui::Context::default();
            install_fonts(&ctx);
            theme.apply(&ctx);
            let mut baseline = None;
            for mut message in [String::new(), "Long message line\n".repeat(100)] {
                for focused in [false, true] {
                    for _ in 0..3 {
                        let mut rect = egui::Rect::NOTHING;
                        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                            ui.set_width(470.0);
                            if focused {
                                ui.memory_mut(|memory| {
                                    memory.request_focus(egui::Id::unique("stash.message"))
                                });
                            }
                            let response = message_editor(ui, &mut message, true);
                            rect = response.rect;
                        });
                        output.textures_delta.clear();
                        assert_eq!(rect.height(), 126.0);
                        if let Some(before) = baseline {
                            assert_eq!(rect, before);
                        } else {
                            baseline = Some(rect);
                        }
                        assert!(
                            output.shapes.iter().any(|shape| {
                                matches!(&shape.shape, egui::Shape::Rect(border)
                                if border.rect == rect && border.stroke.width > 0.0
                                    && shape.clip_rect.contains_rect(rect))
                            }),
                            "The complete input border must remain visible"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn stash_dialog_keeps_compact_geometry_and_controls_across_states() {
        for (theme, style, size) in [
            (
                ThemeChoice::Light,
                InterfaceStyle::Classic,
                egui::vec2(1100.0, 700.0),
            ),
            (
                ThemeChoice::Dark,
                InterfaceStyle::Modern,
                egui::vec2(1536.0, 1024.0),
            ),
        ] {
            for (managing, selected) in [(false, false), (true, false), (true, true)] {
                let ctx = egui::Context::default();
                install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                app.settings.interface_style = style;
                app.dialogs.stash_dialog = Some(crate::mock_data::stash_dialog());
                app.dialogs.stash_dialog.as_mut().unwrap().managing = managing;
                app.dialogs.stash_dialog.as_mut().unwrap().selected = selected.then_some(0);
                let mut baseline = None;
                let mut controls = None;
                for stage in 0..6 {
                    let dialog = app.dialogs.stash_dialog.as_mut().unwrap();
                    match stage {
                        0 => {
                            dialog.entries.clear();
                            dialog.entries_current = false;
                        }
                        1 => {
                            dialog.entries = crate::mock_data::stash_entries();
                            dialog.entries_current = true;
                        }
                        2 => {
                            dialog.entry_files =
                                selected.then(|| vec![crate::mock_data::changes().remove(0).path]);
                        }
                        3 => {
                            dialog.error =
                                Some("Could not apply stash; entry retained. ".repeat(100));
                        }
                        4 => {
                            dialog.error = None;
                            dialog.status = "Stash operation in progress…".into();
                        }
                        _ => {
                            dialog.message = "Long message line\n".repeat(100);
                            dialog.entries[0].message = "Very long stash message ".repeat(100);
                            dialog.confirm_drop = true;
                        }
                    }
                    for frame in 0..4 {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    size,
                                )),
                                ..Default::default()
                            },
                            |ui| show(ui.ctx(), &mut app),
                        );
                        output.textures_delta.clear();
                        if frame < 3 {
                            continue;
                        }
                        let rect = ctx
                            .memory(|memory| {
                                memory.area_rect(egui::Id::unique(if managing {
                                    "stash.manage.dialog"
                                } else {
                                    "stash.dialog"
                                }))
                            })
                            .unwrap();
                        assert!(
                            egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect),
                            "Stash dialog overflow: {rect:?} at {size:?}"
                        );
                        assert!(
                            rect.height()
                                < if selected {
                                    550.0
                                } else if managing {
                                    450.0
                                } else {
                                    380.0
                                },
                            "Stash dialog has excess height: {rect:?}"
                        );
                        if let Some(before) = baseline {
                            assert_eq!(
                                rect, before,
                                "Stash dialog resized at stage {stage}: {theme:?} {style:?}"
                            );
                        } else {
                            baseline = Some(rect);
                        }
                        let positions = output
                            .shapes
                            .iter()
                            .filter_map(|shape| match &shape.shape {
                                egui::Shape::Text(text)
                                    if [
                                        "Message:",
                                        "Include untracked files",
                                        "Save Stash",
                                        "Saved stashes",
                                        "Reload list",
                                        "Restore staged state",
                                        "Apply",
                                        "Pop",
                                        "Drop",
                                        "Close",
                                        "Cancel",
                                    ]
                                    .contains(&text.galley.job.text.as_str()) =>
                                {
                                    Some((text.galley.job.text.clone(), text.pos))
                                }
                                _ => None,
                            })
                            .collect::<Vec<_>>();
                        assert_eq!(positions.len(), if managing { 7 } else { 5 });
                        assert!(rect.width() < if managing { 700.0 } else { 520.0 });
                        if let Some(before) = &controls {
                            assert_eq!(
                                &positions, before,
                                "Stash controls moved at stage {stage}: {theme:?} {style:?}"
                            );
                        } else {
                            controls = Some(positions);
                        }
                    }
                }
            }
        }
    }
}
