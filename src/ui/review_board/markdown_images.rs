use crate::{
    app::review_board::images::{ImageState, ReviewImageCache},
    i18n,
    theme::Palette,
    ui::controls::{
        icons::{self, Icon},
        tooltips::TooltipResponse,
    },
};
use eframe::egui::{
    self, CornerRadius, CursorIcon, Frame, Margin, RichText, Sense, Stroke, Ui, Vec2,
};

const MAX_INLINE_IMAGE_HEIGHT: f32 = 420.0;
const PLACEHOLDER_MAX_HEIGHT: f32 = 220.0;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct MarkdownImage {
    pub(super) url: String,
    pub(super) alt: String,
    pub(super) width: Option<f32>,
    pub(super) height: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Segment {
    Text(String),
    Image(MarkdownImage),
}

pub(super) fn render_inline_image(
    ui: &mut Ui,
    img: &MarkdownImage,
    images: &mut ReviewImageCache,
    palette: Palette,
) -> Option<String> {
    let max_w = ui.available_width().max(80.0);
    let state = images.get_or_request(&img.url, ui.ctx());
    match state {
        ImageState::Ready(texture) => {
            let natural = texture.resolution_vec2();
            let base = match (img.width, img.height) {
                (Some(w), Some(h)) if w > 0.0 && h > 0.0 => Vec2::new(w, h),
                (Some(w), None) if w > 0.0 && natural.x > 0.0 => {
                    Vec2::new(w, w * (natural.y / natural.x))
                }
                _ => natural,
            };
            let display_size = fit_image_size(base, max_w, MAX_INLINE_IMAGE_HEIGHT);
            let frame_resp = Frame::new()
                .fill(palette.panel)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(Margin::same(2))
                .show(ui, |ui| {
                    ui.add(
                        egui::Image::new((texture.id(), display_size))
                            .corner_radius(CornerRadius::same(3))
                            .sense(Sense::click()),
                    )
                });
            let resp = frame_resp.inner.on_hover_cursor(CursorIcon::PointingHand);
            let tip = if img.alt.is_empty() {
                i18n::tr_key("review.image_open_hint")
            } else {
                format!("{}\n{}", img.alt, i18n::tr_key("review.image_open_hint"))
            };
            let clicked = resp.help_text(tip).clicked();
            clicked.then(|| img.url.clone())
        }
        ImageState::Loading => {
            let hint_size = match (img.width, img.height) {
                (Some(w), Some(h)) if w > 0.0 && h > 0.0 => {
                    fit_image_size(Vec2::new(w, h), max_w, PLACEHOLDER_MAX_HEIGHT)
                }
                _ => Vec2::new(max_w.min(260.0), 44.0),
            };
            let placeholder_size = Vec2::new(hint_size.x.max(140.0), hint_size.y.max(36.0));
            let (rect, _) = ui.allocate_exact_size(placeholder_size, Sense::hover());
            ui.painter()
                .rect_filled(rect, CornerRadius::same(4), palette.panel);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(4),
                Stroke::new(1.0, palette.border),
                egui::StrokeKind::Inside,
            );
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(rect.shrink(8.0))
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            child.spacing_mut().item_spacing.x = 6.0;
            child.add(
                crate::ui::controls::spinner::Spinner::new()
                    .size(13.0)
                    .color(palette.accent),
            );
            let label = if img.alt.is_empty() {
                i18n::tr_key("review.image_loading")
            } else {
                format!("{} ({})", i18n::tr_key("review.image_loading"), img.alt)
            };
            child.add(
                egui::Label::new(RichText::new(label).small().color(palette.muted)).truncate(),
            );
            None
        }
        ImageState::Failed => {
            let label = if img.alt.is_empty() {
                img.url.as_str()
            } else {
                img.alt.as_str()
            };
            if !crate::review::is_safe_browser_url(&img.url) {
                ui.add(egui::Label::new(
                    RichText::new(label).small().color(palette.muted),
                ));
                return None;
            }
            let resp = ui
                .add(
                    egui::Button::new((
                        RichText::new(label).small().color(palette.accent),
                        icons::image(Icon::ExternalLink, palette.accent, 12.0),
                    ))
                    .gap(6.0)
                    .fill(palette.panel)
                    .stroke(Stroke::new(1.0, palette.border))
                    .corner_radius(CornerRadius::same(4)),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .help_text(i18n::tr_key("review.image_open_hint"));
            resp.clicked().then(|| img.url.clone())
        }
    }
}

pub(super) fn fit_image_size(natural: Vec2, max_width: f32, max_height: f32) -> Vec2 {
    if natural.x <= 0.0 || natural.y <= 0.0 {
        return Vec2::new(max_width.min(200.0), 120.0);
    }
    let scale = (max_width / natural.x).min(max_height / natural.y).min(1.0);
    Vec2::new((natural.x * scale).max(16.0), (natural.y * scale).max(16.0))
}

/// Split a paragraph into text and image segments (Markdown `![alt](url)` and HTML `<img ...>`).
pub(super) fn split_segments(text: &str) -> Vec<Segment> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut plain_start = 0;

    while i < bytes.len() {
        if bytes[i] == b'!' && i + 1 < bytes.len() && bytes[i + 1] == b'[' {
            if let Some((img, next_i)) = parse_md_image(text, i) {
                if plain_start < i {
                    out.push(Segment::Text(text[plain_start..i].to_owned()));
                }
                out.push(Segment::Image(img));
                i = next_i;
                plain_start = i;
                continue;
            }
        }
        if bytes[i] == b'<' {
            if let Some((img, next_i)) = parse_html_img(text, i) {
                if plain_start < i {
                    out.push(Segment::Text(text[plain_start..i].to_owned()));
                }
                out.push(Segment::Image(img));
                i = next_i;
                plain_start = i;
                continue;
            }
        }
        i += 1;
    }
    if plain_start < text.len() {
        out.push(Segment::Text(text[plain_start..].to_owned()));
    }
    out
}

