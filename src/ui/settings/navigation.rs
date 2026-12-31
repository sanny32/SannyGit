use super::{
    ai::{repository_ai_page, timeouts_page},
    ai_forms::{commit_context_page, repository_llm_prompt_tab},
    ai_usage::repository_ai_usage_page,
    close_after_save, close_without_saving, heading,
};
use crate::{
    app::{SannyGitApp, SettingsPage},
    theme::Palette,
    ui::controls::{
        dialog_style::{self, DialogResponse},
        icons::{self, Icon},
        selectable_row,
        tooltips::TooltipResponse,
        tree_step,
    },
};
use eframe::egui::{self, Align, Frame, Layout, Margin, Panel, ScrollArea, TextWrapMode, Ui, Vec2};

pub(super) const NAV_WIDTH: f32 = 236.0;

pub(super) fn repository_navigation(ui: &mut Ui, app: &mut SannyGitApp, palette: Palette) {
    Panel::left("repository.preferences.navigation")
        .resizable(false)
        .exact_size(NAV_WIDTH)
        .show_separator_line(false)
        .frame(Frame::new().fill(palette.dialog_body).inner_margin(Margin {
            left: 12,
            right: 0,
            top: 12,
            bottom: 12,
        }))
        .show(ui, |ui| {
            ui.take_available_space();
            let panel_size = ui.available_size();
            Frame::new()
                .fill(palette.panel)
                .stroke((1.0, palette.border))
                .show(ui, |ui| {
                    ui.set_min_size(panel_size - Vec2::splat(2.0));
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let scroll_height = ui.available_height();
                    ScrollArea::vertical()
                        .auto_shrink([false; 2])
                        .max_height(scroll_height)
                        .show(ui, |ui| {
                            section(
                                ui,
                                app,
                                SettingsPage::Llm,
                                &crate::i18n::tr_msg("AI"),
                                |ui, app| {
                                    entry(
                                        ui,
                                        app,
                                        SettingsPage::Timeouts,
                                        &crate::i18n::tr_msg("Timeouts"),
                                    );
                                    entry(
                                        ui,
                                        app,
                                        SettingsPage::CommitContext,
                                        &crate::i18n::tr_msg("Context"),
                                    );
                                    entry(
                                        ui,
                                        app,
                                        SettingsPage::CommitMessages,
                                        &crate::i18n::tr_msg("Commit messages"),
                                    );
                                    entry(
                                        ui,
                                        app,
                                        SettingsPage::AiUsage,
                                        &crate::i18n::tr_msg("Token usage"),
                                    );
                                },
                            );
                        });
                });
        });
}

pub(super) fn repository_page(ui: &mut Ui, app: &mut SannyGitApp, palette: Palette) {
    ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
    let Some(path) = app.settings.settings_window.llm_repository.clone() else {
        return;
    };
    match app.settings.settings_window.page {
        SettingsPage::Llm => repository_ai_page(ui, app, palette, &path),
        SettingsPage::Timeouts => timeouts_page(ui, app, palette, Some(&path)),
        SettingsPage::CommitMessages => {
            heading(ui, &crate::i18n::tr_msg("Commit messages"));
            ui.label(
                egui::RichText::new(crate::i18n::tr_msg(
                    "Override language and prompt instructions for AI-generated commit messages in this repository.",
                ))
                .small()
                .color(palette.muted),
            );
            ui.add_space(6.0);
            repository_llm_prompt_tab(ui, app, Some(&path), palette);
        }
        SettingsPage::CommitContext => {
            heading(ui, &crate::i18n::tr_msg("Context"));
            commit_context_page(
                ui,
                palette,
                &mut app.settings.settings_window.llm.config,
                "repository.commit_context",
            );
        }
        SettingsPage::AiUsage => repository_ai_usage_page(ui, app, palette, &path),
        _ => {}
    }
}

