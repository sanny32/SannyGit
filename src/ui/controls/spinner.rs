use std::{f32::consts::TAU, time::Duration};

use eframe::egui::{
    self, Color32, Pos2, Rect, Response, Role, Sense, Shape, Stroke, Ui, Vec2, Widget, WidgetInfo,
};

const THROTTLED_FRAME_DELAY: Duration = Duration::from_millis(200);

/// Throttle spinner repaints in background windows and on software renderers.
#[must_use]
#[derive(Default)]
pub(in crate::ui) struct Spinner {
    size: Option<f32>,
    color: Option<Color32>,
}

impl Spinner {
    pub(in crate::ui) fn new() -> Self {
        Self::default()
    }

    pub(in crate::ui) fn size(mut self, size: f32) -> Self {
        self.size = Some(size);
        self
    }

    pub(in crate::ui) fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    pub(in crate::ui) fn paint_at(&self, ui: &Ui, rect: Rect) {
        if !crate::render_mode::throttle_animations(ui.ctx()) {
            let mut inner = egui::Spinner::new();
            if let Some(size) = self.size {
                inner = inner.size(size);
            }
            if let Some(color) = self.color {
                inner = inner.color(color);
            }
            inner.paint_at(ui, rect);
            return;
        }
        if !ui.is_rect_visible(rect) {
            return;
        }
        ui.ctx().request_repaint_after(THROTTLED_FRAME_DELAY);
        let radius = (rect.height().min(rect.width()) * 0.5) - 2.0;
        if radius <= 0.5 {
            return;
        }
        let color = self
            .color
            .unwrap_or_else(|| ui.visuals().strong_text_color());
        let time = ui.input(|input| input.time) as f32;
        let start = (time * 3.0) % TAU;
        let span = TAU * 0.65;
        let steps = 12_usize;
        let center = rect.center();
        let points: Vec<Pos2> = (0..=steps)
            .map(|step| {
                let angle = start + span * (step as f32 / steps as f32);
                center + Vec2::angled(angle) * radius
            })
            .collect();
        ui.painter()
            .add(Shape::line(points, Stroke::new(2.0, color)));
    }
}

impl Widget for Spinner {
    fn ui(self, ui: &mut Ui) -> Response {
        let size = self.size.unwrap_or_else(|| ui.spacing().interact_size.y);
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        response.widget_info(|| WidgetInfo::new(Role::ProgressIndicator));
        self.paint_at(ui, rect);
        response
    }
}

pub(in crate::ui) fn show(ui: &mut Ui) -> Response {
    ui.add(Spinner::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, RawInput};

    #[test]
    fn software_spinner_throttles_repaint_instead_of_requesting_immediate_frame() {
        let ctx = Context::default();
        crate::render_mode::set_software_renderer(&ctx, true);

        assert_throttled(&ctx, true);
    }

    #[test]
    fn unfocused_window_throttles_even_with_hardware_rendering() {
        assert_throttled(&Context::default(), false);
    }

    fn assert_throttled(ctx: &Context, focused: bool) {
        let mut repaint_after = Duration::ZERO;
        for step in 0..4 {
            let mut input = RawInput {
                time: Some(f64::from(step) * 0.25),
                ..RawInput::default()
            };
            input
                .viewports
                .entry(egui::ViewportId::ROOT)
                .or_default()
                .focused = Some(focused);
            let mut output = ctx.run_ui(input, |ui| {
                let response = show(ui);
                assert!(response.rect.width() > 0.0);
            });
            output.textures_delta.clear();
            repaint_after = output
                .viewport_output
                .get(&egui::ViewportId::ROOT)
                .map(|viewport| viewport.repaint_delay)
                .unwrap_or(Duration::ZERO);
        }
        assert!(
            repaint_after >= Duration::from_millis(150) && repaint_after <= THROTTLED_FRAME_DELAY,
            "spinner should throttle repaints, got {repaint_after:?}"
        );
    }
}
