use super::controls::{
    dialog_style::{self, DialogResponse},
    icons::{self, Icon},
};
use crate::{
    app::SannyGitApp,
    theme::{semibold_family, Palette, ABOUT_BRAND_FONT_SIZE, ABOUT_CAPTION_FONT_SIZE},
};
use eframe::egui::{self, Align, Frame, Layout, Margin, RichText, Ui, Vec2, ViewportCommand};

const TITLE: &str = "About SannyGit";
const SIZE: Vec2 = egui::vec2(640.0, 305.0);
const BODY_HEIGHT: f32 = 224.0;
const COPYRIGHT: &str = concat!("© ", env!("SANNYGIT_BUILD_YEAR"), " Alexandr Ananev");

pub fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let state_id = egui::Id::unique("sannygit.about.presentation");
    if !app.dialogs.about_dialog {
        ctx.data_mut(|data| data.remove::<Option<egui::Pos2>>(state_id));
        return;
    }
    let title = crate::i18n::tr_msg(TITLE);
    let saved_position = ctx.data(|data| data.get_temp::<Option<egui::Pos2>>(state_id));
    let first_frame = saved_position.is_none();
    let position = saved_position.unwrap_or_else(|| {
        let position = ctx.input(|input| {
            input
                .viewport()
                .outer_rect
                .map(|rect| rect.center() - SIZE / 2.0)
        });
        ctx.data_mut(|data| data.insert_temp(state_id, position));
        position
    });
    // On Wayland, winit creates client-side decorations after applying the
    // initial size constraints. Lock the client size once the frame exists.
    #[cfg(target_os = "linux")]
    let lock_size_after_configure = crate::native_window::uses_wayland();
    #[cfg(not(target_os = "linux"))]
    let lock_size_after_configure = false;
    let builder = crate::theme::native_viewport()
        .with_title(title.as_str())
        .with_inner_size(SIZE)
        .with_resizable(lock_size_after_configure)
        .with_decorations(true)
        .with_taskbar(false)
        .with_minimize_button(false)
        .with_maximize_button(false);
    #[cfg(target_os = "linux")]
    let builder = builder.with_window_type(egui::X11WindowType::Dialog);
    let builder = match position {
        Some(position) => builder.with_position(position),
        None => builder,
    };
    ctx.show_viewport_immediate(
        crate::branding::dialog_viewport(ctx, "sannygit.about"),
        builder,
        |ui, class| {
            if ui.input(|input| input.viewport().close_requested()) {
                crate::theme::paint_native_background(ui, app.palette());
                close(ui.ctx(), app);
                return;
            }
            #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
            if first_frame && class == egui::ViewportClass::Immediate {
                if let Err(error) = crate::native_window::begin_modal(ui.ctx(), &title) {
                    app.workspace.error =
                        Some(format!("Cannot attach About to the main window: {error}"));
                    crate::theme::paint_native_background(ui, app.palette());
                    close(ui.ctx(), app);
                    return;
                }
            }
            crate::theme::paint_native_background(ui, app.palette());
            #[cfg(target_os = "windows")]
            if let Err(error) = crate::native_window::finish_first_presentation(ui.ctx()) {
                app.workspace.error = Some(error.to_string());
            }
            let palette = app.palette();
            let mut dismiss = false;
            let mut check_updates = false;
            let mut opened = None;
            if class == egui::ViewportClass::EmbeddedWindow {
                ui.set_width(SIZE.x);
                (dismiss, check_updates, opened) = contents(ui, palette);
            } else {
                if app.has_error_dialog() {
                    ui.disable();
                }
                egui::CentralPanel::default()
                    .frame(Frame::new().fill(about_background(palette, palette.panel)))
                    .show(ui, |ui| {
                        (dismiss, check_updates, opened) = contents(ui, palette)
                    });
                super::show_errors(ui, app);
            }
            if let Some(url) = opened {
                if let Err(err) = crate::review::Target::open_url(&url) {
                    app.workspace.error = Some(crate::i18n::tr_key(&err));
                }
            }
            if check_updates {
                close(ui.ctx(), app);
                app.open_check_for_updates(ctx);
            } else if dismiss {
                close(ui.ctx(), app);
            } else if first_frame && class == egui::ViewportClass::Immediate {
                if lock_size_after_configure {
                    ui.ctx().send_viewport_cmd(ViewportCommand::InnerSize(SIZE));
                    ui.ctx()
                        .send_viewport_cmd(ViewportCommand::Resizable(false));
                }
                #[cfg(target_os = "windows")]
                if let Err(error) =
                    crate::native_window::prepare_child_presentation(ui.ctx(), &title)
                {
                    app.workspace.error = Some(error.to_string());
                }
                ui.ctx().send_viewport_cmd(ViewportCommand::Visible(true));
            }
        },
    );
}

