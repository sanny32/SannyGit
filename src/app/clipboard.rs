//! One-shot clipboard text reading through egui/eframe's `RequestPaste` flow.

use eframe::egui;

/// Tracks a single non-blocking clipboard read requested via
/// [`egui::ViewportCommand::RequestPaste`].
///
/// Both `eframe` native backends (`glow` and `wgpu`) queue `ActionRequested::Paste`
/// in `handle_viewport_output` after painting `requested_frame`, read the OS
/// clipboard at the end of `requested_frame + 1`, and deliver [`egui::Event::Paste`]
/// on `requested_frame + 2` (synthetic tests may deliver it on `requested_frame + 1`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ClipboardRead {
    #[default]
    Idle,
    Awaiting {
        requested_frame: u64,
    },
}

impl ClipboardRead {
    pub(crate) fn request(&mut self, ctx: &egui::Context) {
        if matches!(self, Self::Awaiting { .. }) {
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
        ctx.request_repaint();
        *self = Self::Awaiting {
            requested_frame: ctx.cumulative_frame_nr(),
        };
    }

    /// Consumes the synthetic paste event for an active read, returning its text
    /// once available. Never leaves the synthetic event in egui's input queue.
    pub(crate) fn poll(&mut self, ctx: &egui::Context) -> Option<String> {
        let Self::Awaiting { requested_frame } = *self else {
            return None;
        };
        let frame = ctx.cumulative_frame_nr();
        if frame <= requested_frame {
            return None;
        }
        match take_paste_event(ctx) {
            PasteOutcome::Text(text) => {
                *self = Self::Idle;
                Some(text)
            }
            PasteOutcome::NonText => {
                *self = Self::Idle;
                None
            }
            PasteOutcome::None => {
                if frame >= requested_frame.saturating_add(2) {
                    *self = Self::Idle;
                } else {
                    ctx.request_repaint();
                }
                None
            }
        }
    }

    /// Drains any in-flight synthetic paste event after its consumer closes so
    /// the event cannot leak into another focused text field.
    pub(crate) fn discard(&mut self, ctx: &egui::Context) {
        let _ = self.poll(ctx);
    }
}

enum PasteOutcome {
    Text(String),
    NonText,
    None,
}

fn take_paste_event(ctx: &egui::Context) -> PasteOutcome {
    ctx.input_mut(|input| {
        if let Some(index) = input
            .events
            .iter()
            .position(|event| matches!(event, egui::Event::Paste(_) | egui::Event::PasteImage(_)))
        {
            match input.events.remove(index) {
                egui::Event::Paste(text) => PasteOutcome::Text(text),
                egui::Event::PasteImage(_) => PasteOutcome::NonText,
                _ => PasteOutcome::None,
            }
        } else {
            PasteOutcome::None
        }
    })
}
