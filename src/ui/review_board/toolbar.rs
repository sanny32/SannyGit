use super::{filter_label, BoardAction};
use crate::{
    app::SannyGitApp,
    i18n,
    review::PrStateFilter,
    theme::Palette,
    ui::controls::{
        icons::{self, Icon},
        tooltips::TooltipResponse,
    },
};
use eframe::egui::{Align, Frame, Label, Layout, Margin, Panel, RichText, Stroke, TextStyle, Ui};

pub(super) fn show(ui: &mut Ui, app: &mut SannyGitApp, palette: Palette, action: &mut BoardAction) {
    let modern = app.settings.interface_style == crate::theme::InterfaceStyle::Modern;
    let toolbar_height = if modern { 68.0 } else { 56.0 };

    Panel::top("review_board.toolbar")
        .exact_size(toolbar_height)
        .frame(Frame::new().fill(palette.header).inner_margin(Margin::ZERO))
        .show(ui, |ui| {
            let panel_rect = ui.max_rect();
            Frame::new()
                .inner_margin(Margin::symmetric(10, 4))
                .show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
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
                        let tool_btn = |ui: &mut Ui,
                                        icon: Icon,
                                        caption: String,
                                        enabled: bool,
                                        selected: bool| {
                            let w =
                                crate::ui::toolbar::action_button_width(ui, &caption, font_size);
                            crate::ui::toolbar::toolbar_button(
                                ui,
                                (&caption, font_size, Some(caption.clone())),
                                enabled,
                                palette,
                                w,
                                selected,
                                |ui, rect, color| {
                                    icons::image(icon, color, rect.width()).paint_at(ui, rect);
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
                        if tool_btn(ui, Icon::Plus, cap("review.create"), true, false) {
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
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if let Some(target) = &board.target {
                                ui.hyperlink_to(
                                    format!("{}/{}", target.owner, target.repo),
                                    target.web_url(),
                                );
                                ui.add(icons::image(
                                    Icon::for_provider(target.provider),
                                    palette.text,
                                    15.0,
                                ))
                                .help_text(target.provider_name());
                            }
                            if let Some(status) = &board.status_message {
                                ui.add_space(6.0);
                                ui.add(
                                    Label::new(RichText::new(status).color(palette.muted))
                                        .truncate()
                                        .show_tooltip_when_elided(true),
                                );
                            }
                        });
                    });
                });
            ui.painter().hline(
                panel_rect.left()..=panel_rect.right(),
                panel_rect.bottom() - 0.5,
                Stroke::new(1.0, palette.border),
            );
        });
}
