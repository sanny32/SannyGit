use super::super::controls::{
    self,
    dialog_style::{self, DialogResponse},
    tooltips::TooltipResponse,
};
use super::RemoteUi;
use crate::{
    app::RemoteDialog,
    i18n,
    remotes::{self, Operation},
};
use eframe::egui::{self, ComboBox, RichText, Ui};

pub(super) fn depth_confirmation(
    ui: &mut Ui,
    view: &RemoteUi<'_>,
    dialog: &mut RemoteDialog,
    busy: bool,
    submit: &mut bool,
    keep: &mut bool,
) {
    let palette = view.palette;
    let is_fetch_more = dialog.operation == Operation::FetchMore;
    let description = i18n::tr_msg(if is_fetch_more {
        "Deepen a shallow repository by fetching additional commits or full history from a remote."
    } else {
        "Limit repository history to a specific commit depth or restore full history from a remote."
    });
    dialog_style::header(ui, palette, dialog.operation.label(), &description);
    let loaded = dialog.state.is_some();
    let state = dialog.state.clone().unwrap_or_default();
    let parsed_depth = remotes::parse_depth(&dialog.depth.commits);
    dialog_style::section(ui, palette.header, egui::Margin::same(18), |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.add_enabled_ui(!busy && loaded, |ui| {
            depth_fields(ui, dialog, &state, is_fetch_more, loaded, palette);
        });
        let message = depth_message(
            view,
            dialog,
            &state,
            is_fetch_more,
            loaded,
            busy,
            &parsed_depth,
        );
        dialog_style::text_line(ui, RichText::new(&message).color(palette.muted), 30.0)
            .help_text(&message);
    });
    let valid = dialog.state.as_ref().is_some_and(|state| {
        state.remotes.contains(&dialog.remote)
            && if is_fetch_more {
                state.is_shallow && (dialog.depth.unshallow || parsed_depth.is_ok())
            } else if dialog.depth.unshallow {
                state.is_shallow
            } else {
                parsed_depth.is_ok()
            }
    });
    dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 12), |ui| {
        dialog_style::button_row(ui, |ui| {
            if ui
                .add_enabled(
                    !busy && valid && view.current,
                    dialog_style::primary(dialog.operation.label(), palette),
                )
                .dialog_accept()
            {
                *submit = true;
            }
            if ui.add(dialog_style::button("Cancel")).dialog_cancel() {
                if busy && view.cancellable {
                    view.cancel.set(true);
                } else {
                    *keep = false;
                }
            }
        });
    });
}

fn depth_fields(
    ui: &mut Ui,
    dialog: &mut RemoteDialog,
    state: &remotes::State,
    is_fetch_more: bool,
    loaded: bool,
    palette: crate::theme::Palette,
) {
    egui::Grid::new("remote.depth.fields")
        .min_col_width(110.0)
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            ui.label(i18n::tr_msg("Remote:"));
            ComboBox::from_id_salt("remote.depth.name")
                .width(310.0)
                .truncate()
                .selected_text(&dialog.remote)
                .show_ui(ui, |ui| {
                    for remote in &state.remotes {
                        ui.selectable_value(&mut dialog.remote, remote.clone(), remote);
                    }
                });
            ui.end_row();
            ui.label(i18n::tr_msg("History:"));
            let status_text = if !loaded {
                i18n::tr_msg("Loading remotes…")
            } else if state.is_shallow {
                match state.head_commit_count {
                    Some(count) => i18n::tr_args(
                        "Shallow repository (%{count} commits from HEAD)",
                        &[("count", &count.to_string())],
                    ),
                    None => i18n::tr_msg("Shallow repository"),
                }
            } else {
                i18n::tr_msg("Full history (not shallow)")
            };
            ui.label(RichText::new(status_text).color(palette.muted));
            ui.end_row();
        });
    ui.add_space(4.0);
    let enable_modes = !is_fetch_more || state.is_shallow;
    ui.add_enabled_ui(enable_modes, |ui| {
        ui.horizontal(|ui| {
            let commits_label = i18n::tr_msg(if is_fetch_more {
                "Deepen by commits:"
            } else {
                "Limit depth to commits:"
            });
            if ui.radio(!dialog.depth.unshallow, commits_label).clicked() {
                dialog.depth.unshallow = false;
            }
            ui.add_enabled_ui(!dialog.depth.unshallow, |ui| {
                ui.add_sized(
                    [96.0, 24.0],
                    controls::singleline(&mut dialog.depth.commits).char_limit(7),
                );
            });
        });
        ui.add_enabled_ui(state.is_shallow, |ui| {
            let unshallow_label = i18n::tr_msg(if is_fetch_more {
                "Fetch full history (unshallow)"
            } else {
                "Full history (unshallow)"
            });
            if ui.radio(dialog.depth.unshallow, unshallow_label).clicked() {
                dialog.depth.unshallow = true;
            }
        });
    });
}

fn depth_message(
    view: &RemoteUi<'_>,
    dialog: &RemoteDialog,
    state: &remotes::State,
    is_fetch_more: bool,
    loaded: bool,
    busy: bool,
    parsed_depth: &Result<usize, &'static str>,
) -> String {
    if view.has_error {
        return i18n::tr_msg("Review the options and retry.");
    }
    if !loaded {
        return i18n::tr_msg("Loading remotes…");
    }
    if busy {
        return i18n::tr_msg(view.status);
    }
    if state.remotes.is_empty() {
        return i18n::tr_msg(
            "No configured remotes. Add one through Remote → Add…, then reopen this dialog.",
        );
    }
    if is_fetch_more && !state.is_shallow {
        return i18n::tr_msg(
            "This repository already has full history. Use Set Depth… to limit history depth.",
        );
    }
    if dialog.depth.unshallow {
        if !state.is_shallow {
            return i18n::tr_msg("This repository already has full history.");
        }
        return String::new();
    }
    match parsed_depth {
        Err(reason) => i18n::tr_msg(reason),
        Ok(depth) if !is_fetch_more => {
            let shortening =
                !state.is_shallow || state.head_commit_count.is_some_and(|count| *depth < count);
            if shortening {
                i18n::tr_msg(
                    "Shortening history updates the shallow boundary; older objects stay until garbage collection.",
                )
            } else {
                String::new()
            }
        }
        Ok(_) => String::new(),
    }
}
