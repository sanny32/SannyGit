//! Modal dialog displaying AI explanations for commits and diffs.
use super::controls::{
    dialog_style::{self, DialogResponse, DialogScaffold},
    icons::Icon,
    tooltips::TooltipResponse,
};
use crate::app::{ai_assistant::AssistantKind, SannyGitApp};
use eframe::egui::{self, RichText, ScrollArea};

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

    let mut close = false;
    let mut cancel = false;
    let mut copy = false;

    let prompt = DialogScaffold::new("ai.explain.dialog", 620.0)
        .header(&title, &subtitle, Icon::Sparkles)
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(14, 12), |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                if loading {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(crate::i18n::tr_msg("Generating explanation with AI…"));
                    });
                } else if let Some(err) = error.as_deref() {
                    ui.label(RichText::new(err).color(ui.visuals().error_fg_color));
                } else {
                    let max_height = (ctx.content_rect().height() - 240.0).clamp(180.0, 440.0);
                    ScrollArea::vertical()
                        .id_salt("ai.explain.scroll")
                        .max_height(max_height)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.style_mut().interaction.selectable_labels = true;
                            ui.spacing_mut().item_spacing.y = 6.0;
                            ui.set_width(ui.available_width());
                            super::review_board::markdown::render_markdown(ui, &content, palette);
                        });
                    if show_tokens {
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
                }
            });
            dialog_style::footer_with_left(
                ui,
                palette,
                |ui| {
                    if !loading && !content.is_empty() {
                        copy = ui
                            .add(dialog_style::button("Copy"))
                            .help_text(crate::i18n::tr_msg("Copy explanation to clipboard"))
                            .clicked();
                    }
                },
                |ui| {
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
                },
            );
        });

    if cancel {
        app.cancel_ai_assistant();
    } else if close || dialog_style::dismissed(&prompt) {
        if app.ai_assistant.is_running(AssistantKind::ExplainCommit)
            || app.ai_assistant.is_running(AssistantKind::ExplainDiff)
        {
            app.cancel_ai_assistant();
        }
        app.ai_assistant.explain_dialog = None;
    } else if copy {
        crate::app::copy_to_clipboard(ctx, content);
    }
}
