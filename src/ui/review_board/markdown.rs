use super::markdown_images::{render_inline_image, split_segments, Segment};
use crate::{app::review_board::images::ReviewImageCache, theme::Palette};
use chrono::{DateTime, Local};
use eframe::egui::{
    self, text::LayoutJob, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, RichText,
    ScrollArea, Stroke, TextFormat, TextStyle, Ui,
};

/// Format an RFC 3339 timestamp for display: `(compact, full_local_tooltip)`.
pub(super) fn format_timestamp(raw: &str) -> (String, Option<String>) {
    let Ok(parsed) = DateTime::parse_from_rfc3339(raw) else {
        return (raw.to_owned(), None);
    };
    let local: DateTime<Local> = parsed.with_timezone(&Local);
    let now = Local::now();
    let compact = if local.date_naive() == now.date_naive() {
        local.format("%H:%M").to_string()
    } else if local.format("%Y").to_string() == now.format("%Y").to_string() {
        local.format("%b %d").to_string()
    } else {
        local.format("%Y-%m-%d").to_string()
    };
    let full = local.format("%Y-%m-%d %H:%M").to_string();
    (compact, Some(full))
}

/// Lightweight Markdown renderer for text panels without remote image loading.
pub(crate) fn render_markdown(ui: &mut Ui, source: &str, palette: Palette) {
    let _ = render_markdown_inner(ui, source, palette, None);
}

/// Lightweight Markdown renderer for PR descriptions and review comments with inline images.
/// Returns a clicked image URL if the user clicks an image to open it in the browser.
pub(super) fn render_markdown_with_images(
    ui: &mut Ui,
    source: &str,
    palette: Palette,
    images: &mut ReviewImageCache,
) -> Option<String> {
    render_markdown_inner(ui, source, palette, Some(images))
}

fn render_markdown_inner(
    ui: &mut Ui,
    source: &str,
    palette: Palette,
    mut images: Option<&mut ReviewImageCache>,
) -> Option<String> {
    let body_size = TextStyle::Body.resolve(ui.style()).size;
    let mono_size = TextStyle::Monospace.resolve(ui.style()).size;
    let lines: Vec<&str> = source.lines().collect();
    let mut i = 0;
    let mut opened_url = None;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        // Fenced code block (```)
        if trimmed.starts_with("```") {
            i += 1;
            let mut code_lines = Vec::new();
            while i < lines.len() && !lines[i].trim().starts_with("```") {
                code_lines.push(lines[i]);
                i += 1;
            }
            if i < lines.len() {
                i += 1;
            }
            render_code_block(ui, &code_lines.join("\n"), mono_size, palette);
            continue;
        }

        // Headings (#, ##, ###)
        if let Some((level, heading_text)) = parse_heading(trimmed) {
            let size = match level {
                1 => body_size + 3.0,
                2 => body_size + 1.5,
                _ => body_size + 0.5,
            };
            ui.add_space(2.0);
            ui.add(
                egui::Label::new(
                    RichText::new(heading_text)
                        .size(size)
                        .strong()
                        .color(palette.text),
                )
                .wrap(),
            );
            i += 1;
            continue;
        }

        // Horizontal rule
        if matches!(trimmed, "---" | "***" | "___") {
            ui.separator();
            i += 1;
            continue;
        }

        // Blockquote (> ...)
        if let Some(quote) = trimmed
            .strip_prefix("> ")
            .or_else(|| trimmed.strip_prefix('>'))
        {
            let mut quote_lines = vec![quote.trim_start()];
            i += 1;
            while i < lines.len() {
                let next = lines[i].trim();
                if let Some(q) = next.strip_prefix("> ").or_else(|| next.strip_prefix('>')) {
                    quote_lines.push(q.trim_start());
                    i += 1;
                } else {
                    break;
                }
            }
            render_blockquote(ui, &quote_lines.join(" "), body_size, mono_size, palette);
            continue;
        }

        // Bullet list item (- / * / +)
        if let Some(item) = parse_bullet(trimmed) {
            ui.horizontal_top(|ui| {
                ui.add_space(6.0);
                ui.label(RichText::new("•").color(palette.muted));
                let job = build_inline_job(item, body_size, mono_size, palette, palette.text);
                ui.add(egui::Label::new(job).wrap());
            });
            i += 1;
            continue;
        }

        // Regular paragraph: collect consecutive plain lines
        let mut para = vec![trimmed];
        i += 1;
        while i < lines.len() {
            let next = lines[i].trim();
            if next.is_empty()
                || next.starts_with("```")
                || parse_heading(next).is_some()
                || parse_bullet(next).is_some()
                || next.starts_with('>')
                || matches!(next, "---" | "***" | "___")
            {
                break;
            }
            para.push(next);
            i += 1;
        }
        let joined = para.join(" ");
        for segment in split_segments(&joined) {
            match segment {
                Segment::Text(text) => {
                    let trimmed_seg = text.trim();
                    if !trimmed_seg.is_empty() {
                        let job = build_inline_job(
                            trimmed_seg,
                            body_size,
                            mono_size,
                            palette,
                            palette.text,
                        );
                        ui.add(egui::Label::new(job).wrap());
                    }
                }
                Segment::Image(img) => {
                    if let Some(cache) = images.as_deref_mut() {
                        if let Some(url) = render_inline_image(ui, &img, cache, palette) {
                            opened_url = Some(url);
                        }
                    } else {
                        let label = if img.alt.is_empty() {
                            img.url.as_str()
                        } else {
                            img.alt.as_str()
                        };
                        ui.label(RichText::new(format!("[{label}]")).color(palette.muted));
                    }
                }
            }
        }
    }
    opened_url
}

