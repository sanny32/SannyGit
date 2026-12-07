use crate::{
    app::SannyGitApp,
    llm::{format_token_count_u64, provider_usage_label, TokenTotals},
    theme::{semibold_family, Palette},
    ui::controls::{
        icons::{self, Icon},
        section_header, table_header_divider, table_resize_style,
        tooltips::TooltipResponse,
        TABLE_CELL_PADDING,
    },
};
use eframe::egui::{
    Align, Button, Frame, Label, Layout, Margin, Rect, RichText, ScrollArea, Sense, Ui, Vec2,
};
use egui_extras::{Column, TableBuilder};

const HEADER_HEIGHT: f32 = 24.0;
const ROW_HEIGHT: f32 = 22.0;
const COLUMN_SPACING: f32 = 4.0;
const HEADER_BUTTON_HEIGHT: f32 = 28.0;

struct UsageRow {
    label: String,
    totals: Option<TokenTotals>,
    show_zero: bool,
    detail: Option<String>,
}

impl UsageRow {
    fn period(label: &str, totals: TokenTotals) -> Self {
        Self {
            label: crate::i18n::tr_msg(label),
            totals: Some(totals),
            show_zero: true,
            detail: None,
        }
    }
}

fn usage_section(
    ui: &mut Ui,
    palette: Palette,
    (title, id, column_title): (&str, &'static str, &str),
    rows: &[UsageRow],
) {
    let column_title = crate::i18n::tr_msg(column_title);
    section_header(RichText::new(crate::i18n::tr_msg(title)).family(semibold_family()))
        .id_salt(id)
        .default_open(true)
        .show_unindented(ui, |ui| {
            ui.add_space(6.0);
            Frame::new()
                .inner_margin(Margin::symmetric(6, 0))
                .show(ui, |ui| usage_table(ui, palette, id, &column_title, rows));
        });
}

fn usage_page_shell(
    ui: &mut Ui,
    palette: Palette,
    staged_clear: &mut bool,
    has_usage: bool,
    repository_scope: bool,
    (summary_rows, model_rows, provider_rows): (&[UsageRow], &[UsageRow], &[UsageRow]),
) {
    let (scroll_id, summary_id, models_id, providers_id) = if repository_scope {
        (
            "repository.preferences.ai_usage.scroll",
            "repository.preferences.ai_usage.summary",
            "repository.preferences.ai_usage.models",
            "repository.preferences.ai_usage.providers",
        )
    } else {
        (
            "preferences.ai_usage.scroll",
            "preferences.ai_usage.summary",
            "preferences.ai_usage.models",
            "preferences.ai_usage.providers",
        )
    };
    let header_row_height = HEADER_BUTTON_HEIGHT.max(ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), header_row_height),
        Layout::left_to_right(Align::Min),
        |ui| {
            ui.label(
                RichText::new(crate::i18n::tr_msg("Token usage"))
                    .size(crate::theme::SETTINGS_TITLE_FONT_SIZE)
                    .family(semibold_family()),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                clear_statistics_button(ui, palette, staged_clear, has_usage, repository_scope);
            });
        },
    );
    ui.add_space(4.0);
    ui.label(
        RichText::new(crate::i18n::tr_msg(
            "Tokens reported by AI providers during commit message generation.",
        ))
        .small()
        .color(palette.muted),
    );
    if *staged_clear {
        ui.label(
            RichText::new(crate::i18n::tr_msg(
                "Statistics will be cleared when you click OK.",
            ))
            .small()
            .color(palette.muted),
        );
    }
    ui.add_space(4.0);
    let scroll_height = ui.available_height().max(0.0);
    ScrollArea::vertical()
        .id_salt(scroll_id)
        .auto_shrink([false, false])
        .max_height(scroll_height)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for (index, (spec, rows)) in [
                (("Summary", summary_id, "Period"), summary_rows),
                (("By model", models_id, "Model"), model_rows),
                (("By provider", providers_id, "Provider"), provider_rows),
            ]
            .into_iter()
            .filter(|(_, rows)| !rows.is_empty())
            .enumerate()
            {
                if index > 0 {
                    ui.add_space(4.0);
                }
                usage_section(ui, palette, spec, rows);
            }
        });
}

fn visible_totals(cleared: bool, totals: TokenTotals) -> TokenTotals {
    if cleared {
        TokenTotals::default()
    } else {
        totals
    }
}

