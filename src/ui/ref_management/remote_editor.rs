use crate::{
    app::ref_management::RemoteEditor,
    remote_config,
    ui::controls::{dialog_style::DialogResponse, tooltips::TooltipResponse},
};
use eframe::egui::{self, Button};
pub(super) fn remote_editor(
    ui: &mut egui::Ui,
    editor: &mut RemoteEditor,
    busy: bool,
    current: bool,
) -> Option<bool> {
    let mut change = None;
    ui.horizontal(|ui| {
        ui.strong(crate::i18n::tr_msg("Configured remotes"));
        if ui
            .add_enabled(!busy, Button::new(crate::i18n::tr_msg("New Remote")))
            .clicked()
        {
            editor.select(None);
        }
    });
    let mut selected = None;
    egui::ScrollArea::vertical()
        .id_salt("remote.manager.list")
        .min_scrolled_height(58.0)
        .max_height(58.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if let Some(snapshot) = &editor.snapshot {
                if snapshot.entries.is_empty() {
                    ui.label(crate::i18n::tr_msg("No configured remotes"));
                }
                for entry in &snapshot.entries {
                    let label = format!("{}   {}", entry.name, entry.fetch_display);
                    if ui
                        .add_enabled(
                            !busy,
                            Button::selectable(
                                editor.selected.as_deref() == Some(&entry.name),
                                &label,
                            )
                            .wrap_mode(egui::TextWrapMode::Truncate),
                        )
                        .help_text(format!(
                            "Fetch: {}\nPush: {}\n{}",
                            entry.fetch_display, entry.push_display, entry.note
                        ))
                        .clicked()
                    {
                        selected = Some(entry.name.clone());
                    }
                }
            } else {
                ui.label(crate::i18n::tr_msg("Loading remotes…"));
            }
        });
    if let Some(name) = selected {
        editor.select(Some(name));
    }
    let entry = editor.selected.as_deref().and_then(|name| {
        editor
            .snapshot
            .as_ref()?
            .entries
            .iter()
            .find(|entry| entry.name == name)
    });
    let can_edit = entry.is_none_or(|entry| entry.can_edit) && editor.current && !busy;
    let can_remove = entry.is_some_and(|entry| entry.can_remove) && editor.current && !busy;
    let field_width = ui.available_width() - 102.0;
    ui.add_enabled_ui(can_edit, |ui| {
        egui::Grid::new("remote.manager.fields")
            .min_col_width(90.0)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label(crate::i18n::tr_msg("Name:"));
                if ui
                    .add_enabled_ui(editor.selected.is_none(), |ui| {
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
                let masked =
                    !editor.url.is_empty() && remote_config::url_hint(&editor.url).is_some();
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
                let masked = !editor.push_url.is_empty()
                    && remote_config::url_hint(&editor.push_url).is_some();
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
    });
    let validation = remote_config::name_hint(&editor.name)
        .or_else(|| remote_config::url_hint(&editor.url))
        .or_else(|| {
            if editor.push_url.is_empty() {
                None
            } else {
                remote_config::url_hint(&editor.push_url)
            }
        });
    ui.horizontal(|ui| {
        let valid = can_edit && current && validation.is_none();
        if ui.add_enabled(valid && editor.selected.is_none(), Button::new(crate::i18n::tr_msg("Add Remote"))).disabled_help_text(validation.unwrap_or(&crate::i18n::tr_msg("Choose New Remote to add an entry"))).dialog_accept() { change = Some(false); }
        if ui.add_enabled(valid && editor.selected.is_some(), Button::new(crate::i18n::tr_msg("Save URLs"))).disabled_help_text(validation.unwrap_or(&crate::i18n::tr_msg("Select an editable repository-local remote"))).dialog_accept() { change = Some(false); }
        if ui.add_enabled(can_remove && current && editor.confirm_remove, Button::new(crate::i18n::tr_msg("Remove Remote"))).disabled_help_text(crate::i18n::tr_msg("Select a repository-local remote with standard fetch destinations and confirm removal below")).clicked() { change = Some(true); }
    });
    ui.scope(|ui| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
        let text = crate::i18n::tr_args(
            "Confirm removing '%{remote}' and its cached remote-tracking refs",
            &[(
                "remote",
                editor
                    .selected
                    .as_deref()
                    .unwrap_or(&crate::i18n::tr_msg("selected remote")),
            )],
        );
        ui.add_enabled(
            can_remove,
            egui::Checkbox::new(&mut editor.confirm_remove, &text),
        )
        .help_text(text);
    });
    change
}
