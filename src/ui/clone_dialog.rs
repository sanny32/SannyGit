use super::controls::dialog_style::{DialogFooter, DialogResponse};
use super::controls::icons::{self, Icon};
use super::controls::tooltips::TooltipResponse;
use crate::{
    app::{clone_wizard::CloneWizardAction, SannyGitApp},
    clone_source::Provider,
    repository,
};
use eframe::egui::{self, Align, Button, ComboBox, Layout, RichText, ScrollArea, Ui};

const PROVIDER_ROW_GAP: f32 = 3.0;
/// The provider list is the tallest step. Shorter pages keep this slot, and a
/// taller page scrolls inside it so the wizard does not resize.
const BODY_HEIGHT: f32 = {
    let rows = Provider::ALL.len() as f32;
    crate::theme::CONTROL_HEIGHT * rows + PROVIDER_ROW_GAP * (rows - 1.0)
};

pub(super) fn choose_folder(ui: &mut Ui, value: &mut String) -> egui::Response {
    choose_folder_picked(ui, value).0
}

fn choose_folder_picked(ui: &mut Ui, value: &mut String) -> (egui::Response, bool) {
    let response = icons::button(ui, Icon::Folder, "Open directory chooser");
    let mut picked = false;
    if response.clicked() {
        let mut picker = rfd::FileDialog::new()
            .set_title("Choose directory")
            .set_can_create_directories(true);
        let path = repository::expand_path(value);
        if path.is_dir() {
            picker = picker.set_directory(path);
        }
        if let Some(path) = picker.pick_folder() {
            *value = path.to_string_lossy().into_owned();
            picked = true;
        }
    }
    (response, picked)
}

pub(super) fn url_repository_row(
    ui: &mut Ui,
    value: &mut String,
    hint: &str,
) -> (egui::Response, egui::Response) {
    ui.horizontal(|ui| {
        let gap = ui.spacing().item_spacing.x;
        let field_width = (ui.available_width() - icons::BUTTON_SIZE - gap).max(80.0);
        let field = ui.add_sized(
            [field_width, crate::theme::CONTROL_HEIGHT],
            crate::ui::controls::singleline(value).hint_text(hint),
        );
        let folder = choose_folder(ui, value);
        (field, folder)
    })
    .inner
}

