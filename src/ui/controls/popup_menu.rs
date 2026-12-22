use super::menu_rows;
use super::{
    icons::{self, Icon},
    tooltips::TooltipResponse,
};
use crate::theme::Palette;
#[cfg(any(not(target_os = "macos"), test))]
use eframe::egui::containers::menu::MenuButton;
use eframe::egui::containers::menu::{self, MenuConfig};
use eframe::egui::{Atom, Button, CornerRadius, Response, Stroke, Style, TextWrapMode, Ui, Vec2};
#[cfg(any(not(target_os = "macos"), test))]
use eframe::egui::{Popup, UiKind, UiStackInfo};

/// Popup chrome for egui menus. The main menu bar is native on macOS, but the
/// Conflict Solver menu is an in-window egui bar on every platform.
pub(crate) fn config(palette: Palette) -> MenuConfig {
    MenuConfig::new()
        .submenu_gap(0.0)
        .style(move |style: &mut Style| apply_style(style, palette))
}

/// A shared description keeps native and egui menus on the same command path.
pub(crate) enum Entry<T> {
    Item {
        label: String,
        enabled: bool,
        checked: bool,
        action: T,
        help: String,
        shortcut: Option<eframe::egui::KeyboardShortcut>,
    },
    Submenu {
        label: String,
        entries: Vec<Entry<T>>,
    },
    Separator,
}

impl<T> Entry<T> {
    pub(crate) fn item(label: impl Into<String>, enabled: bool, action: T) -> Self {
        Self::Item {
            label: crate::i18n::tr_msg(&label.into()),
            enabled,
            checked: false,
            action,
            help: String::new(),
            shortcut: None,
        }
    }
    pub(crate) fn checked(mut self, checked: bool) -> Self {
        if let Self::Item { checked: value, .. } = &mut self {
            *value = checked;
        }
        self
    }
    pub(crate) fn help(mut self, text: impl Into<String>) -> Self {
        if let Self::Item { help, .. } = &mut self {
            *help = crate::i18n::tr_msg(&text.into());
        }
        self
    }
    pub(crate) fn shortcut(mut self, shortcut: eframe::egui::KeyboardShortcut) -> Self {
        if let Self::Item {
            shortcut: value, ..
        } = &mut self
        {
            *value = Some(shortcut);
        }
        self
    }
    pub(crate) fn maybe_shortcut(
        mut self,
        shortcut: Option<eframe::egui::KeyboardShortcut>,
    ) -> Self {
        if let Some(shortcut) = shortcut {
            self = self.shortcut(shortcut);
        }
        self
    }
    pub(crate) fn submenu(label: impl Into<String>, entries: Vec<Self>) -> Self {
        Self::Submenu {
            label: crate::i18n::tr_msg(&label.into()),
            entries,
        }
    }
}

/// Close every context menu when its window no longer has focus.
pub(crate) fn dismiss_on_focus_loss(ctx: &eframe::egui::Context) {
    if !ctx.input(|input| input.focused) && eframe::egui::Popup::is_any_open(ctx) {
        eframe::egui::Popup::close_all(ctx);
    }
}

pub(crate) fn context<T: Clone>(
    response: &Response,
    palette: Palette,
    entries: impl FnOnce() -> Vec<Entry<T>>,
) -> Option<T> {
    // An unfocused window must not keep or open a menu. This covers every
    // caller: branches, changes, and repositories.
    dismiss_on_focus_loss(&response.ctx);
    if !response.ctx.input(|input| input.focused) {
        return None;
    }
    #[cfg(all(target_os = "macos", not(test)))]
    {
        let _ = palette;
        // The click frame has already painted the old selection. Wait until the
        // next frame has presented the highlighted row, then open the menu.
        deferred_native_menu(response, entries)
    }
    #[cfg(any(not(target_os = "macos"), test))]
    {
        let config = config(palette);
        let mut selected = None;
        Popup::context_menu(response)
            .style(config.style.clone())
            .info(
                UiStackInfo::new(UiKind::Menu).with_tag_value(MenuConfig::MENU_CONFIG_TAG, config),
            )
            .show(|ui| {
                let max_height =
                    ui.ctx().content_rect().height() - ui.spacing().menu_margin.sum().y;
                ui.set_max_height(max_height.max(1.0));
                selected = eframe::egui::ScrollArea::vertical()
                    .show(ui, |ui| show_entries(ui, &entries()))
                    .inner;
            });
        selected
    }
}

