use crate::{
    app::ref_management::{RemoteEditor, RemoteForm},
    i18n::tr_msg,
    remote_config,
    theme::Palette,
    ui::controls::{self, dialog_style::DialogResponse, tooltips::TooltipResponse},
};
use eframe::egui::{self, Align, Label, Layout, Sense, Ui};
use egui_extras::{Column, TableBuilder};

pub(super) fn remote_editor(
    ui: &mut Ui,
    editor: &mut RemoteEditor,
    busy: bool,
    current: bool,
    palette: Palette,
) {
    if let Some(name) = egui::Frame::new()
        .fill(ui.visuals().text_edit_bg_color())
        .stroke((1.0, palette.border))
        .show(ui, |ui| remote_table(ui, editor, busy, palette))
        .inner
    {
        editor.select(Some(name));
    }
    let entry = selected_entry(editor);
    let ready = editor.current && current && !busy;
    let mut form = None;
    ui.horizontal(|ui| {
        for (label, action, enabled) in [
            ("New Remote", RemoteForm::Add, ready),
            (
                "Edit URLs…",
                RemoteForm::Edit,
                ready && entry.is_some_and(|entry| entry.can_edit),
            ),
            (
                "Rename…",
                RemoteForm::Rename,
                ready && entry.is_some_and(|entry| entry.can_rename),
            ),
            (
                "Remove Remote",
                RemoteForm::Remove,
                ready && entry.is_some_and(|entry| entry.can_remove),
            ),
        ] {
            if ui
                .add_enabled(enabled, controls::dialog_style::button(label))
                .clicked()
            {
                form = Some(action);
            }
        }
    });
    if let Some(form) = form {
        if form == RemoteForm::Add {
            editor.name.clear();
            editor.url.clear();
            editor.push_url.clear();
        } else if form == RemoteForm::Rename {
            if let Some(name) = editor.selected.clone() {
                editor.name = name;
            }
        }
        editor.confirm_remove = false;
        editor.form = Some(form);
    }
}

fn selected_entry(editor: &RemoteEditor) -> Option<&remote_config::Remote> {
    editor.selected.as_deref().and_then(|name| {
        editor
            .snapshot
            .as_ref()?
            .entries
            .iter()
            .find(|entry| entry.name == name)
    })
}

pub(super) fn remote_form(
    ctx: &egui::Context,
    editor: &mut RemoteEditor,
    form: RemoteForm,
    idle: bool,
    current: bool,
    palette: Palette,
) -> controls::dialog_style::DialogOutcome<bool> {
    use controls::dialog_style as style;
    let entry = selected_entry(editor);
    let ready = idle
        && current
        && editor.current
        && match form {
            RemoteForm::Add => true,
            RemoteForm::Edit => entry.is_some_and(|entry| entry.can_edit),
            RemoteForm::Rename => entry.is_some_and(|entry| entry.can_rename),
            RemoteForm::Remove => entry.is_some_and(|entry| entry.can_remove),
        };
    let (id, title, description, submit_label) = match form {
        RemoteForm::Add => (
            "remote.manager.add",
            "Add Remote",
            "Specify a name and URLs for the remote.",
            "Add Remote",
        ),
        RemoteForm::Edit => (
            "remote.manager.edit",
            "Edit URLs…",
            "Edit fetch and push URLs for this repository.",
            "Save URLs",
        ),
        RemoteForm::Rename => (
            "remote.manager.rename",
            "Rename Remote",
            "Rename the remote and update its remote-tracking refs and branch upstream settings.",
            "Rename",
        ),
        RemoteForm::Remove => (
            "remote.manager.remove",
            "Remove Remote",
            "Confirm removal of the selected remote.",
            "Remove Remote",
        ),
    };
    let mut submit = false;
    let mut cancel = false;
    let mut reload = false;
    let response = style::DialogScaffold::new(id, 620.0)
        .header(title, description, controls::icons::Icon::Repository)
        .show(ctx, palette, |ui| {
            style::section(ui, palette.header, egui::Margin::symmetric(18, 10), |ui| {
                ui.add_enabled_ui(ready, |ui| {
                    if form == RemoteForm::Remove {
                        let text = crate::i18n::tr_args(
                            "Confirm removing '%{remote}' and its cached remote-tracking refs",
                            &[("remote", &editor.name)],
                        );
                        ui.checkbox(&mut editor.confirm_remove, text);
                    } else if form == RemoteForm::Rename {
                        rename_fields(ui, editor);
                    } else {
                        remote_fields(ui, editor, form == RemoteForm::Add);
                    }
                });
            });
            let validation = match form {
                RemoteForm::Remove => None,
                RemoteForm::Rename => {
                    let old_name = editor.selected.as_deref().unwrap_or("");
                    let duplicate = editor.snapshot.as_ref().is_some_and(|snapshot| {
                        snapshot
                            .entries
                            .iter()
                            .any(|item| item.name == editor.name && item.name != old_name)
                    });
                    remote_config::name_hint(&editor.name)
                        .or_else(|| {
                            (editor.name == old_name).then_some("Enter a different remote name.")
                        })
                        .or_else(|| duplicate.then_some("A remote with this name already exists."))
                }
                RemoteForm::Add | RemoteForm::Edit => remote_config::name_hint(&editor.name)
                    .or_else(|| remote_config::url_hint(&editor.url))
                    .or_else(|| {
                        (!editor.push_url.is_empty())
                            .then(|| remote_config::url_hint(&editor.push_url))
                            .flatten()
                    }),
            };
            let valid = ready
                && validation.is_none()
                && (form != RemoteForm::Remove || editor.confirm_remove);
            style::section(ui, palette.header, egui::Margin::symmetric(18, 10), |ui| {
                style::button_row(ui, |ui| {
                    let button = ui.add_enabled(valid, style::primary(submit_label, palette));
                    let button = if let Some(reason) = validation {
                        button.disabled_help_text(tr_msg(reason))
                    } else {
                        button
                    };
                    submit = if form == RemoteForm::Remove {
                        button.clicked()
                    } else {
                        button.dialog_accept()
                    };
                    cancel = ui.add(style::button("Cancel")).dialog_cancel();
                    reload = ui
                        .add_enabled(idle && !editor.current, style::button("Reload details"))
                        .clicked();
                });
            });
        });
    if cancel || response.should_close() {
        editor.form = None;
        editor.select(editor.selected.clone());
        style::DialogOutcome::Closed
    } else {
        style::DialogOutcome::from_actions(
            false,
            submit.then_some(form == RemoteForm::Remove),
            reload,
        )
    }
}

