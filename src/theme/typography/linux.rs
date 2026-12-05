#[cfg(target_os = "linux")]
use super::system_font::{prefer_semibold_weight, read_file, validated_face, SystemFonts};

#[cfg(target_os = "linux")]
pub(super) fn read() -> (Option<f32>, Option<SystemFonts>) {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let (size, fonts) = if desktop
        .split(':')
        .any(|name| name.eq_ignore_ascii_case("KDE"))
    {
        let value = ["kreadconfig6", "kreadconfig5"]
            .into_iter()
            .find_map(|command| {
                read_setting(
                    command,
                    &[
                        "--file",
                        "kdeglobals",
                        "--group",
                        "General",
                        "--key",
                        "font",
                    ],
                )
                .filter(|value| !value.trim().is_empty())
            });
        let size = value.as_deref().and_then(kde_font_size);
        let fonts = value
            .as_deref()
            .and_then(kde_family)
            .and_then(|family| read_fonts(family, false));
        (size, fonts)
    } else if desktop
        .split(':')
        .any(|name| name.eq_ignore_ascii_case("GNOME") || name.eq_ignore_ascii_case("Unity"))
    {
        let get = |key| read_setting("gsettings", &["get", "org.gnome.desktop.interface", key]);
        let font = get("font-name");
        let scale = get("text-scaling-factor");
        let fonts = font
            .as_deref()
            .and_then(gnome_family)
            .and_then(|family| read_fonts(family, true));
        (gnome_font_size(font.as_deref(), scale.as_deref()), fonts)
    } else {
        (None, None)
    };
    (size, fonts.or_else(|| read_fonts("system-ui", false)))
}

#[cfg(target_os = "linux")]
fn read_fonts(mut family: &str, strip_style: bool) -> Option<SystemFonts> {
    loop {
        if let Some(regular) = match_font(family, "regular") {
            return Some(SystemFonts {
                regular,
                semibold: match_font(family, "demibold").map(prefer_semibold_weight),
            });
        }
        if !strip_style {
            return None;
        }
        family = without_trailing_style(family)?;
    }
}

#[cfg(target_os = "linux")]
fn match_font(family: &str, weight: &str) -> Option<eframe::egui::FontData> {
    let mut pattern = String::new();
    for ch in family.chars() {
        if matches!(ch, '\\' | ':' | ',' | '-') {
            pattern.push('\\');
        }
        pattern.push(ch);
    }
    pattern.push_str(":weight=");
    pattern.push_str(weight);
    let output = read_setting(
        "fc-match",
        &["--format=%{family}\n%{index}\n%{file}", "--", &pattern],
    )?;
    let (path, index) = matched_file(family, &output)?;
    validated_face(read_file(std::path::Path::new(path))?, index)
}

fn matched_file<'a>(family: &str, output: &'a str) -> Option<(&'a str, u32)> {
    let mut fields = output.splitn(3, '\n');
    let names = fields.next()?;
    let generic = ["sans", "sans-serif", "serif", "monospace", "system-ui"]
        .iter()
        .any(|alias| family.eq_ignore_ascii_case(alias));
    if !generic
        && !names
            .split(',')
            .any(|name| name.trim().eq_ignore_ascii_case(family))
    {
        return None;
    }
    // Fontconfig packs a variable instance into the upper half of the index.
    let index = fields.next()?.parse::<u32>().ok()? & 0xFFFF;
    let path = fields.next()?;
    (!path.is_empty()).then_some((path, index))
}

fn gnome_family(font: &str) -> Option<&str> {
    let font = font.trim().trim_matches(['\'', '"']).trim();
    let family = if let Some((family, last)) = font.rsplit_once(char::is_whitespace) {
        if positive_number(last.strip_suffix("px").unwrap_or(last)).is_some() {
            family.trim_end()
        } else {
            font
        }
    } else {
        font
    };
    (!family.is_empty()).then_some(family)
}

