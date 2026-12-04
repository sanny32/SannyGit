use crate::{
    app::{RepositoryJob, SannyGitApp},
    clone_source::Provider,
    menu::MenuAction,
    ui::controls::dialog_style::{self as style, DialogResponse},
};
use eframe::egui::{self, Align, Layout, RichText, Ui};

const STEPS_INNER_WIDTH: f32 = 114.0;
const PAGE_WIDTH: f32 = 510.0;
const WIZARD_WIDTH: f32 = STEPS_INNER_WIDTH + 36.0 + PAGE_WIDTH;
const WIZARD_BODY_HEIGHT: f32 = 92.0;
const MIN_LABEL_WIDTH: f32 = 132.0;

pub(super) fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let Some(action) = app.manager.submodule_form.action else {
        return;
    };
    if action == MenuAction::SubmoduleAdd {
        show_add_wizard(ctx, app);
        return;
    }
    show_action_form(ctx, app, action);
}

fn show_add_wizard(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let busy = app.busy();
    let form = &mut app.manager.submodule_form;
    let step = form.step.min(1);
    form.step = step;

    let mut start = false;
    let mut close = false;
    let response = style::modal(ctx, palette, "submodule.form").show(ctx, |ui| {
        ui.set_width(WIZARD_WIDTH);
        style::setup(ui);
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;

        let (title, description) = if step == 0 {
            (
                "Repository",
                "Specify the repository to clone as submodule.",
            )
        } else {
            ("Path", "Specify the local path for the new submodule.")
        };
        let header_rect = style::header(ui, palette, title, description);

        ui.horizontal_top(|ui| {
            let background = ui.painter().add(egui::Shape::Noop);
            let steps = egui::Frame::new().inner_margin(18).show(ui, |ui| {
                ui.set_width(STEPS_INNER_WIDTH);
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.set_width(STEPS_INNER_WIDTH);
                    ui.spacing_mut().item_spacing.y = 10.0;
                    for (index, title) in ["Repository", "Path"].iter().enumerate() {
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
                ui.set_width(PAGE_WIDTH);
                ui.spacing_mut().item_spacing.y = 0.0;
                style::section(ui, palette.header, egui::Margin::same(18), |ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), WIZARD_BODY_HEIGHT),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_min_height(WIZARD_BODY_HEIGHT);
                            ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                            ui.add_enabled_ui(!busy, |ui| {
                                if step == 0 {
                                    repository_step(ui, form);
                                } else {
                                    path_step(ui, form);
                                }
                            });
                        },
                    );
                });
                style::section(ui, palette.header, egui::Margin::symmetric(18, 12), |ui| {
                    ui.horizontal(|ui| {
                        if ui.add(style::button("Cancel")).dialog_cancel() {
                            close = true;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if step == 0 {
                                let can_continue = !busy && !form.source.trim().is_empty();
                                if ui
                                    .add_enabled(can_continue, style::primary("Next >", palette))
                                    .dialog_accept()
                                {
                                    derive_path_defaults(form);
                                    form.step = 1;
                                }
                            } else {
                                let valid = !form.destination.trim().is_empty()
                                    && !form.registered_url.trim().is_empty();
                                if ui
                                    .add_enabled(!busy && valid, style::primary("Finish", palette))
                                    .dialog_accept()
                                {
                                    start = true;
                                }
                            }
                            if ui
                                .add_enabled(!busy && step == 1, style::button("< Back"))
                                .clicked()
                            {
                                form.step = 0;
                            }
                        });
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
            let border = egui::Stroke::new(1.0, palette.border);
            ui.painter().vline(panel.right(), panel.y_range(), border);
        });

        ui.painter().hline(
            header_rect.x_range(),
            header_rect.bottom(),
            egui::Stroke::new(1.0, palette.border),
        );
    });

    if close || response.should_close() {
        app.manager.dialog = None;
    } else if start {
        let form = app.manager.submodule_form.clone();
        app.run_repository_job(RepositoryJob::SubmoduleWorkflow(form));
    }
}

fn repository_step(ui: &mut Ui, form: &mut crate::app::SubmoduleForm) {
    ui.label(crate::i18n::tr_msg("Repository URL or local path:"));
    crate::ui::clone_dialog::url_repository_row(ui, &mut form.source, Provider::Url.hint());
}

fn path_step(ui: &mut Ui, form: &mut crate::app::SubmoduleForm) {
    let labels = ["Local Path:", "URL for .gitmodules:"].map(crate::i18n::tr_msg);
    let font = egui::TextStyle::Body.resolve(ui.style());
    let label_width = ui.fonts_mut(|fonts| {
        labels
            .iter()
            .map(|label| {
                fonts
                    .layout_no_wrap(label.clone(), font.clone(), egui::Color32::WHITE)
                    .size()
                    .x
            })
            .fold(MIN_LABEL_WIDTH, f32::max)
            .ceil()
    });
    ui.spacing_mut().item_spacing.y = 12.0;
    for (label, value) in labels
        .into_iter()
        .zip([&mut form.destination, &mut form.registered_url])
    {
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(label_width, crate::theme::CONTROL_HEIGHT),
                Layout::right_to_left(Align::Center),
                |ui| ui.add(egui::Label::new(label).wrap_mode(egui::TextWrapMode::Extend)),
            );
            let field_width = ui.available_width().max(80.0);
            ui.add_sized(
                [field_width, crate::theme::CONTROL_HEIGHT],
                crate::ui::controls::singleline(value),
            );
        });
    }
}

