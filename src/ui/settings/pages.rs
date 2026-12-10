use super::{
    ai::ai_page,
    ai_forms::{commit_context_page, instructions_form},
    ai_usage::ai_usage_page,
    form_label, group, heading,
    shortcuts::keyboard_shortcuts_page,
};
use crate::{
    app::{SannyGitApp, SettingsPage},
    logging::{self, Level},
    theme::{InterfaceStyle, Palette, ThemeChoice},
    ui::controls::{
        icons::{self, Icon},
        singleline,
        tooltips::TooltipResponse,
    },
};
use eframe::egui::{self, RichText, TextWrapMode, Ui};
pub(super) fn page(ui: &mut Ui, app: &mut SannyGitApp, palette: Palette) {
    ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
    match app.settings.settings_window.page {
        SettingsPage::General => {
            ui.spacing_mut().item_spacing.y = 4.0;
            heading(ui, &crate::i18n::tr_msg("User Interface"));
            ui.horizontal(|ui| {
                form_label(ui, "Language:");
                egui::ComboBox::from_id_salt("preferences.language")
                    .selected_text(app.settings.settings_window.preferences.language.label())
                    .width(150.0)
                    .show_ui(ui, |ui| {
                        for language in crate::preferences::Language::ALL {
                            ui.selectable_value(
                                &mut app.settings.settings_window.preferences.language,
                                language,
                                language.label(),
                            );
                        }
                    })
                    .response
                    .help_text(crate::i18n::tr_msg(
                        "Choose the language used throughout the application",
                    ));
            });
            // Keep the remaining checkbox and radio sections compact; the language
            // field above uses the application's shared input height.
            ui.spacing_mut().interact_size.y = 20.0;
            ui.add_space(4.0);
            group(ui, palette, &crate::i18n::tr_msg("Behavior"), |ui| {
                ui.checkbox(
                    &mut app.settings.settings_window.preferences.show_welcome,
                    crate::i18n::tr_msg("Show welcome dialog if no repository is reopened"),
                );
                ui.checkbox(
                    &mut app.settings.settings_window.preferences.staged_only_after_staging,
                    crate::i18n::tr_msg("Use Staged only when opening or staging files"),
                )
                .help_text(crate::i18n::tr_msg("Use only staged changes for commits and message generation when opening a repository with staged files or after staging a file. Switch back to All changes when the index is empty."));
            });
            ui.add_space(4.0);
            group(
                ui,
                palette,
                &crate::i18n::tr_msg("Double-clicking a local file"),
                |ui| {
                    ui.radio_value(
                        &mut app.settings.settings_window.preferences.file_double_click,
                        crate::preferences::FileDoubleClick::ShowDiff,
                        crate::i18n::tr_msg("Show changes in the diff panel"),
                    );
                    ui.radio_value(
                        &mut app.settings.settings_window.preferences.file_double_click,
                        crate::preferences::FileDoubleClick::ToggleStage,
                        crate::i18n::tr_msg("Stage or unstage changes"),
                    );
                },
            );
            ui.add_space(4.0);
            group(ui, palette, &crate::i18n::tr_msg("Confirmations"), |ui| {
                ui.checkbox(
                    &mut app
                        .settings
                        .settings_window
                        .preferences
                        .confirm_pick_or_revert,
                    crate::i18n::tr_msg("Confirm Cherry-Pick and Revert"),
                );
                let restore_enabled = app.settings.settings_window.skip_push_confirmation
                    || app
                        .settings
                        .settings_window
                        .preferences
                        .skip_sync_confirmation;
                ui.add_enabled(
                    restore_enabled,
                    egui::Checkbox::new(
                        &mut app.settings.settings_window.restore_all_confirmations,
                        crate::i18n::tr_msg("Restore all confirmation dialogs"),
                    ),
                )
                .help_text(crate::i18n::tr_msg(
                    "Re-enable upstream push and sync confirmations",
                ))
                .disabled_help_text(crate::i18n::tr_msg(
                    "All confirmation dialogs are already enabled",
                ));
            });
        }
        SettingsPage::Appearance => {
            const COMBO_WIDTH: f32 = 300.0;
            heading(ui, &crate::i18n::tr_msg("Appearance"));
            group(ui, palette, &crate::i18n::tr_msg("Interface"), |ui| {
                egui::Grid::new("preferences.appearance")
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        form_label(ui, &crate::i18n::tr_msg("Interface style:"));
                        let style = &mut app.settings.settings_window.interface_style;
                        egui::ComboBox::from_id_salt("preferences.interface_style")
                            .selected_text(crate::i18n::tr_msg(style.label()))
                            .width(COMBO_WIDTH)
                            .truncate()
                            .show_ui(ui, |ui| {
                                for choice in [InterfaceStyle::Classic, InterfaceStyle::Modern] {
                                    ui.selectable_value(
                                        style,
                                        choice,
                                        crate::i18n::tr_msg(choice.label()),
                                    );
                                }
                            });
                        ui.end_row();
                        form_label(ui, &crate::i18n::tr_msg("Color theme:"));
                        egui::ComboBox::from_id_salt("preferences.theme")
                            .selected_text(crate::i18n::tr_msg(
                                if app.settings.settings_window.preferences.follow_system_theme {
                                    "Automatic (system)"
                                } else {
                                    app.settings.settings_window.theme.label()
                                },
                            ))
                            .width(COMBO_WIDTH)
                            .truncate()
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(
                                        app.settings
                                            .settings_window
                                            .preferences
                                            .follow_system_theme,
                                        crate::i18n::tr_msg("Automatic (system)"),
                                    )
                                    .clicked()
                                {
                                    app.settings.settings_window.preferences.follow_system_theme =
                                        true;
                                }
                                for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
                                    if ui
                                        .selectable_label(
                                            !app.settings
                                                .settings_window
                                                .preferences
                                                .follow_system_theme
                                                && app.settings.settings_window.theme == theme,
                                            crate::i18n::tr_msg(theme.label()),
                                        )
                                        .clicked()
                                    {
                                        app.settings
                                            .settings_window
                                            .preferences
                                            .follow_system_theme = false;
                                        app.settings.settings_window.theme = theme;
                                    }
                                }
                            });
                        ui.end_row();
                        super::typography::fields(
                            ui,
                            &mut app.settings.settings_window.preferences,
                            COMBO_WIDTH,
                        );
                    });
            });
            ui.add_space(6.0);
            group(ui, palette, &crate::i18n::tr_msg("Repositories"), |ui| {
                ui.spacing_mut().interact_size.y = 20.0;
                ui.checkbox(
                    &mut app
                        .settings
                        .settings_window
                        .preferences
                        .show_repository_path,
                    crate::i18n::tr_msg("Show repository path"),
                )
                .help_text(crate::i18n::tr_msg(
                    "Display the local directory path below each repository name",
                ));
            });
        }
        SettingsPage::DateTime => {
            use crate::preferences::{DateFormat, TimeFormat};
            heading(ui, &crate::i18n::tr_msg("Date & Time"));
            group(ui, palette, &crate::i18n::tr_msg("Commit dates"), |ui| {
                let preferences = &mut app.settings.settings_window.preferences;
                egui::Grid::new("preferences.date_time")
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        form_label(ui, &crate::i18n::tr_msg("Date format:"));
                        egui::ComboBox::from_id_salt("preferences.date_format")
                            .selected_text(preferences.date_format.label())
                            .width(150.0)
                            .show_ui(ui, |ui| {
                                for format in [
                                    DateFormat::Iso,
                                    DateFormat::DayMonthYear,
                                    DateFormat::MonthDayYear,
                                ] {
                                    ui.selectable_value(
                                        &mut preferences.date_format,
                                        format,
                                        format.label(),
                                    );
                                }
                            });
                        ui.end_row();
                        form_label(ui, &crate::i18n::tr_msg("Example:"));
                        ui.label(RichText::new(preferences.date_example()).color(palette.muted));
                        ui.end_row();
                        form_label(ui, &crate::i18n::tr_msg("Time format:"));
                        egui::ComboBox::from_id_salt("preferences.time_format")
                            .selected_text(preferences.time_format.label())
                            .width(150.0)
                            .show_ui(ui, |ui| {
                                for format in [TimeFormat::Hours24, TimeFormat::Hours12] {
                                    ui.selectable_value(
                                        &mut preferences.time_format,
                                        format,
                                        format.label(),
                                    );
                                }
                            });
                        ui.end_row();
                        form_label(ui, &crate::i18n::tr_msg("Example:"));
                        ui.label(RichText::new(preferences.time_example()).color(palette.muted));
                        ui.end_row();
                    });
                ui.add_space(8.0);
                ui.checkbox(
                    &mut preferences.verbose_dates,
                    crate::i18n::tr_msg("Show Today and Yesterday for recent dates"),
                );
                ui.label(
                    RichText::new(crate::i18n::tr_msg(
                        "Commit dates are shown in your local time zone.",
                    ))
                    .small()
                    .color(palette.muted),
                );
            });
        }
        SettingsPage::Logging => {
            heading(ui, &crate::i18n::tr_msg("Logging"));
            group(ui, palette, &crate::i18n::tr_msg("Application log"), |ui| {
                let label = |ui: &mut Ui, text| {
                    ui.horizontal(|ui| {
                        ui.set_min_width(82.0);
                        ui.label(crate::i18n::tr_msg(text));
                    });
                };
                let level = &mut app.settings.settings_window.preferences.log_level;
                ui.horizontal(|ui| {
                    label(ui, "Log level:");
                    egui::ComboBox::from_id_salt("preferences.logging.level")
                        .selected_text(crate::i18n::tr_msg(level.label()))
                        .width(150.0)
                        .show_ui(ui, |ui| {
                            for option in Level::ALL {
                                ui.selectable_value(
                                    level,
                                    option,
                                    crate::i18n::tr_msg(option.label()),
                                );
                            }
                        })
                        .response
                        .help_text(crate::i18n::tr_msg(
                            "Debug includes Git command timings and exit codes",
                        ));
                });
                if let Some(path) = logging::path() {
                    let display = path.to_string_lossy().into_owned();
                    ui.horizontal(|ui| {
                        label(ui, "Log file:");
                        let gap = ui.spacing().item_spacing.x;
                        let field_width =
                            (ui.available_width() - icons::BUTTON_SIZE - gap).max(80.0);
                        // Same text edit as the other fields. Edits are discarded.
                        let mut text = LockedText(&display);
                        ui.add_sized(
                            [field_width, crate::theme::CONTROL_HEIGHT],
                            singleline(&mut text).id_salt("preferences.log_path"),
                        )
                        .help_text(&display);
                        if icons::button(ui, Icon::ExternalLink, "Open log file").clicked() {
                            app.open_log_file(path);
                        }
                    });
                }
            });
        }
        SettingsPage::Git => {
            heading(ui, &crate::i18n::tr_msg("Git executable"));
            group(ui, palette, &crate::i18n::tr_msg("Command"), |ui| {
                ui.label(crate::i18n::tr_msg("Path to Git executable:"));
                ui.horizontal(|ui| {
                    let value = &mut app.settings.settings_window.preferences.git_executable;
                    ui.add_sized(
                        [ui.available_width() - 34.0, ui.spacing().interact_size.y],
                        singleline(value),
                    );
                    if icons::button(ui, Icon::Folder, "Choose Git executable").clicked() {
                        let mut picker = rfd::FileDialog::new()
                            .set_title(crate::i18n::tr_msg("Choose Git executable"));
                        if let Some(parent) =
                            std::path::Path::new(value).parent().filter(|p| p.is_dir())
                        {
                            picker = picker.set_directory(parent);
                        }
                        if let Some(path) = picker.pick_file() {
                            *value = path.to_string_lossy().into_owned();
                        }
                    }
                });
            });
        }
        SettingsPage::Remote => {
            heading(ui, &crate::i18n::tr_msg("Remote"));
            group(ui, palette, &crate::i18n::tr_msg("Automatic fetch"), |ui| {
                ui.checkbox(
                    &mut app.settings.settings_window.auto_fetch,
                    crate::i18n::tr_msg("Fetch the upstream repository every 60 seconds"),
                );
                ui.label(
                    RichText::new(crate::i18n::tr_msg(
                        "Automatic fetch runs only while a repository is open and the application is idle.",
                    ))
                    .small()
                    .color(palette.muted),
                );
            });
            ui.add_space(4.0);
            group(
                ui,
                palette,
                &crate::i18n::tr_msg("Published commits"),
                |ui| {
                    ui.checkbox(
                        &mut app
                            .settings
                            .settings_window
                            .preferences
                            .allow_modifying_pushed_commits,
                        crate::i18n::tr_msg("Allow modifying pushed commits"),
                    )
                    .help_text(crate::i18n::tr_msg(
                        "Publishing rewritten history can require a force push.",
                    ));
                },
            );
        }
        SettingsPage::ExternalTools => {
            heading(ui, &crate::i18n::tr_msg("External Tools"));
            external_tool_group(
                ui,
                palette,
                "External diff tool",
                &mut app.settings.settings_window.preferences.external_diff_tool,
                "Choose external diff tool",
                "Placeholders: ${leftFile}, ${rightFile}",
                crate::preferences::ExternalTool::DEFAULT_DIFF_ARGUMENTS,
            );
            ui.add_space(6.0);
            external_tool_group(
                ui,
                palette,
                "External merge tool",
                &mut app.settings.settings_window.preferences.external_merge_tool,
                "Choose external merge tool",
                "Placeholders: ${baseFile}, ${leftFile}, ${rightFile}, ${mergedFile}",
                crate::preferences::ExternalTool::DEFAULT_MERGE_ARGUMENTS,
            );
        }
        SettingsPage::Llm => {
            ai_page(ui, app, palette, true, None);
        }
        SettingsPage::CommitMessages => {
            heading(ui, &crate::i18n::tr_msg("Commit messages"));
            ui.checkbox(
                &mut app.settings.settings_window.preferences.show_commit_token_usage,
                crate::i18n::tr_msg("Show token counts after generation"),
            )
            .help_text(crate::i18n::tr_msg(
                "On the commit message and in AI dialogs, show input and output tokens for the last generation and the total for this session.",
            ));
            ui.add_space(6.0);
            instructions_form(ui, &mut app.settings.settings_window.llm, palette, true);
        }
        SettingsPage::KeyboardShortcuts => {
            keyboard_shortcuts_page(ui, app, palette);
        }
        SettingsPage::CommitContext => {
            heading(ui, &crate::i18n::tr_msg("Context"));
            commit_context_page(
                ui,
                palette,
                &mut app.settings.settings_window.llm.config,
                "preferences.commit_context",
            );
        }
        SettingsPage::AiUsage => {
            ai_usage_page(ui, app, palette);
        }
    }
}

