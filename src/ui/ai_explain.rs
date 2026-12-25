//! Modal dialog displaying AI explanations for commits and diffs.
use super::controls::{
    dialog_style::{self, DialogResponse, DialogScaffold},
    icons::{self, Icon},
    tooltips::TooltipResponse,
};
use crate::app::{ai_assistant::AssistantKind, SannyGitApp};
use eframe::egui::{self, Align, Frame, Id, Layout, Margin, RichText, ScrollArea};

const DIALOG_ID: &str = "ai.explain.dialog";
const DIALOG_MIN_SIZE: egui::Vec2 = egui::vec2(460.0, 240.0);
const DIALOG_MAX_INITIAL_SIZE: egui::Vec2 = egui::vec2(680.0, 520.0);
const OUTPUT_MIN_HEIGHT: f32 = 48.0;
const FOOTER_HEIGHT: f32 = 48.0;

fn fit_dialog_size(ctx: &egui::Context, loading: bool, text: &str) -> egui::Vec2 {
    if loading || text.trim().is_empty() {
        return DIALOG_MIN_SIZE;
    }
    let font_id = egui::TextStyle::Body.resolve(&ctx.global_style());
    let (max_line_width, row_height, wrapped_lines) = ctx.fonts_mut(|fonts| {
        let row_height = fonts.row_height(&font_id);
        let max_text_width = DIALOG_MAX_INITIAL_SIZE.x - 108.0;
        let mut max_width = 0.0_f32;
        let mut total_lines = 0usize;
        for line in text.lines() {
            let line_width = fonts
                .layout_no_wrap(line.to_owned(), font_id.clone(), egui::Color32::WHITE)
                .size()
                .x;
            max_width = max_width.max(line_width);
            let wraps = ((line_width / max_text_width).ceil() as usize).max(1);
            total_lines += wraps;
        }
        (max_width, row_height, total_lines.max(1))
    });
    let width = (max_line_width + 108.0).clamp(DIALOG_MIN_SIZE.x, DIALOG_MAX_INITIAL_SIZE.x);
    let height = (wrapped_lines as f32 * (row_height + 4.0) + 210.0)
        .clamp(DIALOG_MIN_SIZE.y, DIALOG_MAX_INITIAL_SIZE.y);
    egui::vec2(width, height)
}

