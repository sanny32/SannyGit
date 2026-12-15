use eframe::egui::{self, Align, ComboBox, Layout, RichText, TextWrapMode, Ui};

#[cfg(test)]
mod tests;

use super::controls::dialog_style::{self as style, DialogResponse};
use super::controls::tooltips::TooltipResponse;
use crate::{
    app::{RepositoryJob as Job, SannyGitApp, SubtreeDialogKind, SubtreeForm},
    subtree::SubtreeContext,
    theme::CONTROL_HEIGHT,
};

const DIALOG_WIDTH: f32 = 560.0;
const MIN_LABEL_WIDTH: f32 = 116.0;
const PICKER_WIDTH: f32 = 124.0;

pub fn show(ctx: &egui::Context, app: &mut SannyGitApp, kind: SubtreeDialogKind) {
    let palette = app.palette();
    let busy = app.busy();
    let loaded = app.manager.subtree_loaded;
    let context = app.manager.subtree_context.clone();
    app.manager.subtree_form.kind = kind;

    let mut close = false;
    let mut submit = false;
    let modal_id = match kind {
        SubtreeDialogKind::Add => "remote.subtree.add",
        SubtreeDialogKind::Merge => "remote.subtree.merge",
        SubtreeDialogKind::Push => "remote.subtree.push",
        SubtreeDialogKind::Reset => "remote.subtree.reset",
        SubtreeDialogKind::Split => "remote.subtree.split",
    };
    let response = style::modal(ctx, palette, modal_id).show(ctx, |ui| {
        ui.set_width(DIALOG_WIDTH.min(ctx.content_rect().width() - 48.0));
        style::setup(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        style::header(ui, palette, kind.title(), kind.description());
        style::section(ui, palette.header, egui::Margin::same(18), |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.add_enabled_ui(!busy, |ui| {
                let label_width = measure_label_width(ui, kind);
                let form = &mut app.manager.subtree_form;
                prefix_row(ui, label_width, kind, form, &context, loaded, palette.muted);
                match kind {
                    SubtreeDialogKind::Add | SubtreeDialogKind::Merge => {
                        repository_row(ui, label_width, kind, form, &context, false);
                        target_ref_row(ui, label_width, kind, form, &context);
                        message_row(ui, label_width, form, true);
                    }
                    SubtreeDialogKind::Push => {
                        repository_row(ui, label_width, kind, form, &context, true);
                        refspec_row(ui, label_width, form, &context);
                        annotate_row(ui, label_width, form);
                    }
                    SubtreeDialogKind::Reset => {
                        repository_row(ui, label_width, kind, form, &context, false);
                        target_ref_row(ui, label_width, kind, form, &context);
                        message_row(ui, label_width, form, form.commit_reset);
                    }
                    SubtreeDialogKind::Split => {
                        branch_row(ui, label_width, form, &context);
                        source_ref_row(ui, label_width, form, &context);
                        onto_row(ui, label_width, form);
                        annotate_row(ui, label_width, form);
                        message_row(ui, label_width, form, form.rejoin);
                    }
                }
                options_section(ui, label_width, kind, form, palette.warning);
            });
        });
        style::section(ui, palette.header, egui::Margin::symmetric(18, 12), |ui| {
            let can_submit = !busy && form_ready(&app.manager.subtree_form);
            style::button_row(ui, |ui| {
                submit = ui
                    .add_enabled(can_submit, style::primary(kind.action_label(), palette))
                    .disabled_help_text(crate::i18n::tr_msg(missing_fields_hint(kind)))
                    .dialog_accept();
                close = ui
                    .add_enabled(!busy, style::button("Cancel"))
                    .dialog_cancel();
            });
        });
    });

    if submit {
        let form = app.manager.subtree_form.clone();
        app.run_repository_job(Job::SubtreeWorkflow(form));
    } else if close || (response.should_close() && !busy) {
        app.manager.dialog = None;
    }
}

