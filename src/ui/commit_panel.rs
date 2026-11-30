use super::controls::icons::{self, Icon};
use super::controls::tooltips::TooltipResponse;
use crate::{
    app::SannyGitApp,
    theme::{semibold_family, Palette},
};
use eframe::egui::{
    Align, Align2, Button, CursorIcon, FontId, Frame, Layout, Margin, Rect, RichText, ScrollArea,
    Sense, Shape, Stroke, StrokeKind, TextEdit, Ui, Vec2,
};

#[derive(Clone, Copy)]
enum MessageAction {
    Cancel,
    Generate,
    Settings,
}

pub fn show(ui: &mut Ui, app: &mut SannyGitApp) {
    let palette = app.palette();
    ui.spacing_mut().item_spacing.y = 0.0;
    super::header(ui, 28.0, palette, |ui| {
        ui.spacing_mut().interact_size.y = 20.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(60.0, 28.0), Sense::hover());
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            crate::i18n::tr_msg("Commit"),
            FontId::new(crate::theme::ui_font_size(), semibold_family()),
            palette.text,
        );
        ui.add_enabled_ui(!app.busy(), |ui| {
            eframe::egui::ComboBox::from_id_salt("commit.contents")
                .width(98.0)
                .selected_text(crate::i18n::tr_msg(app.workspace.commit.contents.label()))
                .show_ui(ui, |ui| {
                    for mode in [
                        crate::git::CommitContents::All,
                        crate::git::CommitContents::Staged,
                    ] {
                        ui.selectable_value(
                            &mut app.workspace.commit.contents,
                            mode,
                            crate::i18n::tr_msg(mode.label()),
                        );
                    }
                });
        });
        let staged = app.workspace.changes.iter().filter(|c| c.staged).count();
        ui.label(
            RichText::new(crate::i18n::tr_args(
                "%{count} staged",
                &[("count", &staged.to_string())],
            ))
            .small()
            .color(palette.muted),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            use super::controls::popup_menu::{self, Entry};
            let action = popup_menu::button(
                ui,
                Icon::Chevron,
                "Commit contents and message options",
                || {
                    let mut entries = Vec::new();
                    if app.workspace.commit.generating_message {
                        entries.push(Entry::item(
                            "Cancel generation",
                            true,
                            MessageAction::Cancel,
                        ));
                    }
                    entries.push(
                        Entry::item(
                            "Generate commit message",
                            app.generate_commit_message_blocker().is_none(),
                            MessageAction::Generate,
                        )
                        .help(crate::i18n::tr_blocker(
                            app.generate_commit_message_blocker(),
                        )),
                    );
                    entries.push(Entry::item(
                        "Repository AI settings…",
                        app.repository_list
                            .repositories
                            .get(app.repository_list.selected_repository)
                            .is_some(),
                        MessageAction::Settings,
                    ));
                    entries
                },
            );
            match action {
                Some(MessageAction::Cancel) => app.cancel_commit_message_generation(),
                Some(MessageAction::Generate) => app.generate_commit_message(),
                Some(MessageAction::Settings) => app.open_repository_llm_settings(),
                None => {}
            }

            let blocker = app.generate_commit_message_blocker();
            let generating = app.workspace.commit.generating_message;
            if icons::action(
                ui,
                if generating {
                    Icon::Stop
                } else {
                    Icon::Sparkles
                },
                generating || blocker.is_none(),
            )
            .help_text(if generating {
                crate::i18n::tr_msg("Cancel commit message generation")
            } else if app.workspace.commit.contents == crate::git::CommitContents::All {
                crate::i18n::tr_msg(
                    "Generate a commit message from all changes, including new files",
                )
            } else {
                crate::i18n::tr_msg("Generate a commit message from staged contents only")
            })
            .disabled_help_text(crate::i18n::tr_blocker(blocker))
            .clicked()
            {
                if generating {
                    app.cancel_commit_message_generation();
                } else {
                    app.generate_commit_message();
                }
            }
        });
    });
    Frame::new()
        .inner_margin(Margin {
            left: 8,
            right: 8,
            top: 6,
            bottom: 16,
        })
        .show(ui, |ui| {
            let editor_height = (ui.available_height() - 38.0).max(32.0);
            let busy = app.busy();
            ui.add_enabled_ui(!busy, |ui| {
                let corner_radius = ui.visuals().widgets.inactive.corner_radius;
                let editor = Frame::new()
                    .fill(ui.visuals().text_edit_bg_color())
                    .corner_radius(corner_radius)
                    .show(ui, |ui| {
                        ScrollArea::vertical()
                            .id_salt("commit.message.scroll")
                            .min_scrolled_height(editor_height)
                            .max_height(editor_height)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let response = ui.add(
                                    TextEdit::multiline(&mut app.workspace.commit.message)
                                        .id(eframe::egui::Id::unique("commit.message"))
                                        .frame(Frame::NONE.inner_margin(Margin::symmetric(6, 4)))
                                        .desired_rows(1)
                                        .desired_width(f32::INFINITY)
                                        .min_size(Vec2::new(0.0, editor_height)),
                                );
                                if app.workspace.commit.message.trim().is_empty() {
                                    app.workspace.commit.last_generation_tokens = None;
                                }
                                response
                            })
                            .inner
                    });
                let border = if editor.inner.has_focus() {
                    ui.visuals().selection.stroke
                } else {
                    ui.style().interact(&editor.inner).bg_stroke
                };
                ui.painter().rect_stroke(
                    editor.response.rect,
                    corner_radius,
                    border,
                    StrokeKind::Inside,
                );
                if app.workspace.commit.generating_message {
                    let time = ui.input(|input| input.time);
                    draw_generation_animation(ui, editor.response.rect, time, palette);
                } else if app.settings.preferences.show_commit_token_usage {
                    if let Some(usage) = app.workspace.commit.last_generation_tokens {
                        draw_token_usage_badge(
                            ui,
                            editor.response.rect,
                            usage,
                            app.workspace.commit.session_generation_tokens,
                            palette,
                        );
                    }
                }
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let blocker = app.amend_blocker();
                let mut amend = app.workspace.commit.amend;
                if ui.add_enabled(
                    blocker.is_none(),
                    eframe::egui::Checkbox::new(
                        &mut amend,
                        crate::i18n::tr_msg("Amend last commit"),
                    ),
                )
                .help_text(crate::i18n::tr_msg("Replace the last commit using the selected contents mode. Rewrites commit history."))
                .disabled_help_text(crate::i18n::tr_blocker(blocker))
                .changed() {
                    app.set_amend(amend);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let blocker = app.commit_blocker();
                    let label = crate::i18n::tr_msg(if app.workspace.commit.amend { "Amend" } else { "Commit" });
                    let response = if app.settings.interface_style == crate::theme::InterfaceStyle::Modern {
                        ui.add_enabled(
                            blocker.is_none(),
                            super::controls::dialog_style::primary(
                                if app.workspace.commit.amend { "✓  Amend" } else { "✓  Commit" },
                                palette,
                            ),
                        )
                    } else {
                        ui.add_enabled(
                            blocker.is_none(),
                            Button::new(label).min_size(Vec2::new(72.0, 24.0)),
                        )
                    };
                    if response
                        .help_text(crate::i18n::tr_msg(match (app.workspace.commit.amend, app.workspace.commit.contents) {
                            (false, crate::git::CommitContents::All) => "Commit all changes, including new files",
                            (false, crate::git::CommitContents::Staged) => "Commit staged changes only; preserve unstaged changes",
                            (true, crate::git::CommitContents::All) => "Replace the last commit with this message and all changes, including new files",
                            (true, crate::git::CommitContents::Staged) => "Replace the last commit with this message and staged changes only; preserve unstaged changes",
                        }))
                        .disabled_help_text(crate::i18n::tr_blocker(blocker))
                        .clicked()
                    {
                        app.create_commit();
                    }
                });
            });
        });
}

