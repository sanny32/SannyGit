use eframe::egui::{self, Color32, Context, FontFamily, Stroke, Style, Visuals};
use serde::{Deserialize, Serialize};

pub(crate) mod typography;

pub const INTERFACE_STYLE_STORAGE_KEY: &str = "sannygit.interface_style";
pub const DIALOG_TITLE_FONT_SIZE: f32 = 16.0;
pub const SETTINGS_TITLE_FONT_SIZE: f32 = 18.0;
pub const TOOLBAR_BRAND_FONT_SIZE: f32 = 24.0;
pub const ABOUT_BRAND_FONT_SIZE: f32 = 32.0;
pub const ABOUT_CAPTION_FONT_SIZE: f32 = 14.0;
pub const COMMIT_AVATAR_FONT_SIZE: f32 = 32.0;

/// Shared minimum height for form fields and their adjacent controls, in logical pixels.
pub const CONTROL_HEIGHT: f32 = 28.0;

pub fn native_viewport() -> egui::ViewportBuilder {
    egui::ViewportBuilder::default().with_visible(false)
}

pub fn paint_native_background(ui: &egui::Ui, palette: Palette) {
    ui.ctx()
        .layer_painter(egui::LayerId::background())
        .rect_filled(ui.ctx().viewport_rect(), 0, palette.background);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum InterfaceStyle {
    Classic,
    #[default]
    Modern,
}

impl InterfaceStyle {
    pub fn label(self) -> &'static str {
        match self {
            Self::Classic => "Classic",
            Self::Modern => "Modern",
        }
    }

    pub fn apply(self, context: &Context) {
        ThemeChoice::Light.configure_style(context, self);
        ThemeChoice::Dark.configure_style(context, self);
    }

    pub fn palette(self, theme: ThemeChoice) -> Palette {
        let mut palette = theme.palette();
        if self == Self::Modern && theme == ThemeChoice::Light {
            palette.background = Color32::from_rgb(241, 244, 249);
            palette.panel = Color32::from_rgb(252, 253, 255);
            palette.panel_alt = Color32::from_rgb(246, 248, 252);
            palette.header = Color32::from_rgb(246, 248, 252);
            palette.editor = palette.panel;
            palette.border = Color32::from_rgb(218, 225, 237);
            palette.text = Color32::from_rgb(20, 28, 45);
            palette.muted = Color32::from_rgb(111, 122, 145);
            palette.selection = Color32::from_rgb(225, 237, 254);
            palette.hover = Color32::from_rgb(235, 242, 253);
        }
        palette.panel_radius = if self == Self::Modern { 7 } else { 0 };
        palette
    }
}

pub const THEME_STORAGE_KEY: &str = "sannygit.theme";

pub fn semibold_family() -> FontFamily {
    FontFamily::Name("UI Semibold".into())
}

#[cfg(test)]
pub fn install_fonts(context: &Context) {
    install_fonts_for(context, typography::UiFontFamily::Default);
}

pub(crate) fn install_fonts_for(context: &Context, family: typography::UiFontFamily) {
    context.data_mut(|data| data.insert_temp(typography::active_family_key(), family));
    let mut fonts = font_definitions(family.prefer_inter());
    use typography::UiFontFamily;
    let variable_font: Option<&'static [u8]> = match family {
        UiFontFamily::Roboto => Some(include_bytes!("../assets/fonts/Roboto.ttf")),
        UiFontFamily::IbmPlexSans => Some(include_bytes!("../assets/fonts/IBMPlexSans.ttf")),
        UiFontFamily::NotoSans => Some(include_bytes!("../assets/fonts/NotoSans.ttf")),
        UiFontFamily::Default | UiFontFamily::Inter | UiFontFamily::SourceSans3 => None,
    };
    if let Some(bytes) = variable_font {
        let name = family.label();
        let regular = egui::FontData::from_static(bytes);
        let mut semibold = regular.clone();
        semibold.tweak.coords.push(b"wght", 600.0);
        let semibold_name = format!("{name} Semibold");
        for (family, name, data) in [
            (FontFamily::Proportional, name.to_owned(), regular),
            (semibold_family(), semibold_name, semibold),
        ] {
            fonts.font_data.insert(name.clone(), data.into());
            fonts.families.entry(family).or_default().insert(0, name);
        }
    }
    if let Some(system) = (family == typography::UiFontFamily::Default)
        .then(|| typography::system_fonts(context))
        .flatten()
    {
        system.prefer_in(&mut fonts);
    }
    context.set_fonts(fonts);
    context.request_repaint();
}

