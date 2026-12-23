use super::{form_label, group};
use crate::{
    app::SannyGitApp,
    theme::Palette,
    ui::controls::{dialog_style, editable_combobox, singleline, tooltips::TooltipResponse},
};
use eframe::egui::{self, Margin, Popup, RichText, Ui};
pub(super) fn repository_llm_prompt_tab(
    ui: &mut Ui,
    app: &mut SannyGitApp,
    path: Option<&str>,
    palette: Palette,
) {
    let window = &mut app.settings.settings_window;
    let global = window.llm.config.instructions.clone();
    let Some(path) = path else {
        let mut instructions = global;
        let default_text = crate::llm::CommitMessageLanguage::from_instructions(&instructions)
            .unwrap_or_default()
            .instructions();
        instructions_editor(ui, &mut instructions, &default_text, 0.0);
        return;
    };
    let mut instructions = window
        .llm_instructions
        .get(path)
        .cloned()
        .or_else(|| {
            window
                .llm_repositories
                .get(path)
                .filter(|draft| draft.config.instructions != global)
                .map(|draft| draft.config.instructions.clone())
        })
        .unwrap_or_else(|| global.clone());
    let reset_target = if instructions != global {
        global.clone()
    } else {
        crate::llm::CommitMessageLanguage::from_instructions(&instructions)
            .unwrap_or_default()
            .instructions()
    };
    group(ui, palette, "Generation instructions", |ui| {
        commit_message_language_instructions_row(
            ui,
            palette,
            "repository.commit_message.language",
            &mut instructions,
        );
        instructions_editor(ui, &mut instructions, &reset_target, 0.0);
    });
    if instructions == global {
        window.llm_instructions.remove(path);
    } else {
        window
            .llm_instructions
            .insert(path.to_owned(), instructions);
    }
    if let Some(draft) = window.llm_repositories.get_mut(path) {
        draft.config.instructions.clone_from(&global);
    }
}

pub(super) fn llm_api_form(
    ui: &mut Ui,
    draft: &mut crate::app::LlmSettings,
    palette: Palette,
    repository: Option<&str>,
    catalog: &mut crate::app::ModelCatalog,
    show_heading: bool,
) {
    catalog.update();
    ui.push_id(("llm.form", repository), |ui| {
        let title = if show_heading {
            "OpenAI-compatible API"
        } else {
            ""
        };
        group(ui, palette, title, |ui| {
            let key_left = egui::Grid::new("preferences.llm.connection")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    form_label(ui, &crate::i18n::tr_msg("Endpoint:"));
                    let original_endpoint = crate::llm::base_endpoint(&draft.config.endpoint);
                    let mut endpoint = original_endpoint.to_owned();
                    let endpoints: Vec<_> = crate::llm::PROVIDER_PRESETS
                        .iter()
                        .map(|provider| provider.endpoint.to_owned())
                        .collect();
                    let endpoint_response = editable_combobox::show(
                        ui,
                        ui.make_persistent_id("preferences.llm.endpoint"),
                        &mut endpoint,
                        &endpoints,
                        ui.available_width(),
                        palette,
                        "No provider presets",
                    );
                    let preset_selected =
                        endpoint_response.changed() && !endpoint_response.has_focus();
                    let custom_endpoint = crate::i18n::tr_msg("Custom endpoint");
                    let provider = crate::llm::PROVIDER_PRESETS.iter()
                        .find(|provider| provider.endpoint == endpoint)
                        .map_or(custom_endpoint.as_str(), |provider| provider.name.as_str());
                    endpoint_response.clone().help_text(crate::i18n::tr_args(
                        "%{provider}. HTTPS is required outside loopback. HTTP is allowed for localhost and loopback IPs. Redirects are blocked. Use the API key field; URL credentials, queries and fragments are rejected.",
                        &[("provider", provider)],
                    ));
                    if endpoint != original_endpoint {
                        draft.config.endpoint = endpoint;
                        draft.config.api_key.clear();
                        draft.api_key_dirty = false;
                        draft.secret_error = None;
                        if let Some(provider) = crate::llm::PROVIDER_PRESETS
                            .iter()
                            .find(|provider| provider.endpoint == draft.config.endpoint)
                        {
                            draft.config.model = provider.model.to_owned();
                        }
                        if draft.config.is_local() {
                            draft.config.store_api_key = false;
                        }
                    }
                    // The model dropdown can unlock saved credentials on demand.
                    if (preset_selected || endpoint_response.lost_focus())
                        && ui.is_enabled()
                        && (!draft.config.api_key.trim().is_empty()
                            || (draft.config.is_local() && !draft.config.store_api_key))
                    {
                        catalog.load(&draft.config, repository, ui.ctx());
                    }
                    ui.end_row();
                    form_label(ui, &crate::i18n::tr_msg("Model:"));
                    let id = ui.make_persistent_id("preferences.llm.model");
                    let popup = id.with("popup");
                    let was_open = Popup::is_id_open(ui.ctx(), popup);
                    let models = catalog.entry(&draft.config, repository);
                    let should_load = !models.attempted || (models.error.is_some() && !was_open);
                    let empty_text = crate::i18n::tr_msg(if models.loading() {
                        "Loading models…"
                    } else {
                        "Enter a model name"
                    });
                    editable_combobox::show(
                        ui,
                        id,
                        &mut draft.config.model,
                        &models.options,
                        ui.available_width(),
                        palette,
                        &empty_text,
                    )
                    .help_text(crate::i18n::tr_msg("Select a model from the server or enter a custom model name"));
                    if ui.is_enabled() && should_load && Popup::is_id_open(ui.ctx(), popup) {
                        catalog.load_from_dropdown(&draft.config, repository, ui.ctx());
                    }
                    ui.end_row();
                    form_label(ui, &crate::i18n::tr_msg("API key:"));
                    let api_key_response = ui.add(
                        singleline(&mut draft.config.api_key)
                            .hint_text(crate::i18n::tr_msg(if draft.config.store_api_key {
                                "Leave unchanged to keep saved key"
                            } else {
                                "Optional for local servers"
                            }))
                            .password(true)
                            .desired_width(f32::INFINITY),
                    );
                    if api_key_response.changed() {
                        draft.api_key_dirty = true;
                    }
                    if api_key_response.lost_focus()
                        && draft.api_key_dirty
                        && ui.is_enabled()
                        && (!draft.config.api_key.trim().is_empty()
                            || (draft.config.is_local() && !draft.config.store_api_key))
                    {
                        catalog.load(&draft.config, repository, ui.ctx());
                    }
                    ui.end_row();
                    api_key_response.rect.left()
                }).inner;
            if show_heading {
                store_api_key(ui, &mut draft.config.store_api_key);
            } else {
                ui.horizontal(|ui| {
                    ui.add_space((key_left - ui.cursor().min.x).max(0.0));
                    store_api_key(ui, &mut draft.config.store_api_key);
                });
            }
            let models = catalog.entry(&draft.config, repository);
            if models.loading() {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(50));
            }
        });
    });
}

