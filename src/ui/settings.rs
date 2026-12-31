mod ai;
mod ai_banners;
mod ai_forms;
mod ai_generation;
mod ai_usage;
mod copilot_dialog;
mod general;
mod git;
mod hosting;
mod navigation;
mod pages;
mod proxy;
mod shortcuts;
mod typography;

#[cfg(test)]
use self::navigation::{
    repository_settings_differ_from_defaults, reset_repository_settings_draft, NAV_ICON_GAP,
    NAV_ICON_SIZE, NAV_WIDTH,
};
use self::{
    navigation::{footer, navigation, repository_navigation, repository_page},
    pages::page,
};
use super::controls::dialog_style;
#[cfg(test)]
use crate::{
    app::AiConnectionStatus,
    logging::{self, Level},
    theme::{InterfaceStyle, ThemeChoice},
};
use crate::{
    app::{SannyGitApp, SettingsPage},
    branding,
    theme::{semibold_family, Palette},
    window_size::{self, WindowKind},
};
use eframe::egui::{
    self, Align, CentralPanel, Frame, Key, Label, Layout, Margin, Popup, Pos2, Rect, RichText,
    ScrollArea, Sense, TextWrapMode, Ui, Vec2, ViewportCommand, ViewportId,
};
const PREFERENCES_SIZE: Vec2 = egui::vec2(880.0, 600.0);
const PREFERENCES_MIN_SIZE: Vec2 = egui::vec2(710.0, 380.0);

pub fn show(ui: &mut Ui, app: &mut SannyGitApp) {
    if !app.settings.settings_window.open {
        #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
        if !app.dialogs.about_dialog {
            crate::native_window::end_modal(ui.ctx());
        }
        return;
    }
    let ctx = ui.ctx();
    if app.settings.settings_window.llm_repository.is_some() {
        let title = crate::i18n::tr_msg("Repository AI Settings");
        settings_viewport(
            ctx,
            app,
            crate::branding::dialog_viewport(ctx, "sannygit.repository.llm.settings"),
            &title,
            true,
        );
        return;
    }
    let title = crate::i18n::tr_msg(branding::PREFERENCES_WINDOW_TITLE);
    settings_viewport(
        ctx,
        app,
        crate::branding::dialog_viewport(ctx, "sannygit.preferences"),
        &title,
        false,
    );
}

#[cfg(target_os = "windows")]
fn store_presentation_error(app: &mut SannyGitApp, result: Result<(), impl ToString>) {
    if let Err(error) = result {
        app.workspace.error = Some(error.to_string());
    }
}

fn settings_viewport(
    ctx: &egui::Context,
    app: &mut SannyGitApp,
    viewport_id: ViewportId,
    title: &str,
    repository: bool,
) {
    let kind = if repository {
        WindowKind::RepositoryLlmSettings
    } else {
        WindowKind::Preferences
    };
    let size = *app
        .settings
        .settings_window
        .initial_size
        .get_or_insert_with(|| {
            window_size::restored_size(
                &app.settings.window_sizes,
                kind,
                PREFERENCES_SIZE,
                PREFERENCES_MIN_SIZE,
            )
            .0
        });
    if !app.settings.settings_window.initial_position_set {
        app.settings.settings_window.initial_position = ctx.input(|input| {
            let viewport = input.viewport();
            viewport
                .outer_rect
                .map(|outer| centered_position(outer, viewport.inner_rect, size))
        });
        app.settings.settings_window.initial_position_set = true;
    }
    let builder = crate::theme::native_viewport()
        .with_title(title)
        .with_inner_size(size)
        .with_min_inner_size([PREFERENCES_MIN_SIZE.x, PREFERENCES_MIN_SIZE.y])
        .with_clamp_size_to_monitor_size(true)
        .with_decorations(true)
        .with_taskbar(false)
        .with_minimize_button(false)
        .with_maximize_button(false);
    #[cfg(target_os = "linux")]
    let builder = builder.with_window_type(egui::X11WindowType::Dialog);
    let builder = match app.settings.settings_window.initial_position {
        Some(position) => builder.with_position(position),
        None => builder,
    };
    ctx.show_viewport_immediate(viewport_id, builder, |ui, class| {
        if escape_pressed(ui.ctx(), app) || ui.input(|input| input.viewport().close_requested()) {
            // The backend clears this viewport after the callback. Paint the
            // theme color, but leave the window up so the owner is not uncovered
            // before its own frame is presented.
            crate::theme::paint_native_background(ui, app.palette());
            close_without_saving(ui.ctx(), app);
            return;
        }

        #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
        if app.settings.settings_window.needs_reveal && class == egui::ViewportClass::Immediate {
            if let Err(error) = crate::native_window::begin_modal(ui.ctx(), title) {
                app.workspace.error = Some(format!(
                    "Cannot attach settings to the main window: {error}"
                ));
                crate::theme::paint_native_background(ui, app.palette());
                close_without_saving(ui.ctx(), app);
                return;
            }
        }
        crate::theme::paint_native_background(ui, app.palette());
        #[cfg(target_os = "windows")]
        store_presentation_error(
            app,
            crate::native_window::finish_first_presentation(ui.ctx()),
        );
        if repository {
            repository_window_contents(ui, app);
        } else {
            window_contents(ui, app);
        }
        if app.settings.settings_window.open && class == egui::ViewportClass::Immediate {
            if app.settings.settings_window.needs_reveal {
                // Immediate viewports process this command after painting and swapping the frame.
                #[cfg(target_os = "windows")]
                store_presentation_error(
                    app,
                    crate::native_window::prepare_child_presentation(ui.ctx(), title),
                );
                ui.ctx().send_viewport_cmd(ViewportCommand::Visible(true));
                app.settings.settings_window.needs_reveal = false;
            } else {
                window_size::record(
                    ui.ctx(),
                    &mut app.settings.window_sizes,
                    kind,
                    PREFERENCES_MIN_SIZE,
                );
            }
        }
    });
}

