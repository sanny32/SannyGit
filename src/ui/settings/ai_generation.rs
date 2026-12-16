use crate::theme::{semibold_family, Palette};
use eframe::egui::{
    self, Align, Frame, Layout, Margin, Popup, Rect, RectAlign, RichText, ScrollArea, Sense,
    StrokeKind, TextWrapMode, Ui, UiBuilder, Vec2,
};
fn generation_menu_max_height(ui: &Ui, field_bottom: f32) -> f32 {
    const FOOTER_HEIGHT: f32 = 46.0;
    const MARGIN: f32 = 8.0;
    let limit = ui.ctx().content_rect().bottom() - field_bottom - FOOTER_HEIGHT - MARGIN;
    limit.clamp(100.0, ui.spacing().combo_height)
}

fn generation_menu_width(ui: &Ui, field_width: f32) -> f32 {
    field_width.min(ui.ctx().content_rect().width() - 12.0)
}

pub(super) fn generation_settings_field(
    ui: &mut Ui,
    palette: Palette,
    settings: &mut crate::llm::SubscriptionModelSettings,
    models: &[crate::llm::chatgpt::Model],
) {
    let id = ui.make_persistent_id("chatgpt.generation");
    let width = ui.available_width();
    let height = ui
        .spacing()
        .interact_size
        .y
        .max(crate::theme::CONTROL_HEIGHT);
    let popup_open = Popup::is_id_open(ui.ctx(), id.with("popup"));
    use crate::llm::chatgpt::selected_model;
    let automatic = settings.model.is_empty();
    let selected = selected_model(models, &settings.model);
    let model_name = if automatic {
        selected.map_or_else(
            || "Automatic".to_owned(),
            |model| format!("Automatic ({})", model.display_name),
        )
    } else {
        selected.map_or_else(
            || settings.model.clone(),
            |model| model.display_name.clone(),
        )
    };
    let effort = effort_summary(settings, selected, models);
    let corner = ui.style().visuals.widgets.inactive.corner_radius;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    ui.painter().rect(
        rect,
        corner,
        palette.panel_alt,
        egui::Stroke::NONE,
        StrokeKind::Inside,
    );

    let icon_width = ui.spacing().icon_width;
    let right_padding = ui.spacing().button_padding.x;
    let button_rect = Rect::from_min_max(
        egui::pos2(rect.right() - icon_width - 2.0 * right_padding, rect.top()),
        rect.max,
    );
    let label_rect = Rect::from_min_max(
        rect.min + Vec2::new(8.0, 0.0),
        egui::pos2(button_rect.left() - 4.0, rect.bottom()),
    );
    {
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(label_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        child.style_mut().interaction.selectable_labels = false;
        child.horizontal(|ui| {
            ui.set_width(label_rect.width().max(0.0));
            ui.label(
                RichText::new(model_name)
                    .family(semibold_family())
                    .color(palette.text),
            );
            if let Some(effort) = effort {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(effort).size(12.0).color(palette.muted));
                });
            }
        });
    }
    let button = ui.interact(button_rect, id.with("arrow"), Sense::click());
    let visuals = ui.style().interact(&button);
    let triangle_rect = Rect::from_center_size(
        egui::pos2(
            rect.right() - right_padding - icon_width / 2.0,
            rect.center().y,
        ),
        Vec2::new(icon_width * 0.7, icon_width * 0.45),
    )
    .expand(visuals.expansion);
    ui.painter().add(egui::Shape::rotated_triangle(
        triangle_rect,
        0.0,
        visuals.fg_stroke.color,
    ));

    let response = response.union(button);
    let border = if popup_open || response.hovered() {
        palette.accent
    } else {
        palette.border
    };
    ui.painter()
        .rect_stroke(rect, corner, (1.0, border), StrokeKind::Inside);

    let mut anchor = response.rect;
    if let Some(to_global) = ui.ctx().layer_transform_to_global(response.layer_id) {
        anchor = to_global * anchor;
    }
    let menu_height = generation_menu_max_height(ui, anchor.bottom());
    let menu_width = generation_menu_width(ui, width);

    Popup::menu(&response)
        .id(id.with("popup"))
        .width(menu_width)
        .anchor(anchor.left_bottom())
        .align(RectAlign::BOTTOM_START)
        .align_alternatives(&[])
        .gap(2.0)
        .show(|ui| {
            ui.set_width(menu_width);
            let scroll = ui.style().spacing.scroll;
            let scrollbar_pad = scroll.bar_width + scroll.bar_inner_margin;
            ScrollArea::vertical()
                .auto_shrink([false; 2])
                .max_height(menu_height)
                .show(ui, |ui| {
                    Frame::new()
                        .inner_margin(Margin {
                            right: scrollbar_pad as i8,
                            ..Margin::ZERO
                        })
                        .show(ui, |ui| {
                            ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
                            generation_settings_menu(ui, palette, settings, models);
                            ui.add_space(4.0);
                        });
                });
        });
    ui.advance_cursor_after_rect(rect);
}