fn external_tool_group(
    ui: &mut Ui,
    palette: Palette,
    title: &str,
    tool: &mut crate::preferences::ExternalTool,
    picker_title: &str,
    placeholders: &str,
    default_arguments: &str,
) {
    group(ui, palette, &crate::i18n::tr_msg(title), |ui| {
        let field_width = (ui.available_width() - 82.0 - icons::BUTTON_SIZE - 24.0).max(80.0);
        egui::Grid::new(("preferences.external_tool", title))
            .num_columns(3)
            .min_col_width(icons::BUTTON_SIZE)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                form_label(ui, "Command:");
                ui.add_sized(
                    [field_width, ui.spacing().interact_size.y],
                    singleline(&mut tool.command),
                );
                if icons::button(ui, Icon::Folder, picker_title).clicked() {
                    let mut picker =
                        rfd::FileDialog::new().set_title(crate::i18n::tr_msg(picker_title));
                    if let Some(parent) = std::path::Path::new(&tool.command)
                        .parent()
                        .filter(|parent| parent.is_dir())
                    {
                        picker = picker.set_directory(parent);
                    }
                    if let Some(path) = picker.pick_file() {
                        tool.command = path.to_string_lossy().into_owned();
                    }
                }
                ui.end_row();
                form_label(ui, "Arguments:");
                ui.add_sized(
                    [field_width, ui.spacing().interact_size.y],
                    singleline(&mut tool.arguments).hint_text(default_arguments),
                );
                ui.label("");
                ui.end_row();
            });
        ui.label(
            RichText::new(crate::i18n::tr_msg(placeholders))
                .small()
                .color(palette.muted),
        );
    });
}

/// Text-edit buffer that keeps the caret, selection, and I-beam, and ignores edits.
struct LockedText<'a>(&'a str);

impl egui::TextBuffer for LockedText<'_> {
    fn is_mutable(&self) -> bool {
        true
    }

    fn as_str(&self) -> &str {
        self.0
    }

    fn insert_text(&mut self, _text: &str, _char_index: egui::text::CharIndex) -> usize {
        0
    }

    fn delete_char_range(&mut self, _char_range: std::ops::Range<egui::text::CharIndex>) {}

    fn type_id(&self) -> std::any::TypeId {
        std::any::TypeId::of::<LockedText<'static>>()
    }
}