pub(crate) fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let show_tokens = app.settings.preferences.show_commit_token_usage;
    let Some(dialog) = app
        .ai_assistant
        .explain_dialog
        .as_ref()
        .filter(|dialog| dialog.viewport == ctx.viewport_id())
    else {
        return;
    };
    let title = dialog.title.clone();
    let subtitle = dialog.subtitle.clone();
    let loading = dialog.loading;
    let content = dialog.content.clone();
    let error = dialog.error.clone();
    let tokens = dialog.tokens;

    let size_state_key = Id::unique(DIALOG_ID).with("sized_state");
    let current_state = (
        loading,
        content.len(),
        error.as_ref().map_or(0, String::len),
    );
    let prev_state = ctx.data(|data| data.get_temp::<(bool, usize, usize)>(size_state_key));
    if prev_state != Some(current_state) {
        dialog_style::reset_resizable_size(ctx, DIALOG_ID);
        ctx.data_mut(|data| data.insert_temp(size_state_key, current_state));
    }
    let measure_text = error.as_deref().unwrap_or(&content);
    let initial_size = fit_dialog_size(ctx, loading, measure_text);

    let mut close = false;
    let mut cancel = false;
    let mut copy = false;

    let prompt = DialogScaffold::new(DIALOG_ID, initial_size.x)
        .resizable(initial_size, DIALOG_MIN_SIZE)
        .header(&title, &subtitle, Icon::Sparkles)
        .show(ctx, palette, |ui| {
            let body_height = (ui.available_height() - FOOTER_HEIGHT).max(OUTPUT_MIN_HEIGHT);
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), body_height),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_min_height(body_height);
                    dialog_style::section(ui, palette.header, Margin::symmetric(14, 12), |ui| {
                        ui.spacing_mut().item_spacing.y = 8.0;
                        let token_reserve =
                            if !loading && error.is_none() && show_tokens && tokens.is_some() {
                                24.0
                            } else {
                                0.0
                            };
                        let box_height =
                            (ui.available_height() - token_reserve).max(OUTPUT_MIN_HEIGHT);
                        Frame::new()
                            .fill(palette.panel)
                            .stroke((1.0, palette.border))
                            .inner_margin(8)
                            .show(ui, |ui| {
                                let inner_height =
                                    ui.available_height().min(box_height).max(OUTPUT_MIN_HEIGHT);
                                ui.set_min_height(inner_height);
                                if loading {
                                    ui.horizontal(|ui| {
                                        crate::ui::controls::spinner::show(ui);
                                        ui.label(crate::i18n::tr_msg(
                                            "Generating explanation with AI…",
                                        ));
                                    });
                                } else if let Some(err) = error.as_deref() {
                                    ui.label(RichText::new(err).color(ui.visuals().error_fg_color));
                                } else {
                                    let btn_size = 26.0_f32;
                                    let row_height = ui.text_style_height(&egui::TextStyle::Body);
                                    let top_align = if content.is_empty() {
                                        0.0
                                    } else {
                                        ((btn_size - row_height) * 0.5).max(0.0)
                                    };
                                    let output = ScrollArea::vertical()
                                        .id_salt("ai.explain.scroll")
                                        .min_scrolled_height(inner_height)
                                        .max_height(inner_height)
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            if top_align > 0.0 {
                                                ui.add_space(top_align);
                                            }
                                            ui.style_mut().interaction.selectable_labels = true;
                                            ui.spacing_mut().item_spacing.y = 6.0;
                                            let content_width = (ui.available_width()
                                                - if content.is_empty() {
                                                    0.0
                                                } else {
                                                    btn_size + 6.0
                                                })
                                            .max(80.0);
                                            ui.set_width(content_width);
                                            super::review_board::markdown::render_markdown(
                                                ui, &content, palette,
                                            );
                                        });
                                    if !content.is_empty() {
                                        let v_scrolling = output.content_size.y
                                            > output.inner_rect.height() + 1.0;
                                        let right_inset = if v_scrolling {
                                            ui.spacing().scroll.bar_width
                                                + ui.spacing().scroll.bar_outer_margin
                                                + 6.0
                                        } else {
                                            0.0
                                        };
                                        let copy_rect = egui::Rect::from_min_size(
                                            egui::pos2(
                                                output.inner_rect.right() - right_inset - btn_size,
                                                output.inner_rect.top(),
                                            ),
                                            egui::vec2(btn_size, btn_size),
                                        );
                                        ui.painter().rect_filled(
                                            copy_rect,
                                            ui.visuals().widgets.inactive.corner_radius,
                                            palette.panel,
                                        );
                                        let clicked = ui
                                            .scope_builder(
                                                egui::UiBuilder::new().max_rect(copy_rect),
                                                |ui| {
                                                    icons::button(
                                                        ui,
                                                        Icon::Copy,
                                                        "Copy explanation to clipboard",
                                                    )
                                                    .on_hover_cursor(egui::CursorIcon::Default)
                                                    .clicked()
                                                },
                                            )
                                            .inner;
                                        if clicked {
                                            copy = true;
                                        }
                                    }
                                }
                            });
                        if !loading && error.is_none() && show_tokens {
                            if let Some(usage) = tokens {
                                ui.label(
                                    RichText::new(crate::i18n::tr_args(
                                        "Tokens: %{input} in / %{output} out (%{total} total)",
                                        &[
                                            ("input", &usage.input.to_string()),
                                            ("output", &usage.output.to_string()),
                                            ("total", &usage.total.to_string()),
                                        ],
                                    ))
                                    .small()
                                    .color(palette.muted),
                                );
                            }
                        }
                    });
                },
            );
            dialog_style::footer(ui, palette, |ui| {
                if loading {
                    if ui
                        .add(dialog_style::button("Cancel"))
                        .help_text(crate::i18n::tr_msg("Cancel the active AI request"))
                        .dialog_cancel()
                    {
                        cancel = true;
                    }
                } else if ui.add(dialog_style::button("Close")).dialog_cancel() {
                    close = true;
                }
            });
        });

    if cancel {
        app.cancel_ai_assistant();
    } else if close || dialog_style::dismissed(&prompt) {
        if app.ai_assistant.is_running(AssistantKind::ExplainCommit)
            || app.ai_assistant.is_running(AssistantKind::ExplainDiff)
        {
            app.cancel_ai_assistant();
        }
        ctx.data_mut(|data| data.remove::<(bool, usize, usize)>(size_state_key));
        dialog_style::reset_resizable_size(ctx, DIALOG_ID);
        app.ai_assistant.explain_dialog = None;
    } else if copy {
        crate::app::copy_to_clipboard(ctx, content);
    }
}