fn close(ctx: &egui::Context, app: &mut SannyGitApp) {
    #[cfg(target_os = "windows")]
    crate::native_window::cancel_first_presentation(ctx);
    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
    crate::native_window::end_modal(ctx);
    app.dialogs.about_dialog = false;
    if ctx.viewport_id() != egui::ViewportId::ROOT {
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
}

fn about_background(palette: Palette, default: egui::Color32) -> egui::Color32 {
    if palette.panel_radius == 0 {
        palette.dialog_body
    } else {
        default
    }
}

fn contents(ui: &mut Ui, palette: Palette) -> (bool, bool, Option<String>) {
    dialog_style::setup(ui);
    ui.spacing_mut().item_spacing.y = 0.0;
    let opened = Frame::new()
        .fill(about_background(palette, palette.editor))
        .inner_margin(Margin::symmetric(24, 16))
        .show(ui, |ui| body(ui, palette))
        .inner;
    let (dismiss, check_updates) = dialog_style::footer(ui, palette, |ui| {
        let dismiss = ui.add(dialog_style::primary("OK", palette)).dialog_close();
        let check_updates = ui
            .add(dialog_style::button(&crate::i18n::tr_key(
                "help.check_for_updates",
            )))
            .clicked();
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.label(RichText::new(COPYRIGHT).color(palette.muted));
        });
        (dismiss, check_updates)
    });
    (dismiss, check_updates, opened)
}

fn body(ui: &mut Ui, palette: Palette) -> Option<String> {
    let mut opened = None;
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(214.0, BODY_HEIGHT),
            Layout::top_down(Align::Center),
            |ui| {
                ui.add_space(12.0);
                ui.add(
                    egui::Image::from_bytes(
                        "bytes://app/sannygit.svg",
                        include_bytes!("../../assets/app/sannygit.svg"),
                    )
                    .fit_to_exact_size(Vec2::splat(128.0)),
                );
                ui.add_space(4.0);
                brand_caption(ui, palette);
            },
        );
        let (separator, _) =
            ui.allocate_exact_size(egui::vec2(1.0, BODY_HEIGHT), egui::Sense::hover());
        ui.painter().line_segment(
            [separator.center_top(), separator.center_bottom()],
            (1.0, palette.border),
        );
        ui.add_space(8.0);
        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            ui.add_space(8.0);
            ui.label(
                RichText::new(crate::i18n::tr_msg("SannyGit"))
                    .size(ABOUT_BRAND_FONT_SIZE)
                    .family(semibold_family()),
            );
            ui.add_space(8.0);
            ui.label(crate::i18n::tr_args(
                "Version %{version}",
                &[("version", crate::branding::APP_VERSION)],
            ));
            ui.add_space(12.0);
            ui.label(RichText::new(crate::i18n::tr_msg(
                "A desktop Git client built with Rust and egui.",
            )));
            ui.add_space(16.0);
            detail_row(ui, palette, Icon::TextFile, "License:", |ui| {
                ui.label(crate::i18n::tr_msg("MIT"));
            });
            detail_row(ui, palette, Icon::CodeFile, "Source code:", |ui| {
                if super::controls::external_link(
                    ui,
                    "github.com/sanny32/sannygit",
                    "https://github.com/sanny32/sannygit",
                )
                .clicked()
                {
                    opened = Some("https://github.com/sanny32/sannygit".to_owned());
                }
            });
            detail_row(ui, palette, Icon::Globe, "Website:", |ui| {
                if super::controls::external_link(
                    ui,
                    "sanny32.github.io/SannyGit",
                    "https://sanny32.github.io/SannyGit",
                )
                .clicked()
                {
                    opened = Some("https://sanny32.github.io/SannyGit".to_owned());
                }
            });
        });
    });
    opened
}