/// A right-click selects the row before the menu opens. The native menu blocks
/// the event loop, so it must wait until that selection has been presented.
#[cfg(any(target_os = "macos", test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PendingMenu {
    presented: bool,
    frame: u64,
}

#[cfg(any(target_os = "macos", test))]
fn step_pending_menu(
    pending: Option<PendingMenu>,
    secondary_clicked: bool,
    frame: u64,
) -> (Option<PendingMenu>, bool) {
    if secondary_clicked {
        return (
            Some(PendingMenu {
                presented: false,
                frame,
            }),
            false,
        );
    }
    let Some(pending) = pending else {
        return (None, false);
    };
    if frame == pending.frame {
        return (Some(pending), false);
    }
    if frame != pending.frame + 1 {
        return (None, false);
    }
    if !pending.presented {
        return (
            Some(PendingMenu {
                presented: true,
                frame,
            }),
            false,
        );
    }
    (None, true)
}

#[cfg(all(target_os = "macos", not(test)))]
fn deferred_native_menu<T: Clone>(
    response: &Response,
    entries: impl FnOnce() -> Vec<Entry<T>>,
) -> Option<T> {
    let id = eframe::egui::Id::unique(("native-context-menu", response.id));
    let frame = response.ctx.cumulative_frame_nr();
    let pending = response.ctx.data(|data| data.get_temp::<PendingMenu>(id));
    let (pending, open) = step_pending_menu(pending, response.secondary_clicked(), frame);
    response.ctx.data_mut(|data| {
        if let Some(pending) = pending {
            data.insert_temp(id, pending);
        } else {
            data.remove::<PendingMenu>(id);
        }
    });
    if pending.is_some() {
        response.ctx.request_repaint();
    }
    if open {
        crate::native_menu::popup(&entries())
    } else {
        None
    }
}

#[cfg(any(not(target_os = "macos"), test))]
fn show_entries<T: Clone>(ui: &mut Ui, entries: &[Entry<T>]) -> Option<T> {
    menu_rows::metrics(ui);
    let mut selected = None;
    for entry in entries {
        match entry {
            Entry::Item {
                label,
                enabled,
                checked,
                action,
                help,
                shortcut,
            } => {
                if menu_rows::row(ui, label, *enabled, *checked, shortcut.as_ref())
                    .on_disabled_hover_text(help)
                    .clicked()
                {
                    selected = Some(action.clone());
                    ui.close();
                }
            }
            Entry::Submenu { label, entries } => menu_rows::submenu(ui, label, |ui| {
                if let Some(action) = show_entries(ui, entries) {
                    selected = Some(action);
                }
            }),
            Entry::Separator => menu_rows::separator(ui),
        }
    }
    selected
}

fn apply_style(style: &mut Style, palette: Palette) {
    menu::menu_style(style);
    style.override_font_id = Some(eframe::egui::TextStyle::Body.resolve(style));
    style.wrap_mode = Some(TextWrapMode::Extend);
    style.spacing.item_spacing = Vec2::ZERO;
    style.spacing.button_padding = Vec2::new(menu_rows::TEXT_INSET, 2.0);
    style.spacing.interact_size.y = menu_rows::ROW_HEIGHT;
    style.visuals.window_fill = palette.menu_background;
    style.visuals.window_stroke = Stroke::new(1.0, palette.border);
    style.visuals.menu_corner_radius = CornerRadius::same(4);
    for widget in [
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
        &mut style.visuals.widgets.open,
    ] {
        widget.corner_radius = CornerRadius::ZERO;
        widget.expansion = 0.0;
    }
    style.visuals.widgets.hovered.weak_bg_fill = palette.hover;
    style.visuals.widgets.open.weak_bg_fill = palette.hover;
}

