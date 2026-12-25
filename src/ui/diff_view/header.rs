use super::render::file_name;
use crate::{
    app::SannyGitApp,
    conflict::Action,
    ui::controls::{
        icons::{self, Icon},
        menu_rows,
        tooltips::TooltipResponse,
    },
};
use eframe::egui::{Align, Button, Label, Layout, RichText, TextWrapMode, Ui, Vec2};
pub(super) fn display_menu(ui: &mut Ui, app: &mut SannyGitApp) {
    icons::menu(ui, Icon::List, "Display", |ui| {
        ui.set_min_width(180.0);
        menu_rows::metrics(ui);
        let ignore = app.settings.preferences.diff_ignore_whitespace;
        let ignore_label = crate::i18n::tr_msg("Ignore whitespace");
        let ignore_help = crate::i18n::tr_msg(
            "Hide changes that only add or remove whitespace. Line edits stay disabled while this is on.",
        );
        if menu_rows::row(ui, &ignore_label, true, ignore, None)
            .help_text(&ignore_help)
            .clicked()
        {
            app.settings.preferences.diff_ignore_whitespace = !ignore;
            app.reload_selected_diff();
        }
        let endings = app.settings.preferences.diff_show_line_endings;
        if menu_rows::row(
            ui,
            &crate::i18n::tr_msg("Show line endings"),
            true,
            endings,
            None,
        )
        .clicked()
        {
            app.settings.preferences.diff_show_line_endings = !endings;
        }
        menu_rows::separator(ui);
        let compact = app.settings.preferences.diff_compact;
        if menu_rows::row(ui, &crate::i18n::tr_msg("Compact"), true, compact, None).clicked() {
            app.settings.preferences.diff_compact = !compact;
        }
        let side_by_side = app.settings.preferences.diff_side_by_side;
        for (value, label) in [(false, "Unified"), (true, "Side by Side")] {
            if menu_rows::row(
                ui,
                &crate::i18n::tr_msg(label),
                true,
                side_by_side == value,
                None,
            )
            .clicked()
            {
                app.settings.preferences.diff_side_by_side = value;
            }
        }
    });
}

pub(super) fn ignore_whitespace(ui: &mut Ui, app: &mut SannyGitApp) {
    if ui
        .checkbox(
            &mut app.settings.preferences.diff_ignore_whitespace,
            crate::i18n::tr_msg("Ignore whitespace"),
        )
        .help_text(crate::i18n::tr_msg(
            "Hide changes that only add or remove whitespace. Line edits stay disabled while this is on.",
        ))
        .changed()
    {
        app.reload_selected_diff();
    }
}

pub(super) fn conflict_bar(ui: &mut Ui, app: &mut SannyGitApp, index: usize) {
    let palette = app.palette();
    let state = app.workspace.changes[index].conflict_status.map_or_else(
        || crate::i18n::tr_msg("Conflicted"),
        |status| crate::i18n::tr_args("Conflicted (%{status})", &[("status", status)]),
    );
    let compact = ui.available_width() < 570.0;
    let secondary = [Action::Ours, Action::Theirs, Action::Recreate];
    let mut requested = None;
    let mut stage = false;
    let stage_enabled = app.staging_allowed(index, true);
    let conflict_button = |ui: &mut Ui, action: Action| {
        ui.add_enabled(
            app.can_open_conflict(index, action),
            Button::new(crate::i18n::tr_msg(action.label())),
        )
        .help_text(crate::i18n::tr_msg(action.description()))
        .disabled_help_text(crate::i18n::tr_msg(
            "Select a single file and wait for the working tree to be current",
        ))
        .clicked()
    };
    crate::ui::header(
        ui,
        30.0,
        crate::theme::Palette {
            header: palette.warning_background,
            panel_radius: 0,
            ..palette
        },
        |ui| {
            ui.spacing_mut().interact_size.y = 22.0;
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                stage = ui
                    .add_enabled(stage_enabled, Button::new(crate::i18n::tr_msg("Stage")))
                    .help_text(crate::i18n::tr_msg("Stage the working copy after resolving the conflict"))
                    .disabled_help_text(crate::i18n::tr_msg(if app.workspace.merging {
                        "Wait for the current operation or refresh the working tree"
                    } else {
                        "Direct staging of conflicts is available during a merge. Use Conflict Solver to stage a resolution."
                    }))
                    .clicked();
                if compact {
                    ui.menu_button(crate::i18n::tr_msg("Resolve"), |ui| {
                        menu_rows::metrics(ui);
                        for action in secondary {
                            let enabled = app.can_open_conflict(index, action);
                            let label = crate::i18n::tr_msg(action.label());
                            let help = crate::i18n::tr_msg(action.description());
                            let blocked = crate::i18n::tr_msg(
                                "Select a single file and wait for the working tree to be current",
                            );
                            if menu_rows::row(ui, &label, enabled, false, None)
                                .help_text(&help)
                                .disabled_help_text(&blocked)
                                .clicked()
                            {
                                requested = Some(action);
                                ui.close();
                            }
                        }
                    });
                } else {
                    for action in secondary.into_iter().rev() {
                        if conflict_button(ui, action) {
                            requested = Some(action);
                        }
                    }
                }
                if conflict_button(ui, Action::Edit) {
                    requested = Some(Action::Edit);
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    icons::paint(ui, Icon::Warning, palette.warning, 16.0);
                    ui.add(Label::new(&state).truncate().show_tooltip_when_elided(false))
                        .help_text(&state);
                });
            });
        },
    );
    if let Some(action) = requested {
        app.open_conflict(index, action);
    } else if stage {
        app.set_staged(index, true);
    }
}

