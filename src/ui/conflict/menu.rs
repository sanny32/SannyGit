use super::{
    navigation::{can_step_change, can_step_conflict, step_change, step_conflict},
    resolution::{apply_take, can_take},
};
use crate::{
    app::conflict::{Dialog, Layout},
    conflict::WhitespaceMode,
    theme::Palette,
    ui::controls::{menu_rows, popup_menu, tooltips::TooltipResponse},
};
use eframe::egui::{self, Frame, Key, KeyboardShortcut, Margin, Modifiers, Panel, Ui};

#[derive(Default)]
pub(super) struct MenuAction {
    pub(super) save: bool,
    pub(super) external_merge: bool,
    pub(super) close: bool,
}

const SHORTCUT_SAVE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
#[cfg(target_os = "macos")]
const SHORTCUT_CLOSE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::W);
#[cfg(not(target_os = "macos"))]
const SHORTCUT_CLOSE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::CTRL, Key::F4);
const SHORTCUT_FIND: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::F);
const SHORTCUT_FIND_NEXT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F3);
const SHORTCUT_FIND_PREV: KeyboardShortcut = KeyboardShortcut::new(Modifiers::SHIFT, Key::F3);
const SHORTCUT_TAKE_LEFT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::ALT, Key::ArrowRight);
const SHORTCUT_TAKE_RIGHT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::ALT, Key::ArrowLeft);
const SHORTCUT_LAYOUT_ALL: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Num1);
const SHORTCUT_LAYOUT_LEFT_MERGE: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Num2);
const SHORTCUT_LAYOUT_MERGE_RIGHT: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Num3);
const SHORTCUT_LAYOUT_BELOW: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Num4);
const SHORTCUT_PREV_CHANGE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::SHIFT, Key::F6);
const SHORTCUT_NEXT_CHANGE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F6);
const SHORTCUT_PREV_CONFLICT: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::K);
const SHORTCUT_NEXT_CONFLICT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::K);

pub(super) fn handle_shortcuts(
    ui: &Ui,
    dialog: &mut Dialog,
    busy: bool,
    blocked: bool,
    repository_active: bool,
) -> MenuAction {
    let mut action = MenuAction::default();
    if busy || blocked || egui::Popup::is_any_open(ui.ctx()) {
        return action;
    }
    let row_height = ui.text_style_height(&egui::TextStyle::Monospace) + 4.0;
    if repository_active
        && dialog.ready()
        && ui.input_mut(|input| input.consume_shortcut(&SHORTCUT_SAVE))
    {
        action.save = true;
        return action;
    }
    if ui.input_mut(|input| input.consume_shortcut(&SHORTCUT_CLOSE)) {
        action.close = true;
        return action;
    }
    if ui.input_mut(|input| input.consume_shortcut(&SHORTCUT_FIND)) {
        dialog.open_find();
        return action;
    }
    if dialog.find.open {
        let escape = KeyboardShortcut::new(Modifiers::NONE, Key::Escape);
        if ui.input_mut(|input| input.consume_shortcut(&SHORTCUT_FIND_PREV)) {
            dialog.step_find_match(false);
            return action;
        }
        if ui.input_mut(|input| input.consume_shortcut(&SHORTCUT_FIND_NEXT)) {
            dialog.step_find_match(true);
            return action;
        }
        if ui.input_mut(|input| input.consume_shortcut(&escape)) {
            dialog.close_find();
            return action;
        }
    }
    if layouts_enabled(dialog, busy) {
        for (shortcut, layout) in [
            (SHORTCUT_LAYOUT_ALL, Layout::ThreeWay),
            (SHORTCUT_LAYOUT_LEFT_MERGE, Layout::OursResult),
            (SHORTCUT_LAYOUT_MERGE_RIGHT, Layout::ResultTheirs),
            (SHORTCUT_LAYOUT_BELOW, Layout::ResultBelow),
        ] {
            if ui.input_mut(|input| input.consume_shortcut(&shortcut)) {
                set_layout(dialog, layout);
                return action;
            }
        }
    }
    if can_step_change(dialog, false)
        && ui.input_mut(|input| input.consume_shortcut(&SHORTCUT_PREV_CHANGE))
    {
        step_change(dialog, false);
        return action;
    }
    if can_step_change(dialog, true)
        && ui.input_mut(|input| input.consume_shortcut(&SHORTCUT_NEXT_CHANGE))
    {
        step_change(dialog, true);
        return action;
    }
    if can_step_conflict(dialog, row_height, false)
        && ui.input_mut(|input| input.consume_shortcut(&SHORTCUT_PREV_CONFLICT))
    {
        step_conflict(dialog, row_height, false);
        return action;
    }
    if can_step_conflict(dialog, row_height, true)
        && ui.input_mut(|input| input.consume_shortcut(&SHORTCUT_NEXT_CONFLICT))
    {
        step_conflict(dialog, row_height, true);
        return action;
    }
    if !ui.ctx().egui_wants_keyboard_input() {
        if can_take(dialog, 0, false)
            && ui.input_mut(|input| input.consume_shortcut(&SHORTCUT_TAKE_LEFT))
        {
            apply_take(dialog, 0, false);
        } else if can_take(dialog, 1, false)
            && ui.input_mut(|input| input.consume_shortcut(&SHORTCUT_TAKE_RIGHT))
        {
            apply_take(dialog, 1, false);
        }
    }
    action
}