pub fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    app.prepare_clone_wizard(ctx);
    let palette = app.palette();
    let busy = app.busy();
    let mut action = None;
    super::controls::dialog_style::modal(ctx, palette, "clone.wizard").show(ctx, |ui| {
        ui.set_width(760.0);
        super::controls::dialog_style::setup(ui);
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        let step = app.manager.clone_step;
        let (title, description) = match step {
            1 => ("Selection", "Customize how and what to clone."),
            2 => (
                "Local Directory",
                "Specify the local directory for the new repository.",
            ),
            _ => ("Repository", "Specify the repository to clone."),
        };
        let header_rect = super::controls::dialog_style::header(ui, palette, title, description);
        ui.horizontal_top(|ui| {
            let background = ui.painter().add(egui::Shape::Noop);
            let steps = egui::Frame::new().inner_margin(18).show(ui, |ui| {
                ui.set_width(114.0);
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.set_width(114.0);
                    ui.spacing_mut().item_spacing.y = 10.0;
                    for (index, title) in ["Repository", "Selection", "Local Directory"]
                        .iter()
                        .enumerate()
                    {
                        let title = crate::i18n::tr_msg(title);
                        let text = if index == step {
                            RichText::new(format!("› {title}")).strong()
                        } else {
                            RichText::new(title).color(palette.muted)
                        };
                        ui.label(text);
                    }
                });
            });
            let page = ui.vertical(|ui| {
                ui.set_width(610.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                super::controls::dialog_style::section(
                    ui,
                    palette.header,
                    egui::Margin::same(18),
                    |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(10.0, 10.0);
                        ScrollArea::vertical()
                            .id_salt(("clone.wizard.body", step))
                            .auto_shrink([false, false])
                            .max_height(BODY_HEIGHT)
                            .min_scrolled_height(BODY_HEIGHT)
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.add_enabled_ui(!busy, |ui| match step {
                                    0 => source_page(ui, app),
                                    1 => selection_page(ui, app),
                                    _ => directory_page(ui, app),
                                });
                            });
                    },
                );
                let footer = DialogFooter::new(palette).bottom_left_radius(palette.panel_radius);
                footer.show(ui, |ui| {
                    let enabled = app.clone_wizard_can_continue();
                    if ui
                        .add_enabled(
                            enabled,
                            super::controls::dialog_style::primary(
                                if step == 2 { "Finish" } else { "Continue" },
                                palette,
                            ),
                        )
                        .dialog_accept()
                    {
                        action = Some(CloneWizardAction::Continue);
                    }
                    if ui
                        .add_enabled(
                            !busy && step > 0,
                            super::controls::dialog_style::button("Go Back"),
                        )
                        .clicked()
                    {
                        action = Some(CloneWizardAction::Back);
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        if ui
                            .add(super::controls::dialog_style::button("Cancel"))
                            .dialog_cancel()
                        {
                            action = Some(CloneWizardAction::Cancel);
                        }
                    });
                });
            });
            let height = steps
                .response
                .rect
                .height()
                .max(page.response.rect.height());
            let panel = egui::Rect::from_min_size(
                steps.response.rect.min,
                egui::vec2(steps.response.rect.width(), height),
            );
            ui.painter().set(
                background,
                egui::Shape::rect_filled(
                    panel,
                    egui::CornerRadius {
                        nw: 0,
                        ne: 0,
                        sw: 7,
                        se: 0,
                    },
                    palette.panel,
                ),
            );
            ui.painter().vline(
                panel.right(),
                panel.y_range(),
                egui::Stroke::new(1.0, palette.border),
            );
        });
        ui.painter().hline(
            header_rect.x_range(),
            header_rect.bottom(),
            egui::Stroke::new(1.0, palette.border),
        );
    });
    if let Some(action) = action {
        app.apply_clone_wizard_action(action);
    }
}

fn source_page(ui: &mut Ui, app: &mut SannyGitApp) {
    let provider_width = 200.0;
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(provider_width);
            ui.spacing_mut().item_spacing.y = PROVIDER_ROW_GAP;
            for provider in Provider::ALL {
                let icon = match provider {
                    Provider::Url => Icon::Repository,
                    Provider::GitHub | Provider::GitHubEnterprise => Icon::GitHub,
                    Provider::Bitbucket | Provider::BitbucketServer => Icon::Bitbucket,
                    Provider::GitLab | Provider::GitLabSelfHosted => Icon::GitLab,
                    Provider::Codeberg => Icon::Globe,
                    Provider::Gitea => Icon::GitFork,
                    Provider::Azure | Provider::AzureServer => Icon::AzureDevOps,
                };
                let button = Button::new((
                    icons::image(icon, ui.visuals().text_color(), 16.0),
                    provider.label(),
                    egui::Atom::grow(),
                ))
                .gap(8.0)
                .selected(app.manager.clone_form.provider == provider);
                if ui
                    .add_sized([provider_width, crate::theme::CONTROL_HEIGHT], button)
                    .clicked()
                {
                    app.manager.clone_form.provider = provider;
                    app.manager.clone_options.disable_ssl_verify = false;
                    app.manager.clone_options.trusted_ssl_ca = None;
                    app.workspace.error = None;
                }
            }
        });
        ui.vertical(|ui| {
            let provider = app.manager.clone_form.provider;
            let width = ui.available_width();
            if provider.self_hosted() {
                ui.label(crate::i18n::tr_msg("Server URL:"));
                if ui
                    .add_sized(
                        [width, crate::theme::CONTROL_HEIGHT],
                        crate::ui::controls::singleline(app.manager.clone_form.server())
                            .hint_text("https://git.example.com"),
                    )
                    .changed()
                {
                    app.manager.clone_options.disable_ssl_verify = false;
                    app.manager.clone_options.trusted_ssl_ca = None;
                    app.workspace.error = None;
                }
            }
            ui.label(crate::i18n::tr_msg(if provider == Provider::Url {
                "Repository URL or local path:"
            } else {
                "Repository path or clone URL:"
            }));
            let changed = if provider == Provider::Url {
                url_repository_row(ui, app.manager.clone_form.input(), provider.hint())
                    .0
                    .changed()
            } else {
                ui.add_sized(
                    [width, crate::theme::CONTROL_HEIGHT],
                    crate::ui::controls::singleline(app.manager.clone_form.input())
                        .hint_text(provider.hint()),
                )
                .changed()
            };
            if changed {
                app.manager.clone_options.disable_ssl_verify = false;
                app.manager.clone_options.trusted_ssl_ca = None;
                app.workspace.error = None;
            }
            show_progress(ui, app);
        });
    });
}

