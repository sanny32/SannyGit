use super::heading;
use crate::{
    app::{SannyGitApp, ShortcutConflict},
    theme::Palette,
    ui::controls::{selectable_row, singleline},
};
use eframe::egui::{
    self, Align, Frame, Key, Label, Layout, RichText, ScrollArea, Sense, Ui, UiBuilder, Vec2,
};
const COMMAND_COLUMN_MIN: f32 = 80.0;
const SHORTCUT_COLUMN_MIN: f32 = 72.0;
const DEFAULT_COLUMN_MIN: f32 = 64.0;
const SHORTCUT_COLUMN_MAX: f32 = 360.0;
const DEFAULT_COLUMN_MAX: f32 = 280.0;

fn shortcut_column_id() -> egui::Id {
    egui::Id::unique("preferences.shortcuts.column_widths")
}

fn shortcut_column_widths(ui: &mut Ui, width: f32) -> [f32; 3] {
    let stored = ui
        .data_mut(|data| data.get_persisted::<[f32; 2]>(shortcut_column_id()))
        .unwrap_or([108.0, 84.0]);
    fit_shortcut_columns(width, stored)
}

fn fit_shortcut_columns(width: f32, stored: [f32; 2]) -> [f32; 3] {
    let mut shortcut = stored[0].clamp(SHORTCUT_COLUMN_MIN, SHORTCUT_COLUMN_MAX);
    let mut default = stored[1].clamp(DEFAULT_COLUMN_MIN, DEFAULT_COLUMN_MAX);
    let max_pair = (width - COMMAND_COLUMN_MIN).max(SHORTCUT_COLUMN_MIN + DEFAULT_COLUMN_MIN);
    if shortcut + default > max_pair {
        let overflow = shortcut + default - max_pair;
        let from_shortcut = overflow.min((shortcut - SHORTCUT_COLUMN_MIN).max(0.0));
        shortcut -= from_shortcut;
        default = (default - (overflow - from_shortcut)).max(DEFAULT_COLUMN_MIN);
    }
    [width - shortcut - default, shortcut, default]
}

fn drag_shortcut_columns(width: f32, stored: &mut [f32; 2], separator: usize, delta: f32) {
    if separator == 0 {
        let max_shortcut = (width - COMMAND_COLUMN_MIN - stored[1])
            .clamp(SHORTCUT_COLUMN_MIN, SHORTCUT_COLUMN_MAX);
        stored[0] = (stored[0] - delta).clamp(SHORTCUT_COLUMN_MIN, max_shortcut);
        return;
    }
    let pair = stored[0] + stored[1];
    let max_shortcut = (pair - DEFAULT_COLUMN_MIN).clamp(SHORTCUT_COLUMN_MIN, SHORTCUT_COLUMN_MAX);
    let shortcut = (stored[0] + delta).clamp(SHORTCUT_COLUMN_MIN, max_shortcut);
    stored[1] = pair - shortcut;
    stored[0] = shortcut;
}