pub(super) fn menu_bar(
    ui: &mut Ui,
    dialog: &mut Dialog,
    palette: Palette,
    busy: bool,
    repository_active: bool,
    external_merge_configured: bool,
) -> MenuAction {
    let mut action = MenuAction::default();
    let row_height = ui.text_style_height(&egui::TextStyle::Monospace) + 4.0;
    Panel::top("conflict.menu")
        .exact_size(28.0)
        .frame(Frame::new().fill(palette.header).inner_margin(Margin {
            left: 8,
            right: 8,
            top: 2,
            bottom: 2,
        }))
        .show(ui, |ui| {
            ui.spacing_mut().interact_size.y = 24.0;
            egui::MenuBar::new()
                .config(popup_menu::config(palette))
                .style(|style: &mut egui::Style| {
                    egui::containers::menu::menu_style(style);
                    style.spacing.item_spacing.x = 0.0;
                    style.spacing.button_padding.x = 8.0;
                    style.spacing.interact_size.y = 24.0;
                    style.override_font_id = Some(egui::TextStyle::Body.resolve(style));
                })
                .ui(ui, |ui| {
                    ui.menu_button(crate::i18n::tr_msg("File"), |ui| {
                        file_menu(
                            ui,
                            dialog,
                            busy,
                            repository_active,
                            external_merge_configured,
                            &mut action,
                        );
                    });
                    ui.menu_button(crate::i18n::tr_msg("Edit"), |ui| {
                        edit_menu(ui, dialog, busy);
                    });
                    ui.menu_button(crate::i18n::tr_msg("View"), |ui| {
                        view_menu(ui, dialog, busy);
                    });
                    ui.menu_button(crate::i18n::tr_msg("Go To"), |ui| {
                        go_to_menu(ui, dialog, busy, row_height);
                    });
                });
        });
    action
}

