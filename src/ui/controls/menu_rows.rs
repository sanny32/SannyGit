//! One row layout for every egui command menu.
//!
//! Text starts at [`TEXT_INSET`]. A check is painted in that gutter only when the item is on.
//! Submenu arrows stay on the right. Call [`metrics`] at the start of a popup: toolbar menu
//! buttons copy the parent spacing in and would otherwise undo this inset.
#[cfg(any(not(target_os = "macos"), test))]
use super::icons::{self, Icon};
#[cfg(any(not(target_os = "macos"), test))]
use eframe::egui::containers::menu::SubMenuButton;
#[cfg(any(not(target_os = "macos"), test))]
use eframe::egui::Atom;
use eframe::egui::{Button, Response, Stroke, TextWrapMode, Ui, Vec2};

pub(crate) const TEXT_INSET: f32 = 28.0;
pub(crate) const ROW_HEIGHT: f32 = 24.0;

pub(crate) fn metrics(ui: &mut Ui) {
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    ui.spacing_mut().button_padding = Vec2::new(TEXT_INSET, 2.0);
    ui.spacing_mut().interact_size.y = ROW_HEIGHT;
    ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
}

pub(crate) fn separator(ui: &mut Ui) {
    ui.add(eframe::egui::Separator::default().spacing(10.0));
}

#[cfg(any(not(target_os = "macos"), test))]
pub(crate) fn submenu(ui: &mut Ui, label: &str, content: impl FnOnce(&mut Ui)) {
    let arrow_size = Vec2::splat(12.0);
    let arrow = Atom::paint(arrow_size, move |ui, args| {
        // Keep the shared text inset while bringing the arrow toward the right edge.
        let offset = ui.spacing().button_padding.x - 6.0;
        let rect = args.rect.translate(Vec2::new(offset, 0.0));
        icons::image(Icon::Chevron, args.fallback_text_color, arrow_size.x)
            .rotate(-std::f32::consts::FRAC_PI_2, Vec2::splat(0.5))
            .paint_at(ui, rect);
    });
    SubMenuButton::from_button(Button::new(label).right_text(arrow)).ui(ui, |ui| {
        metrics(ui);
        content(ui);
    });
}

pub(crate) fn row(
    ui: &mut Ui,
    label: &str,
    enabled: bool,
    checked: bool,
    shortcut: Option<&eframe::egui::KeyboardShortcut>,
) -> Response {
    command_row(ui, label, enabled, checked, shortcut, false)
}

/// Same row as [`row`], with the external-link mark immediately after the label.
/// macOS draws this mark in the native menu instead.
#[cfg(not(target_os = "macos"))]
pub(crate) fn external_row(
    ui: &mut Ui,
    label: &str,
    enabled: bool,
    checked: bool,
    shortcut: Option<&eframe::egui::KeyboardShortcut>,
) -> Response {
    command_row(ui, label, enabled, checked, shortcut, true)
}

fn command_row(
    ui: &mut Ui,
    label: &str,
    enabled: bool,
    checked: bool,
    shortcut: Option<&eframe::egui::KeyboardShortcut>,
    external: bool,
) -> Response {
    let mut button = if external {
        let mark = super::icons::image(
            super::icons::Icon::ExternalLink,
            eframe::egui::Color32::WHITE,
            12.0,
        );
        Button::new((label, mark))
            .gap(6.0)
            .image_tint_follows_text_color(true)
    } else {
        Button::new(label)
    };
    if let Some(shortcut) = shortcut {
        button = button.shortcut_text(crate::shortcuts::format_shortcut_text(ui.ctx(), *shortcut));
    }
    let response = ui.add_enabled(enabled, button);
    if checked {
        paint_check(ui, &response, enabled);
    }
    response
}

fn paint_check(ui: &Ui, response: &Response, enabled: bool) {
    let center = eframe::egui::pos2(
        response.rect.left() + TEXT_INSET * 0.5,
        response.rect.center().y,
    );
    let color = if enabled {
        ui.visuals().text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    ui.painter().line(
        vec![
            eframe::egui::pos2(center.x - 4.0, center.y),
            eframe::egui::pos2(center.x - 1.2, center.y + 3.0),
            eframe::egui::pos2(center.x + 4.5, center.y - 3.2),
        ],
        Stroke::new(1.5, color),
    );
}
