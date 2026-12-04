#[cfg(target_os = "linux")]
pub(super) fn read() -> Option<f32> {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    if desktop
        .split(':')
        .any(|name| name.eq_ignore_ascii_case("KDE"))
    {
        return ["kreadconfig6", "kreadconfig5"]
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
                .and_then(|value| kde_font_size(&value))
            });
    }
    if !desktop
        .split(':')
        .any(|name| name.eq_ignore_ascii_case("GNOME") || name.eq_ignore_ascii_case("Unity"))
    {
        return None;
    }
    let get = |key| read_setting("gsettings", &["get", "org.gnome.desktop.interface", key]);
    let font = get("font-name");
    let scale = get("text-scaling-factor");
    gnome_font_size(font.as_deref(), scale.as_deref())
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
}