pub(super) fn line_action(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    tooltip: &str,
    reason: &Option<Option<String>>,
) -> bool {
    let enabled = reason.as_ref().is_some_and(Option::is_none);
    let response = ui
        .add_enabled_ui(enabled, |ui| {
            ui.add(
                Button::image_and_text(icons::image(icon, ui.visuals().text_color(), 14.0), label)
                    .gap(4.0)
                    .frame(true)
                    .frame_when_inactive(false)
                    .wrap_mode(TextWrapMode::Extend),
            )
        })
        .inner;
    response.widget_info(|| {
        eframe::egui::WidgetInfo::labeled(eframe::egui::Role::Button, enabled, label)
    });
    if let Some(help) = reason.as_ref().and_then(|reason| reason.as_deref()) {
        response.disabled_help_text(help).clicked()
    } else {
        response.help_text(tooltip).clicked()
    }
}

#[derive(Default)]
pub(super) struct FileHeaderAction {
    pub(super) close: bool,
    pub(super) external_diff: bool,
    pub(super) external_merge: bool,
    pub(super) explain_diff: bool,
}

fn labeled_icon_button<'a>(icon: Icon, label: &'a str, color: eframe::egui::Color32) -> Button<'a> {
    let glyph = icons::image(icon, color, 14.0);
    // The external-link mark follows the label. Other glyphs stay leading action icons.
    if icon == Icon::ExternalLink {
        Button::new((label, glyph))
    } else {
        Button::image_and_text(glyph, label)
    }
}

fn header_tool_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    tooltip: &str,
    reason: Option<&str>,
) -> bool {
    let label = crate::i18n::tr_msg(label);
    let enabled = reason.is_none();
    let response = ui
        .add_enabled_ui(enabled, |ui| {
            ui.add(
                labeled_icon_button(icon, label.as_str(), ui.visuals().text_color())
                    .gap(4.0)
                    .frame(true)
                    .frame_when_inactive(false)
                    .min_size(Vec2::new(0.0, icons::BUTTON_SIZE))
                    .wrap_mode(TextWrapMode::Extend),
            )
        })
        .inner;
    response.widget_info(|| {
        eframe::egui::WidgetInfo::labeled(eframe::egui::Role::Button, enabled, label.clone())
    });
    if let Some(help) = reason {
        response
            .disabled_help_text(crate::i18n::tr_msg(help))
            .clicked()
    } else {
        response.help_text(crate::i18n::tr_msg(tooltip)).clicked()
    }
}