fn derive_path_defaults(form: &mut crate::app::SubmoduleForm) {
    let source = form.source.trim().to_owned();
    if form.destination.is_empty() {
        form.destination = source
            .trim_end_matches('/')
            .trim_end_matches('\\')
            .rsplit(['/', '\\', ':'])
            .next()
            .unwrap_or("submodule")
            .trim_end_matches(".git")
            .to_owned();
    }
    if form.registered_url.is_empty() {
        form.registered_url = source;
    }
}

fn show_action_form(ctx: &egui::Context, app: &mut SannyGitApp, action: MenuAction) {
    let palette = app.palette();
    let busy = app.busy();
    let form = &mut app.manager.submodule_form;
    let (title, description, accept) = match action {
        MenuAction::SubmoduleInitialize => (
            "Initialize Submodule",
            "Submodule entries will be added to .git/config. You may pull immediately.",
            "Initialize",
        ),
        MenuAction::SubmoduleSynchronize => (
            "Synchronize Submodules",
            "Submodule entries will be updated in .git/config. You may pull immediately.",
            "Synchronize",
        ),
        MenuAction::SubmoduleReset => (
            "Reset Submodule",
            "Check out the recorded commit without overwriting local changes.",
            "Reset Gitlink",
        ),
        MenuAction::SubmoduleDeactivate => (
            "Deactivate Submodule",
            "Mark the submodule inactive in local Git configuration. Files and commits are preserved.",
            "Deactivate",
        ),
        MenuAction::SubmoduleDeinit => (
            "Deinit Submodule",
            "Remove the submodule working tree and local registration. Git refuses local changes. The recorded gitlink and stored commits remain.",
            "Deinit",
        ),
        _ => (
            "Unregister Submodule",
            "Stage removal of the gitlink and its .gitmodules entry. Keep the submodule directory and commits. Review and commit the parent repository changes.",
            "Unregister",
        ),
    };
    let mut start = false;
    let mut close = false;
    let response = style::modal(ctx, palette, "submodule.form").show(ctx, |ui| {
        ui.set_width(440.0);
        style::setup(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        style::header(ui, palette, title, description);
        style::section(ui, palette.header, egui::Margin::symmetric(14, 10), |ui| {
            ui.add_enabled_ui(!busy, |ui| {
                egui::ComboBox::from_id_salt("submodule.scope")
                    .selected_text(
                        form.path
                            .as_deref()
                            .map(str::to_owned)
                            .unwrap_or_else(|| crate::i18n::tr_msg("All submodules")),
                    )
                    .show_ui(ui, |ui| {
                        if matches!(
                            action,
                            MenuAction::SubmoduleInitialize | MenuAction::SubmoduleSynchronize
                        ) {
                            ui.selectable_value(
                                &mut form.path,
                                None,
                                crate::i18n::tr_msg("All submodules"),
                            );
                        }
                        for entry in &app.manager.submodules {
                            ui.selectable_value(
                                &mut form.path,
                                Some(entry.path.clone()),
                                &entry.path,
                            );
                        }
                    });
                if matches!(
                    action,
                    MenuAction::SubmoduleInitialize | MenuAction::SubmoduleSynchronize
                ) {
                    ui.checkbox(
                        &mut form.pull,
                        crate::i18n::tr_msg("Pull submodule repositories"),
                    );
                }
            });
        });
        style::section(ui, palette.header, egui::Margin::symmetric(14, 10), |ui| {
            style::button_row(ui, |ui| {
                start = ui
                    .add_enabled(!busy, style::primary(accept, palette))
                    .dialog_accept();
                close = ui.add(style::button("Cancel")).dialog_cancel();
            });
        });
    });
    if close || response.should_close() {
        app.manager.dialog = None;
    } else if start {
        let form = app.manager.submodule_form.clone();
        app.run_repository_job(RepositoryJob::SubmoduleWorkflow(form));
    }
}
