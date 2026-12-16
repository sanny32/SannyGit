use super::controls::{
    dialog_style::{self, DialogResponse, DialogScaffold},
    icons::Icon,
    tooltips::TooltipResponse,
};
use crate::{
    app::{interactive_rebase::ModifyKind, SannyGitApp},
    i18n,
    rebase::interactive::{validate_plan, TodoAction},
};
use eframe::egui;

pub(super) fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    show_rebase_to_head(ctx, app);
    show_interactive(ctx, app);
    show_squash(ctx, app);
    show_modify_split(ctx, app);
}

fn show_rebase_to_head(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    if app.dialogs.rebase_to_head.is_none() {
        return;
    }
    let ready = app.can_rebase_to_head();
    let Some(dialog) = app.dialogs.rebase_to_head.as_mut() else {
        return;
    };
    let (mut cancel, mut accept) = (false, false);
    let prompt = DialogScaffold::new("rebase.to_head", 460.0)
        .header(
            "Rebase To HEAD",
            "Replay the selected local branch onto the current HEAD commit.",
            Icon::Branch,
        )
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(14, 12), |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.label(i18n::tr_args(
                    "Target HEAD: %{branch} (%{id})",
                    &[
                        ("branch", &dialog.branch),
                        ("id", &dialog.head[..dialog.head.len().min(7)]),
                    ],
                ));
                ui.label(i18n::tr_msg("Branch to rebase"));
                egui::ComboBox::from_id_salt("rebase.to_head.branch")
                    .selected_text(&dialog.selected)
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        for branch in &dialog.candidates {
                            ui.selectable_value(&mut dialog.selected, branch.clone(), branch);
                        }
                    });
            });
            dialog_style::footer(ui, palette, |ui| {
                accept = ui
                    .add_enabled(
                        ready && !dialog.selected.is_empty(),
                        dialog_style::primary("Rebase", palette),
                    )
                    .help_text("Rebase the selected branch onto HEAD")
                    .dialog_accept();
                cancel = ui.add(dialog_style::button("Cancel")).dialog_cancel();
            });
        });
    if cancel || dialog_style::dismissed(&prompt) {
        app.dialogs.rebase_to_head = None;
    } else if accept {
        app.submit_rebase_to_head();
    }
}

fn show_interactive(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let visible = app
        .dialogs
        .interactive_rebase
        .as_ref()
        .is_some_and(|dialog| dialog.viewport == ctx.viewport_id());
    if !visible {
        return;
    }
    let ready = app.allows(crate::app::Action::RefsReady);
    let Some(dialog) = app.dialogs.interactive_rebase.as_mut() else {
        return;
    };
    let (mut cancel, mut start) = (false, false);
    let prompt = DialogScaffold::new("rebase.interactive", 640.0)
        .header(
            "Interactive Rebase",
            "Reorder commits or choose an action for each commit before replaying them.",
            Icon::Branch,
        )
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(14, 12), |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                let count = dialog.plan.entries.len();
                let mut move_up = None;
                let mut move_down = None;
                egui::ScrollArea::vertical()
                    .id_salt("rebase.interactive.list")
                    .max_height(210.0)
                    .min_scrolled_height(140.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for index in 0..count {
                            let selected = dialog.selected_index == index;
                            ui.horizontal(|ui| {
                                if ui
                                    .add_enabled(index > 0, egui::Button::new("▲").small())
                                    .clicked()
                                {
                                    move_up = Some(index);
                                }
                                if ui
                                    .add_enabled(index + 1 < count, egui::Button::new("▼").small())
                                    .clicked()
                                {
                                    move_down = Some(index);
                                }
                                let entry = &mut dialog.plan.entries[index];
                                egui::ComboBox::from_id_salt(("rebase.interactive.act", index))
                                    .selected_text(i18n::tr_msg(entry.action.label()))
                                    .width(86.0)
                                    .show_ui(ui, |ui| {
                                        for action in TodoAction::ALL {
                                            ui.selectable_value(
                                                &mut entry.action,
                                                action,
                                                i18n::tr_msg(action.label()),
                                            );
                                        }
                                    });
                                let label = format!("{}  {}", entry.short_hash, entry.subject);
                                if ui
                                    .add(egui::Button::selectable(selected, label).truncate())
                                    .clicked()
                                {
                                    dialog.selected_index = index;
                                }
                            });
                        }
                    });
                if let Some(index) = move_up {
                    dialog.plan.entries.swap(index - 1, index);
                    dialog.selected_index = index - 1;
                } else if let Some(index) = move_down {
                    dialog.plan.entries.swap(index, index + 1);
                    dialog.selected_index = index + 1;
                }

                ui.separator();
                if let Some(entry) = dialog.plan.entries.get_mut(dialog.selected_index) {
                    let editable = matches!(entry.action, TodoAction::Reword | TodoAction::Squash);
                    let label = ui.label(if editable {
                        i18n::tr_args("Commit message (%{id})", &[("id", &entry.short_hash)])
                    } else {
                        i18n::tr_args(
                            "Commit message preview (%{id})",
                            &[("id", &entry.short_hash)],
                        )
                    });
                    if editable {
                        let editor = framed_multiline(
                            ui,
                            "rebase.interactive.msg",
                            "rebase.interactive.msg_input",
                            &mut entry.edited_message,
                            110.0,
                            label.id,
                        );
                        dialog_style::preserve_multiline_enter(&editor);
                    } else {
                        let mut preview = entry.full_message.as_str();
                        framed_multiline(
                            ui,
                            "rebase.interactive.msg",
                            "rebase.interactive.msg_preview",
                            &mut preview,
                            110.0,
                            label.id,
                        );
                    }
                }
            });
            let invalid = validate_plan(&dialog.plan.entries).err();
            dialog_style::footer(ui, palette, |ui| {
                start = ui
                    .add_enabled(
                        ready && invalid.is_none(),
                        dialog_style::primary("Start Rebase", palette),
                    )
                    .help_text(
                        invalid
                            .as_deref()
                            .unwrap_or("Start interactive rebase with the selected plan"),
                    )
                    .dialog_accept();
                cancel = ui.add(dialog_style::button("Cancel")).dialog_cancel();
            });
        });
    if cancel || dialog_style::dismissed(&prompt) {
        app.dialogs.interactive_rebase = None;
    } else if start {
        app.submit_interactive_rebase();
    }
}