pub(super) fn file_header(
    ui: &mut Ui,
    path: &str,
    palette: crate::theme::Palette,
    external_diff_reason: Option<Option<&str>>,
    external_merge_reason: Option<Option<&str>>,
    explain_diff_reason: Option<Option<&str>>,
) -> FileHeaderAction {
    let mut action = FileHeaderAction::default();
    crate::ui::panel_header(ui, crate::ui::WORKSPACE_HEADER_HEIGHT, palette, |ui| {
        ui.spacing_mut().interact_size.y = 20.0;
        ui.scope_builder(
            eframe::egui::UiBuilder::new()
                .layout(Layout::right_to_left(Align::Center))
                .sense(eframe::egui::Sense::empty()),
            |ui| {
                if let Some(merge_reason) = external_merge_reason {
                    action.external_merge = header_tool_button(
                        ui,
                        Icon::ExternalLink,
                        "External Merge",
                        "Resolve this conflict using the configured external merge tool",
                        merge_reason,
                    );
                }
                if let Some(diff_reason) = external_diff_reason {
                    action.external_diff = header_tool_button(
                        ui,
                        Icon::ExternalLink,
                        "External Diff",
                        "Compare this file using the configured external diff tool",
                        diff_reason,
                    );
                }
                if let Some(explain_reason) = explain_diff_reason {
                    action.explain_diff = header_tool_button(
                        ui,
                        Icon::Sparkles,
                        "AI Explain",
                        "Explain this diff using AI",
                        explain_reason,
                    );
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let title = ui
                        .label(
                            RichText::new(crate::i18n::tr_msg("Changes"))
                                .family(crate::theme::semibold_family()),
                        )
                        .rect;
                    ui.add_space(8.0);
                    let font = eframe::egui::TextStyle::Body.resolve(ui.style());
                    let text =
                        ui.painter()
                            .layout_no_wrap(file_name(path).to_owned(), font, palette.text);
                    let width = (text.size().x + 64.0).min(ui.available_width()).max(64.0);
                    let (rect, response) = ui
                        .allocate_exact_size(Vec2::new(width, 26.0), eframe::egui::Sense::hover());
                    ui.painter().rect(
                        rect,
                        4,
                        palette.panel,
                        (1.0, palette.border),
                        eframe::egui::StrokeKind::Inside,
                    );
                    response.help_text(path);
                    icons::image(Icon::for_file(path), palette.accent, 14.0).paint_at(
                        ui,
                        eframe::egui::Rect::from_center_size(
                            eframe::egui::pos2(rect.left() + 13.0, rect.center().y),
                            Vec2::splat(14.0),
                        ),
                    );
                    let close_rect = eframe::egui::Rect::from_min_max(
                        eframe::egui::pos2(rect.right() - 27.0, rect.top() + 1.0),
                        eframe::egui::pos2(rect.right() - 1.0, rect.bottom() - 1.0),
                    );
                    let close_response = ui.interact(
                        close_rect,
                        ui.scope_id().with("diff.close"),
                        eframe::egui::Sense::click(),
                    );
                    close_response.widget_info(|| {
                        eframe::egui::WidgetInfo::labeled(
                            eframe::egui::Role::Button,
                            true,
                            "Close diff",
                        )
                    });
                    if close_response.hovered() {
                        ui.painter().rect_filled(close_rect, 3, palette.hover);
                    }
                    icons::image(Icon::Close, palette.text, 16.0).paint_at(
                        ui,
                        eframe::egui::Rect::from_center_size(
                            close_rect.center(),
                            Vec2::splat(16.0),
                        ),
                    );
                    action.close = close_response
                        .help_text(crate::i18n::tr_msg("Close diff"))
                        .clicked();
                    let text_rect = eframe::egui::Rect::from_min_max(
                        eframe::egui::pos2(rect.left() + 24.0, rect.top() + 1.0),
                        eframe::egui::pos2(close_rect.left() - 4.0, rect.bottom() - 1.0),
                    );
                    ui.painter()
                        .with_clip_rect(ui.clip_rect().intersect(text_rect))
                        .galley(
                            eframe::egui::pos2(
                                text_rect.left(),
                                rect.center().y - text.size().y / 2.0,
                            ),
                            text,
                            palette.text,
                        );
                    title
                })
                .inner
            },
        )
        .inner
    });
    action
}
