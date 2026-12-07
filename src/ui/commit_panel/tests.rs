use super::*;
use crate::theme::ThemeChoice;
use eframe::egui::{self, Pos2};

#[test]
fn token_badge_marks_sent_tokens_up_and_received_tokens_down() {
    let usage = crate::llm::TokenUsage {
        input: 2_048,
        output: 35,
        total: 2_083,
    };
    assert_eq!(token_badge_label(usage), "↑2.0k ↓35");
    assert_eq!(
        token_usage_tooltip(usage, 5_000),
        "↑ 2.0k input tokens\n↓ 35 output tokens\nSession: 5k tokens"
    );
}

#[test]
fn token_counts_hide_without_moving_the_message() {
    use eframe::egui::{Context, RawInput, Shape};

    let usage = crate::llm::TokenUsage {
        input: 2_048,
        output: 35,
        total: 2_083,
    };
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let context = Context::default();
        crate::theme::install_fonts(&context);
        theme.apply(&context);
        let mut app = SannyGitApp::with_theme(theme);
        app.workspace.commit.message = "Keep this draft in place.".into();
        app.workspace.commit.last_generation_tokens = Some(usage);
        app.settings.llm_session_usage.total.total = 5_000;
        let render = |app: &mut SannyGitApp| {
            let mut output = context.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(420.0, 280.0))),
                    ..Default::default()
                },
                |ui| {
                    ui.set_width(420.0);
                    ui.set_height(280.0);
                    show(ui, app);
                },
            );
            output.textures_delta.clear();
            output
        };
        let message_pos = |output: &eframe::egui::FullOutput| {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    Shape::Text(text) if text.galley.job.text == "Keep this draft in place." => {
                        Some(text.pos)
                    }
                    _ => None,
                })
                .expect("commit message")
        };
        let badge_visible = |output: &eframe::egui::FullOutput| {
            output.shapes.iter().any(|shape| {
                matches!(
                    &shape.shape,
                    Shape::Text(text) if text.galley.job.text == "↑2.0k ↓35"
                )
            })
        };
        app.settings.preferences.show_commit_token_usage = true;
        let shown = render(&mut app);
        app.settings.preferences.show_commit_token_usage = false;
        let hidden = render(&mut app);
        assert!(badge_visible(&shown), "token badge missing in {theme:?}");
        assert!(
            !badge_visible(&hidden),
            "token badge stays visible when disabled in {theme:?}"
        );
        assert_eq!(
            message_pos(&shown),
            message_pos(&hidden),
            "hiding token counts moved the message in {theme:?}"
        );
        assert_eq!(app.workspace.commit.last_generation_tokens, Some(usage));
        assert_eq!(app.session_generation_tokens(), 5_000);
    }
}

#[test]
fn commit_modes_and_generation_preserve_layout_and_draft_in_both_themes() {
    for size in [Vec2::new(1100.0, 700.0), Vec2::new(1536.0, 1024.0)] {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for style in [
                crate::theme::InterfaceStyle::Classic,
                crate::theme::InterfaceStyle::Modern,
            ] {
                let context = egui::Context::default();
                crate::theme::install_fonts(&context);
                egui_extras::install_image_loaders(&context);
                theme.apply_style(&context, style);
                let mut app = SannyGitApp::with_theme(theme);
                app.settings.interface_style = style;
                let short_draft = "Existing draft\n\nKeep this text readable.";
                let merge_draft = format!(
                    "Merge branch 'feature'\n\n# Conflicts:\n{}",
                    (0..50)
                        .map(|i| format!("#\tfile-{i}\n"))
                        .collect::<String>()
                );
                let mut idle_layout = None;
                for (frame, generating) in [false, true, true, false, false, false]
                    .into_iter()
                    .enumerate()
                {
                    let draft = if frame < 4 { short_draft } else { &merge_draft };
                    app.workspace.commit.message = draft.into();
                    let typed = frame == 3;
                    if typed {
                        context.memory_mut(|memory| {
                            memory.request_focus(egui::Id::unique("commit.message"));
                        });
                    }
                    app.workspace.commit.contents = if frame % 2 == 0 {
                        crate::git::CommitContents::All
                    } else {
                        crate::git::CommitContents::Staged
                    };
                    app.workspace.commit.generating_message = generating;
                    app.workspace.commit.amend = generating;
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        time: Some(frame as f64 * 0.75),
                        events: typed
                            .then(|| egui::Event::Text(" More text.".into()))
                            .into_iter()
                            .collect(),
                        ..Default::default()
                    };
                    let mut output = context.run_ui(input, |ui| {
                        ui.set_width(size.x * 0.4);
                        ui.set_height(size.y * 0.25);
                        show(ui, &mut app);
                        let layout = ui.min_rect();
                        if let Some(idle) = idle_layout {
                            assert_eq!(layout, idle, "Commit panel changed layout in {theme:?}");
                        } else {
                            idle_layout = Some(layout);
                        }
                    });
                    output.textures_delta.clear();
                    if typed {
                        assert_eq!(app.workspace.commit.message, format!("{draft} More text."));
                        let text_pos = output
                            .shapes
                            .iter()
                            .find_map(|shape| match &shape.shape {
                                Shape::Text(text)
                                    if text.galley.job.text == app.workspace.commit.message =>
                                {
                                    Some(text.pos)
                                }
                                _ => None,
                            })
                            .expect("Commit message text missing");
                        assert!(output.shapes.iter().any(|shape| {
                            matches!(&shape.shape, Shape::Rect(rect)
                                        if rect.stroke.width > 0.0
                                    && rect.rect.contains(text_pos)
                                    && (text_pos - rect.rect.min - Vec2::new(6.0, 4.0)).length() < 1.0)
                        }), "Commit message padding changed while typing in {theme:?}");
                        context.memory_mut(|memory| {
                            memory.surrender_focus(egui::Id::unique("commit.message"));
                        });
                    } else {
                        assert_eq!(app.workspace.commit.message, draft);
                    }
                }
            }
        }
    }
}

#[test]
fn commit_panel_counts_staged_files_without_listing_paths() {
    use crate::models::{ChangeFile, ChangeKind};
    use eframe::egui::{Context, RawInput, Shape};

    let context = Context::default();
    crate::theme::install_fonts(&context);
    ThemeChoice::Light.apply(&context);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.workspace.changes.push(ChangeFile {
        path: "src/main.rs".into(),
        original_path: None,
        kind: ChangeKind::Modified,
        conflict_status: None,
        staged: true,
        unstaged: false,
        diff: String::new(),
    });
    app.workspace.commit.contents = crate::git::CommitContents::Staged;
    app.workspace.commit.message = "Draft".into();
    let mut output = context.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(420.0, 280.0))),
            ..Default::default()
        },
        |ui| {
            ui.set_width(420.0);
            ui.set_height(280.0);
            show(ui, &mut app);
        },
    );
    output.textures_delta.clear();
    let shows = |text: &str| {
        output.shapes.iter().any(
            |shape| matches!(&shape.shape, Shape::Text(painted) if painted.galley.job.text == text),
        )
    };
    assert!(shows("1 staged"));
    assert!(!shows("src/main.rs"));
}