fn escape_pressed(ctx: &egui::Context, app: &SannyGitApp) -> bool {
    app.workspace.error_dialogs.pending.is_empty()
        && app.settings.settings_window.hosting_dialog.is_none()
        && !copilot_dialog::is_open(app)
        && !Popup::is_any_open(ctx)
        && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Escape))
}

fn close_after_save(ctx: &egui::Context, app: &mut SannyGitApp) {
    app.commit_global_ai_connection_session();
    finish_close(ctx, app);
}

fn close_without_saving(ctx: &egui::Context, app: &mut SannyGitApp) {
    app.discard_unsaved_global_ai_connection();
    finish_close(ctx, app);
}

fn finish_close(ctx: &egui::Context, app: &mut SannyGitApp) {
    if !app.settings.settings_window.needs_reveal && ctx.viewport_id() != ViewportId::ROOT {
        let kind = if app.settings.settings_window.llm_repository.is_some() {
            WindowKind::RepositoryLlmSettings
        } else {
            WindowKind::Preferences
        };
        window_size::record(
            ctx,
            &mut app.settings.window_sizes,
            kind,
            PREFERENCES_MIN_SIZE,
        );
    }
    #[cfg(target_os = "windows")]
    crate::native_window::cancel_first_presentation(ctx);
    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
    crate::native_window::end_modal(ctx);
    app.settings.settings_window.open = false;
    if ctx.viewport_id() != ViewportId::ROOT {
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
}

fn centered_position(outer: Rect, inner: Option<Rect>, size: Vec2) -> Pos2 {
    let decorations = inner.map_or(Vec2::ZERO, |inner| {
        (outer.size() - inner.size()).max(Vec2::ZERO)
    });
    outer.center() - (size + decorations) / 2.0
}

fn fixed_height_page(ui: &mut Ui, content_height: f32, mut draw: impl FnMut(&mut Ui)) {
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), content_height),
        Layout::top_down(Align::Min),
        |ui| {
            ui.set_min_height(content_height);
            ui.set_max_height(content_height);
            draw(ui);
        },
    );
}

fn scrollable_page(
    ui: &mut Ui,
    content_height: f32,
    id_salt: &'static str,
    mut draw: impl FnMut(&mut Ui),
) {
    ScrollArea::vertical()
        .id_salt(id_salt)
        .auto_shrink([false, false])
        .max_height(content_height)
        .show(ui, |ui| draw(ui));
}

