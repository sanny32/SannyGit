use super::toolbar::ToolbarStyle;
use crate::{app::conflict::Layout, theme::Palette};
use eframe::egui::{self, Ui};
#[derive(Clone, Copy)]
pub(super) enum ToolIcon {
    Base,
    Save,
    ExternalMerge,
    AiSolver,
    Navigate { previous: bool, conflict: bool },
    Take { first: usize, both: bool },
    Panes(Layout),
}

pub(super) fn tool(
    ui: &mut Ui,
    style: ToolbarStyle,
    icon: ToolIcon,
    label: &str,
    enabled: bool,
    selected: bool,
) -> egui::Response {
    crate::ui::toolbar::toolbar_button(
        ui,
        (label, style.font_size, None),
        enabled,
        style.palette,
        style.width,
        selected,
        |ui, rect, color| {
            paint_tool_icon(
                ui,
                rect,
                color,
                style.palette,
                enabled && ui.is_enabled(),
                icon,
            )
        },
    )
}

fn paint_tool_icon(
    ui: &Ui,
    rect: egui::Rect,
    color: egui::Color32,
    palette: Palette,
    enabled: bool,
    icon: ToolIcon,
) {
    let painter = ui.painter();
    let point = |x, y| rect.lerp_inside(egui::vec2(x, y));
    let panel = |x, y, right, bottom| egui::Rect::from_min_max(point(x, y), point(right, bottom));
    match icon {
        ToolIcon::Base => {
            let outline = if enabled { palette.text } else { color };
            let root = if enabled { palette.accent } else { color };
            let stroke = egui::Stroke::new(1.65, outline);
            painter.line_segment([point(0.5, 0.29), point(0.5, 0.46)], stroke);
            painter.add(egui::Shape::line(
                vec![
                    point(0.24, 0.60),
                    point(0.24, 0.46),
                    point(0.76, 0.46),
                    point(0.76, 0.60),
                ],
                stroke,
            ));
            painter.circle_filled(point(0.5, 0.19), rect.width() * 0.11, root);
            for x in [0.24, 0.76] {
                painter.rect_stroke(
                    panel(x - 0.17, 0.60, x + 0.17, 0.94),
                    1.0,
                    stroke,
                    egui::StrokeKind::Inside,
                );
                painter.line_segment([point(x - 0.06, 0.77), point(x + 0.06, 0.77)], stroke);
            }
        }
        ToolIcon::Save => {
            let outline = if enabled { palette.text } else { color };
            let shutter = if enabled { palette.accent } else { color };
            let stroke = egui::Stroke::new(1.65, outline);
            painter.add(egui::Shape::closed_line(
                vec![
                    point(0.10, 0.09),
                    point(0.72, 0.09),
                    point(0.90, 0.27),
                    point(0.90, 0.91),
                    point(0.10, 0.91),
                ],
                stroke,
            ));
            painter.add(egui::Shape::line(
                vec![
                    point(0.27, 0.14),
                    point(0.27, 0.35),
                    point(0.65, 0.35),
                    point(0.65, 0.14),
                ],
                (1.65, shutter),
            ));
            painter.add(egui::Shape::line(
                vec![
                    point(0.28, 0.91),
                    point(0.28, 0.57),
                    point(0.72, 0.57),
                    point(0.72, 0.91),
                ],
                stroke,
            ));
        }
        ToolIcon::ExternalMerge => {
            let outline = if enabled { palette.text } else { color };
            let arrow = if enabled { palette.accent } else { color };
            let stroke = egui::Stroke::new(1.65, outline);
            painter.add(egui::Shape::line(
                vec![
                    point(0.50, 0.16),
                    point(0.14, 0.16),
                    point(0.14, 0.86),
                    point(0.84, 0.86),
                    point(0.84, 0.50),
                ],
                stroke,
            ));
            painter.line_segment([point(0.46, 0.54), point(0.86, 0.14)], (1.8, arrow));
            painter.add(egui::Shape::line(
                vec![point(0.60, 0.14), point(0.86, 0.14), point(0.86, 0.40)],
                (1.8, arrow),
            ));
        }
        ToolIcon::AiSolver => {
            let tint = if enabled { palette.accent } else { color };
            crate::ui::controls::icons::image(
                crate::ui::controls::icons::Icon::Sparkles,
                tint,
                rect.width(),
            )
            .paint_at(ui, rect);
        }
        ToolIcon::Navigate { previous, conflict } => {
            let color = if enabled && conflict {
                palette.warning
            } else {
                color
            };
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
        ToolIcon::Take { first, both } => {
            let accent = if enabled { palette.incoming } else { color };
            let outline = if enabled { palette.text } else { color };
            painter.line_segment([point(0.50, 0.10), point(0.50, 0.90)], (1.5, outline));
            for (order, (side, y)) in [(first, if both { 0.26 } else { 0.50 }), (1 - first, 0.74)]
                .into_iter()
                .take(if both { 2 } else { 1 })
                .enumerate()
            {
                let x = |left| if side == 0 { left } else { 1.0 - left };
                let start = x(if both { 0.21 } else { 0.06 });
                let shoulder = x(0.32);
                painter.line_segment([point(start, y), point(shoulder, y)], (1.7, accent));
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        point(x(0.45), y),
                        point(shoulder, y - 0.13),
                        point(shoulder, y + 0.13),
                    ],
                    accent,
                    egui::Stroke::NONE,
                ));
                if both {
                    painter.text(
                        point(x(0.05), y),
                        egui::Align2::CENTER_CENTER,
                        if order == 0 { "1" } else { "2" },
                        egui::FontId::monospace(8.5),
                        outline,
                    );
                }
            }
        }
        ToolIcon::Panes(layout) => {
            let accent = if enabled { palette.accent } else { color };
            paint_layout_icon(ui, rect, color, accent, layout);
        }
    }
}

fn document_icon(ui: &Ui, rect: egui::Rect, border: egui::Color32, lines: egui::Color32) {
    ui.painter()
        .rect_stroke(rect, 0.5, (1.0, border), egui::StrokeKind::Inside);
    let point = |x, y| rect.lerp_inside(egui::vec2(x, y));
    for (y, right) in [(0.30, 0.75), (0.52, 0.75), (0.74, 0.58)] {
        ui.painter()
            .line_segment([point(0.24, y), point(right, y)], (0.85, lines));
    }
}
pub(super) fn paint_layout_icon(
    ui: &Ui,
    rect: egui::Rect,
    color: egui::Color32,
    accent: egui::Color32,
    layout: Layout,
) {
    let rect = rect.shrink2(egui::vec2(0.5, 3.0));
    let (columns, result) = match layout {
        Layout::OursResult => (2, 1),
        Layout::ThreeWay => (3, 1),
        Layout::ResultTheirs => (2, 0),
        Layout::ResultBelow => (2, 2),
    };
    let bottom = layout == Layout::ResultBelow;
    let pane_bottom = if bottom {
        rect.center().y
    } else {
        rect.bottom()
    };
    let width = rect.width() / columns as f32;
    for column in 0..columns {
        let left = rect.left() + column as f32 * width;
        let pane = egui::Rect::from_min_max(
            egui::pos2(left, rect.top()),
            egui::pos2(left + width, pane_bottom),
        );
        document_icon(
            ui,
            pane.shrink2(egui::vec2(0.5, 0.0)),
            color,
            if column == result { accent } else { color },
        );
    }
    if bottom {
        let pane = egui::Rect::from_min_max(
            egui::pos2(rect.left(), pane_bottom + 1.0),
            rect.right_bottom(),
        );
        document_icon(ui, pane, color, accent);
    }
}