pub(super) fn footer(ui: &mut Ui, app: &mut SannyGitApp, palette: Palette, repository: bool) {
    Panel::bottom("preferences.footer")
        .exact_size(46.0)
        .frame(
            Frame::new()
                .fill(palette.header)
                .inner_margin(Margin::symmetric(12, 9)),
        )
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if repository {
                    if let Some(path) = app.settings.settings_window.llm_repository.clone() {
                        let enabled = repository_settings_differ_from_defaults(app, &path);
                        if ui
                            .add_enabled(
                                enabled,
                                dialog_style::button("Reset"),
                            )
                            .help_text(crate::i18n::tr_msg(
                                "Reset to defaults: discard repository overrides and use the settings from Preferences",
                            ))
                            .disabled_help_text(crate::i18n::tr_msg(
                                "This repository already uses the application defaults",
                            ))
                            .clicked()
                        {
                            reset_repository_settings_draft(app, &path);
                        }
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.set_width(ui.available_width());
                    if ui
                        .add(dialog_style::primary("OK", palette))
                        .dialog_accept()
                    {
                        match app.apply_settings() {
                            Ok(()) => close_after_save(ui.ctx(), app),
                            Err(error) => app.report_settings_error(error),
                        }
                    }
                    if ui
                        .add(dialog_style::button("Cancel"))
                        .dialog_cancel()
                    {
                        close_without_saving(ui.ctx(), app);
                    }
                });
            });
        });
}

pub(super) fn repository_settings_differ_from_defaults(app: &SannyGitApp, path: &str) -> bool {
    let window = &app.settings.settings_window;
    let global = &app.settings.llm_config;
    if window.llm_instructions.contains_key(path) {
        return true;
    }
    if let Some(draft) = window.llm_repositories.get(path) {
        let mut config = draft.config.clone();
        SannyGitApp::strip_repository_connection_mode(&mut config, global);
        if !SannyGitApp::repository_model_matches_global(&config, global) {
            return true;
        }
    }
    false
}

pub(super) fn reset_repository_settings_draft(app: &mut SannyGitApp, path: &str) {
    let window = &mut app.settings.settings_window;
    window.llm_instructions.remove(path);
    window.llm_repositories.remove(path);
    let mut config = app.settings.llm_config.clone();
    SannyGitApp::strip_repository_connection_mode(&mut config, &app.settings.llm_config);
    insert_repository_llm_draft(app, path, config);
}

pub(super) fn insert_repository_llm_draft(
    app: &mut SannyGitApp,
    path: &str,
    config: crate::llm::Config,
) {
    app.settings.settings_window.llm_repositories.insert(
        path.to_owned(),
        crate::app::LlmSettings {
            config,
            ..Default::default()
        },
    );
}

pub(super) fn navigation(ui: &mut Ui, app: &mut SannyGitApp, palette: Palette) {
    Panel::left("preferences.navigation")
        .resizable(false)
        .exact_size(NAV_WIDTH)
        .show_separator_line(false)
        .frame(Frame::new().fill(palette.dialog_body).inner_margin(Margin {
            left: 12,
            right: 0,
            top: 12,
            bottom: 12,
        }))
        .show(ui, |ui| {
            ui.take_available_space();
            let panel_size = ui.available_size();
            Frame::new()
                .fill(palette.panel)
                .stroke((1.0, palette.border))
                .show(ui, |ui| {
                    ui.set_min_size(panel_size - Vec2::splat(2.0));
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let scroll_height = ui.available_height();
                    ScrollArea::vertical()
                        .auto_shrink([false; 2])
                        .max_height(scroll_height)
                        .show(ui, |ui| {
                            section(
                                ui,
                                app,
                                SettingsPage::General,
                                &crate::i18n::tr_msg("User Interface"),
                                |ui, app| {
                                    entry(
                                        ui,
                                        app,
                                        SettingsPage::Appearance,
                                        &crate::i18n::tr_msg("Appearance"),
                                    );
                                    entry(
                                        ui,
                                        app,
                                        SettingsPage::DateTime,
                                        &crate::i18n::tr_msg("Date & Time"),
                                    );
                                    entry(
                                        ui,
                                        app,
                                        SettingsPage::Logging,
                                        &crate::i18n::tr_msg("Logging"),
                                    );
                                },
                            );
                            leaf(
                                ui,
                                app,
                                SettingsPage::KeyboardShortcuts,
                                "Keyboard Shortcuts",
                            );
                            section(
                                ui,
                                app,
                                SettingsPage::Git,
                                &crate::i18n::tr_msg("Git"),
                                |ui, app| {
                                    entry(
                                        ui,
                                        app,
                                        SettingsPage::Remote,
                                        &crate::i18n::tr_msg("Remote"),
                                    );
                                    entry(
                                        ui,
                                        app,
                                        SettingsPage::Hosting,
                                        &crate::i18n::tr_msg("Hosting Providers"),
                                    );
                                    entry(
                                        ui,
                                        app,
                                        SettingsPage::Proxy,
                                        &crate::i18n::tr_msg("Proxy"),
                                    );
                                    entry(
                                        ui,
                                        app,
                                        SettingsPage::ExternalTools,
                                        &crate::i18n::tr_msg("External Tools"),
                                    );
                                },
                            );
                            section(
                                ui,
                                app,
                                SettingsPage::Llm,
                                &crate::i18n::tr_msg("AI"),
                                |ui, app| {
                                    entry(
                                        ui,
                                        app,
                                        SettingsPage::Timeouts,
                                        &crate::i18n::tr_msg("Timeouts"),
                                    );
                                    entry(
                                        ui,
                                        app,
                                        SettingsPage::CommitContext,
                                        &crate::i18n::tr_msg("Context"),
                                    );
                                    entry(
                                        ui,
                                        app,
                                        SettingsPage::CommitMessages,
                                        &crate::i18n::tr_msg("Commit messages"),
                                    );
                                    entry(
                                        ui,
                                        app,
                                        SettingsPage::AiUsage,
                                        &crate::i18n::tr_msg("Token usage"),
                                    );
                                },
                            );
                        });
                });
        });
}