fn parse_heading(line: &str) -> Option<(usize, &str)> {
    let hashes = line.bytes().take_while(|&b| b == b'#').count();
    if (1..=6).contains(&hashes) {
        let rest = &line[hashes..];
        if rest.starts_with(' ') {
            return Some((hashes, rest.trim()));
        }
    }
    None
}

fn parse_bullet(line: &str) -> Option<&str> {
    line.strip_prefix("- ")
        .or_else(|| line.strip_prefix("* "))
        .or_else(|| line.strip_prefix("+ "))
        .map(str::trim)
}

fn render_code_block(ui: &mut Ui, code: &str, mono_size: f32, palette: Palette) {
    Frame::new()
        .fill(palette.panel_alt)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ScrollArea::horizontal()
                .id_salt(ui.next_auto_id())
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(code)
                                .font(FontId::new(mono_size, FontFamily::Monospace))
                                .color(palette.text),
                        )
                        .selectable(true),
                    );
                });
        });
}

fn render_blockquote(ui: &mut Ui, text: &str, body_size: f32, mono_size: f32, palette: Palette) {
    let resp = Frame::new()
        .inner_margin(Margin {
            left: 10,
            right: 4,
            top: 2,
            bottom: 2,
        })
        .show(ui, |ui| {
            let job = build_inline_job(text, body_size, mono_size, palette, palette.muted);
            ui.add(egui::Label::new(job).wrap());
        });
    let bar = egui::Rect::from_min_max(
        resp.response.rect.min,
        egui::pos2(resp.response.rect.min.x + 2.5, resp.response.rect.max.y),
    );
    ui.painter()
        .rect_filled(bar, CornerRadius::same(1), palette.border);
}

fn build_inline_job(
    text: &str,
    body_size: f32,
    mono_size: f32,
    palette: Palette,
    base_color: Color32,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    let normal = TextFormat {
        font_id: FontId::new(body_size, FontFamily::Proportional),
        color: base_color,
        ..Default::default()
    };
    let bold = TextFormat {
        font_id: FontId::new(body_size, crate::theme::semibold_family()),
        color: base_color,
        ..Default::default()
    };
    let code = TextFormat {
        font_id: FontId::new(mono_size, FontFamily::Monospace),
        color: palette.text,
        background: palette.panel_alt,
        ..Default::default()
    };
    let link = TextFormat {
        font_id: FontId::new(body_size, FontFamily::Proportional),
        color: palette.accent,
        underline: Stroke::new(1.0, palette.accent),
        ..Default::default()
    };

    let bytes = text.as_bytes();
    let mut i = 0;
    let mut plain_start = 0;

    let flush = |job: &mut LayoutJob, start: usize, end: usize, fmt: &TextFormat| {
        if start < end {
            job.append(&text[start..end], 0.0, fmt.clone());
        }
    };

    while i < bytes.len() {
        // Inline code: `...`
        if bytes[i] == b'`' {
            if let Some(rel_end) = text[i + 1..].find('`') {
                let end = i + 1 + rel_end;
                flush(&mut job, plain_start, i, &normal);
                job.append(&text[i + 1..end], 0.0, code.clone());
                i = end + 1;
                plain_start = i;
                continue;
            }
        }
        // Bold: **...**
        if i + 1 < bytes.len() && bytes[i] == b'*' && bytes[i + 1] == b'*' {
            if let Some(rel_end) = text[i + 2..].find("**") {
                let end = i + 2 + rel_end;
                flush(&mut job, plain_start, i, &normal);
                job.append(&text[i + 2..end], 0.0, bold.clone());
                i = end + 2;
                plain_start = i;
                continue;
            }
        }
        // Markdown link: [label](url)
        if bytes[i] == b'[' {
            if let Some(close_bracket) = text[i + 1..].find("](") {
                let label_end = i + 1 + close_bracket;
                let url_start = label_end + 2;
                if let Some(close_paren) = text[url_start..].find(')') {
                    let url_end = url_start + close_paren;
                    flush(&mut job, plain_start, i, &normal);
                    job.append(&text[i + 1..label_end], 0.0, link.clone());
                    i = url_end + 1;
                    plain_start = i;
                    continue;
                }
            }
        }
        i += 1;
    }
    flush(&mut job, plain_start, text.len(), &normal);
    job
}