fn label_keys_for(kind: SubtreeDialogKind) -> &'static [&'static str] {
    match kind {
        SubtreeDialogKind::Add | SubtreeDialogKind::Merge | SubtreeDialogKind::Reset => {
            &["Directory:", "Repository:", "Commit / Ref:", "Message:"]
        }
        SubtreeDialogKind::Push => &["Directory:", "Repository:", "Target Branch:", "Annotate:"],
        SubtreeDialogKind::Split => &[
            "Directory:",
            "Branch:",
            "Source Commit:",
            "Onto:",
            "Annotate:",
            "Message:",
        ],
    }
}

fn measure_label_width(ui: &mut Ui, kind: SubtreeDialogKind) -> f32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    ui.fonts_mut(|fonts| {
        label_keys_for(kind)
            .iter()
            .map(|key| {
                fonts
                    .layout_no_wrap(crate::i18n::tr_msg(key), font.clone(), egui::Color32::WHITE)
                    .size()
                    .x
            })
            .fold(MIN_LABEL_WIDTH, f32::max)
            .ceil()
    })
}

fn form_row(ui: &mut Ui, label_width: f32, label_key: &str, content: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.allocate_ui_with_layout(
            egui::vec2(label_width, CONTROL_HEIGHT),
            Layout::right_to_left(Align::Center),
            |ui| {
                ui.add(
                    egui::Label::new(crate::i18n::tr_msg(label_key))
                        .wrap_mode(TextWrapMode::Extend),
                );
            },
        );
        content(ui);
    });
}

fn form_ready(form: &SubtreeForm) -> bool {
    let has_prefix = !form.prefix.trim().is_empty();
    let has_repo = !form.repository.trim().is_empty();
    let has_ref = !form.target_ref.trim().is_empty();
    match form.kind {
        SubtreeDialogKind::Add | SubtreeDialogKind::Merge | SubtreeDialogKind::Reset => {
            has_prefix && has_ref
        }
        SubtreeDialogKind::Push => has_prefix && has_repo && has_ref,
        SubtreeDialogKind::Split => has_prefix,
    }
}

fn missing_fields_hint(kind: SubtreeDialogKind) -> &'static str {
    match kind {
        SubtreeDialogKind::Add | SubtreeDialogKind::Merge | SubtreeDialogKind::Reset => {
            "Enter a subtree directory and a branch, tag, or commit."
        }
        SubtreeDialogKind::Push => {
            "Enter a subtree directory, repository or remote, and target branch."
        }
        SubtreeDialogKind::Split => "Enter a subtree directory path.",
    }
}

fn prefix_row(
    ui: &mut Ui,
    label_width: f32,
    kind: SubtreeDialogKind,
    form: &mut SubtreeForm,
    context: &SubtreeContext,
    loaded: bool,
    muted: egui::Color32,
) {
    form_row(ui, label_width, "Directory:", |ui| {
        let show_picker = kind != SubtreeDialogKind::Add && !context.subtrees.is_empty();
        let reserved = if show_picker {
            PICKER_WIDTH + 8.0
        } else if !loaded {
            76.0
        } else {
            0.0
        };
        let field_width = (ui.available_width() - reserved).max(120.0);
        ui.add_sized(
            [field_width, CONTROL_HEIGHT],
            super::controls::singleline(&mut form.prefix)
                .hint_text(crate::i18n::tr_msg("e.g. libs/shared")),
        );
        if show_picker {
            ComboBox::from_id_salt(("subtree.prefix.pick", kind))
                .selected_text(crate::i18n::tr_msg("Detected…"))
                .width(PICKER_WIDTH)
                .show_ui(ui, |ui| {
                    for info in &context.subtrees {
                        if ui
                            .selectable_label(form.prefix == info.prefix, &info.prefix)
                            .clicked()
                        {
                            form.prefix = info.prefix.clone();
                        }
                    }
                });
        } else if !loaded {
            ui.label(RichText::new(crate::i18n::tr_msg("Loading…")).color(muted));
        }
    });
}