fn shortcut_header(ui: &mut Ui, palette: Palette, width: f32, columns: [f32; 3]) {
    // Same band as the file and journal tables: header fill and a bottom rule.
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, palette.header);
    crate::ui::header_separator(ui, rect, palette);
    let mut cells = ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink2(Vec2::new(6.0, 1.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    shortcut_cell(
        &mut cells,
        columns[0],
        RichText::new(crate::i18n::tr_msg("Command")),
    );
    shortcut_cell(
        &mut cells,
        columns[1],
        RichText::new(crate::i18n::tr_msg("Shortcut")),
    );
    shortcut_cell(
        &mut cells,
        columns[2],
        RichText::new(crate::i18n::tr_msg("Default")),
    );
    let mut x = rect.left() + 6.0 + columns[0];
    let mut stored = [columns[1], columns[2]];
    let mut changed = false;
    for separator in 0..2 {
        if let Some(delta) = crate::ui::controls::table_header_splitter(
            ui,
            ("preferences.shortcuts.resize", separator),
            x,
            rect,
            palette,
        ) {
            drag_shortcut_columns(width, &mut stored, separator, delta);
            changed = true;
        }
        x += columns[1];
    }
    if changed {
        ui.data_mut(|data| data.insert_persisted(shortcut_column_id(), stored));
    }
}

fn shortcut_cell(ui: &mut Ui, width: f32, text: RichText) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, ui.available_height()), Sense::hover());
    let mut cell = ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink2(Vec2::new(4.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    cell.add(Label::new(text).truncate());
}

fn remember_shortcut(
    app: &mut SannyGitApp,
    ui: &Ui,
    shortcut: Option<eframe::egui::KeyboardShortcut>,
) {
    app.settings.settings_window.shortcut_pending = shortcut;
    app.settings.settings_window.shortcut_assign_text = shortcut
        .map(|shortcut| crate::shortcuts::format_shortcut_text(ui.ctx(), shortcut))
        .unwrap_or_default();
}

pub(super) fn keyboard_shortcuts_page(ui: &mut Ui, app: &mut SannyGitApp, palette: Palette) {
    use crate::shortcuts::{self, format_shortcut_text, shortcut_from_input};
    use eframe::egui::Event;

    let assign_id = ui.scope_id().with("preferences.shortcuts.assign");
    heading(ui, &crate::i18n::tr_msg("Keyboard Shortcuts"));
    ui.add(
        singleline(&mut app.settings.settings_window.shortcut_filter)
            .hint_text(crate::i18n::tr_msg("Filter"))
            .desired_width(ui.available_width()),
    );
    ui.add_space(4.0);
    let filter = app
        .settings
        .settings_window
        .shortcut_filter
        .trim()
        .to_lowercase();
    let column_width = (ui.available_width() - 12.0).max(120.0);
    let columns = shortcut_column_widths(ui, column_width);
    let bar_height = ui.spacing().interact_size.y + 8.0;
    let conflict_height = if app.settings.settings_window.shortcut_conflict.is_some() {
        56.0
    } else {
        0.0
    };
    // Keep the command list in its own box so the last row cannot cover the editor.
    let table_height = (ui.available_height() - bar_height - conflict_height - 6.0).max(80.0);
    Frame::new()
        .fill(ui.visuals().text_edit_bg_color())
        .stroke((1.0, palette.border))
        .inner_margin(0)
        .show(ui, |ui| {
            ui.set_min_height(table_height);
            ui.set_max_height(table_height);
            ui.spacing_mut().item_spacing.y = 0.0;
            shortcut_header(ui, palette, column_width, columns);
            let list_height = ui.available_height().max(40.0);
            ScrollArea::vertical()
                .id_salt("preferences.shortcuts.list")
                .auto_shrink([false, false])
                .max_height(list_height)
                .show(ui, |ui| {
                    for command in shortcuts::catalog() {
                        if !filter.is_empty()
                            && !command.label().to_lowercase().contains(&filter)
                            && !command.category().to_lowercase().contains(&filter)
                        {
                            continue;
                        }
                        let selected = app.settings.settings_window.shortcut_selected.as_deref()
                            == Some(command.id);
                        let shortcuts = &app.settings.settings_window.preferences.shortcuts;
                        let effective = shortcuts.effective(command.id);
                        let shortcut_text = effective
                            .map(|shortcut| format_shortcut_text(ui.ctx(), shortcut))
                            .unwrap_or_default();
                        let default_text = if shortcuts.is_customized(command.id) {
                            command
                                .default
                                .map(|shortcut| format_shortcut_text(ui.ctx(), shortcut))
                                .unwrap_or_default()
                        } else {
                            String::new()
                        };
                        let response = selectable_row(ui, selected, 22.0, |ui| {
                            shortcut_cell(ui, columns[0], RichText::new(command.label()));
                            shortcut_cell(ui, columns[1], RichText::new(shortcut_text));
                            shortcut_cell(
                                ui,
                                columns[2],
                                RichText::new(default_text).color(palette.muted),
                            );
                        });
                        if response.double_clicked() {
                            ui.memory_mut(|memory| memory.request_focus(assign_id));
                        }
                        if response.clicked() {
                            app.settings.settings_window.shortcut_conflict = None;
                            app.settings.settings_window.shortcut_selected =
                                Some(command.id.to_owned());
                            remember_shortcut(app, ui, effective);
                        }
                    }
                });
        });
    let conflict = app
        .settings
        .settings_window
        .shortcut_conflict
        .clone()
        .filter(|conflict| {
            app.settings.settings_window.shortcut_selected.as_deref()
                == Some(conflict.command_id.as_str())
        });
    if let Some(conflict) = conflict.as_ref() {
        ui.add_space(4.0);
        let names = conflict
            .others
            .iter()
            .filter_map(|id| {
                shortcuts::catalog()
                    .iter()
                    .find(|command| command.id == id)
                    .map(|command| {
                        crate::i18n::tr_args(
                            "%{category} — %{command}",
                            &[
                                ("category", &command.category()),
                                ("command", &command.label()),
                            ],
                        )
                    })
            })
            .collect::<Vec<_>>()
            .join(", ");
        ui.label(crate::i18n::tr_args(
            "Already used by %{names}.",
            &[("names", &names)],
        ));
        ui.horizontal(|ui| {
            if ui.button(crate::i18n::tr_msg("Clear Others")).clicked() {
                app.settings
                    .settings_window
                    .preferences
                    .shortcuts
                    .assign_resolving(&conflict.command_id, conflict.shortcut, true);
                app.settings.settings_window.shortcut_conflict = None;
            }
            if ui.button(crate::i18n::tr_msg("Keep Others")).clicked() {
                app.settings
                    .settings_window
                    .preferences
                    .shortcuts
                    .assign_resolving(&conflict.command_id, conflict.shortcut, false);
                app.settings.settings_window.shortcut_conflict = None;
            }
            if ui.button(crate::i18n::tr_msg("Cancel")).clicked() {
                app.settings.settings_window.shortcut_conflict = None;
            }
        });
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr_msg("Shortcut:"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let selected = app.settings.settings_window.shortcut_selected.is_some();
            let button = |ui: &mut Ui, enabled: bool, label: &str| {
                ui.add_enabled_ui(enabled, |ui| {
                    ui.add_sized(
                        Vec2::new(80.0, ui.spacing().interact_size.y),
                        egui::Button::new(label),
                    )
                })
                .inner
            };
            let reset = button(ui, selected, "Reset");
            let clear = button(ui, selected, "Clear");
            let assign_button = button(
                ui,
                selected && app.settings.settings_window.shortcut_pending.is_some(),
                "Assign",
            );
            let assign = ui.add_sized(
                Vec2::new(ui.available_width(), ui.spacing().interact_size.y),
                singleline(&mut app.settings.settings_window.shortcut_assign_text).id(assign_id),
            );
            if assign.has_focus() {
                let captured = ui.input_mut(|input| {
                    let mut captured = None;
                    input.events.retain(|event| {
                        let Event::Key {
                            key,
                            modifiers,
                            pressed: true,
                            repeat: false,
                            ..
                        } = event
                        else {
                            return true;
                        };
                        if *key == Key::Escape {
                            return true;
                        }
                        captured = shortcut_from_input(*key, *modifiers);
                        false
                    });
                    captured
                });
                if let Some(shortcut) = captured {
                    app.settings.settings_window.shortcut_conflict = None;
                    remember_shortcut(app, ui, Some(shortcut));
                }
            }
            if assign_button.clicked() {
                if let (Some(id), Some(shortcut)) = (
                    app.settings.settings_window.shortcut_selected.clone(),
                    app.settings.settings_window.shortcut_pending,
                ) {
                    let others = app
                        .settings
                        .settings_window
                        .preferences
                        .shortcuts
                        .conflicts_for(&id, shortcut)
                        .into_iter()
                        .map(str::to_owned)
                        .collect::<Vec<_>>();
                    if others.is_empty() {
                        app.settings
                            .settings_window
                            .preferences
                            .shortcuts
                            .assign(&id, Some(shortcut));
                        app.settings.settings_window.shortcut_conflict = None;
                    } else {
                        app.settings.settings_window.shortcut_conflict = Some(ShortcutConflict {
                            command_id: id,
                            shortcut,
                            others,
                        });
                    }
                }
            }
            if clear.clicked() {
                if let Some(id) = app.settings.settings_window.shortcut_selected.clone() {
                    app.settings
                        .settings_window
                        .preferences
                        .shortcuts
                        .assign(&id, None);
                    app.settings.settings_window.shortcut_conflict = None;
                    remember_shortcut(app, ui, None);
                }
            }
            if reset.clicked() {
                if let Some(id) = app.settings.settings_window.shortcut_selected.clone() {
                    app.settings
                        .settings_window
                        .preferences
                        .shortcuts
                        .reset(&id);
                    app.settings.settings_window.shortcut_conflict = None;
                    let shortcut = app
                        .settings
                        .settings_window
                        .preferences
                        .shortcuts
                        .effective(&id);
                    remember_shortcut(app, ui, shortcut);
                }
            }
        });
    });
}

#[cfg(test)]
mod tests;
