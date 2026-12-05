use super::system_font::{prefer_semibold_weight, read_file, validated_face, SystemFonts};
use core_foundation::{
    base::{CFType, CFTypeRef, TCFType},
    dictionary::{CFDictionary, CFDictionaryGetValue, CFDictionaryRef},
    number::CFNumber,
    string::{CFString, CFStringRef},
    url::CFURL,
};
use eframe::egui::FontData;
use skrifa::{raw::FileRef, string::StringId, MetadataProvider};

const SYSTEM_UI_FONT: u32 = 2;
const EMPHASIZED_SYSTEM_UI_FONT: u32 = 3;

#[link(name = "CoreText", kind = "framework")]
extern "C" {
    static kCTFontURLAttribute: CFStringRef;
    fn CTFontCreateUIFontForLanguage(role: u32, size: f64, language: CFStringRef) -> CFTypeRef;
    fn CTFontCopyAttribute(font: CFTypeRef, attribute: CFStringRef) -> CFTypeRef;
    fn CTFontCopyVariation(font: CFTypeRef) -> CFDictionaryRef;
    fn CTFontCopyPostScriptName(font: CFTypeRef) -> CFStringRef;
}

pub(super) fn read() -> Option<SystemFonts> {
    let regular = load_face(SYSTEM_UI_FONT)?;
    let semibold = load_face(EMPHASIZED_SYSTEM_UI_FONT).map(prefer_semibold_weight);
    Some(SystemFonts { regular, semibold })
}

fn load_face(role: u32) -> Option<FontData> {
    // SAFETY: the role is one of Core Text's UI font types. We own all
    // non-null Create/Copy results and check the URL's concrete type.
    let (path, name, variations) = unsafe {
        let font = CTFontCreateUIFontForLanguage(role, 0.0, std::ptr::null());
        if font.is_null() {
            return None;
        }
        let font = CFType::wrap_under_create_rule(font);
        let url = CTFontCopyAttribute(font.as_CFTypeRef(), kCTFontURLAttribute);
        let name = CTFontCopyPostScriptName(font.as_CFTypeRef());
        let url = (!url.is_null()).then(|| CFType::wrap_under_create_rule(url));
        let name = (!name.is_null()).then(|| CFString::wrap_under_create_rule(name));
        let variations = CTFontCopyVariation(font.as_CFTypeRef());
        let variations = (!variations.is_null())
            .then(|| CFDictionary::<CFNumber, CFNumber>::wrap_under_create_rule(variations));
        (
            url?.downcast_into::<CFURL>()?.to_path()?,
            name?.to_string(),
            variations,
        )
    };
    let bytes = read_file(&path)?;
    let index = match FileRef::new(&bytes).ok()? {
        FileRef::Font(_) => 0,
        FileRef::Collection(faces) => faces.iter().position(|face| {
            face.ok().is_some_and(|face| {
                face.localized_strings(StringId::POSTSCRIPT_NAME)
                    .any(|candidate| candidate.chars().eq(name.chars()))
            })
        })? as u32,
    };
    let mut font = validated_face(bytes, index)?;
    if let Some(variations) = variations {
        for axis in font.variation_axes() {
            let tag = axis.tag.into_bytes();
            let key = CFNumber::from(i64::from(u32::from_be_bytes(tag)));
            // SAFETY: Core Text supplies CFNumber values owned by the dictionary.
            let coordinate = unsafe {
                let value =
                    CFDictionaryGetValue(variations.as_concrete_TypeRef(), key.as_CFTypeRef());
                (!value.is_null())
                    .then(|| CFNumber::wrap_under_get_rule(value.cast()))
                    .and_then(|value| value.to_f64())
            };
            if let Some(coordinate) = coordinate {
                // Heading weight is set by prefer_semibold_weight below the loader.
                if role != EMPHASIZED_SYSTEM_UI_FONT || &tag != b"wght" {
                    font.tweak
                        .coords
                        .push(tag, axis.range.clamp(coordinate as f32));
                }
            }
        }
    }
    Some(font)
}

#[test]
fn loads_the_core_text_ui_font() {
    assert!(read().is_some());
}