/// Text offset of an expandable navigation row: the space reserved for the
/// disclosure chevron plus the gap before its label.
fn nav_title_offset(ui: &Ui) -> f32 {
    ui.spacing().indent + ui.spacing().item_spacing.x
}

pub(super) const NAV_ICON_SIZE: f32 = 14.0;
pub(super) const NAV_ICON_GAP: f32 = 4.0;

fn nav_icon(page: SettingsPage) -> Icon {
    match page {
        SettingsPage::General | SettingsPage::Appearance => Icon::DeviceDesktop,
        SettingsPage::KeyboardShortcuts => Icon::Command,
        SettingsPage::Git => Icon::Repository,
        SettingsPage::Llm => Icon::SparklesOutline,
        SettingsPage::DateTime => Icon::Info,
        SettingsPage::Logging => Icon::List,
        SettingsPage::Remote | SettingsPage::Hosting | SettingsPage::Proxy => Icon::Globe,
        SettingsPage::ExternalTools => Icon::ExternalLink,
        SettingsPage::CommitMessages => Icon::TextFile,
        SettingsPage::CommitContext => Icon::Code,
        SettingsPage::Timeouts | SettingsPage::AiUsage => Icon::Info,
    }
}

pub(super) fn section(
    ui: &mut Ui,
    app: &mut SannyGitApp,
    page: SettingsPage,
    title: &str,
    contents: impl FnOnce(&mut Ui, &mut SannyGitApp),
) {
    let id = ui.make_persistent_id(("preferences.section", title));
    let mut state =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
    let color = app.palette().text;
    let response = selectable_row(ui, app.settings.settings_window.page == page, 23.0, |ui| {
        state.show_toggle_button(ui, icons::collapsing_icon);
        ui.spacing_mut().item_spacing.x = NAV_ICON_GAP;
        icons::paint(ui, nav_icon(page), color, NAV_ICON_SIZE);
        ui.label(crate::i18n::tr_msg(title));
    });
    if response.clicked() {
        app.settings.settings_window.page = page;
    }
    state.show_body_unindented(ui, |ui| contents(ui, app));
}

pub(super) fn leaf(ui: &mut Ui, app: &mut SannyGitApp, page: SettingsPage, label: &str) {
    let label = crate::i18n::tr_msg(label);
    let selected = app.settings.settings_window.page == page;
    let offset = nav_title_offset(ui);
    let color = app.palette().text;
    let response = selectable_row(ui, selected, 23.0, |ui| {
        ui.add_space(offset);
        ui.spacing_mut().item_spacing.x = NAV_ICON_GAP;
        icons::paint(ui, nav_icon(page), color, NAV_ICON_SIZE);
        ui.label(&label);
    });
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, selected, label.clone())
    });
    if response.clicked() {
        app.settings.settings_window.page = page;
    }
}

pub(super) fn entry(ui: &mut Ui, app: &mut SannyGitApp, page: SettingsPage, label: &str) {
    let label = crate::i18n::tr_msg(label);
    let selected = app.settings.settings_window.page == page;
    let offset = nav_title_offset(ui) + NAV_ICON_SIZE + NAV_ICON_GAP + tree_step(ui);
    let response = selectable_row(ui, selected, 23.0, |ui| {
        ui.add_space(offset);
        ui.label(&label);
    });
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, selected, label.clone())
    });
    if response.clicked() {
        app.settings.settings_window.page = page;
    }
}
