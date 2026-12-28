use crate::{
    app::SannyGitApp,
    ui::controls::{
        dialog_style::DialogResponse,
        icons::{self, Icon},
        tooltips::TooltipResponse,
    },
};
use eframe::egui::{
    Align, Button, Frame, Layout, Margin, RichText, ScrollArea, StrokeKind, TextEdit, Ui, Vec2,
};
const TAG_DIALOG_DEFAULT_SIZE: Vec2 = Vec2::new(500.0, 434.0);
const TAG_DIALOG_MIN_SIZE: Vec2 = Vec2::new(460.0, 390.0);
/// Footer bar: vertical margin 10 + 10 and a 28px action row.
const TAG_FOOTER_HEIGHT: f32 = 48.0;
const TAG_BODY_MIN_HEIGHT: f32 = 220.0;
const TAG_EDITOR_MIN_HEIGHT: f32 = 60.0;

pub(super) fn tag_dialog(ui: &mut Ui, app: &mut SannyGitApp) {
    if !app.branches.tag_dialog_open {
        return;
    }
    let ctx = ui.ctx().clone();
    let palette = app.palette();
    let tag_names = crate::branches::tags_newest_first(&app.branches.entries);
    let mut keep = true;
    let busy = app.busy();
    let generating = app.branches.suggesting_tag;
    let inputs_enabled = !busy && !generating;
    let title = if app.branches.tag_from_commit.is_some() {
        "Add tag to selected commit"
    } else {
        "Add tag to current branch (HEAD)"
    };
    crate::ui::controls::dialog_style::DialogScaffold::new(
        "branches.add.tag",
        TAG_DIALOG_DEFAULT_SIZE.x,
    )
    .resizable(TAG_DIALOG_DEFAULT_SIZE, TAG_DIALOG_MIN_SIZE)
    .header(
        title,
        "Enter the name of the tag to create. If entering a message, an annotated tag is created.",
        Icon::Tag,
    )
    .show(&ctx, palette, |ui| {
        let body_height = (ui.available_height() - TAG_FOOTER_HEIGHT).max(TAG_BODY_MIN_HEIGHT);
        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), body_height),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_min_height(body_height);
                crate::ui::controls::dialog_style::section(
                    ui,
                    palette.header,
                    Margin::same(18),
                    |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    if let Some(hash) = &app.branches.tag_from_commit {
                        ui.label(RichText::new(&hash[..12]).monospace())
                            .help_text(hash);
                    }
                    let mut picked_tag = None;
                    ui.horizontal(|ui| {
                        ui.label(crate::i18n::tr_msg("Tag:"));
                        let combo_width = ui.available_width().max(40.0);
                        ui.add_enabled_ui(inputs_enabled, |ui| {
                            let (combo, picked) =
                                crate::ui::controls::editable_combobox::show_with_selection(
                                    ui,
                                    ui.make_persistent_id("tag.name"),
                                    &mut app.branches.new_tag_name,
                                    &tag_names,
                                    combo_width,
                                    palette,
                                    "No existing tags",
                                );
                            picked_tag = picked;
                            if generating {
                                let time = ui.input(|input| input.time);
                                crate::ui::commit_panel::draw_generation_animation(
                                    ui,
                                    combo.rect,
                                    time,
                                    palette,
                                );
                            }
                        });
                    });
                    if let Some(tag_name) = picked_tag {
                        app.load_tag_message_for_dialog(&ctx, &tag_name);
                    }
                    ui.label(crate::i18n::tr_msg("Annotated Tag Message:"));
                    let editor_width = ui.available_width();
                    let spacing_y = ui.spacing().item_spacing.y;
                    let below_editor = spacing_y
                        + ui.spacing().interact_size.y
                        + spacing_y
                        + crate::theme::CONTROL_HEIGHT;
                    let editor_height =
                        (ui.available_height() - below_editor).max(TAG_EDITOR_MIN_HEIGHT);
                    let corner_radius = ui.visuals().widgets.inactive.corner_radius;
                    let editor = ui
                        .add_enabled_ui(inputs_enabled, |ui| {
                            ui.set_max_width(editor_width);
                            let editor = Frame::new()
                                .fill(ui.visuals().text_edit_bg_color())
                                .corner_radius(corner_radius)
                                .show(ui, |ui| {
                                    ui.set_max_width(editor_width);
                                    ScrollArea::vertical()
                                        .id_salt("tag.message.scroll")
                                        .max_width(editor_width)
                                        .min_scrolled_height(editor_height)
                                        .max_height(editor_height)
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            let response = ui.add(
                                                TextEdit::multiline(
                                                    &mut app.branches.new_tag_message,
                                                )
                                                .frame(
                                                    Frame::NONE
                                                        .inner_margin(Margin::symmetric(6, 4)),
                                                )
                                                .desired_rows(1)
                                                .desired_width(ui.available_width())
                                                .min_size(Vec2::new(0.0, editor_height)),
                                            );
                                            crate::ui::controls::dialog_style::preserve_multiline_enter(
                                                &response,
                                            );
                                            if response.changed() {
                                                app.branches.cancel_tag_message_load();
                                            }
                                            response
                                        })
                                        .inner
                                });
                            let border = if editor.inner.has_focus() {
                                ui.visuals().widgets.hovered.bg_stroke
                            } else {
                                ui.style().interact(&editor.inner).bg_stroke
                            };
                            ui.painter().rect_stroke(
                                editor.response.rect,
                                corner_radius,
                                border,
                                StrokeKind::Inside,
                            );
                            if generating {
                                let time = ui.input(|input| input.time);
                                crate::ui::commit_panel::draw_generation_animation(
                                    ui,
                                    editor.response.rect,
                                    time,
                                    palette,
                                );
                            }
                            editor
                        })
                        .inner;
                    let _ = editor;
                    ui.add_enabled_ui(inputs_enabled, |ui| {
                        ui.checkbox(
                            &mut app.branches.new_tag_sign,
                            crate::i18n::tr_msg("Sign tag (GPG / SSH)"),
                        )
                        .help_text(crate::i18n::tr_msg(
                            "Create a signed annotated tag (-s, or -u when a signing key is specified).",
                        ));
                        ui.add_enabled_ui(app.branches.new_tag_sign, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(crate::i18n::tr_msg("Signing key:"));
                                ui.add(
                                    crate::ui::controls::singleline(
                                        &mut app.branches.new_tag_signing_key,
                                    )
                                    .id_salt("tag.signing_key")
                                    .desired_width(ui.available_width())
                                    .hint_text(crate::i18n::tr_msg(
                                        "Default Git signing key (optional -u)",
                                    )),
                                );
                            });
                        });
                    });
                },
            );
            },
        );
        crate::ui::controls::dialog_style::footer(ui, palette, |ui| {
                let blocker = app.create_tag_blocker();
                        if ui
                            .add_enabled(
                                blocker.is_none(),
                                crate::ui::controls::dialog_style::button("Add Tag & Push"),
                            )
                            .disabled_help_text(crate::i18n::tr_blocker(blocker))
                            .on_hover_text(crate::i18n::tr_msg(
                                "Create the tag and push it to the current remote",
                            ))
                            .clicked()
                        {
                            app.create_tag(true);
                        }
                        if ui
                            .add_enabled(
                                blocker.is_none(),
                                crate::ui::controls::dialog_style::primary("Add Tag", palette),
                            )
                            .disabled_help_text(crate::i18n::tr_blocker(blocker))
                            .dialog_accept()
                        {
                            app.create_tag(false);
                        }
                        if ui
                            .add_enabled(!busy, crate::ui::controls::dialog_style::button("Cancel"))
                            .dialog_cancel()
                        {
                            keep = false;
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            let blocker = app.suggest_tag_blocker();
                            let enabled = generating || blocker.is_none();
                            let icon = if generating {
                                Icon::Stop
                            } else {
                                Icon::Sparkles
                            };
                            let icon_color = if enabled {
                                palette.text
                            } else {
                                palette.muted
                            };
                            let generate_label = crate::i18n::tr_msg("Generate");
                            let stop_label = crate::i18n::tr_msg("Stop");
                            let font = eframe::egui::TextStyle::Button.resolve(ui.style());
                            let text_width = ui.fonts_mut(|fonts| {
                                let g = fonts
                                    .layout_no_wrap(generate_label.clone(), font.clone(), icon_color)
                                    .size()
                                    .x;
                                let s = fonts
                                    .layout_no_wrap(stop_label.clone(), font, icon_color)
                                    .size()
                                    .x;
                                g.max(s)
                            });
                            let button_width = (14.0
                                + ui.spacing().icon_spacing
                                + text_width
                                + ui.spacing().button_padding.x * 2.0)
                                .ceil();
                            let label = if generating {
                                stop_label
                            } else {
                                generate_label
                            };
                            let button = ui
                                .add_enabled(
                                    enabled,
                                    Button::image_and_text(
                                        icons::image(icon, icon_color, 14.0),
                                        label,
                                    )
                                    .min_size(Vec2::new(
                                        button_width,
                                        crate::theme::CONTROL_HEIGHT,
                                    )),
                                )
                                .help_text(if generating {
                                    crate::i18n::tr_msg("Cancel tag suggestion")
                                } else {
                                    crate::i18n::tr_msg(
                                        "Suggest a tag name and message from the tag history",
                                    )
                                })
                                .disabled_help_text(crate::i18n::tr_blocker(blocker));
                            if button.clicked() {
                                if generating {
                                    app.cancel_tag_suggestion();
                                } else {
                                    app.suggest_tag();
                                }
                            }
                        });
            });
        });
    if !keep {
        if app.branches.suggesting_tag {
            app.cancel_tag_suggestion();
        }
        app.branches.tag_dialog_open = false;
        app.branches.tag_from_commit = None;
        app.branches.new_tag_name.clear();
        app.branches.new_tag_message.clear();
        app.branches.cancel_tag_message_load();
        app.branches.new_tag_sign = false;
        app.branches.new_tag_signing_key.clear();
    }
}

