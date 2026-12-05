use eframe::egui::{Context, FontFamily, FontId, TextStyle, Theme};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[cfg(any(target_os = "linux", test))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod system_font;
#[cfg(target_os = "windows")]
mod windows;
pub(super) use system_font::SystemFonts;

pub(crate) const FONT_SIZES: std::ops::RangeInclusive<u8> = 10..=20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum UiFontFamily {
    #[default]
    Default,
    Inter,
    SourceSans3,
    Roboto,
    IbmPlexSans,
    NotoSans,
}

impl UiFontFamily {
    pub(crate) const ALL: [Self; 6] = [
        Self::Default,
        Self::Inter,
        Self::SourceSans3,
        Self::Roboto,
        Self::IbmPlexSans,
        Self::NotoSans,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Default => "System",
            Self::Inter => "Inter",
            Self::SourceSans3 => "Source Sans 3",
            Self::Roboto => "Roboto",
            Self::IbmPlexSans => "IBM Plex Sans",
            Self::NotoSans => "Noto Sans",
        }
    }

    pub(super) fn prefer_inter(self) -> bool {
        match self {
            Self::Default => cfg!(any(target_os = "windows", target_os = "linux")),
            Self::Inter => true,
            Self::SourceSans3 | Self::Roboto | Self::IbmPlexSans | Self::NotoSans => false,
        }
    }
}

/// Logical pixels before egui applies the monitor scale.
pub(crate) fn platform_default() -> f32 {
    #[cfg(target_os = "macos")]
    {
        static SIZE: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
        *SIZE.get_or_init(|| {
            let size = objc2_app_kit::NSFont::systemFontSize() as f32;
            if size.is_finite() && size > 0.0 {
                size
            } else {
                13.0
            }
        })
    }
    #[cfg(not(target_os = "macos"))]
    {
        if cfg!(target_os = "linux") {
            14.0
        } else {
            12.0
        }
    }
}

pub(crate) fn read_system_typography(context: &Context) {
    let context = context.clone();
    let _ = std::thread::Builder::new()
        .name("system-typography".into())
        .spawn(move || {
            #[cfg(target_os = "linux")]
            let (size, fonts) = linux::read();
            #[cfg(target_os = "windows")]
            let (size, fonts): (Option<f32>, _) = (None, windows::read());
            #[cfg(target_os = "macos")]
            let (size, fonts): (Option<f32>, _) = (None, macos::read());
            context.data_mut(|data| {
                if let Some(size) = size {
                    data.insert_temp(system_size_key(), size);
                }
                if let Some(fonts) = fonts {
                    data.insert_temp(pending_system_fonts_key(), Some(fonts));
                }
            });
            context.request_repaint();
        });
}

fn system_size_key() -> eframe::egui::Id {
    eframe::egui::Id::unique("sannygit.system_font_size")
}

fn pending_system_fonts_key() -> eframe::egui::Id {
    eframe::egui::Id::unique("sannygit.pending_system_fonts")
}

fn system_fonts_key() -> eframe::egui::Id {
    eframe::egui::Id::unique("sannygit.system_fonts")
}

pub(super) fn active_family_key() -> eframe::egui::Id {
    eframe::egui::Id::unique("sannygit.active_ui_font_family")
}

pub(super) fn system_fonts(context: &Context) -> Option<SystemFonts> {
    context.data(|data| data.get_temp(system_fonts_key()))
}

fn finish_system_font_load(context: &Context) {
    let active = context.data_mut(|data| {
        let fonts = data.remove_temp::<Option<SystemFonts>>(pending_system_fonts_key())??;
        data.insert_temp(system_fonts_key(), fonts);
        data.get_temp::<UiFontFamily>(active_family_key())
    });
    if active == Some(UiFontFamily::Default) {
        super::install_fonts_for(context, UiFontFamily::Default);
        crate::logging::emit(
            crate::logging::Event::new(
                crate::logging::Level::Debug,
                crate::logging::Category::App,
                "window.system_font_loaded",
            )
            .outcome(crate::logging::Outcome::Ok),
        );
    }
}

pub(crate) fn apply(context: &Context, size_override: Option<u8>) {
    finish_system_font_load(context);
    let size = size_override.map_or_else(
        || {
            context
                .data(|data| data.get_temp::<f32>(system_size_key()))
                .unwrap_or_else(platform_default)
        },
        f32::from,
    );
    let size = size.clamp(f32::from(*FONT_SIZES.start()), f32::from(*FONT_SIZES.end()));
    for theme in [Theme::Light, Theme::Dark] {
        if TextStyle::Body.resolve(&context.style_of(theme)).size != size {
            context.style_mut_of(theme, |style| style.text_styles = text_styles(size));
        }
    }
}

pub(super) fn text_styles(size: f32) -> BTreeMap<TextStyle, FontId> {
    [
        (TextStyle::Small, FontId::proportional(size)),
        (TextStyle::Body, FontId::proportional(size)),
        (TextStyle::Button, FontId::proportional(size)),
        (
            TextStyle::Heading,
            FontId::new(size, super::semibold_family()),
        ),
        (
            TextStyle::Monospace,
            FontId::new(size, FontFamily::Monospace),
        ),
    ]
    .into()
}

#[cfg(test)]
#[test]
fn loaded_system_fonts_only_replace_the_system_choice() {
    let context = Context::default();
    let inspect = |expected: &str| {
        let mut output = context.run_ui(Default::default(), |ui| {
            ui.fonts(|fonts| {
                assert_eq!(
                    fonts.definitions().families[&FontFamily::Proportional][0],
                    expected
                );
            });
        });
        output.textures_delta.clear();
    };
    super::install_fonts_for(&context, UiFontFamily::Default);
    inspect(if UiFontFamily::Default.prefer_inter() {
        "Inter"
    } else {
        "Source Sans 3"
    });

    super::install_fonts_for(&context, UiFontFamily::Inter);
    let bytes = include_bytes!("../../assets/fonts/SourceSans3-Regular.ttf").to_vec();
    assert!(system_font::validated_face(bytes.clone(), u32::MAX).is_none());
    assert!(system_font::validated_face(b"invalid font".to_vec(), 0).is_none());
    let fonts = SystemFonts {
        regular: system_font::validated_face(bytes, 0).unwrap(),
        semibold: None,
    };
    context.data_mut(|data| data.insert_temp(pending_system_fonts_key(), Some(fonts)));
    finish_system_font_load(&context);
    inspect("Inter");

    super::install_fonts_for(&context, UiFontFamily::Default);
    inspect("System UI");
}

#[cfg(test)]
#[test]
fn font_size_prefers_the_override_and_restores_system_size() {
    let context = Context::default();
    super::InterfaceStyle::Modern.apply(&context);
    context.data_mut(|data| data.insert_temp(system_size_key(), 15.5_f32));
    for (preference, expected) in [
        (None, 15.5),
        (Some(18), 18.0),
        (Some(255), 20.0),
        (None, 15.5),
    ] {
        apply(&context, preference);
        for theme in [Theme::Light, Theme::Dark] {
            assert!(context
                .style_of(theme)
                .text_styles
                .values()
                .all(|font| font.size == expected));
        }
    }
}