fn font_definitions(prefer_inter: bool) -> egui::FontDefinitions {
    static INTER: std::sync::OnceLock<egui::FontDefinitions> = std::sync::OnceLock::new();
    static SOURCE: std::sync::OnceLock<egui::FontDefinitions> = std::sync::OnceLock::new();
    let cache = if prefer_inter { &INTER } else { &SOURCE };
    cache
        .get_or_init(|| build_font_definitions(prefer_inter))
        .clone()
}

fn build_font_definitions(prefer_inter: bool) -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "Source Sans 3".into(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/SourceSans3-Regular.ttf"))
            .into(),
    );
    fonts.font_data.insert(
        "Source Sans 3 Semibold".into(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/SourceSans3-Semibold.ttf"))
            .into(),
    );
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "Source Sans 3".into());
    let mut semibold = vec!["Source Sans 3 Semibold".into()];
    semibold.extend(fonts.families[&FontFamily::Proportional].iter().cloned());
    fonts.families.insert(semibold_family(), semibold);
    // Fit UI glyphs horizontally as well as vertically for small desktop text.
    for name in ["Source Sans 3", "Source Sans 3 Semibold"] {
        if let Some(font) = fonts.font_data.get_mut(name) {
            std::sync::Arc::make_mut(font).tweak.hinting_target =
                egui::epaint::text::HintingTarget::Smooth(egui::epaint::text::SmoothHinting {
                    light: false,
                    symmetric_rendering: false,
                    preserve_linear_metrics: false,
                });
        }
    }
    let mut inter =
        egui::FontData::from_static(include_bytes!("../assets/fonts/Inter-Regular.ttf"));
    inter.tweak.subpixel_binning = Some(true);
    fonts.font_data.insert("Inter".into(), inter.into());
    if prefer_inter {
        let mut semibold =
            egui::FontData::from_static(include_bytes!("../assets/fonts/Inter-SemiBold.ttf"));
        semibold.tweak.subpixel_binning = Some(true);
        fonts
            .font_data
            .insert("Inter Semibold".into(), semibold.into());
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "Inter".into());
        fonts
            .families
            .entry(semibold_family())
            .or_default()
            .insert(0, "Inter Semibold".into());
    }
    fonts.font_data.insert(
        "Noto Sans SC".into(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/NotoSansSC-Regular.otf"))
            .into(),
    );
    for family in [FontFamily::Proportional, semibold_family()] {
        fonts
            .families
            .entry(family)
            .or_default()
            .push("Noto Sans SC".into());
    }
    fonts.font_data.insert(
        "Noto Sans Symbols 2".into(),
        egui::FontData::from_static(include_bytes!(
            "../assets/fonts/NotoSansSymbols2-Regular.ttf"
        ))
        .into(),
    );
    for family in [
        FontFamily::Proportional,
        FontFamily::Monospace,
        semibold_family(),
    ] {
        fonts
            .families
            .entry(family)
            .or_default()
            .push("Noto Sans Symbols 2".into());
    }
    // Inter covers keyboard symbols such as the Return arrow (↩).
    if !prefer_inter {
        for family in [FontFamily::Proportional, semibold_family()] {
            fonts
                .families
                .entry(family)
                .or_default()
                .push("Inter".into());
        }
    }
    // Keep the code font first, but share UI coverage for symbols such as ⌃
    // that are absent from both Hack and Noto Sans Symbols 2.
    let ui_fallbacks = fonts.families[&FontFamily::Proportional].clone();
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .extend(ui_fallbacks);
    fonts
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
pub(crate) struct SystemThemeInput(
    pub(crate) std::sync::Arc<std::sync::Mutex<Option<egui::Theme>>>,
);

#[cfg(any(target_os = "linux", target_os = "windows"))]
impl egui::Plugin for SystemThemeInput {
    fn debug_name(&self) -> &'static str {
        "Desktop system theme"
    }

    fn input_hook(&mut self, _context: &Context, input: &mut egui::RawInput) {
        if let Ok(theme) = self.0.lock() {
            // Apply to every viewport, including native Preferences and Log windows.
            input.system_theme = (*theme).or(input.system_theme);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeChoice {
    Light,
    Dark,
}

impl ThemeChoice {
    pub fn from_system(context: &Context, fallback: Self) -> Self {
        match context.system_theme() {
            Some(egui::Theme::Light) => Self::Light,
            Some(egui::Theme::Dark) => Self::Dark,
            None => fallback,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }

    pub fn palette(self) -> Palette {
        match self {
            Self::Light => Palette::light(),
            Self::Dark => Palette::dark(),
        }
    }

    pub fn select(self, context: &Context, follow_system: bool) {
        context.options_mut(|options| {
            options.theme_preference = if follow_system {
                egui::ThemePreference::System
            } else {
                self.egui_theme().into()
            };
            options.fallback_theme = self.egui_theme();
        });
    }

    fn egui_theme(self) -> egui::Theme {
        match self {
            Self::Light => egui::Theme::Light,
            Self::Dark => egui::Theme::Dark,
        }
    }

    #[cfg(test)]
    pub fn apply(self, context: &Context) {
        self.apply_style(context, InterfaceStyle::Classic);
    }

    #[cfg(test)]
    pub fn apply_style(self, context: &Context, interface: InterfaceStyle) {
        self.configure_style(context, interface);
        self.select(context, false);
    }

    fn configure_style(self, context: &Context, interface: InterfaceStyle) {
        let theme = self.egui_theme();
        let palette = interface.palette(self);
        let mut visuals = match self {
            Self::Light => Visuals::light(),
            Self::Dark => Visuals::dark(),
        };

        visuals.panel_fill = palette.panel;
        visuals.window_fill = palette.panel;
        visuals.extreme_bg_color = palette.background;
        visuals.text_edit_bg_color = Some(palette.editor);
        visuals.faint_bg_color = palette.panel_alt;
        visuals.hyperlink_color = palette.accent;
        // Caret ranges (TextEdit, selectable labels, diff character and fragment
        // drags) share this highlight. egui repaints the selected glyphs with
        // `selection.stroke`, so that stays the normal text color instead of
        // the accent. List and table rows use the same fill. Focus rings and
        // selected diff or conflict lines take `accent` on their own; those
        // are line selections, not caret ranges.
        visuals.selection.bg_fill = palette.selection;
        visuals.selection.stroke = Stroke::new(1.0_f32, palette.text);
        visuals.text_cursor.stroke.color = palette.text;
        visuals.override_text_color = Some(palette.text);
        visuals.text_options.font_hinting = true;
        visuals.text_options.subpixel_binning = false;
        visuals.widgets.noninteractive.weak_bg_fill = palette.panel_alt;
        visuals.widgets.inactive.weak_bg_fill = palette.panel_alt;
        visuals.widgets.hovered.weak_bg_fill = palette.hover;
        visuals.widgets.active.weak_bg_fill = palette.selection;
        visuals.widgets.noninteractive.bg_fill = palette.panel;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, palette.border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, palette.text);
        visuals.widgets.inactive.bg_fill = palette.panel_alt;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, palette.border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, palette.text);
        visuals.widgets.hovered.bg_fill = palette.hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, palette.accent);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, palette.text);
        visuals.widgets.active.bg_fill = palette.selection;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, palette.accent);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, palette.text);
        context.set_visuals_of(theme, visuals);

        context.style_mut_of(theme, |style| {
            *style = Style {
                text_styles: typography::text_styles(typography::platform_default()),
                ..style.clone()
            };
            style.interaction.selectable_labels = false;
            style.spacing.item_spacing = egui::vec2(4.0, 2.0);
            style.spacing.button_padding = egui::vec2(5.0, 2.0);
            style.spacing.menu_margin = egui::Margin::symmetric(10, 6);
            style.spacing.icon_width = 14.0;
            style.spacing.icon_spacing = 4.0;
            style.spacing.text_edit_width = 180.0;
            style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(2);
            style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(2);
            if interface == InterfaceStyle::Modern {
                for widget in [
                    &mut style.visuals.widgets.inactive,
                    &mut style.visuals.widgets.hovered,
                    &mut style.visuals.widgets.active,
                    &mut style.visuals.widgets.noninteractive,
                    &mut style.visuals.widgets.open,
                ] {
                    widget.corner_radius = egui::CornerRadius::same(5);
                }
            }
            style.spacing.indent = 14.0;
            style.spacing.scroll.bar_width = 8.0;
            style.spacing.interact_size.y = CONTROL_HEIGHT;
            // Floating tooltips use the global style and must show their full text.
            style.wrap_mode = Some(egui::TextWrapMode::Wrap);
            style.interaction.resize_grab_radius_side = 5.0;
        });
    }
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub panel_radius: u8,
    pub brand: Color32,
    pub background: Color32,
    pub panel: Color32,
    pub panel_alt: Color32,
    pub header: Color32,
    pub dialog_header: Color32,
    pub dialog_footer: Color32,
    #[cfg(any(not(target_os = "macos"), test))]
    pub menu_background: Color32,
    pub editor: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_active: Color32,
    pub warning: Color32,
    pub warning_background: Color32,
    pub on_accent: Color32,
    pub drag_shadow: Color32,
    pub outgoing: Color32,
    pub incoming: Color32,
    pub selection: Color32,
    pub hover: Color32,
    pub added_background: Color32,
    pub added_text: Color32,
    pub removed_background: Color32,
    pub removed_text: Color32,
    pub status_added: Color32,
    pub status_removed: Color32,
    pub modified: Color32,
    pub modified_background: Color32,
    pub hunk_background: Color32,
    pub graph_main: Color32,
    pub graph_branch: Color32,
    pub graph_root: Color32,
}

