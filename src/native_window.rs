//! Native ownership, modality and first presentation for egui viewports.
#[path = "native_window/placement.rs"]
mod placement;
pub(crate) use placement::{restore_placement, save_placement};

use crate::theme::SystemThemeInput;
use eframe::egui::{self, Context, Id};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    ffi::c_void,
    io,
    sync::{Arc, Mutex},
    time::Duration,
};

type Hwnd = *mut c_void;
const GWLP_HWNDPARENT: i32 = -8;
const DWMWA_CLOAK: u32 = 13;
const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
const RRF_RT_REG_DWORD: u32 = 0x10;

#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(
        key: isize,
        subkey: *const u16,
        name: *const u16,
        flags: u32,
        value_type: *mut u32,
        data: *mut c_void,
        size: *mut u32,
    ) -> i32;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(window: Hwnd, attribute: u32, value: *const c_void, size: u32) -> i32;
    fn DwmFlush() -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn EnumThreadWindows(
        thread: u32,
        callback: unsafe extern "system" fn(Hwnd, isize) -> i32,
        data: isize,
    ) -> i32;
    fn GetWindowThreadProcessId(window: Hwnd, process: *mut u32) -> u32;
    fn GetWindowTextW(window: Hwnd, text: *mut u16, count: i32) -> i32;
    fn SetWindowTextW(window: Hwnd, text: *const u16) -> i32;
    fn EnableWindow(window: Hwnd, enabled: i32) -> i32;
    fn IsWindowEnabled(window: Hwnd) -> i32;
    fn IsWindowVisible(window: Hwnd) -> i32;
    fn SetActiveWindow(window: Hwnd) -> Hwnd;
    fn GetFocus() -> Hwnd;
    fn SetFocus(window: Hwnd) -> Hwnd;
    fn GetActiveWindow() -> Hwnd;
    fn GetForegroundWindow() -> Hwnd;
    #[cfg_attr(target_pointer_width = "32", link_name = "SetWindowLongW")]
    fn SetWindowLongPtrW(window: Hwnd, index: i32, value: isize) -> isize;
}

#[link(name = "kernel32")]
extern "system" {
    fn SetLastError(error: u32);
}

pub fn install_system_theme(context: &Context) {
    let theme = Arc::new(Mutex::new(None));
    let worker_theme = Arc::downgrade(&theme);
    let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"
        .encode_utf16()
        .chain([0])
        .collect();
    let name: Vec<u16> = "AppsUseLightTheme".encode_utf16().chain([0]).collect();
    // The main UI already repaints once a second. The worker stops after egui
    // drops the plugin and keeps registry reads off the UI thread.
    if std::thread::Builder::new()
        .name("windows-system-theme".into())
        .spawn(move || {
            while let Some(theme) = worker_theme.upgrade() {
                let mut value = 0_u32;
                let mut size = std::mem::size_of_val(&value) as u32;
                // SAFETY: the names are NUL-terminated UTF-16 and the output
                // buffer and size describe a writable DWORD.
                let status = unsafe {
                    RegGetValueW(
                        HKEY_CURRENT_USER,
                        subkey.as_ptr(),
                        name.as_ptr(),
                        RRF_RT_REG_DWORD,
                        std::ptr::null_mut(),
                        (&mut value as *mut u32).cast(),
                        &mut size,
                    )
                };
                if let Ok(mut theme) = theme.lock() {
                    *theme = match (status, value) {
                        (0, 0) => Some(egui::Theme::Dark),
                        (0, 1) => Some(egui::Theme::Light),
                        _ => None,
                    };
                }
                drop(theme);
                std::thread::sleep(Duration::from_secs(1));
            }
        })
        .is_ok()
    {
        context.add_plugin(SystemThemeInput(theme));
    }
}

fn owner_key() -> Id {
    Id::unique("sannygit.native_owner")
}

fn disabled_owner_key() -> Id {
    Id::unique("sannygit.modal_disabled_owner")
}

fn disabled_owner_key_for(viewport: egui::ViewportId) -> Id {
    if viewport == egui::ViewportId::ROOT {
        disabled_owner_key()
    } else {
        Id::unique(("sannygit.modal_disabled_owner", viewport))
    }
}

