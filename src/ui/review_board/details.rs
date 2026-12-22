use super::{
    badges::{self, PrVisualState},
    markdown, merge_method_label, BoardAction,
};
use crate::{
    app::{review_board::ReviewBoardWindow, SannyGitApp},
    i18n,
    review::{MergeMethod, PullRequest},
    theme::Palette,
    ui::controls::{
        dialog_style,
        icons::{self, Icon},
        tooltips::TooltipResponse,
    },
};
use eframe::egui::{
    self, Align, CentralPanel, ComboBox, CornerRadius, Frame, Key, Label, Layout, Margin,
    Modifiers, Panel, RichText, ScrollArea, Sides, Stroke, TextEdit, TextStyle, Ui,
};

pub(super) fn pr_details(
    ui: &mut Ui,
    app: &mut SannyGitApp,
    palette: Palette,
    action: &mut BoardAction,
) {
    CentralPanel::default()
        .frame(Frame::new().fill(palette.panel).inner_margin(Margin::ZERO))
        .show(ui, |ui| {
            let Some(board) = app.dialogs.review_board.as_mut() else {
                return;
            };
            let Some(pr) = board.selected.and_then(|idx| board.pulls.get(idx)).cloned() else {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new(i18n::tr_key("review.select_pr_hint")).color(palette.muted),
                    );
                });
                return;
            };

            detail_header(ui, board, &pr, palette, action);
            comment_composer(ui, board, palette, action);
            body_and_comments(ui, board, &pr, palette);
        });
}

fn detail_header(
    ui: &mut Ui,
    board: &mut ReviewBoardWindow,
    pr: &PullRequest,
    palette: Palette,
    action: &mut BoardAction,
) {
    let body_size = TextStyle::Body.resolve(ui.style()).size;
    Panel::top("review_board.detail_header")
        .frame(Frame::new().fill(palette.header).inner_margin(Margin::ZERO))
        .show(ui, |ui| {
            let panel_rect = ui.max_rect();
            Frame::new()
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    Sides::new().shrink_left().show(
                        ui,
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.label(
                                RichText::new(format!("#{}", pr.number))
                                    .monospace()
                                    .size(body_size + 1.0)
                                    .strong()
                                    .color(palette.accent),
                            );
                            ui.add(
                                Label::new(
                                    RichText::new(&pr.title)
                                        .size(body_size + 1.0)
                                        .strong()
                                        .color(palette.text),
                                )
                                .truncate()
                                .show_tooltip_when_elided(true),
                            );
                        },
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            let open_btn = egui::Button::image_and_text(
                                icons::image(Icon::ExternalLink, palette.text, 13.0),
                                i18n::tr_key("review.open_browser"),
                            );
                            if ui.add(open_btn).clicked() {
                                *action = BoardAction::OpenUrl(pr.html_url.clone());
                            }

                            let visual_state = PrVisualState::from_pr(pr);
                            if visual_state.is_mergeable_state() {
                                let can_merge = board.has_token && !board.running_action();
                                let disabled_reason = if board.running_action() {
                                    Some(i18n::tr_key("review.merge_busy"))
                                } else if !board.has_token {
                                    Some(i18n::tr_key("review.merge_requires_token"))
                                } else {
                                    None
                                };
                                let merge_resp = ui.add_enabled(
                                    can_merge,
                                    dialog_style::primary("review.merge_pr", palette),
                                );
                                if merge_resp.clicked() {
                                    *action = BoardAction::Merge;
                                }
                                if let Some(reason) = &disabled_reason {
                                    merge_resp.on_disabled_hover_text(reason);
                                }
                                ui.add_enabled_ui(can_merge, |ui| {
                                    let combo = ComboBox::from_id_salt("review_board.merge_method")
                                        .selected_text(merge_method_label(board.merge_method))
                                        .show_ui(ui, |ui| {
                                            for m in [
                                                MergeMethod::Merge,
                                                MergeMethod::Squash,
                                                MergeMethod::Rebase,
                                            ] {
                                                ui.selectable_value(
                                                    &mut board.merge_method,
                                                    m,
                                                    merge_method_label(m),
                                                );
                                            }
                                        });
                                    if let Some(reason) = &disabled_reason {
                                        combo.response.on_disabled_hover_text(reason);
                                    }
                                });
                            }
                        },
                    );

                    // Metadata line: status badge · author · head → base · updated
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        badges::state_badge(ui, pr, palette);
                        ui.label(RichText::new(&pr.author).strong().color(palette.text));
                        ui.label(RichText::new("·").color(palette.muted));
                        badges::branch_chip(ui, &pr.head_branch, palette, 220.0);
                        ui.label(RichText::new("→").color(palette.muted));
                        badges::branch_chip(ui, &pr.base_branch, palette, 160.0);
                        if !pr.updated_at.trim().is_empty() {
                            let (short_ts, full_ts) = markdown::format_timestamp(&pr.updated_at);
                            ui.label(RichText::new("·").color(palette.muted));
                            let ts_label = ui.label(
                                RichText::new(format!(
                                    "{}: {}",
                                    i18n::tr_key("review.col_updated"),
                                    full_ts.as_deref().unwrap_or(&short_ts)
                                ))
                                .small()
                                .color(palette.muted),
                            );
                            if let Some(full) = full_ts {
                                ts_label.help_text(full);
                            }
                        }
                    });
                });

            let rect = ui.min_rect().union(panel_rect);
            ui.painter().hline(
                rect.left()..=rect.right(),
                rect.bottom() - 0.5,
                Stroke::new(1.0, palette.border),
            );
        });
}

