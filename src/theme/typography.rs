use eframe::egui::{Context, FontFamily, FontId, TextStyle, Theme};
use std::collections::BTreeMap;

#[cfg(any(target_os = "linux", test))]
mod linux;

const FONT_SIZES: std::ops::RangeInclusive<u8> = 10..=20;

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

#[cfg(target_os = "linux")]
pub(crate) fn read_system_font_size(context: &Context) {
    let context = context.clone();
    let _ = std::thread::Builder::new()
        .name("linux-system-font".into())
        .spawn(move || {
            if let Some(size) = linux::read() {
                context.data_mut(|data| data.insert_temp(system_font_key(), size));
                context.request_repaint();
            }
        });
}

fn system_font_key() -> eframe::egui::Id {
    eframe::egui::Id::unique("sannygit.system_font_size")
}

pub(crate) fn apply(context: &Context, size_override: Option<u8>) {
    let size = size_override.map_or_else(
        || {
            context
                .data(|data| data.get_temp::<f32>(system_font_key()))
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
fn font_size_prefers_the_override_and_restores_system_size() {
    let context = Context::default();
    super::InterfaceStyle::Modern.apply(&context);
    context.data_mut(|data| data.insert_temp(system_font_key(), 15.5_f32));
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