pub(super) fn store_api_key(ui: &mut Ui, enabled: &mut bool) {
    ui.checkbox(
        enabled,
        crate::i18n::tr_msg("Store API key and model securely"),
    )
    .help_text(crate::i18n::tr_msg(if cfg!(target_os = "macos") {
        "Builds with Keychain entitlements use Touch ID. Other builds use the login Keychain and may ask for your macOS password."
    } else {
        "Save the API key and model in the OS credential manager"
    }));
}

pub(super) fn instructions_form(
    ui: &mut Ui,
    draft: &mut crate::app::LlmSettings,
    palette: Palette,
    reserve_below: f32,
) {
    group(ui, palette, "Generation instructions", |ui| {
        commit_message_language_row(
            ui,
            palette,
            "preferences.commit_message.language",
            &mut draft.config,
        );
        let default_text = draft
            .config
            .selected_commit_message_language()
            .instructions();
        instructions_editor(
            ui,
            &mut draft.config.instructions,
            &default_text,
            reserve_below,
        );
    });
}

fn commit_message_language_row(
    ui: &mut Ui,
    palette: Palette,
    id: &str,
    config: &mut crate::llm::Config,
) {
    commit_message_language_selector(
        ui,
        palette,
        id,
        config.selected_commit_message_language(),
        |language| config.apply_commit_message_language(language),
    );
}

pub(super) fn timeout_settings(ui: &mut Ui, palette: Palette, config: &mut crate::llm::Config) {
    group(ui, palette, "Timeouts", |ui| {
        egui::Grid::new("ai.timeouts").show(ui, |ui| {
            for (text, seconds, range) in [
                (
                    "Connection timeout (seconds):",
                    &mut config.connect_timeout_seconds,
                    crate::llm::Config::CONNECT_TIMEOUT_RANGE,
                ),
                (
                    "Response timeout (seconds):",
                    &mut config.response_timeout_seconds,
                    crate::llm::Config::RESPONSE_TIMEOUT_RANGE,
                ),
            ] {
                let label = ui.add(
                    egui::Label::new(crate::i18n::tr_msg(text))
                        .wrap_mode(egui::TextWrapMode::Extend),
                );
                ui.add(egui::DragValue::new(seconds).range(range))
                    .labelled_by(label.id);
                ui.end_row();
            }
        });
    });
}