/// Toolbar popup buttons use the same native renderer as context menus.
pub(crate) fn button<T: Clone>(
    ui: &mut eframe::egui::Ui,
    icon: super::icons::Icon,
    label: &str,
    entries: impl FnOnce() -> Vec<Entry<T>>,
) -> Option<T> {
    #[cfg(all(target_os = "macos", not(test)))]
    {
        let response = super::icons::button(ui, icon, label);
        if response.clicked() {
            crate::native_menu::popup(&entries())
        } else {
            None
        }
    }
    #[cfg(any(not(target_os = "macos"), test))]
    {
        let mut selected = None;
        super::icons::menu(ui, icon, label, |ui| {
            selected = show_entries(ui, &entries());
        });
        selected
    }
}

/// Labeled popup menu button with a downward chevron; uses native menus on macOS.
pub(crate) fn labeled_button<T: Clone>(
    ui: &mut Ui,
    palette: Palette,
    label: &str,
    enabled: bool,
    min_size: Vec2,
    disabled_help: Option<&str>,
    entries: impl FnOnce() -> Vec<Entry<T>>,
) -> Option<T> {
    let arrow_size = Vec2::splat(10.0);
    let arrow = Atom::paint(arrow_size, move |ui, args| {
        icons::image(Icon::Chevron, args.fallback_text_color, arrow_size.x).paint_at(ui, args.rect);
    });
    let button = Button::new(crate::i18n::tr_msg(label))
        .right_text(arrow)
        .min_size(min_size);
    #[cfg(all(target_os = "macos", not(test)))]
    {
        let _ = palette;
        let mut response = ui.add_enabled(enabled, button);
        if let Some(help) = disabled_help {
            response = response.disabled_help_text(crate::i18n::tr_msg(help));
        }
        if response.clicked() {
            crate::native_menu::popup(&entries())
        } else {
            None
        }
    }
    #[cfg(any(not(target_os = "macos"), test))]
    {
        let mut selected = None;
        let response = ui
            .add_enabled_ui(enabled, |ui| {
                MenuButton::from_button(button)
                    .config(config(palette))
                    .ui(ui, |ui| {
                        selected = show_entries(ui, &entries());
                    })
                    .0
            })
            .inner;
        if let Some(help) = disabled_help {
            response.disabled_help_text(crate::i18n::tr_msg(help));
        }
        selected
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput};

    #[test]
    fn native_menu_waits_until_the_selection_frame_is_presented() {
        let click = step_pending_menu(None, true, 10);
        assert_eq!(
            click,
            (
                Some(PendingMenu {
                    presented: false,
                    frame: 10
                }),
                false
            )
        );
        let painted = step_pending_menu(click.0, false, 11);
        assert_eq!(
            painted,
            (
                Some(PendingMenu {
                    presented: true,
                    frame: 11
                }),
                false
            )
        );
        let extra_pass = step_pending_menu(painted.0, false, 11);
        assert_eq!(extra_pass, painted);
        assert_eq!(step_pending_menu(painted.0, false, 12), (None, true));
        assert_eq!(step_pending_menu(click.0, false, 13), (None, false));
        assert_eq!(step_pending_menu(None, false, 14), (None, false));
    }

    #[test]
    fn disabled_items_never_dispatch_an_action() {
        for theme in [
            crate::theme::ThemeChoice::Light,
            crate::theme::ThemeChoice::Dark,
        ] {
            let ctx = Context::default();
            theme.apply(&ctx);
            let entries = [
                Entry::item("Disabled", false, 1),
                Entry::item("Enabled", true, 2),
            ];
            let mut positions = [Pos2::ZERO; 2];
            let mut render = |events| {
                let mut selected = None;
                let mut output = ctx.run_ui(
                    RawInput {
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        selected = show_entries(ui, &entries);
                    },
                );
                for shape in &output.shapes {
                    if let eframe::egui::Shape::Text(text) = &shape.shape {
                        let index = match text.galley.job.text.as_str() {
                            "Disabled" => 0,
                            "Enabled" => 1,
                            _ => continue,
                        };
                        positions[index] = text.pos + eframe::egui::vec2(3.0, 3.0);
                    }
                }
                output.textures_delta.clear();
                (selected, positions)
            };
            let (_, positions) = render(Vec::new());
            for (index, expected) in [None, Some(2)].into_iter().enumerate() {
                let pointer = positions[index];
                for pressed in [true, false] {
                    let (selected, _) = render(vec![
                        Event::PointerMoved(pointer),
                        Event::PointerButton {
                            pos: pointer,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ]);
                    assert_eq!(selected, if pressed { None } else { expected });
                }
            }
        }
    }

    #[test]
    fn every_context_menu_closes_when_its_window_loses_focus() {
        let ctx = Context::default();
        let mut output = ctx.run_ui(RawInput::default(), |ui| {
            let response = ui.button("row");
            eframe::egui::Popup::open_id(
                ui.ctx(),
                eframe::egui::Popup::default_response_id(&response),
            );
            dismiss_on_focus_loss(ui.ctx());
            assert!(eframe::egui::Popup::is_any_open(ui.ctx()));
            let selected =
                context::<()>(&response, crate::theme::ThemeChoice::Dark.palette(), || {
                    vec![Entry::item("Format Patch", true, ())]
                });
            assert!(selected.is_none());
            assert!(eframe::egui::Popup::is_any_open(ui.ctx()));
        });
        output.textures_delta.clear();

        let mut output = ctx.run_ui(
            RawInput {
                focused: false,
                ..Default::default()
            },
            |ui| {
                let response = ui.button("row");
                let selected =
                    context::<()>(&response, crate::theme::ThemeChoice::Dark.palette(), || {
                        panic!("A context menu must not stay open after its window loses focus");
                    });
                assert!(selected.is_none());
                assert!(!eframe::egui::Popup::is_any_open(ui.ctx()));
                dismiss_on_focus_loss(ui.ctx());
                assert!(!eframe::egui::Popup::is_any_open(ui.ctx()));
            },
        );
        output.textures_delta.clear();
    }

    #[test]
    fn unopened_context_menu_does_not_build_its_contents() {
        let ctx = Context::default();
        let mut output = ctx.run_ui(RawInput::default(), |ui| {
            let response = ui.button("Target");
            let selected =
                context::<()>(&response, crate::theme::ThemeChoice::Dark.palette(), || {
                    panic!("An unopened menu must not build or copy repository contents");
                });
            assert!(selected.is_none());
        });
        output.textures_delta.clear();
    }

    #[test]
    fn checked_plain_and_submenu_rows_share_one_text_origin() {
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        let entries = [
            Entry::item("Plain", true, 1),
            Entry::item("Checked", true, 2).checked(true),
            Entry::submenu("More", vec![Entry::item("Inner", true, 3)]),
        ];
        let mut output = ctx.run_ui(RawInput::default(), |ui| {
            ui.set_min_width(240.0);
            let _ = show_entries(ui, &entries);
        });
        let x_of = |label: &str| {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    eframe::egui::Shape::Text(text) if text.galley.job.text == label => {
                        Some(text.pos.x)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {label}"))
        };
        let plain = x_of("Plain");
        assert!((x_of("Checked") - plain).abs() <= 1.0);
        assert!((x_of("More") - plain).abs() <= 1.0);
        output.textures_delta.clear();
    }
}
