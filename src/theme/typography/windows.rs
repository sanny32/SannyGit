use super::system_font::{validated_face, SystemFonts, MAX_FONT_BYTES};
use eframe::egui::FontData;
use skrifa::raw::FileRef;
use std::{mem::size_of, ptr::null_mut};
use windows_sys::Win32::{
    Graphics::Gdi::{
        CreateCompatibleDC, CreateFontIndirectW, DeleteDC, DeleteObject, GetFontData, GetTextFaceW,
        SelectObject, HDC, LOGFONTW,
    },
    UI::WindowsAndMessaging::{SystemParametersInfoW, NONCLIENTMETRICSW, SPI_GETNONCLIENTMETRICS},
};

pub(super) fn read() -> Option<SystemFonts> {
    let mut metrics = NONCLIENTMETRICSW {
        cbSize: size_of::<NONCLIENTMETRICSW>() as u32,
        ..Default::default()
    };
    // SAFETY: metrics is a writable NONCLIENTMETRICSW with the ABI size initialized.
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETNONCLIENTMETRICS,
            metrics.cbSize,
            (&mut metrics as *mut NONCLIENTMETRICSW).cast(),
            0,
        )
    };
    if read == 0 {
        return None;
    }
    let mut font = metrics.lfMessageFont;
    let regular = load_face(&font)?;
    font.lfWeight = 600;
    let semibold = load_face(&font).map(super::system_font::prefer_semibold_weight);
    Some(SystemFonts { regular, semibold })
}

fn load_face(description: &LOGFONTW) -> Option<FontData> {
    // SAFETY: the description is initialized by Windows. The DC and font are
    // owned here, and the previous selection is restored before either is freed.
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return None;
        }
        let font = CreateFontIndirectW(description);
        let mut result = None;
        if !font.is_null() {
            let previous = SelectObject(dc, font);
            if !previous.is_null() && previous as isize != -1 {
                let mut selected = [0_u16; 64];
                if GetTextFaceW(dc, selected.len() as i32, selected.as_mut_ptr()) > 0
                    && face_name(&selected)
                        .eq_ignore_ascii_case(&face_name(&description.lfFaceName))
                {
                    result = selected_face(dc);
                }
                SelectObject(dc, previous);
            }
            DeleteObject(font);
        }
        DeleteDC(dc);
        result
    }
}

fn face_name(name: &[u16]) -> String {
    let end = name
        .iter()
        .position(|&value| value == 0)
        .unwrap_or(name.len());
    String::from_utf16_lossy(&name[..end])
}

fn selected_face(dc: HDC) -> Option<FontData> {
    let bytes = font_data(dc, u32::from_le_bytes(*b"ttcf")).or_else(|| font_data(dc, 0))?;
    let index = match FileRef::new(&bytes).ok()? {
        FileRef::Font(_) => 0,
        FileRef::Collection(faces) => {
            let selected_names = font_data(dc, u32::from_le_bytes(*b"name"))?;
            faces.iter().position(|face| {
                face.ok()
                    .and_then(|face| face.table_data(skrifa::Tag::new(b"name")))
                    .is_some_and(|names| names.as_bytes() == selected_names)
            })? as u32
        }
    };
    validated_face(bytes, index)
}

fn font_data(dc: HDC, table: u32) -> Option<Vec<u8>> {
    // SAFETY: dc is live with a selected font. The first call queries the size
    // and the second writes at most that many bytes into the allocated buffer.
    unsafe {
        let size = GetFontData(dc, table, 0, null_mut(), 0);
        if size == 0 || u64::from(size) > MAX_FONT_BYTES {
            return None;
        }
        let mut bytes = vec![0; size as usize];
        (GetFontData(dc, table, 0, bytes.as_mut_ptr().cast(), size) == size).then_some(bytes)
    }
}