fn rename_fields(ui: &mut Ui, editor: &mut RemoteEditor) {
    let field_width = ui.available_width() - 102.0;
    egui::Grid::new("remote.manager.rename.fields")
        .min_col_width(90.0)
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            ui.label(crate::i18n::tr_msg("Current name:"));
            ui.label(editor.selected.as_deref().unwrap_or(""));
            ui.end_row();
            ui.label(crate::i18n::tr_msg("New name:"));
            ui.add_sized(
                [field_width, 26.0],
                crate::ui::controls::singleline(&mut editor.name).char_limit(256),
            );
            ui.end_row();
        });
}

fn remote_fields(ui: &mut Ui, editor: &mut RemoteEditor, adding: bool) {
    let field_width = ui.available_width() - 102.0;
    egui::Grid::new("remote.manager.fields")
        .min_col_width(90.0)
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            ui.label(crate::i18n::tr_msg("Name:"));
            if ui
                .add_enabled_ui(adding, |ui| {
                    ui.add_sized(
                        [field_width, 26.0],
                        crate::ui::controls::singleline(&mut editor.name).char_limit(4096),
                    )
                })
                .inner
                .changed()
            {
                editor.confirm_remove = false;
            }
            ui.end_row();
            ui.label(crate::i18n::tr_msg("Fetch URL:"));
            let masked = !editor.url.is_empty() && remote_config::url_hint(&editor.url).is_some();
            if ui
                .add_sized(
                    [field_width, 26.0],
                    crate::ui::controls::singleline(&mut editor.url)
                        .char_limit(4096)
                        .password(masked),
                )
                .changed()
            {
                editor.confirm_remove = false;
            }
            ui.end_row();
            ui.label(crate::i18n::tr_msg("Push URL:"));
            let masked =
                !editor.push_url.is_empty() && remote_config::url_hint(&editor.push_url).is_some();
            if ui
                .add_sized(
                    [field_width, 26.0],
                    crate::ui::controls::singleline(&mut editor.push_url)
                        .char_limit(4096)
                        .password(masked)
                        .hint_text(crate::i18n::tr_msg("Same as fetch when empty")),
                )
                .changed()
            {
                editor.confirm_remove = false;
            }
            ui.end_row();
        });
}