fn presentation_key(context: &Context) -> Id {
    Id::unique(("sannygit.first_presentation", context.viewport_id()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FocusSnapshot {
    owner: isize,
    keyboard: isize,
    active: isize,
    foreground: isize,
    visible: bool,
    enabled: bool,
    presenting: bool,
}

impl FocusSnapshot {
    fn needs_focus_repair(self) -> bool {
        self.owner != 0
            && self.foreground == self.owner
            && self.active == self.owner
            && self.keyboard == 0
            && self.visible
            && self.enabled
            && !self.presenting
    }
}

/// Repair the Win32 state seen after showing a hidden maximized window:
/// activation succeeded, but no window on the UI thread has keyboard focus.
pub(crate) fn repair_root_focus(context: &Context, modal_open: bool) {
    if context.viewport_id() != egui::ViewportId::ROOT {
        return;
    }
    let snapshot = root_focus_snapshot(context);
    let attempt_key = Id::unique("sannygit.focus_repair_attempted");
    let Some(snapshot) = snapshot.filter(|state| !modal_open && state.needs_focus_repair()) else {
        context.data_mut(|data| data.remove::<bool>(attempt_key));
        return;
    };
    if context.data(|data| data.get_temp::<bool>(attempt_key).unwrap_or(false)) {
        return;
    }
    context.data_mut(|data| data.insert_temp(attempt_key, true));
    // SAFETY: the live root HWND belongs to this UI thread. Recheck native
    // activation immediately before SetFocus so another application or a
    // child dialog keeps its focus. Do not activate or raise any window.
    unsafe {
        let window = snapshot.owner as Hwnd;
        if GetForegroundWindow() != window
            || GetActiveWindow() != window
            || !GetFocus().is_null()
            || IsWindowEnabled(window) == 0
            || IsWindowVisible(window) == 0
        {
            return;
        }
        SetFocus(window);
    }
    // Let winit deliver the real WM_SETFOCUS event on the next frame instead
    // of fabricating egui input or leaving menus enabled in inactive windows.
    context.request_repaint();
}

fn root_focus_snapshot(context: &Context) -> Option<FocusSnapshot> {
    let owner = context.data(|data| data.get_temp::<isize>(owner_key()))?;
    let presenting = context.data(|data| {
        data.get_temp::<FirstPresentation>(presentation_key(context))
            .is_some()
    });
    // SAFETY: these queries run on the window's UI thread. The stored owner
    // HWND belongs to the live root viewport; no window state is modified.
    Some(unsafe {
        FocusSnapshot {
            owner,
            keyboard: GetFocus() as isize,
            active: GetActiveWindow() as isize,
            foreground: GetForegroundWindow() as isize,
            visible: IsWindowVisible(owner as Hwnd) != 0,
            enabled: IsWindowEnabled(owner as Hwnd) != 0,
            presenting,
        }
    })
}

#[derive(Clone, Copy)]
struct FirstPresentation {
    window: isize,
    frame: u64,
    visible_frame: Option<u64>,
}

fn set_cloaked(window: Hwnd, cloaked: bool) -> io::Result<()> {
    let value = i32::from(cloaked);
    // SAFETY: callers supply a live HWND on its UI thread. DWMWA_CLOAK takes
    // a BOOL; the pointer and size describe the stack value for this call.
    let result = unsafe {
        DwmSetWindowAttribute(
            window,
            DWMWA_CLOAK,
            (&value as *const i32).cast(),
            std::mem::size_of_val(&value) as u32,
        )
    };
    if result < 0 {
        return Err(io::Error::other(format!(
            "Windows could not change window presentation (HRESULT {result:#010x})"
        )));
    }
    Ok(())
}

fn begin_first_presentation(context: &Context, window: Hwnd) -> io::Result<()> {
    set_cloaked(window, true)?;
    let key = presentation_key(context);
    let frame = context.cumulative_frame_nr();
    context.data_mut(|data| {
        data.insert_temp(
            key,
            FirstPresentation {
                window: window as isize,
                frame,
                visible_frame: None,
            },
        );
    });
    context.request_repaint();
    context.send_viewport_cmd(eframe::egui::ViewportCommand::RequestPaintWhileHidden);
    Ok(())
}

/// Keep the window out of composition during ShowWindow and its opening
/// animation. Unlike hiding it, cloaking still lets Windows compose GL frames.
pub fn prepare_child_presentation(context: &Context, title: &str) -> io::Result<()> {
    begin_first_presentation(context, find_owned_thread_window(context, title)?)
}

/// Called on subsequent UI frames, after the previous buffer swap. Do not
/// release the cloak during another layout pass of the initial frame.
pub fn finish_first_presentation(context: &Context) -> io::Result<()> {
    let key = presentation_key(context);
    let pending = context.data(|data| data.get_temp::<FirstPresentation>(key));
    let Some(mut pending) = pending else {
        return Ok(());
    };
    // SAFETY: the pending HWND belongs to this live viewport on the UI thread.
    // egui's visibility also includes occlusion, so a cloaked window must be
    // checked using WS_VISIBLE instead.
    let shown = unsafe { IsWindowVisible(pending.window as Hwnd) != 0 };
    if context.cumulative_frame_nr() <= pending.frame || !shown {
        context.request_repaint();
        context.send_viewport_cmd(eframe::egui::ViewportCommand::RequestPaintWhileHidden);
        return Ok(());
    }
    // Showing a WGL window may invalidate the buffer painted while hidden.
    // Require a complete frame swap *after* ShowWindow as well.
    let frame = context.cumulative_frame_nr();
    if pending.visible_frame.is_none() {
        pending.visible_frame = Some(frame);
        context.data_mut(|data| data.insert_temp(key, pending));
    }
    if pending
        .visible_frame
        .is_some_and(|visible| frame <= visible)
    {
        context.request_repaint();
        context.send_viewport_cmd(eframe::egui::ViewportCommand::RequestPaintWhileHidden);
        return Ok(());
    }
    // SAFETY: synchronizes with the compositor after the preceding frame was
    // swapped. Failure must not prevent us from attempting to reveal the window.
    let flushed = unsafe { DwmFlush() };
    set_cloaked(pending.window as Hwnd, false)?;
    context.data_mut(|data| data.remove::<FirstPresentation>(key));
    if flushed < 0 {
        return Err(io::Error::other(format!(
            "Windows could not synchronize window presentation (HRESULT {flushed:#010x})"
        )));
    }
    Ok(())
}

pub fn remember_owner(
    context: &eframe::CreationContext<'_>,
) -> Result<(), raw_window_handle::HandleError> {
    if let RawWindowHandle::Win32(handle) = context.window_handle()?.as_raw() {
        context
            .egui_ctx
            .data_mut(|data| data.insert_temp(owner_key(), handle.hwnd.get()));
    }
    Ok(())
}

pub fn prepare_root_presentation(context: &Context) -> io::Result<()> {
    let owner = context
        .data(|data| data.get_temp::<isize>(owner_key()))
        .ok_or_else(|| io::Error::other("Main window handle is unavailable"))?;
    begin_first_presentation(context, owner as Hwnd)
}

/// Apply the caption before first presentation, without waiting for winit's
/// next viewport command pass. Never target a preferences or other child HWND.
pub fn set_root_title(context: &Context, title: &str) -> io::Result<()> {
    let Some(owner) = viewport_owner(context, context.viewport_id()) else {
        // Headless egui contexts do not have a native window.
        return Ok(());
    };
    let title: Vec<u16> = title.replace('\0', "").encode_utf16().chain([0]).collect();
    // SAFETY: remember_owner retains the live root HWND on this UI thread;
    // title is a terminated UTF-16 string valid for this synchronous call.
    if unsafe { SetWindowTextW(owner as Hwnd, title.as_ptr()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn viewport_owner(context: &Context, id: egui::ViewportId) -> Option<isize> {
    if let Some(window) = eframe::viewport_winit_window(context, id) {
        if let Ok(handle) = window.window_handle() {
            if let RawWindowHandle::Win32(handle) = handle.as_raw() {
                return Some(handle.hwnd.get());
            }
        }
    }
    if id == egui::ViewportId::ROOT {
        return context.data(|data| data.get_temp::<isize>(owner_key()));
    }
    None
}

pub fn cancel_first_presentation(context: &Context) {
    let key = presentation_key(context);
    // The caller is destroying the viewport, including its native cloak.
    context.data_mut(|data| data.remove::<FirstPresentation>(key));
}

fn find_owned_thread_window(context: &Context, title: &str) -> io::Result<Hwnd> {
    if context.viewport_id() != egui::ViewportId::ROOT {
        if let Some(window) = viewport_owner(context, context.viewport_id()) {
            return Ok(window as Hwnd);
        }
    }
    let owner = context
        .data(|data| data.get_temp::<isize>(owner_key()))
        .ok_or_else(|| io::Error::other("Main window handle is unavailable"))?;
    let mut search = WindowSearch {
        title: title.encode_utf16().collect(),
        window: std::ptr::null_mut(),
    };
    // SAFETY: the root HWND is supplied by eframe and remains alive for this UI
    // callback. Enumeration is synchronous; the search pointer stays valid.
    unsafe {
        let thread = GetWindowThreadProcessId(owner as Hwnd, std::ptr::null_mut());
        if thread == 0 {
            return Err(io::Error::last_os_error());
        }
        EnumThreadWindows(
            thread,
            find_window,
            &mut search as *mut WindowSearch as isize,
        );
    }
    if search.window.is_null() {
        return Err(io::Error::other("Native window handle is unavailable"));
    }
    Ok(search.window)
}

pub fn begin_modal(context: &Context, title: &str) -> io::Result<()> {
    let window = find_owned_thread_window(context, title)?;
    let owner = viewport_owner(context, context.parent_viewport_id())
        .ok_or_else(|| io::Error::other("Main window handle is unavailable"))?;
    set_owner(window, owner as Hwnd)?;
    // SAFETY: the root HWND is live on this thread. Remember only a window we
    // actually disable, so closing cannot enable a previously disabled owner.
    unsafe {
        if IsWindowEnabled(owner as Hwnd) != 0 {
            let id = context.viewport_id();
            context.data_mut(|data| data.insert_temp(disabled_owner_key_for(id), owner));
            EnableWindow(owner as Hwnd, 0);
        }
    }
    Ok(())
}

pub fn end_modal(context: &Context) {
    let id = context.viewport_id();
    let owner = context.data_mut(|data| data.remove_temp::<isize>(disabled_owner_key_for(id)));
    if let Some(owner) = owner {
        // SAFETY: the owner lives for the application's UI lifetime. Re-enable
        // it before closing the dialog so Windows can return activation to it.
        unsafe {
            EnableWindow(owner as Hwnd, 1);
            SetActiveWindow(owner as Hwnd);
        }
    }
}

struct WindowSearch {
    title: Vec<u16>,
    window: Hwnd,
}

unsafe extern "system" fn find_window(window: Hwnd, data: isize) -> i32 {
    // SAFETY: EnumThreadWindows receives the live WindowSearch from begin_modal.
    let search = unsafe { &mut *(data as *mut WindowSearch) };
    let mut title = [0u16; 256];
    // SAFETY: the buffer is writable and the HWND comes from Windows enumeration.
    let length = unsafe { GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32) };
    if length > 0 && title[..length as usize] == search.title {
        search.window = window;
        return 0;
    }
    1
}

fn set_owner(window: Hwnd, owner: Hwnd) -> io::Result<()> {
    // SAFETY: both HWNDs belong to the current UI thread. GWLP_HWNDPARENT
    // assigns a top-level owner, preserving native decorations and positioning.
    unsafe {
        SetLastError(0);
        let previous = SetWindowLongPtrW(window, GWLP_HWNDPARENT, owner as isize);
        let error = io::Error::last_os_error();
        if previous == 0 && error.raw_os_error() != Some(0) {
            return Err(error);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