const TOKEN_BADGE_INSET: Vec2 = Vec2::new(6.0, 6.0);

fn token_badge_label(usage: crate::llm::TokenUsage) -> String {
    format!(
        "↑{} ↓{}",
        crate::llm::format_token_count(usage.input),
        crate::llm::format_token_count(usage.output),
    )
}

fn token_badge_size(ui: &Ui, usage: crate::llm::TokenUsage, palette: Palette) -> Vec2 {
    let label = token_badge_label(usage);
    let font = FontId::new(11.0, eframe::egui::FontFamily::Proportional);
    let padding = Vec2::new(4.0, 2.0);
    let text_size = ui.painter().layout_no_wrap(label, font, palette.muted);
    text_size.size() + padding * 2.0
}

fn token_badge_rect(editor: Rect, badge_size: Vec2) -> Rect {
    Rect::from_min_size(
        editor.right_bottom()
            + Vec2::new(
                -badge_size.x - TOKEN_BADGE_INSET.x,
                -badge_size.y - TOKEN_BADGE_INSET.y,
            ),
        badge_size,
    )
}

fn draw_token_usage_badge(
    ui: &Ui,
    rect: Rect,
    usage: crate::llm::TokenUsage,
    session_tokens: u64,
    palette: Palette,
) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let label = token_badge_label(usage);
    let font = FontId::new(11.0, eframe::egui::FontFamily::Proportional);
    let padding = Vec2::new(4.0, 2.0);
    let badge = token_badge_rect(rect, token_badge_size(ui, usage, palette));
    let _response = ui
        .interact(
            badge,
            eframe::egui::Id::unique("commit.message.tokens"),
            Sense::hover(),
        )
        .on_hover_cursor(CursorIcon::Default)
        .help_text(token_usage_tooltip(usage, session_tokens));
    // Opaque scrub: long unbreakable lines can still scroll under the corner.
    ui.painter()
        .rect_filled(badge, 3.0, ui.visuals().text_edit_bg_color());
    ui.painter().text(
        badge.min + padding,
        Align2::LEFT_TOP,
        label,
        font,
        palette.muted,
    );
}

