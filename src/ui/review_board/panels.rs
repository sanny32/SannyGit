use super::{filter_label, merge_method_label, BoardAction, ROW_HEIGHT};
use crate::{
    app::{review_board::ReviewBoardWindow, SannyGitApp},
    i18n,
    review::{MergeMethod, PrStateFilter},
    theme::Palette,
    ui::controls::icons::Icon,
};
use eframe::egui::{
    self, Align, CentralPanel, ComboBox, Frame, Label, Layout, Margin, Panel, RichText, ScrollArea,
    Sense, Sides, TextStyle, Ui,
};

const COL_NUMBER_WIDTH: f32 = 56.0;
const COL_AUTHOR_WIDTH: f32 = 120.0;
const COL_BRANCH_WIDTH: f32 = 200.0;
const COL_SPACING: f32 = 8.0;

pub(super) fn toolbar(
    ui: &mut Ui,
    app: &mut SannyGitApp,
    palette: Palette,
    action: &mut BoardAction,
) {
    let modern = app.settings.interface_style == crate::theme::InterfaceStyle::Modern;
    let toolbar_height = if modern { 68.0 } else { 56.0 };

    Panel::top("review_board.toolbar")
        .exact_size(toolbar_height)
        .frame(
            Frame::new()
                .fill(palette.header)
                .inner_margin(Margin::symmetric(8, 4)),
        )
        .show(ui, |ui| {
            let Some(board) = app.dialogs.review_board.as_mut() else {
                return;
            };
            ui.horizontal_centered(|ui| {
                if modern {
                    crate::ui::toolbar::brand(ui, palette);
                    ui.add_space(12.0);
                }
                let font_size = TextStyle::Body.resolve(ui.style()).size;
                let cap = |key| i18n::tr_key(key).trim_end_matches('…').to_owned();
                let tool_btn =
                    |ui: &mut Ui, icon: Icon, caption: String, enabled: bool, selected: bool| {
                        let w = crate::ui::toolbar::action_button_width(ui, &caption, font_size);
                        crate::ui::toolbar::toolbar_button(
                            ui,
                            (&caption, font_size, Some(caption.clone())),
                            enabled,
                            palette,
                            w,
                            selected,
                            |ui, rect, color| {
                                crate::ui::controls::icons::image(icon, color, rect.width())
                                    .paint_at(ui, rect);
                            },
                        )
                        .clicked()
                    };
                if tool_btn(
                    ui,
                    Icon::Fetch,
                    cap("review.refresh"),
                    !board.loading_list(),
                    false,
                ) {
                    *action = BoardAction::Reload;
                }
                if tool_btn(ui, Icon::GitPullRequest, cap("review.create"), true, false) {
                    *action = BoardAction::CreatePr;
                }
                if tool_btn(ui, Icon::Settings, cap("review.configure"), true, false) {
                    *action = BoardAction::Configure;
                }
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);
                for (state, icon) in [
                    (PrStateFilter::Open, Icon::GitPullRequest),
                    (PrStateFilter::Closed, Icon::GitPullRequestClosed),
                    (PrStateFilter::All, Icon::List),
                ] {
                    if tool_btn(ui, icon, filter_label(state), true, board.filter == state)
                        && board.filter != state
                    {
                        board.filter = state;
                        *action = BoardAction::Reload;
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if let Some(target) = &board.target {
                        ui.add(
                            Label::new(
                                RichText::new(format!("{}/{}", target.owner, target.repo))
                                    .color(palette.muted),
                            )
                            .truncate()
                            .show_tooltip_when_elided(true),
                        );
                        ui.add(
                            Label::new(
                                RichText::new(target.provider_name())
                                    .strong()
                                    .color(palette.accent),
                            )
                            .truncate()
                            .show_tooltip_when_elided(true),
                        );
                    }
                    if let Some(status) = &board.status_message {
                        ui.add(
                            Label::new(RichText::new(status).color(palette.muted))
                                .truncate()
                                .show_tooltip_when_elided(true),
                        );
                    }
                });
            });
        });
}

pub(super) fn pr_list(ui: &mut Ui, app: &SannyGitApp, palette: Palette, action: &mut BoardAction) {
    Panel::top("review_board.list")
        .resizable(true)
        .default_size(200.0)
        .size_range(120.0..=380.0)
        .frame(
            Frame::new()
                .fill(palette.panel)
                .stroke((1.0, palette.border))
                .inner_margin(Margin::ZERO),
        )
        .show(ui, |ui| {
            let Some(board) = app.dialogs.review_board.as_ref() else {
                return;
            };
            if board.loading_list() && board.pulls.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new(i18n::tr_key("review.loading_prs")).color(palette.muted),
                    );
                });
                return;
            }
            if let Some(target) = &board.target {
                if !target.supports_integrated_api() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(((ui.available_height() - 56.0) / 2.0).max(8.0));
                        ui.label(
                            RichText::new(i18n::tr_key("review.api_browser_only"))
                                .color(palette.muted),
                        );
                        ui.add_space(6.0);
                        if ui.button(i18n::tr_key("review.open_browser")).clicked() {
                            *action = BoardAction::OpenUrl(target.web_url());
                        }
                    });
                    return;
                }
            }
            if board.pulls.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.label(RichText::new(i18n::tr_key("review.no_prs")).color(palette.muted));
                });
                return;
            }
            let mono = TextStyle::Monospace.resolve(ui.style());
            ScrollArea::vertical()
                .id_salt("review_board.prs.scroll")
                .auto_shrink([false, false])
                .show_rows(ui, ROW_HEIGHT, board.pulls.len(), |ui, range| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for idx in range {
                        pr_list_row(ui, board, idx, &mono, palette, action);
                    }
                });
        });
}

