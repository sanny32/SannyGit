use eframe::egui::{FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
pub(super) const MAX_FONT_BYTES: u64 = 64 * 1024 * 1024;
const REGULAR: &str = "System UI";
const SEMIBOLD: &str = "System UI Semibold";

#[derive(Clone)]
pub(in crate::theme) struct SystemFonts {
    pub(super) regular: FontData,
    pub(super) semibold: Option<FontData>,
}

impl SystemFonts {
    pub(in crate::theme) fn prefer_in(self, fonts: &mut FontDefinitions) {
        fonts.font_data.insert(REGULAR.into(), self.regular.into());
        let heading = if let Some(semibold) = self.semibold {
            fonts.font_data.insert(SEMIBOLD.into(), semibold.into());
            SEMIBOLD
        } else {
            REGULAR
        };
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, REGULAR.into());
        fonts
            .families
            .entry(crate::theme::semibold_family())
            .or_default()
            .insert(0, heading.into());
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(super) fn read_file(path: &std::path::Path) -> Option<Vec<u8>> {
    use std::{fs::File, io::Read};

    let file = File::open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_FONT_BYTES + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= MAX_FONT_BYTES).then_some(bytes)
}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows", test))]
pub(super) fn validated_face(bytes: Vec<u8>, index: u32) -> Option<FontData> {
    use skrifa::MetadataProvider as _;

    let face = skrifa::FontRef::from_index(&bytes, index).ok()?;
    face.charmap().mappings().next()?;
    let font = FontData::from_blob(Arc::new(bytes), index);
    // Validate with the same shaper and outline parser used by egui before
    // adding the face to its primary family chain.
    harfrust::Font::new(harfrust::font::Blob::from(font.font.clone()), index)?;
    Some(font)
}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
pub(super) fn prefer_semibold_weight(mut font: FontData) -> FontData {
    let weight = eframe::egui::epaint::text::Tag::new(b"wght");
    if let Some(axis) = font
        .variation_axes()
        .into_iter()
        .find(|axis| axis.tag == weight)
    {
        font.tweak.coords.push(b"wght", axis.range.clamp(600.0));
    }
    font
}
