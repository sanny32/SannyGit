mod branch;
mod depth;

use self::branch::branch_confirmation;
use self::depth::depth_confirmation;
use super::controls::dialog_style::DialogResponse;
use super::controls::section_header;
use super::controls::tooltips::TooltipResponse;
use crate::{app::SannyGitApp, remotes::Operation};
use eframe::egui::{self, ComboBox, RichText};

struct RemoteUi<'a> {
    palette: crate::theme::Palette,
    current: bool,
    has_error: bool,
    status: &'a str,
    branch: &'a str,
    cancellable: bool,
    cancel: std::cell::Cell<bool>,
}

pub fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    if app.remote_confirmation_hidden() {
        return;
    }
    let palette = app.palette();
    let busy = app.busy();
    let view = RemoteUi {
        palette,
        current: app.view_is_current(),
        has_error: app.workspace.error.is_some(),
        status: &app.workspace.status,
        branch: &app.branches.current_branch,
        cancellable: app.manager.cancel.is_some(),
        cancel: std::cell::Cell::new(false),
    };
    let Some(dialog) = app.dialogs.network_dialog.as_mut() else {
        return;
    };
    let mut submit = false;
    let mut fetch_only = false;
    let mut keep = true;
    super::controls::dialog_style::DialogScaffold::new("remote.operation", 580.0).show(ctx, palette, |ui| {
        if matches!(dialog.operation, Operation::Push | Operation::Sync) {
            branch_confirmation(ui, &view, dialog, busy, &mut submit, &mut keep);
            return;
        }
        if dialog.operation == Operation::Pull {
            pull_confirmation(ui, &view, dialog, busy, &mut submit, &mut fetch_only, &mut keep);
            return;
        }
        if matches!(dialog.operation, Operation::FetchMore | Operation::SetDepth) {
            depth_confirmation(ui, &view, dialog, busy, &mut submit, &mut keep);
            return;
        }
        let description = crate::i18n::tr_msg("Download remote branches and tags without changing your working tree.");
        super::controls::dialog_style::header_with_icon(
            ui,
            palette,
            dialog.operation.label(),
            &description,
            super::controls::icons::Icon::Fetch,
        );
        let loaded = dialog.state.is_some();
        let state = dialog.state.clone().unwrap_or_default();
        super::controls::dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 12), |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            // Render the same fields while loading, running or reporting errors.
            ui.add_enabled_ui(!busy && loaded, |ui| {
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr_msg("Remote:"));
                    ComboBox::from_id_salt("remote.name")
                        .width(ui.available_width())
                        .truncate()
                        .selected_text(&dialog.remote)
                        .show_ui(ui, |ui| {
                            for remote in &state.remotes {
                                ui.selectable_value(&mut dialog.remote, remote.clone(), remote);
                            }
                        });
                });
                ui.checkbox(
                    &mut dialog.pull.recurse_submodules,
                    crate::i18n::tr_msg("Recurse into submodules"),
                )
                .help_text(crate::i18n::tr_msg(
                    "Fetch updated commits for initialized submodules on demand (--recurse-submodules=on-demand).",
                ));
            });
        });
        let (message, color) = if view.has_error {
            (crate::i18n::tr_msg("Review the options and retry."), palette.muted)
        } else if !loaded {
            (crate::i18n::tr_msg("Loading remotes…"), palette.muted)
        } else if busy {
            (crate::i18n::tr_msg(view.status), palette.muted)
        } else if state.remotes.is_empty() {
            (
                crate::i18n::tr_msg("No configured remotes. Add one through Remote → Add…, then reopen this dialog."),
                palette.muted,
            )
        } else {
            (String::new(), palette.muted)
        };
        super::controls::dialog_style::footer(ui, palette, |ui| {
            let valid = dialog.state.as_ref().is_some_and(|state| state.remotes.contains(&dialog.remote)
                && (dialog.operation == Operation::Fetch || (state.branch.is_some() && crate::branches::name_hint(&dialog.branch).is_none())));
            if ui.add_enabled(!busy && valid && view.current, super::controls::dialog_style::primary(dialog.operation.label(), palette)).dialog_accept() { submit = true; }
            if ui.add(super::controls::dialog_style::button("Cancel")).dialog_cancel() {
                if busy && view.cancellable { view.cancel.set(true); } else { keep = false; }
            }
            super::controls::dialog_style::text_line(ui, RichText::new(&message).color(color), 28.0).help_text(&message);
        });
    });
    if !keep {
        app.dialogs.network_dialog = None;
    }
    if view.cancel.get() {
        app.cancel_repository_job();
    }
    if submit {
        app.run_remote();
    } else if fetch_only {
        app.run_pull_fetch_only();
    }
}

