use super::system_font::{prefer_semibold_weight, read_file, validated_face, SystemFonts};
use core_foundation::{
    base::{CFType, CFTypeRef, TCFType},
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
    let (path, name) = unsafe {
        let font = CTFontCreateUIFontForLanguage(role, 0.0, std::ptr::null());
        if font.is_null() {
            return None;
        }
        let font = CFType::wrap_under_create_rule(font);
        let url = CTFontCopyAttribute(font.as_CFTypeRef(), kCTFontURLAttribute);
        let name = CTFontCopyPostScriptName(font.as_CFTypeRef());
        let url = (!url.is_null()).then(|| CFType::wrap_under_create_rule(url));
        let name = (!name.is_null()).then(|| CFString::wrap_under_create_rule(name));
        (url?.downcast_into::<CFURL>()?.to_path()?, name?.to_string())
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
    validated_face(bytes, index)
}