fn token_usage_tooltip(usage: crate::llm::TokenUsage, session_tokens: u64) -> String {
    format!(
        "↑ {} input tokens\n↓ {} output tokens\nSession: {} tokens",
        crate::llm::format_token_count(usage.input),
        crate::llm::format_token_count(usage.output),
        format_session_tokens(session_tokens),
    )
}

fn format_session_tokens(tokens: u64) -> String {
    if tokens <= u64::from(u32::MAX) {
        crate::llm::format_token_count(tokens as u32)
    } else {
        format!("{:.1}M", tokens as f64 / 1_000_000.0)
    }
}

fn draw_generation_animation(ui: &Ui, rect: Rect, time: f64, palette: Palette) {
    if !ui.is_rect_visible(rect) || rect.width() < 8.0 || rect.height() < 8.0 {
        return;
    }
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(16));
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let outline = rect.shrink(1.5);
    let radius = 3.0_f32.min(outline.height() / 2.0);
    let phase = (time * 0.22).rem_euclid(1.0) as f32;

    // Sample the rounded outline once, then shade by distance so the light moves
    // at the same speed on the long edges and around the corners.
    let mut points = Vec::with_capacity(37);
    for (center, start) in [
        (outline.right_top() + Vec2::new(-radius, radius), -90.0_f32),
        (outline.right_bottom() - Vec2::splat(radius), 0.0),
        (outline.left_bottom() + Vec2::new(radius, -radius), 90.0),
        (outline.left_top() + Vec2::splat(radius), 180.0),
    ] {
        for step in 0..=8 {
            let angle = (start + step as f32 * 90.0 / 8.0).to_radians();
            points.push(center + Vec2::angled(angle) * radius);
        }
    }
    points.push(points[0]);
    let perimeter: f32 = points
        .windows(2)
        .map(|pair| pair[0].distance(pair[1]))
        .sum();
    let mut distance = 0.0;
    for pair in points.windows(2) {
        let length = pair[0].distance(pair[1]);
        let steps = (length / 6.0).ceil().max(1.0) as usize;
        for step in 0..steps {
            let from = pair[0].lerp(pair[1], step as f32 / steps as f32);
            let to = pair[0].lerp(pair[1], (step + 1) as f32 / steps as f32);
            let position = (distance + length * (step as f32 + 0.5) / steps as f32) / perimeter;
            let trail = (phase - position).rem_euclid(0.5) / 0.5;
            let intensity = (1.0 - trail / 0.38).max(0.0).powi(2);
            let color = palette
                .accent
                .lerp_to_gamma(palette.incoming, intensity * 0.65);
            for (width, opacity) in [
                (6.0, intensity * 0.06),
                (3.0, intensity * 0.14),
                (1.2, 0.16 + intensity * 0.75),
            ] {
                painter.line_segment(
                    [from, to],
                    Stroke::new(width, color.gamma_multiply(opacity)),
                );
            }
        }
        distance += length;
    }

    // Keep the glints near the lower edge so an existing draft stays readable.
    for index in 0..5 {
        let cycle = (time * 0.24 + index as f64 * 0.217).rem_euclid(1.0) as f32;
        let envelope = (cycle * std::f32::consts::PI).sin().powi(2);
        let center = eframe::egui::pos2(
            rect.left() + rect.width() * (0.1 + index as f32 * 0.19),
            rect.bottom() - 7.0 - cycle * (rect.height() * 0.2).min(12.0),
        );
        let color = palette
            .accent
            .lerp_to_gamma(palette.incoming, index as f32 / 5.0);
        painter.circle_filled(
            center,
            4.0 * envelope,
            color.gamma_multiply(envelope * 0.06),
        );
        let radius = 2.6 * envelope;
        // Each arm is a convex triangle; a whole four-point star is concave.
        for arm in 0..4 {
            let direction = Vec2::angled(arm as f32 * std::f32::consts::FRAC_PI_2);
            let side = Vec2::new(-direction.y, direction.x) * radius * 0.23;
            painter.add(Shape::convex_polygon(
                vec![center + direction * radius, center + side, center - side],
                color.gamma_multiply(envelope * 0.65),
                Stroke::NONE,
            ));
        }
    }
}

#[cfg(test)]
mod tests {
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
        assert_eq!(format_session_tokens(u64::from(u32::MAX) + 1), "4295.0M");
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
            app.workspace.commit.session_generation_tokens = 5_000;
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
                        Shape::Text(text)
                            if text.galley.job.text == "Keep this draft in place." =>
                        {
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
            assert_eq!(app.workspace.commit.session_generation_tokens, 5_000);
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
                                assert_eq!(
                                    layout, idle,
                                    "Commit panel changed layout in {theme:?}"
                                );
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
}