impl Palette {
    fn dark() -> Self {
        Self {
            panel_radius: 0,
            brand: Color32::from_rgb(244, 91, 53),
            background: Color32::from_gray(34),
            panel: Color32::from_gray(39),
            panel_alt: Color32::from_gray(43),
            header: Color32::from_gray(40),
            dialog_header: Color32::from_gray(39),
            dialog_footer: Color32::from_gray(39),
            #[cfg(any(not(target_os = "macos"), test))]
            menu_background: Color32::from_gray(31),
            editor: Color32::from_gray(34),
            border: Color32::from_gray(58),
            text: Color32::from_gray(224),
            muted: Color32::from_gray(151),
            accent: Color32::from_rgb(28, 131, 242),
            accent_hover: Color32::from_rgb(47, 144, 248),
            accent_active: Color32::from_rgb(21, 108, 207),
            warning: Color32::from_rgb(245, 193, 38),
            warning_background: Color32::from_rgb(76, 55, 37),
            outgoing: Color32::from_rgb(245, 177, 87),
            incoming: Color32::from_rgb(126, 214, 160),
            on_accent: Color32::WHITE,
            drag_shadow: Color32::from_black_alpha(48),
            selection: Color32::from_gray(72),
            hover: Color32::from_gray(53),
            added_background: Color32::from_rgb(23, 55, 34),
            added_text: Color32::from_rgb(151, 234, 139),
            removed_background: Color32::from_rgb(62, 30, 36),
            removed_text: Color32::from_rgb(244, 106, 111),
            status_added: Color32::from_rgb(46, 103, 58),
            status_removed: Color32::from_rgb(147, 65, 75),
            modified: Color32::from_rgb(236, 190, 82),
            modified_background: Color32::from_rgb(113, 87, 41),
            hunk_background: Color32::from_gray(45),
            graph_main: Color32::from_rgb(39, 190, 226),
            graph_branch: Color32::from_rgb(248, 82, 76),
            graph_root: Color32::from_rgb(79, 196, 72),
        }
    }

