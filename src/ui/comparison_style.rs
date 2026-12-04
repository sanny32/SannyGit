use super::controls::icons::{self, Icon};
use crate::theme::Palette;
use eframe::egui::{self, Color32, Frame, Margin, Painter, Rect, Ui};

pub(super) fn toolbar(palette: Palette) -> Frame {
    Frame::new()
        .fill(palette.header)
        .inner_margin(Margin::symmetric(8, 4))
}

pub(super) fn pane_header(ui: &mut Ui, palette: Palette, title: &str) -> Rect {
    let width = ui.available_width();
    Frame::new()
        .fill(palette.panel_alt)
        .inner_margin(Margin::symmetric(7, 3))
        .show(ui, |ui| {
            ui.set_min_width((width - 14.0).max(0.0));
            ui.strong(title);
        })
        .response
        .rect
}

pub(super) fn status(palette: Palette) -> Frame {
    Frame::new()
        .fill(palette.panel_alt)
        .inner_margin(Margin::symmetric(8, 0))
}

pub(super) fn ribbon(painter: &Painter, gap: (f32, f32), bands: [[f32; 2]; 2], fill: Color32) {
    let points = (0..=12)
        .map(|step| {
            let t = step as f32 / 12.0;
            let eased = t * t * (3.0 - 2.0 * t);
            let x = egui::lerp(gap.0..=gap.1, t);
            let top = egui::lerp(bands[0][0]..=bands[1][0], eased);
            let bottom = egui::lerp(bands[0][1]..=bands[1][1], eased);
            egui::epaint::BandPoint::new(x, top..=bottom)
        })
        .collect();
    painter.add(egui::epaint::BandShape::filled(points, fill));
}

pub(super) fn ribbon_button(
    ui: &Ui,
    palette: Palette,
    clip: Rect,
    bands: [[f32; 2]; 2],
    id: (&'static str, usize, usize),
    label: &str,
    toward_right: Option<bool>,
) -> bool {
    let middle = |edge| (bands[0][edge] + bands[1][edge]) / 2.0;
    let top = middle(0).max(clip.top());
    let bottom = middle(1).min(clip.bottom());
    let size = 17.0;
    if bottom <= top || clip.width() < size || clip.height() < size {
        return false;
    }
    let y = ((top + bottom) / 2.0).clamp(clip.top() + size / 2.0, clip.bottom() - size / 2.0);
    let rect = Rect::from_center_size(egui::pos2(clip.center().x, y), egui::Vec2::splat(size));
    let label = crate::i18n::tr_msg(label);
    let response = ui.interact(rect, ui.make_persistent_id(id), egui::Sense::click());
    let info = label.clone();
    let enabled = response.enabled();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, info.clone()));
    let fill = if response.hovered() || response.has_focus() {
        palette.selection
    } else {
        palette.panel_alt
    };
    ui.painter().rect_filled(rect, 3.0, fill);
    let stroke = if response.has_focus() {
        palette.accent
    } else {
        palette.border
    };
    ui.painter()
        .rect_stroke(rect, 3.0, (1.0, stroke), egui::StrokeKind::Inside);
    let color = if response.enabled() {
        palette.text
    } else {
        palette.muted
    };
    let image = if let Some(right) = toward_right {
        let angle = if right {
            -std::f32::consts::FRAC_PI_2
        } else {
            std::f32::consts::FRAC_PI_2
        };
        icons::image(Icon::Chevron, color, 14.0).rotate(angle, egui::vec2(0.5, 0.5))
    } else {
        icons::image(Icon::Fetch, color, 12.0)
    };
    image.paint_at(ui, rect.shrink(2.0));
    response.on_hover_text(label).clicked()
}

pub(super) fn paint_nav_arrow(ui: &Ui, rect: Rect, color: Color32, previous: bool) {
    let painter = ui.painter();
    let point = |x, y| rect.lerp_inside(egui::vec2(x, y));
    let (tip, tail, shoulder) = if previous {
        (0.14, 0.87, 0.44)
    } else {
        (0.87, 0.14, 0.57)
    };
    painter.line_segment([point(0.5, tail), point(0.5, shoulder)], (2.1, color));
    painter.add(egui::Shape::convex_polygon(
        vec![
            point(0.5, tip),
            point(0.24, shoulder),
            point(0.76, shoulder),
        ],
        color,
        egui::Stroke::NONE,
    ));
}

pub(super) fn paint_document_icon(ui: &Ui, rect: Rect, border: Color32, lines: Color32) {
    ui.painter()
        .rect_stroke(rect, 0.5, (1.0, border), egui::StrokeKind::Inside);
    let point = |x, y| rect.lerp_inside(egui::vec2(x, y));
    for (y, right) in [(0.30, 0.75), (0.52, 0.75), (0.74, 0.58)] {
        ui.painter()
            .line_segment([point(0.24, y), point(right, y)], (0.85, lines));
    }
}

pub(super) fn centered_block_offset(
    range: std::ops::Range<usize>,
    row_count: usize,
    row_height: f32,
    viewport_height: f32,
) -> f32 {
    let block_center = (range.start as f32 + range.len() as f32 / 2.0) * row_height;
    let max_offset = (row_count as f32 * row_height - viewport_height).max(0.0);
    (block_center - viewport_height / 2.0).clamp(0.0, max_offset)
}
