use super::controls::dialog_style::DialogResponse;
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
    let response = icons::button(ui, Icon::Folder, "Open directory chooser");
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
        }
    }
    response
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
    app.prepare_clone_wizard();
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
                super::controls::dialog_style::section(
                    ui,
                    palette.header,
                    egui::Margin::symmetric(18, 12),
                    |ui| {
                        ui.horizontal(|ui| {
                            if ui
                                .add(super::controls::dialog_style::button("Cancel"))
                                .dialog_cancel()
                            {
                                action = Some(CloneWizardAction::Cancel);
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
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
                            });
                        });
                    },
                );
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
    let status = crate::i18n::tr_msg(&app.workspace.status);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.add(egui::Spinner::new().size(16.0));
        ui.add(
            egui::Label::new(status)
                .truncate()
                .show_tooltip_when_elided(false),
        )
        .help_text(crate::i18n::tr_msg(&app.workspace.status));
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
        "SannyGit uses your existing Git credential helpers and SSH configuration.",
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
                choose_folder(ui, &mut app.manager.clone_parent);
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
        });
    show_progress(ui, app);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{install_fonts, ThemeChoice};

    #[test]
    fn invalid_clone_step_returns_to_repository_page() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.manager.clone_step = usize::MAX;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| show(ui.ctx(), &mut app));
        output.textures_delta.clear();
        assert_eq!(app.manager.clone_step, 0);
        assert!(!app.busy());
    }

    #[test]
    fn providers_align_left_and_errors_preserve_footer_in_both_themes() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = egui::Context::default();
                install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                let mut footer = None;
                let mut url_field = None;
                for provider in Provider::ALL {
                    app.manager.clone_form.provider = provider;
                    for error in [None, Some("Connection failed. ".repeat(100))] {
                        let quiet = error.is_none();
                        app.workspace.error = error;
                        let mut output = egui::FullOutput::default();
                        for _ in 0..3 {
                            output = ctx.run_ui(
                                egui::RawInput {
                                    screen_rect: Some(egui::Rect::from_min_size(
                                        egui::Pos2::ZERO,
                                        size,
                                    )),
                                    ..Default::default()
                                },
                                |ui| show(ui.ctx(), &mut app),
                            );
                            output.textures_delta.clear();
                        }
                        let text = |label: &str| {
                            output
                                .shapes
                                .iter()
                                .find_map(|shape| match &shape.shape {
                                    egui::Shape::Text(text) if text.galley.job.text == label => {
                                        let rect = text.galley.rect.translate(text.pos.to_vec2());
                                        assert!(
                                            shape.clip_rect.contains_rect(rect),
                                            "Clipped {label}: {rect:?}"
                                        );
                                        assert_eq!(text.galley.rows.len(), 1, "Wrapped {label}");
                                        Some(text.pos)
                                    }
                                    _ => None,
                                })
                                .unwrap_or_else(|| panic!("Missing {label}"))
                        };
                        let left = text(Provider::Url.label()).x;
                        for source in Provider::ALL {
                            assert!((text(source.label()).x - left).abs() < 0.5);
                        }
                        let cancel = text("Cancel");
                        if let Some(previous) = footer {
                            assert!(
                                cancel.distance(previous) < 0.5,
                                "Footer moved for {provider:?}: {previous:?} -> {cancel:?}"
                            );
                        }
                        footer = Some(cancel);
                        assert!(text("Continue").y < size.y);
                        assert!(
                            !output.shapes.iter().any(|shape| shape_contains_text(
                                &shape.shape,
                                "Local repository:"
                            )),
                            "Local repository label should be folded into the folder button"
                        );
                        if quiet && provider == Provider::Url {
                            url_field = Some(path_field_rect(&output.shapes));
                            assert_steps_panel_reaches_page_bottom(&output.shapes);
                            let mut previous = text("› Repository");
                            for label in ["Selection", "Local Directory"] {
                                let pos = text(label);
                                assert!(
                                    (pos.x - previous.x).abs() < 1.0 && pos.y > previous.y + 8.0,
                                    "step labels should stack: {label} at {pos:?}, previous {previous:?}"
                                );
                                previous = pos;
                            }
                        }
                        if quiet && provider == Provider::GitHub {
                            let hosted = path_field_rect(&output.shapes);
                            let local = url_field.expect("URL path field");
                            let reserved = icons::BUTTON_SIZE + 10.0;
                            assert!(
                                (local.left() - hosted.left()).abs() < 0.5,
                                "path fields drifted: local {local:?} hosted {hosted:?}"
                            );
                            assert!(
                                (hosted.right() - local.right() - reserved).abs() < 1.5,
                                "URL path field should leave room for the folder button: local {local:?} hosted {hosted:?}"
                            );
                            assert!((local.height() - crate::theme::CONTROL_HEIGHT).abs() < 0.6);
                        }
                        assert!(!app.busy(), "Rendering must not start Git operations");
                    }
                }
            }
        }
    }

    fn shape_contains_text(shape: &egui::Shape, label: &str) -> bool {
        match shape {
            egui::Shape::Text(text) => text.galley.job.text == label,
            egui::Shape::Vec(shapes) => {
                shapes.iter().any(|shape| shape_contains_text(shape, label))
            }
            _ => false,
        }
    }

    fn shape_rects(shape: &egui::Shape, rects: &mut Vec<egui::Rect>) {
        match shape {
            egui::Shape::Rect(rect) => rects.push(rect.rect),
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    shape_rects(shape, rects);
                }
            }
            _ => {}
        }
    }

    fn assert_steps_panel_reaches_page_bottom(shapes: &[egui::epaint::ClippedShape]) {
        let mut rects = Vec::new();
        for shape in shapes {
            shape_rects(&shape.shape, &mut rects);
        }
        let steps = ["› Repository", "› Selection", "› Local Directory"]
            .into_iter()
            .find_map(|label| {
                shapes.iter().find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == label => Some(text.pos),
                    _ => None,
                })
            })
            .expect("current step label");
        let panel = rects
            .iter()
            .copied()
            .filter(|rect| rect.contains(steps) && rect.width() < 220.0 && rect.height() > 250.0)
            .min_by(|left, right| {
                left.width()
                    .partial_cmp(&right.width())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .expect("steps panel");
        let header = rects
            .iter()
            .copied()
            .filter(|rect| rect.width() > 700.0 && rect.bottom() <= panel.top() + 1.0)
            .max_by(|left, right| left.bottom().total_cmp(&right.bottom()))
            .expect("full-width header above steps panel");
        assert!(
            (panel.top() - header.bottom()).abs() < 1.0,
            "steps panel should start directly below header: header {header:?}, panel {panel:?}"
        );
        let page_bottom = rects
            .iter()
            .filter(|rect| {
                rect.left() >= panel.right() - 1.0
                    && rect.top() >= panel.top() - 1.0
                    && rect.width() > 400.0
            })
            .map(|rect| rect.bottom())
            .fold(panel.top(), f32::max);
        assert!(
            (panel.bottom() - page_bottom).abs() < 1.0,
            "steps panel should reach the dialog bottom: panel {panel:?} page bottom {page_bottom}"
        );
    }

    fn assert_progress_follows_repository_field(shapes: &[egui::epaint::ClippedShape]) {
        let field = path_field_rect(shapes);
        let status = shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text)
                    if text.galley.job.text.starts_with("Inspecting repository") =>
                {
                    Some(text.pos)
                }
                _ => None,
            })
            .expect("progress status");
        assert!(
            status.y > field.bottom() && status.y < field.bottom() + 40.0,
            "progress should sit under the repository field: field {field:?} status {status:?}"
        );
        assert!(
            status.x > field.left() + 12.0 && status.x < field.left() + 40.0,
            "progress text should follow the spinner: field {field:?} status {status:?}"
        );
    }

    fn path_field_rect(shapes: &[egui::epaint::ClippedShape]) -> egui::Rect {
        let mut rects = Vec::new();
        for shape in shapes {
            shape_rects(&shape.shape, &mut rects);
        }
        let label = shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text)
                    if text.galley.job.text == "Repository URL or local path:"
                        || text.galley.job.text == "Repository path or clone URL:" =>
                {
                    Some(text.pos)
                }
                _ => None,
            })
            .expect("repository path label");
        rects
            .into_iter()
            .filter(|rect| {
                rect.top() >= label.y
                    && rect.top() < label.y + 40.0
                    && (rect.height() - crate::theme::CONTROL_HEIGHT).abs() < 0.6
                    && rect.width() > 80.0
            })
            .max_by(|left, right| {
                left.width()
                    .partial_cmp(&right.width())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .expect("repository path field")
    }

    #[test]
    fn url_repository_path_and_folder_share_a_row() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        let mut value = String::new();
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(360.0, 40.0),
                )),
                ..Default::default()
            },
            |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let (field, folder) =
                    url_repository_row(ui, &mut value, "https://example/repo.git");
                assert!((field.rect.height() - crate::theme::CONTROL_HEIGHT).abs() < 0.6);
                assert!((folder.rect.width() - icons::BUTTON_SIZE).abs() < 0.6);
                assert!((folder.rect.height() - icons::BUTTON_SIZE).abs() < 0.6);
                assert!((field.rect.center().y - folder.rect.center().y).abs() < 0.6);
                assert!((folder.rect.left() - field.rect.right() - 10.0).abs() < 0.6);
                assert!(folder.rect.right() <= 360.5);
            },
        );
        output.textures_delta.clear();
    }

    #[test]
    fn clone_wizard_outer_size_stays_fixed_across_steps() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = egui::Context::default();
                install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                app.manager.clone_branches = vec!["main".into(), "feature/very-long-name".into()];
                app.manager.clone_options.branch = "main".into();
                app.manager.clone_parent = "D:/repos".into();
                app.manager.clone_name = "repository".into();
                let mut expected: Option<egui::Rect> = None;
                for (step, provider, busy) in [
                    (0, Provider::Url, false),
                    (0, Provider::GitHubEnterprise, false),
                    (1, Provider::Url, false),
                    (2, Provider::Url, false),
                    (0, Provider::AzureServer, true),
                    (2, Provider::Url, true),
                ] {
                    app.manager.clone_step = step;
                    app.manager.clone_form.provider = provider;
                    app.workspace.commit.generating_message = busy;
                    app.workspace.status = if busy {
                        "Inspecting repository ".repeat(40)
                    } else {
                        String::new()
                    };
                    let mut rect = egui::Rect::NOTHING;
                    let mut shapes = Vec::new();
                    for _ in 0..3 {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    size,
                                )),
                                ..Default::default()
                            },
                            |ui| show(ui.ctx(), &mut app),
                        );
                        rect = ctx
                            .memory(|memory| memory.area_rect(egui::Id::unique("clone.wizard")))
                            .unwrap_or(egui::Rect::NOTHING);
                        shapes = std::mem::take(&mut output.shapes);
                        output.textures_delta.clear();
                    }
                    assert!(
                        rect.width() > 740.0
                            && rect.width() < 790.0
                            && rect.height() < size.y - 40.0,
                        "clone wizard should stay a fixed dialog, got {rect:?} at {size:?}"
                    );
                    if let Some(previous) = expected {
                        assert!(
                            (rect.width() - previous.width()).abs() < 0.5
                                && (rect.height() - previous.height()).abs() < 0.5,
                            "clone wizard resized for step {step} provider {provider:?} busy {busy} theme {theme:?} screen {size:?}: {previous:?} -> {rect:?}"
                        );
                    }
                    expected = Some(rect);
                    assert_steps_panel_reaches_page_bottom(&shapes);
                    if busy && step == 0 {
                        assert_progress_follows_repository_field(&shapes);
                    }
                    if !busy {
                        assert!(!app.busy(), "rendering must not start Git operations");
                    }
                    assert_eq!(app.manager.clone_step, step);
                }
            }
        }
    }
}
