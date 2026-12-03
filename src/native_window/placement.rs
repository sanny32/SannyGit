use super::{owner_key, Context, Hwnd};

const STORAGE_KEY: &str = "windows_window_placement";
const SW_HIDE: u32 = 0;
const SW_SHOWMAXIMIZED: u32 = 3;
const SW_SHOWMINIMIZED: u32 = 2;
const WPF_RESTORETOMAXIMIZED: u32 = 2;

#[derive(Default, serde::Deserialize, serde::Serialize)]
#[repr(C)]
struct WindowPlacement {
    length: u32,
    flags: u32,
    show_cmd: u32,
    min_position: [i32; 2],
    max_position: [i32; 2],
    normal_position: [i32; 4],
}

#[link(name = "user32")]
extern "system" {
    fn GetWindowPlacement(window: Hwnd, placement: *mut WindowPlacement) -> i32;
    fn SetWindowPlacement(window: Hwnd, placement: *const WindowPlacement) -> i32;
}

pub(crate) fn save_placement(ctx: &Context, storage: &mut dyn eframe::Storage) {
    let Some(owner) = ctx.data(|data| data.get_temp::<isize>(owner_key())) else {
        return;
    };
    let mut placement = WindowPlacement {
        length: std::mem::size_of::<WindowPlacement>() as u32,
        ..Default::default()
    };
    // SAFETY: the root HWND is live during eframe's save callback on the UI thread.
    if unsafe { GetWindowPlacement(owner as Hwnd, &mut placement) } != 0 {
        eframe::set_value(storage, STORAGE_KEY, &placement);
    }
}

pub(crate) fn restore_placement(ctx: &eframe::CreationContext<'_>) {
    let Some(mut placement) = ctx
        .storage
        .and_then(|storage| eframe::get_value::<WindowPlacement>(storage, STORAGE_KEY))
    else {
        return;
    };
    let (Some(window), Some(owner)) = (
        ctx.winit_window(),
        ctx.egui_ctx
            .data(|data| data.get_temp::<isize>(owner_key())),
    ) else {
        return;
    };

    let maximized = placement.show_cmd == SW_SHOWMAXIMIZED
        || (placement.show_cmd == SW_SHOWMINIMIZED
            && placement.flags & WPF_RESTORETOMAXIMIZED != 0);
    placement.length = std::mem::size_of::<WindowPlacement>() as u32;
    placement.show_cmd = SW_HIDE;
    placement.flags = 0;
    let was_maximized = window.is_maximized();
    window.set_maximized(false);
    // SAFETY: this is the live root HWND on the UI thread. Windows adjusts a
    // placement that would leave the window completely off-screen.
    if unsafe { SetWindowPlacement(owner as Hwnd, &placement) } != 0 {
        window.set_maximized(maximized);
    } else {
        window.set_maximized(was_maximized);
    }
}
