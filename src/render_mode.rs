use eframe::egui::{Context, Id, Shadow, Theme};

pub(crate) fn throttle_animations(ctx: &Context) -> bool {
    ctx.input(|input| input.viewport().focused == Some(false)) || is_software_renderer(ctx)
}

fn software_renderer_key() -> Id {
    Id::unique("sannygit.software_renderer")
}

pub(crate) fn is_software_renderer(ctx: &Context) -> bool {
    ctx.data(|data| data.get_temp::<bool>(software_renderer_key()))
        .unwrap_or(false)
}

#[cfg(any(target_os = "linux", target_os = "windows", test))]
pub(crate) fn set_software_renderer(ctx: &Context, software: bool) {
    ctx.data_mut(|data| data.insert_temp(software_renderer_key(), software));
    apply_style(ctx);
}

pub(crate) fn apply_style(ctx: &Context) {
    if !is_software_renderer(ctx) {
        return;
    }
    for theme in [Theme::Light, Theme::Dark] {
        ctx.style_mut_of(theme, |style| {
            style.animation_time = 0.0;
            style.visuals.window_shadow = Shadow::NONE;
            style.visuals.popup_shadow = Shadow::NONE;
            style.visuals.text_cursor.blink = false;
        });
    }
}

#[cfg(any(target_os = "linux", target_os = "windows", test))]
pub(crate) fn is_software_renderer_name(renderer: &str) -> bool {
    let lower = renderer.to_ascii_lowercase();
    lower.contains("llvmpipe")
        || lower.contains("softpipe")
        || lower.contains("swrast")
        || lower.contains("swiftshader")
        || lower.contains("microsoft basic render driver")
        || lower.contains("gdi generic")
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
pub(crate) fn detect_gl(ctx: &Context, gl: &eframe::glow::Context) {
    use eframe::glow::HasContext;

    // SAFETY: `gl` is a live OpenGL context created by eframe on the UI thread.
    let renderer = unsafe { gl.get_parameter_string(eframe::glow::RENDERER) };
    let software = is_software_renderer_name(&renderer);
    set_software_renderer(ctx, software);
    crate::logging::emit(
        crate::logging::Event::new(
            crate::logging::Level::Info,
            crate::logging::Category::App,
            if software {
                "app.renderer.software"
            } else {
                "app.renderer.hardware"
            },
        )
        .outcome(crate::logging::Outcome::Ok)
        .detail(renderer),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_common_software_gl_renderers() {
        for name in [
            "llvmpipe (LLVM 15.0.6, 256 bits)",
            "softpipe",
            "Mesa DRI swrast",
            "Google SwiftShader",
            "Microsoft Basic Render Driver",
            "GDI Generic",
        ] {
            assert!(is_software_renderer_name(name), "{name}");
        }
        for name in [
            "AMD Radeon RX 6800 XT",
            "NVIDIA GeForce RTX 4070",
            "Mesa Intel(R) UHD Graphics 630",
            "SVGA3D; build: RELEASE; LLVM;",
        ] {
            assert!(!is_software_renderer_name(name), "{name}");
        }
    }

    #[test]
    fn software_renderer_disables_egui_animations() {
        let ctx = Context::default();
        assert!(!is_software_renderer(&ctx));
        set_software_renderer(&ctx, true);
        assert!(is_software_renderer(&ctx));
        for theme in [Theme::Light, Theme::Dark] {
            let style = ctx.style_of(theme);
            assert_eq!(style.animation_time, 0.0);
            assert_eq!(style.visuals.window_shadow, Shadow::NONE);
            assert_eq!(style.visuals.popup_shadow, Shadow::NONE);
            assert!(!style.visuals.text_cursor.blink);
        }
    }
}