pub(super) fn rename_dialog(ui: &mut Ui, app: &mut SannyGitApp) {
    if app.branches.rename_branch_dialog.is_none() {
        return;
    }
    let ctx = ui.ctx().clone();
    let palette = app.palette();
    let mut cancel = false;
    crate::ui::controls::dialog_style::DialogScaffold::new("branches.rename", 440.0)
        .header(
            "Rename local branch",
            "Choose a new local name. The remote branch keeps its name.",
            Icon::Branch,
        )
        .show(&ctx, palette, |ui| {
            let busy = app.busy();
            crate::ui::controls::dialog_style::section(
                ui,
                palette.header,
                eframe::egui::Margin::same(18),
                |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    if let Some(dialog) = &mut app.branches.rename_branch_dialog {
                        ui.add(
                            eframe::egui::Label::new(
                                dialog
                                    .source
                                    .strip_prefix("refs/heads/")
                                    .unwrap_or(&dialog.source),
                            )
                            .truncate()
                            .show_tooltip_when_elided(false),
                        )
                        .help_text(&dialog.source);
                        ui.add_enabled(
                            !busy,
                            crate::ui::controls::singleline(&mut dialog.name)
                                .desired_width(f32::INFINITY),
                        );
                    }
                    let blocker = app.rename_branch_blocker();
                    let status = crate::i18n::tr_or(blocker, "Ready to rename");
                    ui.add(
                        eframe::egui::Label::new(
                            RichText::new(&status).small().color(palette.muted),
                        )
                        .truncate()
                        .show_tooltip_when_elided(false),
                    )
                    .help_text(status);
                },
            );
            crate::ui::controls::dialog_style::footer(ui, palette, |ui| {
                let blocker = app.rename_branch_blocker();
                if ui
                    .add_enabled(
                        blocker.is_none(),
                        crate::ui::controls::dialog_style::primary("Rename", palette),
                    )
                    .disabled_help_text(crate::i18n::tr_blocker(blocker))
                    .dialog_accept()
                {
                    app.rename_branch();
                }
                if ui
                    .add_enabled(!busy, crate::ui::controls::dialog_style::button("Cancel"))
                    .dialog_cancel()
                {
                    cancel = true;
                }
            });
        });
    if cancel {
        app.branches.rename_branch_dialog = None;
    }
}