fn show_squash(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let visible = app
        .dialogs
        .squash
        .as_ref()
        .is_some_and(|dialog| dialog.viewport == ctx.viewport_id());
    if !visible {
        return;
    }
    let ready = app.allows(crate::app::Action::RefsReady);
    let Some(dialog) = app.dialogs.squash.as_mut() else {
        return;
    };
    let (mut cancel, mut accept) = (false, false);
    let prompt = DialogScaffold::new("rebase.squash", 540.0)
        .header(
            "Squash Commits",
            "Combine the listed commits into a single commit with the message below.",
            Icon::Branch,
        )
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(14, 12), |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.label(i18n::tr_args(
                    "Commits to squash (%{count})",
                    &[("count", &dialog.commits.len().to_string())],
                ));
                egui::ScrollArea::vertical()
                    .id_salt("rebase.squash.list")
                    .max_height(100.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (short, subject) in &dialog.commits {
                            ui.add(egui::Label::new(format!("{short}  {subject}")).truncate());
                        }
                    });
                let label = ui.label(i18n::tr_msg("Combined commit message"));
                let editor = framed_multiline(
                    ui,
                    "rebase.squash.msg",
                    "rebase.squash.msg_input",
                    &mut dialog.message,
                    140.0,
                    label.id,
                );
                dialog_style::preserve_multiline_enter(&editor);
                if std::mem::take(&mut dialog.focus) {
                    editor.request_focus();
                }
            });
            let invalid = crate::git::validate_message(&dialog.message).err();
            dialog_style::footer(ui, palette, |ui| {
                accept = ui
                    .add_enabled(
                        ready && invalid.is_none(),
                        dialog_style::primary("Squash", palette),
                    )
                    .help_text(
                        invalid
                            .as_deref()
                            .unwrap_or("Squash the listed commits into one commit"),
                    )
                    .dialog_accept();
                cancel = ui.add(dialog_style::button("Cancel")).dialog_cancel();
            });
        });
    if cancel || dialog_style::dismissed(&prompt) {
        app.dialogs.squash = None;
    } else if accept {
        app.submit_squash();
    }
}

fn show_modify_split(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let visible = app
        .dialogs
        .modify_split
        .as_ref()
        .is_some_and(|dialog| dialog.viewport == ctx.viewport_id());
    if !visible {
        return;
    }
    let ready = app.allows(crate::app::Action::RefsReady);
    let Some(dialog) = app.dialogs.modify_split.as_ref() else {
        return;
    };
    let (title, description, button_label) = match dialog.kind {
        ModifyKind::Modify => (
            "Modify Commit",
            "Git will pause an interactive rebase at this commit so you can edit files and amend it, then click Continue or Abort.",
            "Modify",
        ),
        ModifyKind::Split => (
            "Split Commit",
            "Git will pause an interactive rebase at this commit and unstage its changes so you can create multiple commits, then click Continue or Abort.",
            "Split",
        ),
    };
    let short = &dialog.commit[..dialog.commit.len().min(7)];
    let summary = format!("{short}  {}", dialog.subject);
    let (mut cancel, mut accept) = (false, false);
    let prompt = DialogScaffold::new("rebase.modify_split", 480.0)
        .header(title, description, Icon::Branch)
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(14, 12), |ui| {
                ui.add(egui::Label::new(summary).truncate());
            });
            dialog_style::footer(ui, palette, |ui| {
                accept = ui
                    .add_enabled(ready, dialog_style::primary(button_label, palette))
                    .dialog_accept();
                cancel = ui.add(dialog_style::button("Cancel")).dialog_cancel();
            });
        });
    if cancel || dialog_style::dismissed(&prompt) {
        app.dialogs.modify_split = None;
    } else if accept {
        app.submit_modify_or_split();
    }
}

fn framed_multiline(
    ui: &mut egui::Ui,
    scroll_id: &str,
    input_id: &str,
    text: &mut dyn egui::TextBuffer,
    height: f32,
    label_id: egui::Id,
) -> egui::Response {
    let corner_radius = ui.visuals().widgets.inactive.corner_radius;
    let editor = egui::Frame::new()
        .fill(ui.visuals().text_edit_bg_color())
        .corner_radius(corner_radius)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt(scroll_id)
                .max_height(height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(text)
                            .id_salt(input_id)
                            .frame(egui::Frame::NONE.inner_margin(ui.spacing().button_padding))
                            .desired_width(f32::INFINITY)
                            .min_size(egui::vec2(0.0, height)),
                    )
                    .labelled_by(label_id)
                })
                .inner
        });
    let stroke = if editor.inner.has_focus() {
        ui.visuals().widgets.active.bg_stroke
    } else {
        ui.style().interact(&editor.inner).bg_stroke
    };
    ui.painter().rect_stroke(
        editor.response.rect,
        corner_radius,
        stroke,
        egui::StrokeKind::Inside,
    );
    editor.inner
}

#[cfg(test)]
mod tests;