pub(super) fn ai_usage_page(ui: &mut Ui, app: &mut SannyGitApp, palette: Palette) {
    let cleared = app.settings.settings_window.clear_token_usage;
    let last = (!cleared)
        .then_some(app.settings.llm_session_usage.last)
        .flatten();
    let last_model = (!cleared)
        .then_some(app.settings.llm_session_usage.last_model.as_deref())
        .flatten()
        .map(|model| crate::i18n::tr_args("Model: %{model}", &[("model", model)]));
    let has_usage =
        !app.settings.llm_session_usage.is_empty() || !app.settings.llm_usage.is_empty();

    let summary_rows = [
        UsageRow {
            label: crate::i18n::tr_msg("Last generation"),
            totals: last.map(TokenTotals::from_usage),
            show_zero: false,
            detail: last_model,
        },
        UsageRow::period(
            "This session",
            visible_totals(cleared, app.settings.llm_session_usage.total),
        ),
        UsageRow::period(
            "All time",
            visible_totals(cleared, app.settings.llm_usage.total),
        ),
    ];
    let model_rows =
        sorted_breakdown_rows(cleared, &app.settings.llm_usage.by_model, str::to_owned);
    let provider_rows = sorted_breakdown_rows(
        cleared,
        &app.settings.llm_usage.by_provider,
        provider_usage_label,
    );

    usage_page_shell(
        ui,
        palette,
        &mut app.settings.settings_window.clear_token_usage,
        has_usage,
        false,
        (&summary_rows, &model_rows, &provider_rows),
    );
}

pub(super) fn repository_ai_usage_page(
    ui: &mut Ui,
    app: &mut SannyGitApp,
    palette: Palette,
    path: &str,
) {
    let cleared = app.settings.settings_window.clear_token_usage;
    let raw_session = app.settings.llm_session_usage.repository(path);
    let raw_all_time = app.settings.llm_usage.repository(path);
    let raw_models = app.settings.llm_usage.repository_models(path);
    let raw_providers = app.settings.llm_usage.repository_providers(path);
    let has_usage = !raw_session.is_empty()
        || !raw_all_time.is_empty()
        || !raw_models.is_empty()
        || !raw_providers.is_empty();
    let summary_rows = [
        UsageRow::period("This session", visible_totals(cleared, raw_session)),
        UsageRow::period("All time", visible_totals(cleared, raw_all_time)),
    ];
    let model_rows = sorted_breakdown_rows(cleared, &raw_models, str::to_owned);
    let provider_rows = sorted_breakdown_rows(cleared, &raw_providers, provider_usage_label);

    usage_page_shell(
        ui,
        palette,
        &mut app.settings.settings_window.clear_token_usage,
        has_usage,
        true,
        (&summary_rows, &model_rows, &provider_rows),
    );
}

fn sorted_breakdown_rows(
    cleared: bool,
    entries: &std::collections::BTreeMap<String, TokenTotals>,
    mut format_key: impl FnMut(&str) -> String,
) -> Vec<UsageRow> {
    if cleared {
        return Vec::new();
    }
    let mut rows: Vec<UsageRow> = entries
        .iter()
        .filter(|(_, totals)| !totals.is_empty())
        .map(|(key, totals)| UsageRow {
            label: format_key(key),
            totals: Some(*totals),
            show_zero: false,
            detail: None,
        })
        .collect();
    rows.sort_by(|left, right| {
        let left_total = left.totals.map_or(0, |t| t.total);
        let right_total = right.totals.map_or(0, |t| t.total);
        right_total
            .cmp(&left_total)
            .then_with(|| left.label.cmp(&right.label))
            .then_with(|| left.detail.cmp(&right.detail))
    });
    rows
}

fn clear_statistics_button(
    ui: &mut Ui,
    palette: Palette,
    staged_clear: &mut bool,
    has_usage: bool,
    repository_scope: bool,
) {
    let enabled = has_usage && !*staged_clear;
    let icon_color = if enabled { palette.text } else { palette.muted };
    let help = if repository_scope {
        "Clear session and saved token usage statistics for this repository without touching API keys."
    } else {
        "Clear session and saved token usage statistics without touching API keys."
    };
    let disabled_help = if *staged_clear {
        "Statistics will be cleared when you click OK."
    } else {
        "No token usage statistics to clear"
    };
    let clicked = ui
        .scope(|ui| {
            ui.spacing_mut().button_padding.x = 10.0;
            ui.add_enabled(
                enabled,
                Button::image_and_text(
                    icons::image(Icon::Discard, icon_color, 15.0),
                    crate::i18n::tr_msg("Clear statistics"),
                )
                .gap(6.0)
                .min_size(Vec2::new(82.0, HEADER_BUTTON_HEIGHT)),
            )
            .help_text(crate::i18n::tr_msg(help))
            .disabled_help_text(crate::i18n::tr_msg(disabled_help))
            .clicked()
        })
        .inner;
    if clicked {
        *staged_clear = true;
    }
}

fn header_text(text: impl Into<String>, palette: Palette) -> RichText {
    RichText::new(text).color(palette.text)
}