pub(super) fn create_dialog(ui: &mut Ui, app: &mut SannyGitApp) {
    if !app.branches.branch_dialog_open {
        return;
    }
    let ctx = ui.ctx().clone();
    let palette = app.palette();
    let busy = app.busy();
    let mut cancel = false;
    let description = if app.branches.create_from_commit.is_some() {
        "Create a local branch from the selected commit."
    } else {
        "Create a local branch from the current HEAD."
    };
    crate::ui::controls::dialog_style::DialogScaffold::new("branches.create", 440.0)
        .header("Create branch", description, Icon::Branch)
        .show(&ctx, palette, |ui| {
            crate::ui::controls::dialog_style::section(
                ui,
                palette.header,
                eframe::egui::Margin::same(18),
                |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    let source = if let Some(hash) = &app.branches.create_from_commit {
                        crate::i18n::tr_args("Create from commit %{commit}", &[("commit", hash)])
                    } else {
                        crate::i18n::tr_args(
                            "Create from HEAD (%{branch})",
                            &[("branch", &app.branches.current_branch)],
                        )
                    };
                    ui.add(
                        eframe::egui::Label::new(&source)
                            .truncate()
                            .show_tooltip_when_elided(false),
                    )
                    .help_text(&source);
                    ui.add_enabled_ui(!busy, |ui| {
                        ui.add(
                            crate::ui::controls::singleline(&mut app.branches.new_branch_name)
                                .hint_text("feature/my-change")
                                .desired_width(f32::INFINITY),
                        );
                        ui.checkbox(
                            &mut app.branches.switch_to_new_branch,
                            crate::i18n::tr_msg("Switch to the new branch"),
                        );
                    });
                    let blocker = app.create_branch_blocker();
                    let status = crate::i18n::tr_or(blocker, "Ready to create");
                    ui.add(
                        eframe::egui::Label::new(
                            RichText::new(&status).small().color(palette.muted),
                        )
                        .truncate()
                        .show_tooltip_when_elided(false),
                    )
                    .help_text(status);
                },
            );
            crate::ui::controls::dialog_style::footer(ui, palette, |ui| {
                let blocker = app.create_branch_blocker();
                if ui
                    .add_enabled(
                        blocker.is_none(),
                        crate::ui::controls::dialog_style::primary("Create", palette),
                    )
                    .disabled_help_text(crate::i18n::tr_blocker(blocker))
                    .dialog_accept()
                {
                    app.create_branch();
                }
                if ui
                    .add_enabled(!busy, crate::ui::controls::dialog_style::button("Cancel"))
                    .dialog_cancel()
                {
                    cancel = true;
                }
            });
        });
    if cancel {
        app.branches.branch_dialog_open = false;
        app.branches.create_from_commit = None;
    }
}
