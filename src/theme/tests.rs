use super::*;
use egui::epaint::FontColorTransferFunction;
use egui::{FontId, TextStyle};

#[test]
fn chosen_ui_font_switches_regular_and_semibold_together() {
    use crate::llm::CommitMessageLanguage;
    use typography::UiFontFamily;
    let context = Context::default();
    for (choice, regular, semibold) in [
        (UiFontFamily::Inter, "Inter", "Inter Semibold"),
        (
            UiFontFamily::SourceSans3,
            "Source Sans 3",
            "Source Sans 3 Semibold",
        ),
        (UiFontFamily::Roboto, "Roboto", "Roboto Semibold"),
        (
            UiFontFamily::IbmPlexSans,
            "IBM Plex Sans",
            "IBM Plex Sans Semibold",
        ),
        (UiFontFamily::NotoSans, "Noto Sans", "Noto Sans Semibold"),
    ] {
        install_fonts_for(&context, choice);
        let mut output = context.run_ui(Default::default(), |ui| {
            ui.fonts(|fonts| {
                let families = &fonts.definitions().families;
                assert_eq!(families[&FontFamily::Proportional][0], regular);
                assert_eq!(families[&semibold_family()][0], semibold);
            });
            for family in [
                FontFamily::Proportional,
                semibold_family(),
                FontFamily::Monospace,
            ] {
                let font = FontId::new(13.0, family);
                for language in CommitMessageLanguage::ALL {
                    let instructions = language.instructions();
                    for character in language.label().chars().chain(instructions.chars()) {
                        if !character.is_control() {
                            assert!(
                                ui.fonts_mut(|fonts| fonts.has_glyph(&font, character)),
                                "{choice:?} is missing {character:?} for {language:?} in {font:?}",
                            );
                        }
                    }
                }
            }
        });
        output.textures_delta.clear();
    }
}

#[test]
fn keyboard_symbols_render_in_ui_and_diff_fonts() {
    for prefer_inter in [false, true] {
        let context = Context::default();
        context.set_fonts(font_definitions(prefer_inter));
        let mut output = context.run_ui(Default::default(), |ui| {
            for family in [
                FontFamily::Proportional,
                FontFamily::Monospace,
                semibold_family(),
            ] {
                let font = FontId::new(13.0, family);
                for c in "⌘⌥⌃⇧⌫⌦↩⇥←↑→↓".chars() {
                    assert!(
                        ui.fonts_mut(|fonts| fonts.has_glyph(&font, c)),
                        "Missing {c} in {font:?} (prefer_inter={prefer_inter})"
                    );
                }
            }
        });
        output.textures_delta.clear();
    }
}

#[test]
fn caret_ranges_keep_the_text_color_on_the_shared_highlight() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for interface in [InterfaceStyle::Classic, InterfaceStyle::Modern] {
            let context = Context::default();
            theme.apply_style(&context, interface);
            let visuals = &context.style_of(theme.egui_theme()).visuals;
            let palette = interface.palette(theme);
            assert_eq!(visuals.selection.bg_fill, palette.selection);
            assert_eq!(visuals.selection.stroke.color, palette.text);
            assert_eq!(visuals.text_cursor.stroke.color, palette.text);
            assert_eq!(visuals.widgets.hovered.bg_stroke.color, palette.accent);
            assert_ne!(palette.text, palette.accent);
        }
    }
}

#[test]
fn automatic_theme_tracks_system_changes_and_keeps_a_fallback() {
    let context = Context::default();
    for (system, expected) in [
        (Some(egui::Theme::Light), ThemeChoice::Light),
        (Some(egui::Theme::Dark), ThemeChoice::Dark),
        (None, ThemeChoice::Light),
    ] {
        let mut output = context.run_ui(
            egui::RawInput {
                system_theme: system,
                ..Default::default()
            },
            |ui| {
                assert_eq!(
                    ThemeChoice::from_system(ui.ctx(), ThemeChoice::Light),
                    expected
                );
            },
        );
        output.textures_delta.clear();
    }
}