fn cell_label(ui: &mut Ui, text: RichText) {
    ui.add(Label::new(text).truncate().selectable(false));
}

fn usage_table(
    ui: &mut Ui,
    palette: Palette,
    id: &'static str,
    label_title: &str,
    rows: &[UsageRow],
) {
    let table_width = (ui.available_width() - 2.0).max(260.0);
    let num_width = ((table_width - 150.0 - COLUMN_SPACING * 4.0) / 4.0).clamp(50.0, 74.0);
    Frame::new()
        .fill(ui.visuals().text_edit_bg_color())
        .stroke((1.0, palette.border))
        .inner_margin(0)
        .show(ui, |ui| {
            ui.set_min_width(table_width);
            ui.set_max_width(table_width);
            ui.spacing_mut().item_spacing = Vec2::new(COLUMN_SPACING, 0.0);
            let header_rect =
                Rect::from_min_size(ui.cursor().min, Vec2::new(table_width, HEADER_HEIGHT));
            let mut table_clip = ui.clip_rect();
            table_clip.min.x = table_clip.min.x.max(header_rect.left());
            table_clip.max.x = table_clip.max.x.min(header_rect.right());
            ui.shrink_clip_rect(table_clip);
            ui.painter().rect_filled(header_rect, 0.0, palette.header);
            table_resize_style(ui);

            let mut separator_xs = Vec::with_capacity(4);
            TableBuilder::new(ui)
                .id_salt(id)
                .vscroll(false)
                .resizable(false)
                .striped(false)
                .sense(Sense::hover())
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::remainder().at_least(100.0))
                .columns(Column::exact(num_width), 4)
                .header(HEADER_HEIGHT, |mut header| {
                    header.col(|ui| {
                        ui.add_space(TABLE_CELL_PADDING);
                        cell_label(ui, header_text(label_title, palette));
                        separator_xs.push(ui.max_rect().right() + COLUMN_SPACING * 0.5);
                    });
                    for (index, title) in
                        ["Requests", "Input", "Output", "Total"].iter().enumerate()
                    {
                        header.col(|ui| {
                            if index < 3 {
                                separator_xs.push(ui.max_rect().right() + COLUMN_SPACING * 0.5);
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.add_space(TABLE_CELL_PADDING);
                                cell_label(ui, header_text(crate::i18n::tr_msg(title), palette));
                            });
                        });
                    }
                })
                .body(|mut body| {
                    for entry in rows {
                        body.row(ROW_HEIGHT, |mut row| {
                            let values = format_row_values(entry.totals, entry.show_zero);
                            let has_values = entry.totals.is_some_and(|totals| !totals.is_empty());
                            let color = if has_values {
                                palette.text
                            } else {
                                palette.muted
                            };
                            row.col(|ui| {
                                ui.add_space(TABLE_CELL_PADDING);
                                cell_label(ui, RichText::new(&entry.label).color(palette.text));
                            });
                            for (index, value) in values.into_iter().enumerate() {
                                row.col(|ui| {
                                    let mut text = RichText::new(value).color(color);
                                    if index == 3 && has_values {
                                        text = text.family(semibold_family());
                                    }
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.add_space(TABLE_CELL_PADDING);
                                        cell_label(ui, text);
                                    });
                                });
                            }
                            if let Some(tip) = row_tooltip(entry.totals, entry.detail.as_deref()) {
                                row.response().help_text(tip);
                            }
                        });
                    }
                });

            crate::ui::header_separator(ui, header_rect, palette);
            for x in separator_xs {
                table_header_divider(ui, x, header_rect, palette);
            }
        });
}

fn format_row_values(totals: Option<TokenTotals>, show_zero: bool) -> [String; 4] {
    match totals {
        Some(totals) if !totals.is_empty() => [
            format_token_count_u64(totals.requests),
            format_token_count_u64(totals.input),
            format_token_count_u64(totals.output),
            format_token_count_u64(totals.total),
        ],
        Some(_) if show_zero => ["0".into(), "0".into(), "0".into(), "0".into()],
        _ => ["—".into(), "—".into(), "—".into(), "—".into()],
    }
}

fn row_tooltip(totals: Option<TokenTotals>, detail: Option<&str>) -> Option<String> {
    let mut parts: Vec<String> = detail.map(str::to_owned).into_iter().collect();
    if let Some(totals) = totals.filter(|totals| !totals.is_empty()) {
        for (template, value) in [
            ("Requests: %{count}", totals.requests),
            ("Input: %{count} tokens", totals.input),
            ("Output: %{count} tokens", totals.output),
            ("Total: %{count} tokens", totals.total),
        ] {
            let count = value.to_string();
            parts.push(crate::i18n::tr_args(template, &[("count", count.as_str())]));
        }
    }
    (!parts.is_empty()).then(|| parts.join("\n"))
}
