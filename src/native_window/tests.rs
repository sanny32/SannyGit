use super::*;

#[link(name = "user32")]
extern "system" {
    fn ShowWindow(window: Hwnd, command: i32) -> i32;
    fn CreateWindowExW(
        ex_style: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: Hwnd,
        menu: Hwnd,
        instance: Hwnd,
        param: *mut c_void,
    ) -> Hwnd;
    fn DestroyWindow(window: Hwnd) -> i32;
    fn GetWindow(window: Hwnd, command: u32) -> Hwnd;
    #[cfg_attr(target_pointer_width = "32", link_name = "GetWindowLongW")]
    fn GetWindowLongPtrW(window: Hwnd, index: i32) -> isize;
}

struct TestWindow(Hwnd);

impl TestWindow {
    fn new(title: &str) -> Self {
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let title: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
        // SAFETY: STATIC is a system class; strings are terminated and live
        // through the call. The window stays hidden and belongs to this thread.
        let window = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                title.as_ptr(),
                0x00CF0000,
                0,
                0,
                100,
                100,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        assert!(!window.is_null(), "{}", io::Error::last_os_error());
        Self(window)
    }
}

impl Drop for TestWindow {
    fn drop(&mut self) {
        // SAFETY: each test window is destroyed on its creating thread.
        unsafe {
            DestroyWindow(self.0);
        }
    }
}

#[test]
fn root_caption_tracks_repository_switch_and_close_before_presentation() {
    let first = TestWindow::new("SannyGit desktop Git client");
    let second = TestWindow::new("SannyGit desktop Git client");
    let context = Context::default();
    context.data_mut(|data| data.insert_temp(owner_key(), first.0 as isize));
    let other_context = Context::default();
    other_context.data_mut(|data| data.insert_temp(owner_key(), second.0 as isize));
    let caption = |window: Hwnd| {
        let mut buffer = vec![0_u16; 1024];
        // SAFETY: test windows are live on this thread; buffer is writable.
        let length = unsafe { GetWindowTextW(window, buffer.as_mut_ptr(), buffer.len() as i32) };
        String::from_utf16_lossy(&buffer[..length as usize])
    };
    let other = crate::models::Repository {
        name: "other".into(),
        path: "C:/other".into(),
    };
    crate::branding::sync_main_window_title(&other_context, Some(&other)).unwrap();
    for repository in [
        Some(crate::models::Repository {
            name: "Проект".into(),
            path: "C:/Проект".into(),
        }),
        Some(crate::models::Repository {
            name: "next".into(),
            path: "D:/next".into(),
        }),
        None,
    ] {
        crate::branding::sync_main_window_title(&context, repository.as_ref()).unwrap();
        assert_eq!(
            caption(first.0),
            crate::branding::main_window_title(repository.as_ref())
        );
        assert_eq!(
            caption(second.0),
            crate::branding::main_window_title(Some(&other))
        );
        assert_ne!(caption(first.0), caption(second.0));
    }
}

#[test]
fn logged_focus_gap_is_repaired_only_for_the_active_visible_root() {
    // Regression snapshot from the failed 2026-11-26 launch: activation
    // completed, but Win32 and winit never acquired keyboard focus.
    let failed = FocusSnapshot {
        owner: 21955348,
        keyboard: 0,
        active: 21955348,
        foreground: 21955348,
        visible: true,
        enabled: true,
        presenting: false,
    };
    assert!(failed.needs_focus_repair());
    for protected in [
        FocusSnapshot {
            foreground: 9767476,
            ..failed
        }, // another application
        FocusSnapshot {
            active: 42,
            ..failed
        }, // native dialog
        FocusSnapshot {
            keyboard: 42,
            ..failed
        }, // child control
        FocusSnapshot {
            keyboard: failed.owner,
            ..failed
        }, // already focused
        FocusSnapshot {
            enabled: false,
            ..failed
        }, // disabled modal owner
        FocusSnapshot {
            visible: false,
            ..failed
        },
        FocusSnapshot {
            presenting: true,
            ..failed
        }, // still cloaked
    ] {
        assert!(!protected.needs_focus_repair(), "{protected:?}");
    }
}