fn file_menu(
    ui: &mut Ui,
    dialog: &mut Dialog,
    busy: bool,
    repository_active: bool,
    external_merge_configured: bool,
    action: &mut MenuAction,
) {
    ui.set_min_width(250.0);
    menu_rows::metrics(ui);
    let base_available = dialog
        .review
        .as_ref()
        .is_some_and(|review| review.versions[0].is_some());
    let base_enabled = !busy && dialog.draft.is_none() && base_available;
    if menu_rows::row(
        ui,
        &crate::i18n::tr_msg("Open Base File Changes"),
        base_enabled,
        dialog.show_base,
        None,
    )
    .disabled_help_text(crate::i18n::tr_msg(
        "The common base is unavailable or the Working Tree is being edited.",
    ))
    .clicked()
    {
        dialog.toggle_base();
        ui.close();
    }

    let save_enabled = !busy && repository_active && dialog.ready();
    if menu_rows::row(
        ui,
        &crate::i18n::tr_msg("Save"),
        save_enabled,
        false,
        Some(&SHORTCUT_SAVE),
    )
    .disabled_help_text(crate::i18n::tr_msg(if repository_active {
        "Resolve all conflicts before saving and staging the file."
    } else {
        "Switch back to this file's repository to save and stage it."
    }))
    .clicked()
    {
        action.save = true;
        ui.close();
    }

    let external_enabled =
        !busy && repository_active && !dialog.dirty() && external_merge_configured;
    let external_help = if !external_merge_configured {
        "Configure an external merge tool in Preferences."
    } else if dialog.dirty() {
        "Save or discard Conflict Solver edits before opening an external merge tool."
    } else if !repository_active {
        "Switch back to this file's repository to open an external merge tool."
    } else {
        "Wait for the current operation to finish."
    };
    if menu_rows::row(
        ui,
        &crate::i18n::tr_msg("External Merge"),
        external_enabled,
        false,
        None,
    )
    .help_text(crate::i18n::tr_msg(
        "Open this conflict in the configured external merge tool.",
    ))
    .disabled_help_text(crate::i18n::tr_msg(external_help))
    .clicked()
    {
        action.external_merge = true;
        ui.close();
    }

    menu_rows::separator(ui);
    if menu_rows::row(
        ui,
        &crate::i18n::tr_msg("Close"),
        !busy,
        false,
        Some(&SHORTCUT_CLOSE),
    )
    .clicked()
    {
        action.close = true;
        ui.close();
    }
}

fn edit_menu(ui: &mut Ui, dialog: &mut Dialog, busy: bool) {
    ui.set_min_width(260.0);
    menu_rows::metrics(ui);
    let can_find = !busy && dialog.comparison.is_some();
    if menu_rows::row(
        ui,
        &crate::i18n::tr_msg("Find…"),
        can_find,
        dialog.find.open,
        Some(&SHORTCUT_FIND),
    )
    .clicked()
    {
        dialog.open_find();
        ui.close();
    }
    let has_matches = can_find && !dialog.find.matches.is_empty();
    if menu_rows::row(
        ui,
        &crate::i18n::tr_msg("Find Next"),
        has_matches,
        false,
        Some(&SHORTCUT_FIND_NEXT),
    )
    .clicked()
    {
        dialog.step_find_match(true);
        ui.close();
    }
    if menu_rows::row(
        ui,
        &crate::i18n::tr_msg("Find Previous"),
        has_matches,
        false,
        Some(&SHORTCUT_FIND_PREV),
    )
    .clicked()
    {
        dialog.step_find_match(false);
        ui.close();
    }

    menu_rows::separator(ui);
    for (label, side, both, shortcut) in [
        ("Take Left Block", 0, false, Some(&SHORTCUT_TAKE_LEFT)),
        ("Take Right Block", 1, false, Some(&SHORTCUT_TAKE_RIGHT)),
        ("Take Left, then Right Block", 0, true, None),
        ("Take Right, then Left Block", 1, true, None),
    ] {
        if menu_rows::row(
            ui,
            &crate::i18n::tr_msg(label),
            !busy && can_take(dialog, side, both),
            false,
            shortcut,
        )
        .clicked()
        {
            apply_take(dialog, side, both);
            ui.close();
        }
    }
}