fn parse_md_image(text: &str, start: usize) -> Option<(MarkdownImage, usize)> {
    let rest = &text[start + 2..];
    let close_bracket = rest.find("](")?;
    let alt = rest[..close_bracket].trim().to_owned();
    let url_part = &rest[close_bracket + 2..];
    let close_paren = url_part.find(')')?;
    let raw_target = url_part[..close_paren].trim();
    // Strip optional Markdown title: `url "title"`
    let url = raw_target
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim_matches(|c| c == '<' || c == '>')
        .to_owned();
    if url.is_empty() {
        return None;
    }
    let next_i = start + 2 + close_bracket + 2 + close_paren + 1;
    Some((
        MarkdownImage {
            url,
            alt,
            width: None,
            height: None,
        },
        next_i,
    ))
}

fn parse_html_img(text: &str, start: usize) -> Option<(MarkdownImage, usize)> {
    let rest = &text[start..];
    if rest.len() < 5 || !rest[1..4].eq_ignore_ascii_case("img") {
        return None;
    }
    let after_tag = rest.as_bytes()[4];
    if !after_tag.is_ascii_whitespace() && after_tag != b'/' && after_tag != b'>' {
        return None;
    }
    let close_gt = rest.find('>')?;
    let attrs = &rest[4..close_gt];
    let src = extract_html_attr(attrs, "src")?;
    if src.is_empty() {
        return None;
    }
    let alt = extract_html_attr(attrs, "alt").unwrap_or_default();
    let width = extract_html_attr(attrs, "width").and_then(|v| v.parse::<f32>().ok());
    let height = extract_html_attr(attrs, "height").and_then(|v| v.parse::<f32>().ok());
    Some((
        MarkdownImage {
            url: src,
            alt,
            width,
            height,
        },
        start + close_gt + 1,
    ))
}

fn extract_html_attr(attrs: &str, name: &str) -> Option<String> {
    let bytes = attrs.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        let key_start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'='
            && bytes[i] != b'/'
        {
            i += 1;
        }
        let key = &attrs[key_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let value = if bytes[i] == b'"' || bytes[i] == b'\'' {
            let quote = bytes[i];
            i += 1;
            let val_start = i;
            while i < bytes.len() && bytes[i] != quote {
                i += 1;
            }
            let val = &attrs[val_start..i];
            if i < bytes.len() {
                i += 1;
            }
            val
        } else {
            let val_start = i;
            while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'/' {
                i += 1;
            }
            &attrs[val_start..i]
        };
        if key.eq_ignore_ascii_case(name) {
            return Some(value.trim().to_owned());
        }
    }
    None
}