fn brand_caption(ui: &mut Ui, palette: Palette) {
    use eframe::egui::{text::LayoutJob, TextFormat};

    let mut title = LayoutJob::default();
    for (text, color) in [("Sanny", palette.text), ("Git", palette.brand)] {
        title.append(
            text,
            0.0,
            TextFormat {
                font_id: egui::FontId::new(ABOUT_BRAND_FONT_SIZE, semibold_family()),
                color,
                ..Default::default()
            },
        );
    }
    ui.label(title);
    ui.label(
        RichText::new(crate::branding::APP_TAGLINE)
            .size(ABOUT_CAPTION_FONT_SIZE)
            .color(palette.muted),
    );
}

fn detail_row(ui: &mut Ui, palette: Palette, icon: Icon, label: &str, value: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 32.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            ui.spacing_mut().item_spacing.x = 12.0;
            icons::paint(ui, icon, palette.muted, 18.0);
            let label = crate::i18n::tr_msg(label);
            let column = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(92.0, 24.0));
            ui.allocate_ui_with_layout(column.size(), Layout::left_to_right(Align::Center), |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                ui.label(label);
            });
            ui.advance_cursor_after_rect(column);
            value(ui);
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{InterfaceStyle, ThemeChoice};

    #[test]
    fn about_contents_fit_fixed_window_in_both_themes_and_styles() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for style in [InterfaceStyle::Classic, InterfaceStyle::Modern] {
                let ctx = egui::Context::default();
                crate::theme::install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                theme.apply_style(&ctx, style);
                for _ in 0..3 {
                    let mut details = 0;
                    let mut wrapped = Vec::new();
                    let mut last_detail_bottom = 0.0_f32;
                    let mut tagline = false;
                    let mut copyright = None;
                    let mut ok = None;
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE)),
                            ..Default::default()
                        },
                        |ui| {
                            egui::CentralPanel::default()
                                .frame(Frame::new())
                                .show(ui, |ui| {
                                    let available = ui.max_rect();
                                    assert_eq!(
                                        contents(ui, style.palette(theme)),
                                        (false, false, None)
                                    );
                                    assert!(
                                        available.expand(0.1).contains_rect(ui.min_rect()),
                                        "About content overflows: {:?} outside {available:?}",
                                        ui.min_rect()
                                    );
                                });
                        },
                    );
                    for shape in &output.shapes {
                        if let egui::epaint::Shape::Text(text) = &shape.shape {
                            let rect = text.galley.rect.translate(text.pos.to_vec2());
                            match text.galley.job.text.as_str() {
                                crate::branding::APP_TAGLINE => tagline = true,
                                COPYRIGHT => copyright = Some(rect),
                                "OK" => ok = Some(rect),
                                _ => {}
                            }
                            if [
                                "License:",
                                "Source code:",
                                "Website:",
                                "github.com/sanny32/sannygit",
                                "sanny32.github.io/SannyGit",
                            ]
                            .contains(&text.galley.job.text.as_str())
                            {
                                last_detail_bottom = last_detail_bottom.max(rect.bottom());
                                if text.galley.rows.len() != 1 {
                                    wrapped.push(text.galley.job.text.to_owned());
                                }
                                details += 1;
                            }
                        }
                    }
                    output.textures_delta.clear();
                    let palette = style.palette(theme);
                    let expected_fill = match style {
                        InterfaceStyle::Classic => palette.dialog_body,
                        InterfaceStyle::Modern => palette.editor,
                    };
                    assert!(
                        output.shapes.iter().any(|shape| matches!(
                            &shape.shape,
                            egui::Shape::Rect(rect)
                                if rect.fill == expected_fill && rect.rect.width() >= SIZE.x - 1.0
                                    && rect.rect.height() >= BODY_HEIGHT
                        )),
                        "Unexpected About body background ({theme:?}, {style:?})"
                    );
                    assert!(wrapped.is_empty(), "Wrapped About detail(s): {wrapped:?}");
                    assert!(tagline, "About tagline missing ({theme:?}, {style:?})");
                    assert_eq!(details, 5);
                    let copyright = copyright.expect("About copyright");
                    let ok = ok.expect("About OK button");
                    assert!(copyright.top() > last_detail_bottom && ok.top() > last_detail_bottom);
                    assert!(copyright.left() < SIZE.x / 3.0 && ok.right() > SIZE.x * 0.9);
                }
            }
        }
    }
}