fn view_menu(ui: &mut Ui, dialog: &mut Dialog, busy: bool) {
    ui.set_min_width(320.0);
    menu_rows::metrics(ui);
    let enabled = layouts_enabled(dialog, busy);
    for (label, layout, shortcut) in [
        ("All", Layout::ThreeWay, &SHORTCUT_LAYOUT_ALL),
        (
            "Left and Merge",
            Layout::OursResult,
            &SHORTCUT_LAYOUT_LEFT_MERGE,
        ),
        (
            "Merge and Right",
            Layout::ResultTheirs,
            &SHORTCUT_LAYOUT_MERGE_RIGHT,
        ),
        (
            "Left and Right Above Merge",
            Layout::ResultBelow,
            &SHORTCUT_LAYOUT_BELOW,
        ),
    ] {
        if menu_rows::row(
            ui,
            &crate::i18n::tr_msg(label),
            enabled,
            dialog.layout == layout,
            Some(shortcut),
        )
        .clicked()
        {
            set_layout(dialog, layout);
            ui.close();
        }
    }

    menu_rows::separator(ui);
    let ws_enabled = !busy && dialog.comparison.is_some();
    for (label, mode) in [
        (
            "Ignore No Whitespace for Line Comparison",
            WhitespaceMode::Exact,
        ),
        (
            "Ignore Whitespace Changes for Line Comparison",
            WhitespaceMode::IgnoreChange,
        ),
        (
            "Ignore All Whitespaces for Line Comparison",
            WhitespaceMode::IgnoreAll,
        ),
    ] {
        if menu_rows::row(
            ui,
            &crate::i18n::tr_msg(label),
            ws_enabled,
            dialog.whitespace == mode,
            None,
        )
        .clicked()
        {
            dialog.set_whitespace_mode(mode);
            ui.close();
        }
    }

    menu_rows::separator(ui);
    if menu_rows::row(
        ui,
        &crate::i18n::tr_msg("Show Whitespace"),
        ws_enabled,
        dialog.show_whitespace,
        None,
    )
    .clicked()
    {
        dialog.show_whitespace = !dialog.show_whitespace;
        ui.close();
    }
}

fn go_to_menu(ui: &mut Ui, dialog: &mut Dialog, busy: bool, row_height: f32) {
    ui.set_min_width(250.0);
    menu_rows::metrics(ui);
    if menu_rows::row(
        ui,
        &crate::i18n::tr_msg("Previous Change"),
        !busy && can_step_change(dialog, false),
        false,
        Some(&SHORTCUT_PREV_CHANGE),
    )
    .clicked()
    {
        step_change(dialog, false);
        ui.close();
    }
    if menu_rows::row(
        ui,
        &crate::i18n::tr_msg("Next Change"),
        !busy && can_step_change(dialog, true),
        false,
        Some(&SHORTCUT_NEXT_CHANGE),
    )
    .clicked()
    {
        step_change(dialog, true);
        ui.close();
    }
    menu_rows::separator(ui);
    if menu_rows::row(
        ui,
        &crate::i18n::tr_msg("Previous Conflict"),
        !busy && can_step_conflict(dialog, row_height, false),
        false,
        Some(&SHORTCUT_PREV_CONFLICT),
    )
    .clicked()
    {
        step_conflict(dialog, row_height, false);
        ui.close();
    }
    if menu_rows::row(
        ui,
        &crate::i18n::tr_msg("Next Conflict"),
        !busy && can_step_conflict(dialog, row_height, true),
        false,
        Some(&SHORTCUT_NEXT_CONFLICT),
    )
    .clicked()
    {
        step_conflict(dialog, row_height, true);
        ui.close();
    }
}

fn layouts_enabled(dialog: &Dialog, busy: bool) -> bool {
    !busy
        && dialog.comparison.is_some()
        && (!dialog.edits.is_empty()
            || dialog
                .review
                .as_ref()
                .is_some_and(|review| review.versions.iter().any(Option::is_some)))
}

fn set_layout(dialog: &mut Dialog, layout: Layout) {
    dialog.layout = layout;
    dialog.scroll_y[1] = dialog.scroll_y[0];
    dialog.refresh_find_matches();
}
