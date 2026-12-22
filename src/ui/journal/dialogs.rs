use crate::{
    app::SannyGitApp,
    theme::Palette,
    ui::controls::{
        self,
        dialog_style::{self, DialogResponse},
    },
};
use eframe::egui::{
    self, Button, Color32, CornerRadius, Id, Key, LayerId, Margin, Order, RichText,
};

pub(super) fn show_dialogs(ctx: &egui::Context, app: &mut SannyGitApp) {
    show_reveal_commit(ctx, app);
    show_graph_drop(ctx, app);
}

fn show_reveal_commit(ctx: &egui::Context, app: &mut SannyGitApp) {
    if app.dialogs.reveal_commit.is_none() {
        return;
    }
    let palette = app.palette();
    let mut submit = false;
    let mut close = false;
    dialog_style::modal(ctx, palette, "journal.reveal_commit").show(ctx, |ui| {
        ui.set_width(420.0);
        dialog_style::setup(ui);
        dialog_style::header(
            ui,
            palette,
            "Reveal Commit",
            "Jump to a commit by hash, branch, tag, or Git revision.",
        );
        dialog_style::section(ui, palette.panel, Margin::same(10), |ui| {
            let Some(dialog) = app.dialogs.reveal_commit.as_mut() else {
                return;
            };
            ui.label(crate::i18n::tr_msg("Commit ID or revision:"));
            ui.add_space(4.0);
            let input_id = Id::unique("journal.reveal_commit.input");
            let response = ui.add_enabled(
                !dialog.loading,
                controls::singleline(&mut dialog.query)
                    .id(input_id)
                    .hint_text(crate::i18n::tr_msg("e.g. a1b2c3d, HEAD~3, v1.0"))
                    .desired_width(f32::INFINITY),
            );
            if dialog.focus_input {
                response.request_focus();
                dialog.focus_input = false;
            }
            if response.has_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                submit = true;
            }
            if let Some(error) = &dialog.error {
                ui.add_space(6.0);
                ui.label(RichText::new(error).color(palette.removed_text));
            }
        });
        let (can_submit, loading) = app
            .dialogs
            .reveal_commit
            .as_ref()
            .map_or((false, false), |d| {
                (!d.query.trim().is_empty() && !d.loading, d.loading)
            });
        dialog_style::footer(ui, palette, |ui| {
            if ui
                .add_enabled(can_submit, dialog_style::primary("Reveal", palette))
                .clicked()
            {
                submit = true;
            }
            if ui
                .add_enabled(!loading, Button::new(crate::i18n::tr_msg("Cancel")))
                .dialog_cancel()
            {
                close = true;
            }
        });
    });
    if submit {
        app.submit_reveal_commit();
    } else if close {
        app.dialogs.reveal_commit = None;
    }
}

fn show_graph_drop(ctx: &egui::Context, app: &mut SannyGitApp) {
    let Some(drop) = app.dialogs.graph_drop.as_ref() else {
        return;
    };
    let palette = app.palette();
    let source = drop.source_label.clone();
    let target = drop.target_label.clone();
    let mut choice: Option<bool> = None;
    let mut close = false;
    dialog_style::modal(ctx, palette, "journal.graph_drop").show(ctx, |ui| {
        ui.set_width(440.0);
        dialog_style::setup(ui);
        dialog_style::header(
            ui,
            palette,
            "Merge or Rebase",
            "Choose how to combine the dragged ref or commit with the current branch.",
        );
        dialog_style::section(ui, palette.panel, Margin::same(10), |ui| {
            ui.label(crate::i18n::tr_args(
                "Dropped '%{source}' onto '%{target}'.",
                &[("source", &source), ("target", &target)],
            ));
        });
        dialog_style::footer(ui, palette, |ui| {
            if ui.add(dialog_style::primary("Rebase…", palette)).clicked() {
                choice = Some(true);
            }
            if ui.add(dialog_style::button("Merge…")).clicked() {
                choice = Some(false);
            }
            if ui
                .add(Button::new(crate::i18n::tr_msg("Cancel")))
                .dialog_cancel()
            {
                close = true;
            }
        });
    });
    if let Some(rebase) = choice {
        app.apply_graph_drop(rebase);
    } else if close {
        app.dialogs.graph_drop = None;
    }
}

pub(crate) fn paint_drag_ghost(ctx: &egui::Context, palette: Palette, text: &str) {
    let Some(pos) = ctx.input(|input| input.pointer.hover_pos()) else {
        return;
    };
    let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("graph.drag.ghost")));
    let font = egui::TextStyle::Body.resolve(&ctx.global_style());
    let galley = painter.layout_no_wrap(text.to_owned(), font, palette.text);
    let rect = egui::Rect::from_min_size(
        pos + egui::vec2(12.0, 12.0),
        galley.size() + egui::vec2(14.0, 8.0),
    );
    painter.rect(
        rect,
        CornerRadius::same(4),
        palette.panel,
        (1.0, palette.accent),
        egui::StrokeKind::Inside,
    );
    painter.galley(
        rect.min + egui::vec2(7.0, 4.0),
        galley,
        Color32::PLACEHOLDER,
    );
}