fn comment_composer(
    ui: &mut Ui,
    board: &mut ReviewBoardWindow,
    palette: Palette,
    action: &mut BoardAction,
) {
    Panel::bottom("review_board.comment_composer")
        .min_size(0.0)
        .frame(Frame::new().fill(palette.header).inner_margin(Margin::ZERO))
        .show(ui, |ui| {
            let panel_rect = ui.max_rect();
            ui.painter().hline(
                panel_rect.left()..=panel_rect.right(),
                panel_rect.top() + 0.5,
                Stroke::new(1.0, palette.border),
            );

            Frame::new()
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    if !board.has_token {
                        Sides::new().shrink_left().show(
                            ui,
                            |ui| {
                                ui.add(
                                    Label::new(
                                        RichText::new(i18n::tr_key("review.token_required"))
                                            .color(palette.muted),
                                    )
                                    .truncate()
                                    .show_tooltip_when_elided(true),
                                );
                            },
                            |ui| {
                                if ui.button(i18n::tr_key("review.configure")).clicked() {
                                    *action = BoardAction::Configure;
                                }
                            },
                        );
                        return;
                    }

                    let enabled = !board.running_action();
                    let can_post = enabled && !board.comment_draft.trim().is_empty();
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        if ui
                            .add_enabled(
                                can_post,
                                dialog_style::primary("review.post_comment", palette),
                            )
                            .clicked()
                        {
                            *action = BoardAction::PostComment;
                        }
                        let edit_width = ui.available_width().max(120.0);
                        let long_draft = board.comment_draft.lines().count() > 5;
                        let edit = TextEdit::multiline(&mut board.comment_draft)
                            .id_salt("review_board.comment_input")
                            .desired_rows(1)
                            .margin(Margin::symmetric(5, 2))
                            .min_size(egui::vec2(edit_width, crate::theme::CONTROL_HEIGHT))
                            .align(egui::Align2::LEFT_CENTER)
                            .desired_width(edit_width)
                            .hint_text(i18n::tr_key("review.comment_hint_submit"));
                        let resp = if long_draft {
                            ScrollArea::vertical()
                                .id_salt("review_board.comment_scroll")
                                .min_scrolled_height(0.0)
                                .max_height(140.0)
                                .auto_shrink([false, true])
                                .show(ui, |ui| ui.add_enabled(enabled, edit))
                                .inner
                        } else {
                            ui.add_enabled(enabled, edit)
                        };
                        if resp.has_focus()
                            && can_post
                            && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter))
                        {
                            *action = BoardAction::PostComment;
                        }
                    });
                });
        });
}

fn body_and_comments(ui: &mut Ui, board: &ReviewBoardWindow, pr: &PullRequest, palette: Palette) {
    CentralPanel::default()
        .frame(Frame::new().fill(palette.panel).inner_margin(Margin::ZERO))
        .show(ui, |ui| {
            ScrollArea::vertical()
                .id_salt("review_board.body_and_comments")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    Frame::new()
                        .inner_margin(Margin::symmetric(14, 12))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.spacing_mut().item_spacing.y = 12.0;

                            // PR Description Card
                            Frame::new()
                                .fill(palette.panel_alt)
                                .stroke(Stroke::new(1.0, palette.border))
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(Margin::same(12))
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.spacing_mut().item_spacing.y = 6.0;
                                    ui.label(
                                        RichText::new(i18n::tr_key("review.description_heading"))
                                            .small()
                                            .strong()
                                            .color(palette.muted),
                                    );
                                    if pr.body.trim().is_empty() {
                                        ui.label(
                                            RichText::new(i18n::tr_key("review.no_description"))
                                                .italics()
                                                .color(palette.muted),
                                        );
                                    } else {
                                        markdown::render_markdown(ui, &pr.body, palette);
                                    }
                                });

                            // Comments Section Header
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.label(
                                    RichText::new(i18n::tr_key("review.comments_heading"))
                                        .strong()
                                        .color(palette.text),
                                );
                                badges::count_badge(
                                    ui,
                                    &format!("{}", board.comments.len()),
                                    palette,
                                );
                                if board.loading_comments() {
                                    ui.add(egui::Spinner::new().size(13.0).color(palette.accent));
                                }
                            });

                            if board.loading_comments() && board.comments.is_empty() {
                                ui.label(
                                    RichText::new(i18n::tr_key("review.loading_comments"))
                                        .color(palette.muted),
                                );
                            } else if board.comments.is_empty() {
                                ui.label(
                                    RichText::new(i18n::tr_key("review.no_comments"))
                                        .color(palette.muted),
                                );
                            } else {
                                for comment in &board.comments {
                                    Frame::new()
                                        .fill(palette.panel_alt)
                                        .stroke(Stroke::new(1.0, palette.border))
                                        .corner_radius(CornerRadius::same(6))
                                        .inner_margin(Margin::same(10))
                                        .show(ui, |ui| {
                                            ui.set_min_width(ui.available_width());
                                            ui.spacing_mut().item_spacing.y = 6.0;
                                            let (short_ts, full_ts) =
                                                markdown::format_timestamp(&comment.created_at);
                                            ui.horizontal_wrapped(|ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                ui.label(
                                                    RichText::new(&comment.author)
                                                        .strong()
                                                        .color(palette.text),
                                                );
                                                let ts = ui.label(
                                                    RichText::new(
                                                        full_ts.as_deref().unwrap_or(&short_ts),
                                                    )
                                                    .small()
                                                    .color(palette.muted),
                                                );
                                                if let Some(full) = full_ts {
                                                    ts.help_text(full);
                                                }
                                            });
                                            markdown::render_markdown(ui, &comment.body, palette);
                                        });
                                }
                            }
                        });
                });
        });
}