fn show_progress(ui: &mut Ui, app: &SannyGitApp) {
    if !app.busy() {
        return;
    }
    let status = app.status_bar_message();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.add(crate::ui::controls::spinner::Spinner::new().size(16.0));
        ui.add(
            egui::Label::new(status.clone())
                .truncate()
                .show_tooltip_when_elided(false),
        )
        .help_text(&status);
    });
}

fn selection_page(ui: &mut Ui, app: &mut SannyGitApp) {
    ui.checkbox(
        &mut app.manager.clone_options.include_submodules,
        crate::i18n::tr_msg("Include Submodules"),
    );
    ui.checkbox(
        &mut app.manager.clone_options.fetch_all,
        crate::i18n::tr_msg("Fetch all Heads and Tags"),
    );
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr_msg("Check Out Branch:"));
        ComboBox::from_id_salt("clone.branch")
            .width(260.0)
            .selected_text(if app.manager.clone_options.branch.is_empty() {
                crate::i18n::tr_msg("Default (empty repository)")
            } else {
                app.manager.clone_options.branch.clone()
            })
            .show_ui(ui, |ui| {
                for branch in &app.manager.clone_branches {
                    ui.selectable_value(
                        &mut app.manager.clone_options.branch,
                        branch.clone(),
                        branch,
                    );
                }
            });
    });
    ui.add_space(24.0);
    ui.add_enabled(
        false,
        egui::Checkbox::new(
            &mut false,
            crate::i18n::tr_msg("Configure SannyGit as credential helper"),
        ),
    )
    .help_text(crate::i18n::tr_msg(
        "SannyGit uses your existing Git credential helpers and SSH configuration. HTTPS usernames and passwords accepted for SannyGit are saved in the OS credential store.",
    ));
    show_progress(ui, app);
}

fn directory_page(ui: &mut Ui, app: &mut SannyGitApp) {
    egui::Grid::new("clone.destination")
        .min_col_width(110.0)
        .spacing([12.0, 12.0])
        .show(ui, |ui| {
            ui.label(crate::i18n::tr_msg("Parent Directory:"));
            ui.horizontal(|ui| {
                ui.add_sized(
                    [388.0, crate::theme::CONTROL_HEIGHT],
                    crate::ui::controls::singleline(&mut app.manager.clone_parent),
                );
                if choose_folder_picked(ui, &mut app.manager.clone_parent).1 {
                    let picked = app.manager.clone_parent.clone();
                    app.remember_clone_parent(&picked);
                }
            });
            ui.end_row();
            ui.label(crate::i18n::tr_msg("Directory Name:"));
            ui.add_sized(
                [388.0, crate::theme::CONTROL_HEIGHT],
                crate::ui::controls::singleline(&mut app.manager.clone_name),
            );
            ui.end_row();
            ui.label(crate::i18n::tr_msg("Clone Into:"));
            let mut path = repository::expand_path(&app.manager.clone_parent)
                .join(&app.manager.clone_name)
                .display()
                .to_string();
            ui.add_sized(
                [424.0, crate::theme::CONTROL_HEIGHT],
                crate::ui::controls::singleline(&mut path).interactive(false),
            );
            ui.end_row();
            if !app.manager.preferences.groups.is_empty() {
                let label = ui.label(crate::i18n::tr_msg("Group:"));
                super::repository_dialogs::group_picker(
                    ui,
                    &app.manager.preferences.groups,
                    &mut app.manager.clone_group,
                )
                .labelled_by(label.id);
                ui.end_row();
            }
        });
    show_progress(ui, app);
}