fn pr_list_row(
    ui: &mut Ui,
    board: &ReviewBoardWindow,
    idx: usize,
    mono: &egui::FontId,
    palette: Palette,
    action: &mut BoardAction,
) {
    let pr = &board.pulls[idx];
    let selected = board.selected == Some(idx);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    let bg = if selected {
        palette.selection
    } else if response.hovered() {
        palette.hover
    } else if idx % 2 == 1 {
        palette.panel_alt
    } else {
        palette.panel
    };
    ui.painter().rect_filled(rect, 0.0, bg);
    let inner_rect = rect.shrink2(egui::vec2(8.0, 0.0));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.spacing_mut().item_spacing.x = COL_SPACING;
    list_cell(
        &mut child,
        COL_NUMBER_WIDTH,
        RichText::new(format!("#{}", pr.number))
            .font(mono.clone())
            .color(palette.accent),
    );
    list_cell(
        &mut child,
        COL_AUTHOR_WIDTH,
        RichText::new(&pr.author).color(palette.muted),
    );
    list_cell(
        &mut child,
        COL_BRANCH_WIDTH,
        RichText::new(format!("{} → {}", pr.head_branch, pr.base_branch)).color(palette.muted),
    );
    let title_width = child.available_width().max(0.0);
    let label = if pr.draft {
        format!("[Draft] {}", pr.title)
    } else {
        pr.title.clone()
    };
    list_cell(
        &mut child,
        title_width,
        RichText::new(label).color(palette.text),
    );
    if response.clicked() {
        *action = BoardAction::Select(idx);
    }
}

fn list_cell(ui: &mut Ui, width: f32, text: RichText) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, ROW_HEIGHT),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_max_width(width);
            ui.add(
                Label::new(text)
                    .truncate()
                    .show_tooltip_when_elided(true)
                    .selectable(false),
            );
        },
    );
}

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

            Panel::top("review_board.detail_header")
                .frame(
                    Frame::new()
                        .fill(palette.header)
                        .stroke((1.0, palette.border))
                        .inner_margin(Margin::symmetric(10, 6)),
                )
                .show(ui, |ui| {
                    Sides::new().shrink_left().show(
                        ui,
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.label(
                                RichText::new(format!("#{}", pr.number))
                                    .monospace()
                                    .strong()
                                    .color(palette.accent),
                            );
                            ui.add(
                                Label::new(RichText::new(&pr.title).strong().color(palette.text))
                                    .truncate()
                                    .show_tooltip_when_elided(true),
                            );
                        },
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if ui.button(i18n::tr_key("review.open_browser")).clicked() {
                                *action = BoardAction::OpenUrl(pr.html_url.clone());
                            }
                            let can_merge = board.has_token
                                && !board.running_action()
                                && pr.state != "closed"
                                && pr.state != "merged";
                            if ui
                                .add_enabled(
                                    can_merge,
                                    crate::ui::controls::dialog_style::primary(
                                        "review.merge_pr",
                                        palette,
                                    ),
                                )
                                .clicked()
                            {
                                *action = BoardAction::Merge;
                            }
                            ComboBox::from_id_salt("review_board.merge_method")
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
                        },
                    );
                });

            Panel::bottom("review_board.comment_composer")
                .frame(
                    Frame::new()
                        .fill(palette.header)
                        .stroke((1.0, palette.border))
                        .inner_margin(Margin::symmetric(10, 6)),
                )
                .show(ui, |ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let enabled = board.has_token && !board.running_action();
                        if ui
                            .add_enabled(
                                enabled && !board.comment_draft.trim().is_empty(),
                                egui::Button::new(i18n::tr_key("review.post_comment")),
                            )
                            .clicked()
                        {
                            *action = BoardAction::PostComment;
                        }
                        ui.add_enabled(
                            enabled,
                            crate::ui::controls::singleline(&mut board.comment_draft)
                                .id_salt("review_board.comment_input")
                                .desired_width(ui.available_width().max(80.0))
                                .hint_text(i18n::tr_key(if board.has_token {
                                    "review.comment_placeholder"
                                } else {
                                    "review.token_required"
                                })),
                        );
                    });
                });

            CentralPanel::default()
                .frame(Frame::new().fill(palette.panel).inner_margin(Margin::ZERO))
                .show(ui, |ui| {
                    ScrollArea::vertical()
                        .id_salt("review_board.body_and_comments")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            Frame::new().inner_margin(Margin::same(10)).show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.spacing_mut().item_spacing.y = 8.0;
                                if !pr.body.trim().is_empty() {
                                    ui.add(
                                        Label::new(RichText::new(&pr.body).color(palette.text))
                                            .wrap(),
                                    );
                                    ui.separator();
                                }
                                if board.loading_comments() {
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
                                            .stroke((1.0, palette.border))
                                            .corner_radius(4)
                                            .inner_margin(Margin::same(8))
                                            .show(ui, |ui| {
                                                ui.set_min_width(ui.available_width());
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.label(
                                                        RichText::new(&comment.author)
                                                            .strong()
                                                            .color(palette.text),
                                                    );
                                                    ui.label(
                                                        RichText::new(&comment.created_at)
                                                            .color(palette.muted),
                                                    );
                                                });
                                                ui.add(
                                                    Label::new(
                                                        RichText::new(&comment.body)
                                                            .color(palette.text),
                                                    )
                                                    .wrap(),
                                                );
                                            });
                                    }
                                }
                            });
                        });
                });
        });
}
