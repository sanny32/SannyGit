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
        .resizable(true)
        .default_size(56.0)
        .size_range(44.0..=260.0)
        .frame(Frame::new().fill(palette.header).inner_margin(Margin::ZERO))
        .show(ui, |ui| {
            let panel_rect = ui.max_rect();
            ui.painter().hline(
                panel_rect.left()..=panel_rect.right(),
                panel_rect.top() + 0.5,
                Stroke::new(1.0, palette.border),
            );

            Frame::new()
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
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
                    let content_rect = ui.available_rect_before_wrap();
                    let content_h = content_rect.height().max(crate::theme::CONTROL_HEIGHT);
                    let post_label = i18n::tr_key("review.post_comment");
                    let btn_font = TextStyle::Button.resolve(ui.style());
                    let btn_text_w = ui
                        .painter()
                        .layout_no_wrap(post_label, btn_font, palette.on_accent)
                        .size()
                        .x;
                    let btn_w = (btn_text_w + ui.spacing().button_padding.x * 2.0 + 12.0).max(88.0);
                    let gap = 10.0;
                    let edit_w = (content_rect.width() - btn_w - gap).max(120.0);

                    let edit_rect =
                        egui::Rect::from_min_size(content_rect.min, egui::vec2(edit_w, content_h));
                    let btn_rect = egui::Rect::from_min_size(
                        egui::pos2(
                            content_rect.right() - btn_w,
                            content_rect.bottom() - crate::theme::CONTROL_HEIGHT,
                        ),
                        egui::vec2(btn_w, crate::theme::CONTROL_HEIGHT),
                    );

                    let mut edit_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(edit_rect)
                            .layout(Layout::top_down(Align::Min)),
                    );
                    let corner_radius = edit_ui.visuals().widgets.inactive.corner_radius;
                    let editor = Frame::new()
                        .fill(edit_ui.visuals().text_edit_bg_color())
                        .corner_radius(corner_radius)
                        .show(&mut edit_ui, |ui| {
                            ScrollArea::vertical()
                                .id_salt("review_board.comment_scroll")
                                .min_scrolled_height(content_h)
                                .max_height(content_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.add_enabled(
                                        enabled,
                                        TextEdit::multiline(&mut board.comment_draft)
                                            .id_salt("review_board.comment_input")
                                            .frame(
                                                Frame::NONE.inner_margin(Margin::symmetric(6, 5)),
                                            )
                                            .desired_rows(1)
                                            .desired_width(f32::INFINITY)
                                            .min_size(egui::vec2(0.0, content_h))
                                            .hint_text(i18n::tr_key("review.comment_hint_submit")),
                                    )
                                })
                                .inner
                        });
                    let border = if editor.inner.has_focus() {
                        edit_ui.visuals().widgets.hovered.bg_stroke
                    } else {
                        edit_ui.style().interact(&editor.inner).bg_stroke
                    };
                    edit_ui.painter().rect_stroke(
                        editor.response.rect,
                        corner_radius,
                        border,
                        egui::StrokeKind::Inside,
                    );
                    if editor.inner.has_focus()
                        && can_post
                        && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter))
                    {
                        *action = BoardAction::PostComment;
                    }

                    let mut btn_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(btn_rect)
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    if btn_ui
                        .add_enabled(
                            can_post,
                            dialog_style::primary("review.post_comment", palette),
                        )
                        .clicked()
                    {
                        *action = BoardAction::PostComment;
                    }
                    ui.advance_cursor_after_rect(content_rect);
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
