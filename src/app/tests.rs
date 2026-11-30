use super::*;
use crate::app::operation::OperationKind;
use crate::test_support::SYSTEM_GIT;
use eframe::egui::{self, epaint::ClippedShape, Rect, Vec2};

mod background_readers;
mod message_generation;
mod operation_results;
mod ref_actions;
mod session;
#[cfg(not(target_os = "macos"))]
mod shortcut_input;
mod stored_credentials;
mod workspace_layout;

fn deliver(app: &mut SannyGitApp, result: WorkerResult) {
    let (sender, receiver) = mpsc::channel();
    app.tasks.worker = Some(receiver.into());
    sender.send(result).ok().unwrap();
    app.poll_worker();
}

fn visible_text_count(shapes: &[ClippedShape], expected: &str) -> usize {
    shapes
        .iter()
        .filter(|shape| {
            if let egui::Shape::Text(text) = &shape.shape {
                text.galley.job.text == expected
                    && shape
                        .clip_rect
                        .intersect(text.galley.rect.translate(text.pos.to_vec2()))
                        .height()
                        > 8.0
            } else {
                false
            }
        })
        .count()
}

fn visible_text(shapes: &[ClippedShape], expected: &str) -> bool {
    visible_text_count(shapes, expected) > 0
}