fn repository_row(
    ui: &mut Ui,
    label_width: f32,
    kind: SubtreeDialogKind,
    form: &mut SubtreeForm,
    context: &SubtreeContext,
    required: bool,
) {
    let hint = if required {
        "Remote name, URL, or local repository path"
    } else {
        "Optional remote name, URL, or local path"
    };
    form_row(ui, label_width, "Repository:", |ui| {
        let show_picker = !context.remotes.is_empty();
        let reserved = if show_picker { PICKER_WIDTH + 8.0 } else { 0.0 };
        let field_width = (ui.available_width() - reserved).max(120.0);
        ui.add_sized(
            [field_width, CONTROL_HEIGHT],
            super::controls::singleline(&mut form.repository).hint_text(crate::i18n::tr_msg(hint)),
        );
        if show_picker {
            ComboBox::from_id_salt(("subtree.remote.pick", kind))
                .selected_text(crate::i18n::tr_msg("Remotes…"))
                .width(PICKER_WIDTH)
                .show_ui(ui, |ui| {
                    for remote in &context.remotes {
                        if ui
                            .selectable_label(form.repository == *remote, remote)
                            .clicked()
                        {
                            form.repository = remote.clone();
                        }
                    }
                });
        }
    });
}

fn target_ref_row(
    ui: &mut Ui,
    label_width: f32,
    kind: SubtreeDialogKind,
    form: &mut SubtreeForm,
    context: &SubtreeContext,
) {
    form_row(ui, label_width, "Commit / Ref:", |ui| {
        let show_picker = !context.branches.is_empty();
        let reserved = if show_picker { PICKER_WIDTH + 8.0 } else { 0.0 };
        let field_width = (ui.available_width() - reserved).max(120.0);
        ui.add_sized(
            [field_width, CONTROL_HEIGHT],
            super::controls::singleline(&mut form.target_ref)
                .hint_text(crate::i18n::tr_msg("Branch, tag, or commit (e.g. main)")),
        );
        if show_picker {
            ComboBox::from_id_salt(("subtree.ref.pick", kind))
                .selected_text(crate::i18n::tr_msg("Branches…"))
                .width(PICKER_WIDTH)
                .show_ui(ui, |ui| {
                    for branch in &context.branches {
                        if ui
                            .selectable_label(form.target_ref == *branch, branch)
                            .clicked()
                        {
                            form.target_ref = branch.clone();
                        }
                    }
                });
        }
    });
}

fn refspec_row(ui: &mut Ui, label_width: f32, form: &mut SubtreeForm, context: &SubtreeContext) {
    form_row(ui, label_width, "Target Branch:", |ui| {
        let show_picker = !context.branches.is_empty();
        let reserved = if show_picker { PICKER_WIDTH + 8.0 } else { 0.0 };
        let field_width = (ui.available_width() - reserved).max(120.0);
        ui.add_sized(
            [field_width, CONTROL_HEIGHT],
            super::controls::singleline(&mut form.target_ref)
                .hint_text(crate::i18n::tr_msg("e.g. main")),
        );
        if show_picker {
            ComboBox::from_id_salt("subtree.push.branch.pick")
                .selected_text(crate::i18n::tr_msg("Branches…"))
                .width(PICKER_WIDTH)
                .show_ui(ui, |ui| {
                    for branch in &context.branches {
                        if ui
                            .selectable_label(form.target_ref == *branch, branch)
                            .clicked()
                        {
                            form.target_ref = branch.clone();
                        }
                    }
                });
        }
    });
}

fn branch_row(ui: &mut Ui, label_width: f32, form: &mut SubtreeForm, context: &SubtreeContext) {
    form_row(ui, label_width, "Branch:", |ui| {
        let show_picker = !context.branches.is_empty();
        let reserved = if show_picker { PICKER_WIDTH + 8.0 } else { 0.0 };
        let field_width = (ui.available_width() - reserved).max(120.0);
        ui.add_sized(
            [field_width, CONTROL_HEIGHT],
            super::controls::singleline(&mut form.branch)
                .hint_text(crate::i18n::tr_msg("Optional local branch (-b)")),
        );
        if show_picker {
            ComboBox::from_id_salt("subtree.split.branch.pick")
                .selected_text(crate::i18n::tr_msg("Branches…"))
                .width(PICKER_WIDTH)
                .show_ui(ui, |ui| {
                    for branch in &context.branches {
                        if ui
                            .selectable_label(form.branch == *branch, branch)
                            .clicked()
                        {
                            form.branch = branch.clone();
                        }
                    }
                });
        }
    });
}