#[test]
fn settings_get_a_native_owner_and_keep_their_window_style() {
    let owner = TestWindow::new("SannyGit test owner");
    let context = Context::default();
    context.data_mut(|data| data.insert_temp(owner_key(), owner.0 as isize));
    let title = "SannyGit Preferences";
    let settings = TestWindow::new(title);
    let unrelated = TestWindow::new("Unrelated window");
    // SAFETY: the windows are live and owned by this test thread.
    let style = unsafe { GetWindowLongPtrW(settings.0, -16) };
    begin_modal(&context, title).unwrap();
    // Repeat to cover the nonzero previous-owner return value.
    begin_modal(&context, title).unwrap();
    unsafe {
        assert_eq!(GetWindow(settings.0, 4), owner.0); // GW_OWNER
        assert!(GetWindow(unrelated.0, 4).is_null());
        assert_eq!(GetWindowLongPtrW(settings.0, -16), style);
        assert_eq!(style & 0x40000000, 0); // no WS_CHILD
        assert_eq!(IsWindowEnabled(owner.0), 0);
        assert_ne!(IsWindowEnabled(settings.0), 0);
        assert_ne!(IsWindowEnabled(unrelated.0), 0);
    }
    end_modal(&context);
    end_modal(&context); // closing more than once is harmless
    assert_ne!(unsafe { IsWindowEnabled(owner.0) }, 0);
    assert!(begin_modal(&context, "Missing settings window").is_err());
    assert_ne!(unsafe { IsWindowEnabled(owner.0) }, 0);
}

#[test]
fn closing_modal_does_not_enable_an_already_disabled_owner() {
    let owner = TestWindow::new("SannyGit test owner");
    let _settings = TestWindow::new("SannyGit Preferences");
    let context = Context::default();
    context.data_mut(|data| data.insert_temp(owner_key(), owner.0 as isize));
    unsafe {
        EnableWindow(owner.0, 0);
    }
    begin_modal(&context, "SannyGit Preferences").unwrap();
    end_modal(&context);
    assert_eq!(unsafe { IsWindowEnabled(owner.0) }, 0);
}

#[test]
fn missing_owner_and_invalid_native_handle_return_errors() {
    assert!(begin_modal(&Context::default(), "SannyGit Preferences").is_err());
    assert!(set_owner(std::ptr::null_mut(), std::ptr::null_mut()).is_err());
    let context = Context::default();
    assert!(begin_first_presentation(&context, std::ptr::null_mut()).is_err());
    let key = presentation_key(&context);
    assert!(context.data(|data| data.get_temp::<FirstPresentation>(key).is_none()));
}

#[test]
fn first_presentation_waits_for_a_frame_after_showing_and_can_be_cancelled() {
    let window = TestWindow::new("SannyGit first presentation test");
    let context = Context::default();
    begin_first_presentation(&context, window.0).unwrap();
    let key = presentation_key(&context);
    // The first frame must stay cloaked, even with a second layout pass.
    let mut output = context.run_ui(Default::default(), |ui| {
        finish_first_presentation(ui.ctx()).unwrap();
        assert!(ui.data(|data| data.get_temp::<FirstPresentation>(key).is_some()));
        if ui.ctx().current_pass_index() == 0 {
            ui.ctx()
                .request_discard("Exercise the initial layout retry");
        }
    });
    output.textures_delta.clear();
    // SAFETY: this window is cloaked, so SW_SHOWNOACTIVATE cannot display
    // it to the user or steal focus. Hide it again before removing the cloak.
    unsafe { ShowWindow(window.0, 4) };
    let mut output = context.run_ui(Default::default(), |ui| {
        finish_first_presentation(ui.ctx()).unwrap();
        let pending = ui.data(|data| data.get_temp::<FirstPresentation>(key).unwrap());
        assert_eq!(pending.visible_frame, Some(ui.ctx().cumulative_frame_nr()));
    });
    output.textures_delta.clear();
    unsafe { ShowWindow(window.0, 0) };
    cancel_first_presentation(&context);
    assert!(context.data(|data| data.get_temp::<FirstPresentation>(key).is_none()));
    set_cloaked(window.0, false).unwrap();
    finish_first_presentation(&context).unwrap();
}

#[test]
fn system_theme_input_prefers_the_current_windows_setting() {
    use egui::Plugin as _;

    let context = Context::default();
    let theme = Arc::new(Mutex::new(None));
    let mut plugin = SystemThemeInput(Arc::clone(&theme));
    for (registered, reported, expected) in [
        (None, egui::Theme::Light, egui::Theme::Light),
        (
            Some(egui::Theme::Dark),
            egui::Theme::Light,
            egui::Theme::Dark,
        ),
        (
            Some(egui::Theme::Light),
            egui::Theme::Dark,
            egui::Theme::Light,
        ),
    ] {
        *theme.lock().unwrap() = registered;
        let mut input = egui::RawInput {
            system_theme: Some(reported),
            ..Default::default()
        };
        plugin.input_hook(&context, &mut input);
        assert_eq!(input.system_theme, Some(expected));
    }
}
