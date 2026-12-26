use super::*;
use eframe::egui::{Context, Pos2, RawInput, Rect, Shape, Vec2};

fn sample_card() -> HelpCard {
    HelpCard {
        title: "refs/heads/main".into(),
        blocks: vec![
            HelpBlock::field("Object", HelpValue::Mono("8cc234257fcf".into()), 0),
            HelpBlock::field("Upstream", HelpValue::Plain("origin/main".into()), 1),
            HelpBlock::field("Push", HelpValue::Plain("0 commits, 0 files".into()), 2),
            HelpBlock::field("Pull", HelpValue::Plain("0 commits, 0 files".into()), 2),
        ],
        notes: vec!["Double-click to switch".into()],
    }
}

fn paint(card: &HelpCard, theme: ThemeChoice, size: Vec2) -> eframe::egui::FullOutput {
    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    theme.apply(&ctx);
    ctx.all_styles_mut(|style| {
        style.text_styles.get_mut(&TextStyle::Body).unwrap().size = 14.0;
        style
            .text_styles
            .get_mut(&TextStyle::Monospace)
            .unwrap()
            .size = 14.0;
    });
    let palette = theme.palette();
    let mut output = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..Default::default()
        },
        |ui| paint_card(ui, card, palette),
    );
    output.textures_delta.clear();
    output
}

fn text_pos(output: &eframe::egui::FullOutput, label: &str) -> Pos2 {
    output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            Shape::Text(text) if text.galley.job.text == label => Some(text.pos),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing {label}"))
}

#[test]
fn card_keeps_each_value_with_its_label_and_separates_groups() {
    let output = paint(&sample_card(), ThemeChoice::Dark, Vec2::new(1100.0, 700.0));
    let object = text_pos(&output, "Object");
    let hash = text_pos(&output, "8cc234257fcf");
    assert!(
        (hash.y - object.y).abs() < 3.0,
        "the abbreviated hash stays beside its label"
    );
    let upstream = text_pos(&output, "Upstream");
    let upstream_value = text_pos(&output, "origin/main");
    assert!(
        (upstream_value.y - upstream.y).abs() < 3.0,
        "a short value stays on the same row as its label"
    );
    let push = text_pos(&output, "Push");
    let pull = text_pos(&output, "Pull");
    let hint = text_pos(&output, "Double-click to switch");
    let push_gap = push.y - upstream.y;
    let pull_gap = pull.y - push.y;
    assert!(
        push_gap > pull_gap + 3.0,
        "push and pull stay closer to each other than to upstream"
    );
    assert!(
        hint.y - pull.y > pull_gap,
        "the action hint is separated from the fields"
    );
    let rule = output.shapes.iter().any(|shape| match &shape.shape {
        Shape::LineSegment { points, .. } => points
            .iter()
            .any(|point| point.y > pull.y && point.y < hint.y),
        _ => false,
    });
    assert!(rule, "a rule sits between the fields and the action hint");
}

#[test]
fn tooltip_hierarchy_and_wrapping_follow_both_themes() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [Vec2::new(1100.0, 700.0), Vec2::new(1440.0, 900.0)] {
            let mut card = sample_card();
            card.title = "refs/heads/".to_owned() + &"topic".repeat(24);
            let output = paint(&card, theme, size);
            let palette = theme.palette();
            let text = |label: &str| {
                output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        Shape::Text(text) if text.galley.job.text == label => Some(&text.galley),
                        _ => None,
                    })
                    .unwrap()
            };
            let title = text(&card.title);
            assert!(title.rows.len() > 1 && title.size().x <= TIP_WIDTH + 1.0);
            assert_eq!(
                title.job.sections[0].format.font_id.family,
                semibold_family()
            );
            let note = &text(&card.notes[0]).job.sections[0].format;
            assert_eq!(note.color, palette.muted);
            assert!(note.font_id.size < title.job.sections[0].format.font_id.size);
            assert_eq!(text("8cc234257fcf").rows.len(), 1);
        }
    }
}