    fn light() -> Self {
        Self {
            panel_radius: 0,
            brand: Color32::from_rgb(244, 91, 53),
            background: Color32::from_rgb(236, 236, 236),
            panel: Color32::from_rgb(255, 255, 255),
            panel_alt: Color32::from_rgb(246, 246, 246),
            header: Color32::from_rgb(236, 236, 236),
            dialog_header: Color32::WHITE,
            dialog_footer: Color32::WHITE,
            #[cfg(any(not(target_os = "macos"), test))]
            menu_background: Color32::WHITE,
            editor: Color32::from_rgb(255, 255, 255),
            border: Color32::from_rgb(202, 202, 202),
            text: Color32::from_rgb(32, 32, 32),
            muted: Color32::from_rgb(120, 120, 124),
            accent: Color32::from_rgb(28, 126, 235),
            accent_hover: Color32::from_rgb(20, 107, 210),
            accent_active: Color32::from_rgb(14, 88, 178),
            warning: Color32::from_rgb(224, 167, 0),
            warning_background: Color32::from_rgb(249, 227, 205),
            outgoing: Color32::from_rgb(156, 88, 0),
            incoming: Color32::from_rgb(23, 118, 55),
            on_accent: Color32::WHITE,
            drag_shadow: Color32::from_black_alpha(48),
            selection: Color32::from_rgb(222, 228, 243),
            hover: Color32::from_rgb(234, 240, 249),
            added_background: Color32::from_rgb(232, 252, 230),
            added_text: Color32::from_rgb(0, 128, 24),
            removed_background: Color32::from_rgb(254, 235, 238),
            removed_text: Color32::from_rgb(215, 40, 53),
            status_added: Color32::from_rgb(189, 238, 182),
            status_removed: Color32::from_rgb(255, 194, 194),
            modified: Color32::from_rgb(174, 119, 12),
            modified_background: Color32::from_rgb(255, 225, 161),
            hunk_background: Color32::from_rgb(232, 240, 254),
            graph_main: Color32::from_rgb(0, 130, 167),
            graph_branch: Color32::from_rgb(230, 63, 54),
            graph_root: Color32::from_rgb(16, 153, 46),
        }
    }
}

#[cfg(test)]
mod tests;