pub(super) fn scope_controls(ui: &mut egui::Ui, app: &mut SannyGitApp, height: f32) {
    let mut all = app.workspace.history.history_all_branches;
    let has_ref_filter = !app.workspace.history.selected_refs.is_empty();
    let mut clear_ref_filter = false;
    if let Some(tag) = app.workspace.history.ref_name() {
        let scope = format!("HEAD + {tag}");
        ui.add_sized([110.0, height], egui::Label::new(&scope).truncate())
            .on_hover_text(scope);
    } else {
        let scope_label = if has_ref_filter {
            crate::i18n::tr_args(
                "Refs (%{count})",
                &[(
                    "count",
                    &app.workspace.history.selected_refs.len().to_string(),
                )],
            )
        } else if all {
            crate::i18n::tr_msg("All branches")
        } else {
            crate::i18n::tr_msg("Current branch")
        };
        ui.add_enabled_ui(!app.blocks_reads(), |ui| {
            egui::ComboBox::from_id_salt("journal.scope")
                .width(106.0)
                .selected_text(scope_label)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(
                            !all && !has_ref_filter,
                            crate::i18n::tr_msg("Current branch"),
                        )
                        .clicked()
                    {
                        all = false;
                        clear_ref_filter = true;
                    }
                    if ui
                        .selectable_label(
                            all && !has_ref_filter,
                            crate::i18n::tr_msg("All branches"),
                        )
                        .clicked()
                    {
                        all = true;
                        clear_ref_filter = true;
                    }
                });
        });
        comparison_chip(ui, app, height);
    }
    if clear_ref_filter && (has_ref_filter || all != app.workspace.history.history_all_branches) {
        app.workspace.history.selected_refs.clear();
        app.workspace.history.history_all_branches = all;
        app.reload_history();
    }
}

pub(super) fn comparison_chip(ui: &mut egui::Ui, app: &mut SannyGitApp, height: f32) {
    let Some(aux) = app.workspace.history.auxiliary_branch.clone() else {
        return;
    };
    if app.workspace.history.history_all_branches
        || app.workspace.history.ref_name().is_some()
        || !app.workspace.history.selected_refs.is_empty()
    {
        return;
    }
    let short = aux
        .strip_prefix("refs/heads/")
        .or_else(|| aux.strip_prefix("refs/remotes/"))
        .or_else(|| aux.strip_prefix("refs/tags/"))
        .unwrap_or(&aux);
    let label = format!("vs {short} ×");
    if ui
        .add(Button::new(RichText::new(label).small()).min_size(egui::vec2(0.0, height)))
        .on_hover_text(crate::i18n::tr_msg("Click to clear comparison branch"))
        .clicked()
    {
        app.set_journal_comparison_ref(None);
    }
}

pub(super) fn commit_drag_id() -> Id {
    Id::unique("journal.commit.drag")
}

pub(super) fn finish_commit_drag(
    ui: &egui::Ui,
    palette: Palette,
    dragged: Option<(String, String)>,
    pointer_released: bool,
) {
    let drag_id = commit_drag_id();
    if let Some((hash, label)) = dragged {
        if pointer_released {
            ui.data_mut(|data| data.remove::<(String, String)>(drag_id));
        } else {
            paint_drag_ghost(ui.ctx(), palette, &label);
            ui.data_mut(|data| data.insert_temp(drag_id, (hash, label)));
        }
    }
}

pub(super) fn handle_commit_drop(app: &mut SannyGitApp, dragged_hash: String, target_hash: String) {
    if dragged_hash == target_hash || !app.merge_allowed() {
        return;
    }
    let head = app.branches.head_commit.clone();
    let short = |hash: &str| hash.get(..8).unwrap_or(hash).to_owned();
    let (source_label, target_label, action_hash) = if dragged_hash.eq_ignore_ascii_case(&head) {
        ("HEAD".to_owned(), short(&target_hash), target_hash)
    } else {
        (
            short(&dragged_hash),
            if target_hash.eq_ignore_ascii_case(&head) {
                "HEAD".to_owned()
            } else {
                short(&target_hash)
            },
            dragged_hash,
        )
    };
    let label = short(&action_hash);
    app.open_graph_drop(
        source_label,
        target_label,
        crate::app::history::GraphDropTarget::Commit {
            hash: action_hash,
            label,
        },
    );
}