#[test]
fn system_mode_keeps_the_native_window_unpinned() {
    let context = Context::default();
    install_fonts(&context);
    let interface = InterfaceStyle::Modern;
    interface.apply(&context);
    ThemeChoice::Light.select(&context, true);

    for (system, expected, window_theme) in [
        (
            egui::Theme::Light,
            ThemeChoice::Light,
            Some(egui::SystemTheme::SystemDefault),
        ),
        (egui::Theme::Dark, ThemeChoice::Dark, None),
        (egui::Theme::Light, ThemeChoice::Light, None),
        (
            egui::Theme::Dark,
            ThemeChoice::Light,
            Some(egui::SystemTheme::Light),
        ),
        (
            egui::Theme::Dark,
            ThemeChoice::Dark,
            Some(egui::SystemTheme::SystemDefault),
        ),
    ] {
        match window_theme {
            Some(egui::SystemTheme::Light) => ThemeChoice::Light.select(&context, false),
            Some(egui::SystemTheme::SystemDefault) => expected.select(&context, true),
            _ => {}
        }
        let mut output = context.run_ui(
            egui::RawInput {
                system_theme: Some(system),
                ..Default::default()
            },
            |ui| {
                assert_eq!(ui.ctx().theme(), expected.egui_theme());
                assert_eq!(ui.visuals().panel_fill, interface.palette(expected).panel);
            },
        );
        let command = output.viewport_output[&egui::ViewportId::ROOT]
            .commands
            .iter()
            .find_map(|command| match command {
                egui::ViewportCommand::SetTheme(theme) => Some(*theme),
                _ => None,
            });
        output.textures_delta.clear();
        assert_eq!(command, window_theme);
    }
}

#[test]
fn switching_themes_preserves_palette_and_typography_across_frames() {
    let context = Context::default();
    install_fonts(&context);
    for (choice, interface) in [
        (ThemeChoice::Dark, InterfaceStyle::Classic),
        (ThemeChoice::Light, InterfaceStyle::Modern),
        (ThemeChoice::Dark, InterfaceStyle::Modern),
        (ThemeChoice::Light, InterfaceStyle::Classic),
        (ThemeChoice::Dark, InterfaceStyle::Classic),
    ] {
        choice.apply_style(&context, interface);
        for _ in 0..2 {
            let mut output = context.run_ui(egui::RawInput::default(), |ui| {
                let style = ui.style();
                assert_eq!(style.visuals.dark_mode, choice == ThemeChoice::Dark);
                assert_eq!(style.visuals.panel_fill, interface.palette(choice).panel);
                assert_eq!(
                    style.visuals.text_edit_bg_color(),
                    interface.palette(choice).editor
                );
                assert_eq!(style.visuals.text_color(), interface.palette(choice).text);
                assert_eq!(
                    style.visuals.widgets.inactive.corner_radius,
                    egui::CornerRadius::same(if interface == InterfaceStyle::Modern {
                        5
                    } else {
                        2
                    })
                );
                assert!(style
                    .text_styles
                    .values()
                    .all(|font| font.size == typography::platform_default()));
                assert!(style.visuals.text_options.font_hinting);
                assert!(!style.visuals.text_options.subpixel_binning);
                assert_eq!(
                    style.visuals.text_options.color_transfer_function,
                    match choice {
                        ThemeChoice::Dark => FontColorTransferFunction::DARK_MODE_DEFAULT,
                        ThemeChoice::Light => FontColorTransferFunction::LIGHT_MODE_DEFAULT,
                    }
                );
                ui.fonts(|fonts| {
                    let families = &fonts.definitions().families;
                    let (regular, semibold) =
                        if cfg!(any(target_os = "windows", target_os = "linux")) {
                            ("Inter", "Inter Semibold")
                        } else {
                            ("Source Sans 3", "Source Sans 3 Semibold")
                        };
                    assert_eq!(families[&FontFamily::Proportional][0], regular);
                    assert_eq!(families[&semibold_family()][0], semibold);
                    if cfg!(target_os = "linux") {
                        assert_eq!(style.text_styles[&TextStyle::Body].size, 14.0);
                        for name in [regular, semibold] {
                            assert_eq!(
                                fonts.definitions().font_data[name].tweak.subpixel_binning,
                                Some(true)
                            );
                        }
                    }
                });
            });
            output.textures_delta.clear();
        }
    }
}