pub fn show_ssl_prompt(ctx: &egui::Context, app: &mut SannyGitApp) {
    let Some(prompt) = app.manager.clone_ssl_prompt.clone() else {
        return;
    };
    let can_trust = crate::ssl_cert::HttpsOrigin::parse(&prompt.source).is_some();
    let palette = app.palette();
    let details_shown = ssl_error_details(&prompt.error);
    let visible_details = details_shown
        .as_ref()
        .map(|(shown, copyable)| (shown.as_str(), *copyable));
    let dialog_width = super::error_dialog::fit_dialog_width(ctx, visible_details);
    let mut trust_cert = false;
    let mut confirm = false;
    let mut cancel = false;
    super::controls::dialog_style::DialogScaffold::new("clone.ssl_verify", dialog_width)
        .header(
            "Untrusted SSL Certificate",
            "Git could not verify the server's SSL certificate.",
            Icon::Warning,
        )
        .show(ctx, palette, |ui| {
            super::controls::dialog_style::section(
                ui,
                palette.header,
                egui::Margin::same(16),
                |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    ui.label(crate::i18n::tr_msg(
                        "Inspect and trust this server's SSL certificate for cloning and in the cloned repository's local Git config. Continue only if you trust this self-hosted server.",
                    ));
                    if !prompt.source.is_empty() {
                        ui.add(
                            egui::Label::new(RichText::new(&prompt.source).strong())
                                .truncate()
                                .show_tooltip_when_elided(false),
                        )
                        .help_text(&prompt.source);
                    }
                    if let Some((shown, copyable)) = details_shown {
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.label(crate::i18n::tr_msg("Git details"));
                            ui.add_space(4.0);
                            super::error_dialog::show_details_box(
                                ui,
                                palette,
                                "clone.ssl_verify.details",
                                &shown,
                                copyable,
                            );
                        });
                    }
                },
            );
            super::controls::dialog_style::footer(ui, palette, |ui| {
                if can_trust {
                    if ui
                        .add(super::controls::dialog_style::primary(
                            "Trust Certificate…",
                            palette,
                        ))
                        .dialog_accept()
                    {
                        trust_cert = true;
                    }
                } else if ui
                    .add(super::controls::dialog_style::button(
                        "Disable SSL Verification & Retry",
                    ))
                    .clicked()
                {
                    confirm = true;
                }
                if ui
                    .add(super::controls::dialog_style::button("Cancel"))
                    .dialog_cancel()
                {
                    cancel = true;
                }
            });
        });
    if trust_cert {
        app.open_trust_cert_for_clone(ctx);
    } else if confirm {
        app.confirm_clone_ssl_disable();
    } else if cancel {
        app.dismiss_clone_ssl_prompt();
    }
}

fn ssl_error_details(error: &str) -> Option<(String, bool)> {
    let details = error
        .find(crate::git::diagnostics::DETAILS_SEPARATOR)
        .map(|index| error[index + crate::git::diagnostics::DETAILS_SEPARATOR.len()..].trim_end())
        .unwrap_or_else(|| error.trim());
    if details.is_empty() {
        return None;
    }
    let copyable = details != "Git produced no output." && !details.trim().is_empty();
    let shown = if details == "Git produced no output." {
        crate::i18n::tr_msg(details)
    } else {
        details.to_owned()
    };
    Some((shown, copyable))
}

#[cfg(test)]
mod tests;