fn source_ref_row(ui: &mut Ui, label_width: f32, form: &mut SubtreeForm, context: &SubtreeContext) {
    form_row(ui, label_width, "Source Commit:", |ui| {
        let show_picker = !context.branches.is_empty();
        let reserved = if show_picker { PICKER_WIDTH + 8.0 } else { 0.0 };
        let field_width = (ui.available_width() - reserved).max(120.0);
        ui.add_sized(
            [field_width, CONTROL_HEIGHT],
            super::controls::singleline(&mut form.source_ref).hint_text(crate::i18n::tr_msg(
                "Optional commit or ref (defaults to HEAD)",
            )),
        );
        if show_picker {
            ComboBox::from_id_salt("subtree.split.source.pick")
                .selected_text(crate::i18n::tr_msg("Branches…"))
                .width(PICKER_WIDTH)
                .show_ui(ui, |ui| {
                    for branch in &context.branches {
                        if ui
                            .selectable_label(form.source_ref == *branch, branch)
                            .clicked()
                        {
                            form.source_ref = branch.clone();
                        }
                    }
                });
        }
    });
}

fn onto_row(ui: &mut Ui, label_width: f32, form: &mut SubtreeForm) {
    form_row(ui, label_width, "Onto:", |ui| {
        let field_width = ui.available_width().max(120.0);
        ui.add_sized(
            [field_width, CONTROL_HEIGHT],
            super::controls::singleline(&mut form.onto).hint_text(crate::i18n::tr_msg(
                "Optional commit to connect onto (--onto)",
            )),
        );
    });
}

fn annotate_row(ui: &mut Ui, label_width: f32, form: &mut SubtreeForm) {
    form_row(ui, label_width, "Annotate:", |ui| {
        let field_width = ui.available_width().max(120.0);
        ui.add_sized(
            [field_width, CONTROL_HEIGHT],
            super::controls::singleline(&mut form.annotate).hint_text(crate::i18n::tr_msg(
                "Optional prefix for split commit messages",
            )),
        );
    });
}

fn message_row(ui: &mut Ui, label_width: f32, form: &mut SubtreeForm, enabled: bool) {
    form_row(ui, label_width, "Message:", |ui| {
        let field_width = ui.available_width().max(120.0);
        ui.add_enabled_ui(enabled, |ui| {
            ui.add_sized(
                [field_width, CONTROL_HEIGHT],
                super::controls::singleline(&mut form.message)
                    .hint_text(crate::i18n::tr_msg("Optional commit message")),
            );
        });
    });
}

fn options_section(
    ui: &mut Ui,
    label_width: f32,
    kind: SubtreeDialogKind,
    form: &mut SubtreeForm,
    warning_color: egui::Color32,
) {
    ui.horizontal(|ui| {
        ui.add_space(label_width + 8.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            match kind {
                SubtreeDialogKind::Add | SubtreeDialogKind::Merge => {
                    ui.checkbox(
                        &mut form.squash,
                        crate::i18n::tr_msg("Squash into a single commit"),
                    );
                }
                SubtreeDialogKind::Push | SubtreeDialogKind::Split => {
                    ui.checkbox(
                        &mut form.rejoin,
                        crate::i18n::tr_msg("Rejoin generated history"),
                    );
                    ui.checkbox(
                        &mut form.ignore_joins,
                        crate::i18n::tr_msg("Ignore prior rejoin commits"),
                    );
                }
                SubtreeDialogKind::Reset => {
                    ui.checkbox(
                        &mut form.commit_reset,
                        crate::i18n::tr_msg("Commit reset changes"),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(crate::i18n::tr_msg(
                                "Replaces all files under the prefix directory with the target tree.",
                            ))
                            .color(warning_color),
                        )
                        .wrap(),
                    );
                }
            }
        });
    });
}