fn without_trailing_style(family: &str) -> Option<&str> {
    let (name, style) = family.rsplit_once(char::is_whitespace)?;
    [
        "regular",
        "book",
        "medium",
        "light",
        "bold",
        "semibold",
        "demibold",
        "italic",
        "oblique",
        "thin",
        "condensed",
        "ultralight",
        "heavy",
        "black",
    ]
    .iter()
    .any(|known| style.eq_ignore_ascii_case(known))
    .then(|| name.trim_end())
}

fn kde_family(font: &str) -> Option<&str> {
    let (family, _) = font.trim().split_once(',')?;
    (!family.is_empty()).then_some(family)
}

#[cfg(target_os = "linux")]
fn read_setting(command: &str, args: &[&str]) -> Option<String> {
    use std::process::{Command, Stdio};

    let output = Command::new(command)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output.status.success().then_some(())?;
    String::from_utf8(output.stdout).ok()
}

fn positive_number(value: &str) -> Option<f32> {
    let size: f32 = value.trim().parse().ok()?;
    (size.is_finite() && size > 0.0).then_some(size)
}

fn gnome_font_size(font: Option<&str>, scale: Option<&str>) -> Option<f32> {
    let size = font.and_then(|font| {
        let token = font
            .trim()
            .trim_matches(['\'', '"'])
            .split_whitespace()
            .next_back()?;
        if let Some(pixels) = token.strip_suffix("px") {
            positive_number(pixels)
        } else {
            positive_number(token).map(points_to_pixels)
        }
    });
    let scale = scale.and_then(positive_number);
    (size.is_some() || scale.is_some()).then(|| size.unwrap_or(14.0) * scale.unwrap_or(1.0))
}

fn kde_font_size(font: &str) -> Option<f32> {
    let mut fields = font.split(',').skip(1);
    let points = fields.next()?;
    let pixels = fields.next()?;
    positive_number(pixels).or_else(|| positive_number(points).map(points_to_pixels))
}

fn points_to_pixels(points: f32) -> f32 {
    points * (96.0 / 72.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gnome_font_applies_only_the_text_scale() {
        assert_eq!(
            gnome_font_size(Some("'Cantarell Bold 12'\n"), Some("1.25\n")),
            Some(20.0)
        );
        assert_eq!(
            gnome_font_size(Some("'Sans 16px'"), Some("invalid")),
            Some(16.0)
        );
        assert_eq!(gnome_font_size(None, Some("1.5")), Some(21.0));
        assert_eq!(gnome_font_size(Some("'Sans'"), Some("NaN")), None);
    }

    #[test]
    fn kde_font_understands_points_and_pixels() {
        assert_eq!(kde_font_size("Noto Sans,12,-1,5,50"), Some(16.0));
        assert_eq!(kde_font_size("Noto Sans,-1,17,5,50"), Some(17.0));
        assert_eq!(kde_font_size("Noto Sans"), None);
    }

    #[test]
    fn desktop_font_names_preserve_real_family_names_and_handle_style_suffixes() {
        assert_eq!(
            gnome_family("'Noto Sans Medium 11'\n"),
            Some("Noto Sans Medium")
        );
        assert_eq!(
            without_trailing_style("Noto Sans Medium"),
            Some("Noto Sans")
        );
        assert_eq!(without_trailing_style("Noto Sans"), None);
        assert_eq!(gnome_family("\"Ubuntu Sans 16px\""), Some("Ubuntu Sans"));
        assert_eq!(kde_family("Noto Sans,12,-1,5,50"), Some("Noto Sans"));
    }

    #[test]
    fn a_missing_configured_family_does_not_accept_fontconfigs_replacement() {
        let output = "DejaVu Sans,Example Alias\n65537\n/usr/share/fonts/example.ttc";
        assert_eq!(matched_file("Missing Font", output), None);
        assert_eq!(
            matched_file("Example Alias", output),
            Some(("/usr/share/fonts/example.ttc", 1))
        );
        assert_eq!(
            matched_file("Sans", output),
            matched_file("Example Alias", output)
        );
    }
}