fn effort_summary(
    settings: &crate::llm::SubscriptionModelSettings,
    model: Option<&crate::llm::chatgpt::Model>,
    models: &[crate::llm::chatgpt::Model],
) -> Option<String> {
    let model = model.or_else(|| crate::llm::chatgpt::selected_model(models, &settings.model))?;
    if model.reasoning_efforts.is_empty() {
        return None;
    }
    let effort = if settings.model.is_empty() {
        crate::llm::chatgpt::cheapest_effort(model)?
    } else {
        settings.reasoning_effort.as_str()
    };
    Some(format!("Effort: {}", reasoning_label(effort)))
}

fn generation_settings_menu(
    ui: &mut Ui,
    palette: Palette,
    settings: &mut crate::llm::SubscriptionModelSettings,
    models: &[crate::llm::chatgpt::Model],
) {
    let row_height = crate::theme::CONTROL_HEIGHT;
    let row_width = ui.available_width();

    ui.spacing_mut().item_spacing.y = 2.0;
    if ui
        .selectable_label(settings.model.is_empty(), "Automatic")
        .clicked()
    {
        settings.model.clear();
        settings.reasoning_effort.clear();
        ui.close();
    }

    for model in models {
        let selected = settings.model == model.slug;
        ui.allocate_ui_with_layout(
            Vec2::new(row_width, row_height),
            Layout::left_to_right(Align::Center),
            |ui| {
                if ui.selectable_label(selected, &model.display_name).clicked() {
                    settings.model.clone_from(&model.slug);
                    sync_effort_with_model(settings, model);
                }
                if !model.reasoning_efforts.is_empty() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let effort_width = ui.available_width().max(0.0);
                        ui.set_width(effort_width);
                        ui.set_min_width(effort_width);
                        generation_menu_effort_pills(ui, palette, settings, model, selected);
                    });
                }
            },
        );
    }
}

fn generation_menu_effort_pills(
    ui: &mut Ui,
    palette: Palette,
    settings: &mut crate::llm::SubscriptionModelSettings,
    model: &crate::llm::chatgpt::Model,
    selected: bool,
) {
    if model.reasoning_efforts.is_empty() {
        return;
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for effort in &model.reasoning_efforts {
            let active = selected && settings.reasoning_effort == *effort;
            if effort_pill(
                ui,
                effort,
                active,
                palette,
                &format!("{}.{}", model.slug, effort),
            )
            .clicked()
            {
                settings.model.clone_from(&model.slug);
                settings.reasoning_effort.clone_from(effort);
                ui.close();
            }
        }
    });
}

fn sync_effort_with_model(
    settings: &mut crate::llm::SubscriptionModelSettings,
    model: &crate::llm::chatgpt::Model,
) {
    if !model
        .reasoning_efforts
        .iter()
        .any(|effort| effort == &settings.reasoning_effort)
    {
        settings.reasoning_effort = model.reasoning_efforts.first().cloned().unwrap_or_default();
    }
}

fn effort_pill(
    ui: &mut Ui,
    effort: &str,
    active: bool,
    palette: Palette,
    id_salt: &str,
) -> egui::Response {
    let label = reasoning_label(effort);
    ui.push_id(id_salt, |ui| {
        let fill = if active {
            palette.selection.gamma_multiply(0.55)
        } else {
            palette.panel_alt
        };
        let stroke = if active {
            (1.0, palette.accent)
        } else {
            (1.0, palette.border)
        };
        ui.add(
            egui::Button::new(RichText::new(label).size(12.0).color(palette.text))
                .fill(fill)
                .stroke(stroke)
                .corner_radius(6)
                .min_size(Vec2::new(0.0, crate::theme::CONTROL_HEIGHT - 4.0)),
        )
    })
    .inner
}

fn reasoning_label(effort: &str) -> &str {
    match effort {
        "" => "Default",
        "none" => "None",
        "minimal" => "Minimal",
        "low" => "Low",
        "medium" => "Medium",
        "high" => "High",
        crate::llm::chatgpt::REASONING_EFFORT_XHIGH => "Extra high",
        "max" => "Maximum",
        _ => effort,
    }
}

#[cfg(test)]
mod tests;