fn pull_confirmation(
    ui: &mut egui::Ui,
    view: &RemoteUi<'_>,
    dialog: &mut crate::app::RemoteDialog,
    busy: bool,
    submit: &mut bool,
    fetch_only: &mut bool,
    keep: &mut bool,
) {
    use super::controls::{dialog_style, icons::Icon};
    let palette = view.palette;
    let loaded = dialog.state.is_some();
    dialog_style::header_with_icon(ui, palette,
        "Pull commits from a remote repository",
        "Pull incorporates fetched changes into the current branch. Expand the options below to configure.", Icon::Pull);
    dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 10), |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.add_enabled_ui(!busy && loaded, |ui| {
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr_msg("Fetch From:"));
                let label = |remote: &str| {
                    dialog
                        .state
                        .as_ref()
                        .and_then(|state| state.remote_urls.get(remote))
                        .filter(|url| !url.is_empty())
                        .map_or_else(|| remote.to_owned(), |url| format!("{remote} ({url})"))
                };
                let selected_label = label(&dialog.remote);
                ComboBox::from_id_salt("pull.remote")
                    .width(ui.available_width())
                    .truncate()
                    .selected_text(&selected_label)
                    .show_ui(ui, |ui| {
                        if let Some(state) = &dialog.state {
                            for remote in &state.remotes {
                                let text = label(remote);
                                ui.selectable_value(&mut dialog.remote, remote.clone(), &text)
                                    .help_text(text);
                            }
                        }
                    })
                    .response
                    .help_text(selected_label);
            });
            let options = section_header(crate::i18n::tr_msg("Options"))
                .id_salt("pull.options")
                .open(Some(dialog.pull.more_options))
                .show(ui, |ui| {
                    ui.radio_value(
                        &mut dialog.pull.rebase,
                        false,
                        crate::i18n::tr_msg("Merge fetched remote changes"),
                    )
                    .help_text(crate::i18n::tr_msg(
                        "Fast-forward when possible. Otherwise create a merge commit. Uncommitted changes stay when incoming commits do not touch those files.",
                    ));
                    ui.radio_value(
                        &mut dialog.pull.rebase,
                        true,
                        crate::i18n::tr_msg("Rebase local branch onto fetched changes"),
                    )
                    .help_text(crate::i18n::tr_msg(
                        "Replay local commits on top of the fetched branch. Requires a clean working tree.",
                    ));
                    ui.checkbox(
                        &mut dialog.pull.update_tags,
                        crate::i18n::tr_msg("Update existing and fetch new tags"),
                    );
                    ui.horizontal(|ui| {
                        ui.add_space(18.0);
                        ui.add_enabled_ui(dialog.pull.update_tags, |ui| {
                            ui.checkbox(
                                &mut dialog.pull.prune_tags,
                                crate::i18n::tr_msg("Prune obsolete tags"),
                            )
                            .help_text(crate::i18n::tr_msg(
                                "Delete local tags that do not exist on the remote, including unpushed local tags.",
                            ));
                        });
                    });
                    ui.checkbox(
                        &mut dialog.pull.recurse_submodules,
                        crate::i18n::tr_msg("Recurse into submodules"),
                    )
                    .help_text(crate::i18n::tr_msg(
                        "Fetch and update initialized submodules alongside the parent repository.",
                    ));
                    ui.checkbox(
                        &mut dialog.pull.remember,
                        crate::i18n::tr_msg("Remember as default for repository"),
                    );
                });
            if options.header_response.clicked() {
                dialog.pull.more_options = !dialog.pull.more_options;
            }
        });
    });
    let message = if view.has_error {
        crate::i18n::tr_msg("Review the options and retry.")
    } else if !loaded {
        crate::i18n::tr_msg("Loading remotes…")
    } else if dialog
        .state
        .as_ref()
        .is_some_and(|state| state.remotes.is_empty())
    {
        crate::i18n::tr_msg("No configured remotes.")
    } else {
        String::new()
    };
    let valid_remote = dialog
        .state
        .as_ref()
        .is_some_and(|state| state.remotes.contains(&dialog.remote));
    let valid_branch = dialog
        .state
        .as_ref()
        .is_some_and(|state| state.branch.is_some())
        && crate::branches::name_hint(&dialog.branch).is_none();
    dialog_style::footer(ui, palette, |ui| {
        *fetch_only = ui
            .add_enabled(
                !busy && valid_remote && view.current,
                dialog_style::button("Fetch Only"),
            )
            .clicked();
        *submit = ui
            .add_enabled(
                !busy && valid_remote && valid_branch && view.current,
                dialog_style::primary("Pull", palette),
            )
            .dialog_accept();
        if ui.add(dialog_style::button("Cancel")).dialog_cancel() {
            if busy && view.cancellable {
                view.cancel.set(true);
            } else {
                *keep = false;
            }
        }
        dialog_style::text_line(ui, RichText::new(&message).color(palette.muted), 28.0)
            .help_text(&message);
    });
}

#[cfg(test)]
mod tests;
