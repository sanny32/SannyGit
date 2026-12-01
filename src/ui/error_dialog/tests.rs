use super::*;
use crate::{git::diagnostics::CommandError, theme::ThemeChoice};
use eframe::egui::{self, pos2, vec2, Event, FullOutput, Modifiers, PointerButton, RawInput, Rect};

#[test]
fn switch_details_start_collapsed_and_copy_only_sanitized_stderr() {
    fn text_position(output: &FullOutput, label: &str) -> Option<egui::Pos2> {
        output.shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.job.text == label => {
                Some(text.pos + vec2(3.0, text.galley.size().y * 0.5))
            }
            _ => None,
        })
    }

    let stderr = b"fatal: helper failed at https://alice:hunter2@example.invalid";
    let details = "fatal: helper failed at [URL hidden]";
    let error = CommandError::exited("switch", Some(1), stderr).to_string();
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = egui::Context::default();
        theme.apply(&ctx);
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let mut app = SannyGitApp::with_theme(theme);
        app.workspace.error = Some(error.clone());
        let render = |app: &mut SannyGitApp, events| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1100.0, 700.0))),
                    events,
                    ..Default::default()
                },
                |ui| show(ui, app),
            );
            output.textures_delta.clear();
            output
        };
        let click = |app: &mut SannyGitApp, pos| {
            render(app, vec![Event::PointerMoved(pos)]);
            let button = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            render(app, vec![button(true)]);
            render(app, vec![button(false)])
        };
        for _ in 0..3 {
            render(&mut app, vec![]);
        }
        let collapsed = render(&mut app, vec![]);
        assert!(text_position(&collapsed, details).is_none());
        assert!(text_position(&collapsed, "Copy details").is_none());
        let header = text_position(&collapsed, "Git details").unwrap();
        click(&mut app, header);
        for _ in 0..3 {
            render(&mut app, vec![]);
        }
        let expanded = render(&mut app, vec![]);
        assert!(text_position(&expanded, details).is_some());
        let copy = text_position(&expanded, "Copy details").unwrap();
        let copied = click(&mut app, copy);
        assert!(copied.platform_output.commands.iter().any(|command| {
            matches!(command, egui::OutputCommand::CopyText(text) if text == details)
        }));
        let ok = text_position(&expanded, "OK").unwrap();
        click(&mut app, ok);
        assert!(app.workspace.error.is_none());
        app.workspace.error = Some(error.clone());
        let reopened = render(&mut app, vec![]);
        assert!(text_position(&reopened, "Copy details").is_none());
    }
}