pub(super) fn commit_context_page(
    ui: &mut Ui,
    palette: Palette,
    config: &mut crate::llm::Config,
    id_prefix: &str,
) {
    ui.label(
        RichText::new(crate::i18n::tr_msg(
            "What is sent when you generate a commit message.",
        ))
        .small()
        .color(palette.muted),
    );
    ui.add_space(8.0);
    group(ui, palette, "Changes", |ui| {
        egui::Grid::new(format!("{id_prefix}.fields"))
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                form_label(ui, &crate::i18n::tr_msg("Changes:"));
                egui::ComboBox::from_id_salt(format!("{id_prefix}.generation_scope"))
                    .selected_text(crate::i18n::tr_msg(config.generation_scope.label()))
                    .width(200.0)
                    .show_ui(ui, |ui| {
                        for scope in [
                            crate::llm::CommitGenerationScope::FollowCommitPanel,
                            crate::llm::CommitGenerationScope::AllChanges,
                            crate::llm::CommitGenerationScope::StagedOnly,
                        ] {
                            ui.selectable_value(
                                &mut config.generation_scope,
                                scope,
                                crate::i18n::tr_msg(scope.label()),
                            );
                        }
                    })
                    .response
                    .help_text(crate::i18n::tr_msg(
                        "Used only when generating a commit message.",
                    ));
                ui.end_row();
                form_label(ui, &crate::i18n::tr_msg("Patch size:"));
                let mut limit = config.max_patch_bytes;
                egui::ComboBox::from_id_salt(format!("{id_prefix}.patch_limit"))
                .selected_text(crate::llm::patch_byte_limit_label(limit))
                .width(200.0)
                .show_ui(ui, |ui| {
                    for &(value, label) in crate::llm::PATCH_BYTE_LIMITS {
                        ui.selectable_value(&mut limit, value, label);
                    }
                })
                .response
                .help_text(crate::i18n::tr_msg(
                    "Generation stops if the diff is larger. Each new file sends at most 64 KiB.",
                ));
                config.max_patch_bytes = limit;
                ui.end_row();
            });
        ui.add_space(4.0);
        ui.checkbox(
            &mut config.include_branch_in_prompt,
            crate::i18n::tr_msg("Include the current branch name"),
        );
    });
    ui.add_space(6.0);
    group(ui, palette, "Excluded paths", |ui| {
        ui.label(
            RichText::new(crate::i18n::tr_msg(
                "One pattern per line. Matching files are left out.",
            ))
            .small()
            .color(palette.muted),
        );
        egui::TextEdit::multiline(&mut config.patch_path_excludes)
            .id_salt(format!("{id_prefix}.path_excludes"))
            .desired_width(f32::INFINITY)
            .desired_rows(4)
            .hint_text("*.lock\npackage-lock.json\ndist/")
            .show(ui);
    });
}

fn commit_message_language_selector(
    ui: &mut Ui,
    _palette: Palette,
    id: &str,
    mut selected: crate::llm::CommitMessageLanguage,
    mut apply: impl FnMut(crate::llm::CommitMessageLanguage),
) {
    ui.horizontal(|ui| {
        form_label(ui, "Language:");
        let previous = selected;
        egui::ComboBox::from_id_salt(id)
            .selected_text(selected.label())
            .width(200.0)
            .show_ui(ui, |ui| {
                for language in crate::llm::CommitMessageLanguage::ALL {
                    ui.selectable_value(&mut selected, language, language.label());
                }
            });
        if selected != previous {
            apply(selected);
        }
    });
    ui.add_space(6.0);
}

fn commit_message_language_instructions_row(
    ui: &mut Ui,
    palette: Palette,
    id: &str,
    instructions: &mut String,
) {
    let selected =
        crate::llm::CommitMessageLanguage::from_instructions(instructions).unwrap_or_default();
    commit_message_language_selector(ui, palette, id, selected, |language| {
        *instructions = language.instructions();
    });
}

fn instructions_editor(
    ui: &mut Ui,
    instructions: &mut String,
    default_text: &str,
    reserve_below: f32,
) {
    const MAX_EDITOR_HEIGHT: f32 = 140.0;
    let editor_height =
        (ui.available_height() - 40.0 - reserve_below).clamp(42.0, MAX_EDITOR_HEIGHT);
    egui::ScrollArea::vertical()
        .id_salt(ui.next_auto_id())
        .min_scrolled_height(editor_height)
        .max_height(editor_height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let response = ui.add_sized(
                [ui.available_width(), editor_height],
                egui::TextEdit::multiline(instructions)
                    .desired_rows(2)
                    .margin(Margin::symmetric(6, 4)),
            );
            dialog_style::preserve_multiline_enter(&response);
        });
    ui.add_space(6.0);
    let can_reset = instructions.trim() != default_text.trim();
    if ui
        .add_enabled(can_reset, dialog_style::button("Reset to Defaults"))
        .clicked()
    {
        *instructions = default_text.to_owned();
    }
}