// Settings pages share a background, padding and title style. Editors that
// consume the remaining height stay fixed; other pages scroll within the shell.
fn settings_page_panel(
    ui: &mut Ui,
    palette: Palette,
    page: SettingsPage,
    repository: bool,
    mut draw: impl FnMut(&mut Ui),
) {
    CentralPanel::default()
        .frame(Frame::new().fill(palette.dialog_body).inner_margin(12))
        .show(ui, |ui| {
            let content_height = ui.available_height();
            if page == SettingsPage::Llm && content_height < 350.0 {
                ui.spacing_mut().item_spacing.y = 3.0;
            }
            if matches!(
                page,
                SettingsPage::CommitMessages
                    | SettingsPage::KeyboardShortcuts
                    | SettingsPage::AiUsage
                    | SettingsPage::Hosting
            ) {
                fixed_height_page(ui, content_height, |ui| draw(ui));
            } else {
                let id = if repository {
                    "repository.preferences.page"
                } else {
                    "preferences.page"
                };
                scrollable_page(ui, content_height, id, |ui| draw(ui));
            }
        });
}

pub(crate) fn window_contents(ui: &mut Ui, app: &mut SannyGitApp) {
    let palette = app.palette();
    dialog_style::prepare_keyboard(ui);
    if app.has_error_dialog()
        || app.settings.settings_window.hosting_dialog.is_some()
        || copilot_dialog::is_open(app)
    {
        ui.disable();
    }
    ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
    footer(ui, app, palette, false);
    navigation(ui, app, palette);
    settings_page_panel(
        ui,
        palette,
        app.settings.settings_window.page,
        false,
        |ui| page(ui, app, palette),
    );
    hosting::show_dialog(ui.ctx(), app);
    copilot_dialog::show(ui.ctx(), app);
    super::show_errors(ui, app);
}

fn repository_window_contents(ui: &mut Ui, app: &mut SannyGitApp) {
    let palette = app.palette();
    dialog_style::prepare_keyboard(ui);
    if app.has_error_dialog() || copilot_dialog::is_open(app) {
        ui.disable();
    }
    ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
    footer(ui, app, palette, true);
    repository_navigation(ui, app, palette);
    settings_page_panel(ui, palette, app.settings.settings_window.page, true, |ui| {
        repository_page(ui, app, palette)
    });
    copilot_dialog::show(ui.ctx(), app);
    super::show_errors(ui, app);
}

fn form_label(ui: &mut Ui, text: &str) {
    let text = crate::i18n::tr_msg(text);
    ui.allocate_ui_with_layout(
        Vec2::new(82.0, ui.spacing().interact_size.y),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.add(Label::new(text).wrap_mode(TextWrapMode::Extend));
        },
    );
}

fn heading(ui: &mut Ui, title: &str) {
    ui.label(
        RichText::new(crate::i18n::tr_msg(title))
            .size(crate::theme::SETTINGS_TITLE_FONT_SIZE)
            .family(semibold_family()),
    );
    ui.add_space(8.0);
}

fn subtitle(ui: &mut Ui, palette: Palette, text: &str) {
    ui.label(
        RichText::new(crate::i18n::tr_msg(text))
            .small()
            .color(palette.muted),
    );
    ui.add_space(6.0);
}

fn group(ui: &mut Ui, palette: Palette, title: &str, contents: impl FnOnce(&mut Ui)) {
    if title.is_empty() {
        contents(ui);
        return;
    }
    ui.horizontal(|ui| {
        ui.label(RichText::new(crate::i18n::tr_msg(title)).family(semibold_family()));
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
        ui.painter()
            .hline(rect.x_range(), rect.center().y, (1.0, palette.border));
    });
    ui.add_space(6.0);
    Frame::new()
        .inner_margin(Margin::symmetric(6, 0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            contents(ui);
        });
}

fn collapsible_group(
    ui: &mut Ui,
    palette: Palette,
    id_salt: impl egui::AsIdSalt,
    title: &str,
    contents: impl FnOnce(&mut Ui),
) {
    let id = ui.make_persistent_id(id_salt);
    let mut state =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
    ui.horizontal(|ui| {
        let original_gap = ui.spacing().item_spacing.x;
        ui.spacing_mut().item_spacing.x = 4.0;
        let _ = state.show_toggle_button(ui, crate::ui::controls::icons::collapsing_icon);
        let label = ui.add(
            Label::new(RichText::new(crate::i18n::tr_msg(title)).family(semibold_family()))
                .sense(Sense::click()),
        );
        if label.clicked() {
            state.toggle(ui);
        }
        ui.spacing_mut().item_spacing.x = original_gap;
        ui.add_space(4.0);
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
        ui.painter()
            .hline(rect.x_range(), rect.center().y, (1.0, palette.border));
    });
    state.show_body_unindented(ui, |ui| {
        ui.add_space(6.0);
        Frame::new()
            .inner_margin(Margin::symmetric(6, 0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                contents(ui);
            });
    });
}

#[cfg(test)]
mod tests;
