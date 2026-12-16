use super::*;
use crate::{
    llm::{chatgpt::Model, SubscriptionModelSettings},
    theme::{InterfaceStyle, ThemeChoice},
};
use eframe::egui::{self, Context, Pos2, RawInput, Rect};

fn sample_models() -> Vec<Model> {
    vec![
        Model {
            slug: "gpt-5-mini".into(),
            display_name: "GPT-5 Mini".into(),
            input_cost_rank: 1,
            reasoning_efforts: vec![
                "none".into(),
                "minimal".into(),
                "low".into(),
                "medium".into(),
                "high".into(),
                crate::llm::chatgpt::REASONING_EFFORT_XHIGH.into(),
                "max".into(),
            ],
        },
        Model {
            slug: "gpt-plain".into(),
            display_name: "GPT Plain".into(),
            input_cost_rank: 2,
            reasoning_efforts: vec![],
        },
    ]
}

#[test]
fn reasoning_labels_and_effort_sync_cover_all_variants() {
    for (input, expected) in [
        ("", "Default"),
        ("none", "None"),
        ("minimal", "Minimal"),
        ("low", "Low"),
        ("medium", "Medium"),
        ("high", "High"),
        (crate::llm::chatgpt::REASONING_EFFORT_XHIGH, "Extra high"),
        ("max", "Maximum"),
        ("custom", "custom"),
    ] {
        assert_eq!(reasoning_label(input), expected);
    }

    let models = sample_models();
    let mut settings = SubscriptionModelSettings {
        model: "gpt-5-mini".into(),
        reasoning_effort: "invalid".into(),
    };
    sync_effort_with_model(&mut settings, &models[0]);
    assert_eq!(settings.reasoning_effort, "none");

    settings.reasoning_effort = "high".into();
    sync_effort_with_model(&mut settings, &models[0]);
    assert_eq!(settings.reasoning_effort, "high");

    sync_effort_with_model(&mut settings, &models[1]);
    assert_eq!(settings.reasoning_effort, "");
}

#[test]
fn generation_settings_field_and_menu_render_all_states() {
    let models = sample_models();
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        theme.apply_style(&ctx, InterfaceStyle::Modern);
        let palette = theme.palette();

        for mut settings in [
            SubscriptionModelSettings::default(),
            SubscriptionModelSettings {
                model: "gpt-5-mini".into(),
                reasoning_effort: "high".into(),
            },
            SubscriptionModelSettings {
                model: "gpt-plain".into(),
                reasoning_effort: String::new(),
            },
            SubscriptionModelSettings {
                model: "unknown-slug".into(),
                reasoning_effort: "low".into(),
            },
        ] {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(640.0, 480.0))),
                    ..Default::default()
                },
                |ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        generation_settings_field(ui, palette, &mut settings, &models);
                        generation_settings_menu(ui, palette, &mut settings, &models);
                    });
                },
            );
            output.textures_delta.clear();
        }
    }
}
