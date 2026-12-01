use super::*;
use eframe::egui::{epaint::ClippedShape, pos2, Event, Modifiers, PointerButton, RawInput, Rect};

mod ai_usage;
mod preference_pages;
mod repository_settings;
mod settings_shell;
mod shortcut_table;

fn visible_text(shapes: &[ClippedShape], expected: &str) -> bool {
    shapes.iter().any(|shape| {
        let egui::Shape::Text(text) = &shape.shape else {
            return false;
        };
        text.galley.job.text == expected
            && shape
                .clip_rect
                .intersect(text.galley.rect.translate(text.pos.to_vec2()))
                .height()
                > 8.0
    })
}

fn text_rows(shapes: &[ClippedShape], expected: &str) -> Option<usize> {
    shapes.iter().find_map(|shape| {
        let egui::Shape::Text(text) = &shape.shape else {
            return None;
        };
        (text.galley.job.text == expected).then_some(text.galley.rows.len())
    })
}

fn text_left(shapes: &[ClippedShape], expected: &str) -> Option<f32> {
    text_position(shapes, expected).map(|position| position.x)
}

fn text_position(shapes: &[ClippedShape], expected: &str) -> Option<egui::Pos2> {
    shapes.iter().find_map(|shape| {
        let egui::Shape::Text(text) = &shape.shape else {
            return None;
        };
        (text.galley.job.text == expected).then_some(text.pos)
    })
}

fn filled_rect_count(shapes: &[ClippedShape], color: egui::Color32) -> usize {
    shapes
        .iter()
        .filter(|shape| {
            matches!(
                &shape.shape,
                egui::Shape::Rect(rect) if rect.fill == color
            )
        })
        .count()
}

fn text_rect(shapes: &[ClippedShape], expected: &str) -> Option<Rect> {
    shapes.iter().find_map(|shape| {
        let egui::Shape::Text(text) = &shape.shape else {
            return None;
        };
        (text.galley.job.text == expected).then_some(text.galley.rect.translate(text.pos.to_vec2()))
    })
}