fn remote_table(
    ui: &mut Ui,
    editor: &RemoteEditor,
    busy: bool,
    palette: Palette,
) -> Option<String> {
    let entries = editor
        .snapshot
        .as_ref()
        .map_or(&[][..], |snapshot| snapshot.entries.as_slice());
    let notes = entries.iter().any(|entry| !entry.note.is_empty());
    let headings = ["Name", "Fetch URL", "Push URL", "Note"];
    let headings = &headings[..if notes { 4 } else { 3 }];
    let mut selected = None;
    let urls_width = if notes { 162.0 } else { 226.0 };
    const HEADER_HEIGHT: f32 = 24.0;
    const BODY_HEIGHT: f32 = 102.0;
    let table_rect = egui::Rect::from_min_size(
        ui.next_widget_position(),
        egui::vec2(ui.available_width(), HEADER_HEIGHT + BODY_HEIGHT),
    );
    ui.shrink_clip_rect(table_rect);
    ui.spacing_mut().item_spacing = egui::vec2(4.0, 0.0);
    controls::table_resize_style(ui);
    let header_rect = egui::Rect::from_min_size(
        table_rect.min,
        egui::vec2(table_rect.width(), HEADER_HEIGHT),
    );
    ui.painter().rect_filled(header_rect, 0.0, palette.header);
    super::super::header_separator(ui, header_rect, palette);
    let mut dividers = [egui::Rect::NOTHING; 3];
    let mut table = TableBuilder::new(ui)
        .id_salt("remote.manager.table")
        .resizable(true)
        .sense(if busy { Sense::hover() } else { Sense::click() })
        .cell_layout(Layout::left_to_right(Align::Center))
        .striped(true)
        .min_scrolled_height(BODY_HEIGHT)
        .max_scroll_height(BODY_HEIGHT)
        .auto_shrink([false, false])
        .column(Column::initial(100.0).range(72.0..=120.0).clip(true))
        .column(
            Column::initial(urls_width)
                .range(112.0..=urls_width + 14.0)
                .clip(true),
        );
    if notes {
        table = table.column(
            Column::initial(urls_width)
                .range(112.0..=urls_width + 14.0)
                .clip(true),
        );
    }
    table
        .column(Column::remainder().at_least(80.0).clip(true))
        .header(HEADER_HEIGHT, |mut header| {
            for (index, title) in headings.iter().enumerate() {
                header.col(|ui| {
                    table_cell(ui, &tr_msg(title));
                    if index + 1 < headings.len() {
                        dividers[index] = ui.max_rect();
                    }
                });
            }
        })
        .body(|mut body| {
            if entries.is_empty() {
                let message = tr_msg(if editor.snapshot.is_some() {
                    "No configured remotes"
                } else {
                    "Loading remotes…"
                });
                body.ui_mut().allocate_ui_with_layout(
                    egui::vec2(table_rect.width(), BODY_HEIGHT),
                    Layout::centered_and_justified(egui::Direction::TopDown),
                    |ui| {
                        ui.add(
                            Label::new(egui::RichText::new(message).color(palette.muted))
                                .wrap()
                                .selectable(false),
                        );
                    },
                );
                return;
            }
            body.rows(23.0, entries.len(), |mut row| {
                let entry = &entries[row.index()];
                row.set_selected(editor.selected.as_deref() == Some(&entry.name));
                row.col(|ui| table_cell(ui, &entry.name));
                row.col(|ui| table_cell(ui, &entry.fetch_display));
                row.col(|ui| {
                    if entry.push_display == "Same as fetch" {
                        table_cell(ui, &tr_msg("Same as fetch"));
                    } else {
                        table_cell(ui, &entry.push_display);
                    }
                });
                if notes {
                    row.col(|ui| table_cell(ui, &tr_msg(&entry.note)));
                }
                if !busy
                    && row.response().clicked()
                    && editor.selected.as_deref() != Some(&entry.name)
                {
                    selected = Some(entry.name.clone());
                }
            });
        });
    for rect in &dividers[..headings.len() - 1] {
        let x = rect.right() + ui.spacing().item_spacing.x * 0.5;
        controls::table_header_divider(ui, x, *rect, palette);
    }
    selected
}

fn table_cell(ui: &mut Ui, text: &str) {
    ui.add_space(controls::TABLE_CELL_PADDING);
    ui.add(
        Label::new(text)
            .truncate()
            .selectable(false)
            .show_tooltip_when_elided(false),
    )
    .help_text(text);
}
