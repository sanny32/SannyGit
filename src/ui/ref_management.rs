use super::controls::dialog_style::DialogResponse;
use super::controls::{dialog_style, icons::Icon, tooltips::TooltipResponse};
use crate::{
    app::{
        ref_management::{BranchAction, Kind, RemoteEditor},
        SannyGitApp,
    },
    branches::{ResetMode, ResetStrategy},
    remote_config,
};
use eframe::egui::{self, Button, ComboBox, RichText};

pub fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let busy = app.busy();
    let current = app.workspace.view_readiness.is_current();
    let Some(dialog) = app.branches.ref_dialog.as_ref() else {
        return;
    };
    let palette = app.palette();
    let (id, title, description, icon, width) = match &dialog.kind {
        Kind::Branch { .. } => {
            show_branch_action(ctx, app);
            return;
        }
        Kind::Delete { .. } => ("ref.delete", "Delete Local Branch", "Delete a local branch. An unmerged branch is removed only after confirmation. The current branch and branches checked out in a worktree are protected.", Icon::Branch, 580.0),
        Kind::DeleteTag { .. } => {
            show_tag_delete(ctx, app);
            return;
        }
        Kind::Tag { .. } => ("ref.tag.push", "Push Selected Tag", "Push exactly one tag object to one reviewed push address. Other branches and tags are not sent. Existing remote tags are not replaced.", Icon::Tag, 580.0),
        Kind::AddTagRemote => ("ref.tag.add_remote", "Add a Remote?", "Configure a remote for this repository, then run Push again to send the tag.", Icon::Tag, 440.0),
        Kind::Reset { advanced: Some(_), choose_changes: false, .. } => {
            show_advanced_reset(ctx, app);
            return;
        }
        Kind::Reset { .. } => {
            show_tag_reset(ctx, app);
            return;
        }
        Kind::Remotes(_) => ("remote.manager", "Manage Remotes", "Edit fetch and push URLs for this repository.", Icon::Repository, 620.0),
    };
    let Some(dialog) = app.branches.ref_dialog.as_mut() else {
        return;
    };
    let mut cancel_job = false;
    let mut close = false;
    let mut reload = false;
    let mut submit = false;
    let mut add_remote = false;
    let mut config_change = None;
    let needs_remote = matches!(dialog.kind, Kind::AddTagRemote);
    dialog_style::DialogScaffold::new(id, width)
        .header(title, description, icon)
        .show(ctx, palette, |ui| {
            if needs_remote {
                dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 10), |ui| {
                    dialog_style::button_row(ui, |ui| {
                        add_remote = ui
                            .add_enabled(
                                !busy && current,
                                dialog_style::primary("Add Remote", palette),
                            )
                            .dialog_accept();
                        let cancel = ui.add(dialog_style::button("Cancel")).dialog_cancel();
                        close = add_remote || cancel;
                    });
                });
                return;
            }
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 10), |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                if !matches!(dialog.kind, Kind::Remotes(_)) {
                    line(
                        ui,
                        crate::i18n::tr_args(
                            "Repository: %{path}",
                            &[("path", &format!("{:?}", dialog.root))],
                        ),
                        palette.muted,
                    );
                }
                match &mut dialog.kind {
                    Kind::Delete { source, prepared } => {
                        line(
                            ui,
                            crate::i18n::tr_args("Branch: %{branch}", &[("branch", source)]),
                            palette.text,
                        );
                        let loading = prepared.is_none()
                            && dialog.error.is_none()
                            && dialog.status == crate::app::ref_management::LOADING_STATUS;
                        let unavailable = if loading {
                            crate::i18n::tr_msg("Checking…")
                        } else {
                            crate::i18n::tr_msg("Not available")
                        };
                        line(
                            ui,
                            crate::i18n::tr_args(
                                "Branch object: %{object}",
                                &[(
                                    "object",
                                    prepared
                                        .as_ref()
                                        .map(|value| value.oid.as_str())
                                        .unwrap_or(&unavailable),
                                )],
                            ),
                            palette.muted,
                        );
                        line(
                            ui,
                            crate::i18n::tr_args(
                                "Current HEAD: %{head}",
                                &[(
                                    "head",
                                    prepared
                                        .as_ref()
                                        .map(|value| value.head.as_str())
                                        .unwrap_or(&unavailable),
                                )],
                            ),
                            palette.muted,
                        );
                        let confirm_label = crate::i18n::tr_msg(
                            if prepared.as_ref().is_some_and(|value| !value.merged) {
                                "Confirm deleting this unmerged local branch"
                            } else {
                                "Confirm deleting this merged local branch"
                            },
                        );
                        let confirm = ui.add_enabled(
                            !busy && prepared.is_some(),
                            egui::Checkbox::new(&mut dialog.confirmed, confirm_label),
                        );
                        if prepared.is_none() && !loading {
                            confirm.disabled_help_text(dialog.status.clone());
                        }
                    }
                    Kind::Tag {
                        source,
                        names,
                        remote,
                        prepared,
                    } => {
                        line(ui, source.clone(), palette.text);
                        line(
                            ui,
                            crate::i18n::tr_args(
                                "Tag object: %{object}",
                                &[(
                                    "object",
                                    prepared
                                        .as_ref()
                                        .map(|value| value.oid.as_str())
                                        .unwrap_or(&crate::i18n::tr_msg("Checking…")),
                                )],
                            ),
                            palette.muted,
                        );
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr_msg("Remote:"));
                            ui.add_enabled_ui(!busy && !names.is_empty(), |ui| {
                                ComboBox::from_id_salt("ref.tag.remote")
                                    .width(320.0)
                                    .truncate()
                                    .selected_text(remote.as_str())
                                    .show_ui(ui, |ui| {
                                        for name in names {
                                            if ui
                                                .selectable_value(
                                                    remote,
                                                    name.clone(),
                                                    name.as_str(),
                                                )
                                                .changed()
                                            {
                                                *prepared = None;
                                                dialog.confirmed = false;
                                                reload = true;
                                            }
                                        }
                                    });
                            });
                        });
                        line(
                            ui,
                            crate::i18n::tr_args(
                                "Push address: %{address}",
                                &[(
                                    "address",
                                    prepared
                                        .as_ref()
                                        .map(|value| value.endpoint_display.as_str())
                                        .unwrap_or(&crate::i18n::tr_msg("Not yet verified")),
                                )],
                            ),
                            palette.muted,
                        );
                        ui.add_enabled(
                            !busy && prepared.is_some(),
                            egui::Checkbox::new(
                                &mut dialog.confirmed,
                                crate::i18n::tr_msg(
                                    "Confirm pushing only this tag to the displayed address",
                                ),
                            ),
                        );
                    }
                    Kind::Remotes(editor) => {
                        config_change = remote_editor(ui, editor, busy, current);
                    }
                    Kind::AddTagRemote
                    | Kind::Reset { .. }
                    | Kind::DeleteTag { .. }
                    | Kind::Branch { .. } => {}
                }
                let message = if dialog.running {
                    app.workspace.status.as_str()
                } else if dialog.status.is_empty() {
                    if let Kind::Remotes(editor) = &dialog.kind {
                        editor
                            .snapshot
                            .as_ref()
                            .and_then(|snapshot| {
                                snapshot
                                    .entries
                                    .iter()
                                    .find(|entry| Some(&entry.name) == editor.selected.as_ref())
                            })
                            .map_or("", |entry| entry.note.as_str())
                    } else {
                        ""
                    }
                } else {
                    dialog.status.as_str()
                };
                line(ui, message.into(), palette.muted);
            });
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 10), |ui| {
                dialog_style::button_row(ui, |ui| {
                    let ready = match &dialog.kind {
                        Kind::Delete { prepared, .. } => prepared.is_some(),
                        Kind::Tag { prepared, .. } => prepared.is_some(),
                        Kind::AddTagRemote
                        | Kind::Reset { .. }
                        | Kind::Remotes(_)
                        | Kind::DeleteTag { .. }
                        | Kind::Branch { .. } => false,
                    };
                    if !matches!(dialog.kind, Kind::Remotes(_))
                        && ui
                            .add_enabled(
                                !busy && current && ready && dialog.confirmed,
                                dialog_style::primary(
                                    if matches!(dialog.kind, Kind::Delete { .. }) {
                                        "Delete Branch"
                                    } else {
                                        "Push Tag"
                                    },
                                    palette,
                                ),
                            )
                            .dialog_accept()
                    {
                        submit = true;
                    }
                    if ui
                        .add_enabled(
                            !dialog.running || matches!(dialog.kind, Kind::Tag { .. }),
                            dialog_style::button(if matches!(dialog.kind, Kind::Remotes(_)) {
                                "Close"
                            } else {
                                "Cancel"
                            }),
                        )
                        .dialog_cancel()
                    {
                        if dialog.running && matches!(dialog.kind, Kind::Tag { .. }) {
                            cancel_job = true;
                        } else {
                            close = true;
                        }
                    }
                    if ui
                        .add_enabled(!busy, dialog_style::button("Reload details"))
                        .clicked()
                    {
                        reload = true;
                    }
                });
            });
        });
    if close {
        app.branches.ref_dialog = None;
    }
    if cancel_job {
        app.cancel_repository_job();
    }
    if add_remote {
        app.open_remote_manager();
    }
    if reload {
        app.reload_ref_dialog();
    }
    if submit {
        app.run_ref_action();
    }
    if let Some(remove) = config_change {
        app.change_remote(remove);
    }
}

fn show_branch_action(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let busy = app.busy();
    let Some(dialog) = app.branches.ref_dialog.as_mut() else {
        return;
    };
    let Kind::Branch {
        source,
        prepared,
        action,
    } = &mut dialog.kind
    else {
        return;
    };
    let name = source
        .strip_prefix("refs/remotes/")
        .or_else(|| source.strip_prefix("refs/heads/"))
        .unwrap_or(source);
    let owner = prepared
        .as_ref()
        .map(|preview| preview.owner.as_str())
        .or_else(|| name.split_once('/').map(|(remote, _)| remote))
        .unwrap_or("");
    let (title, description, icon, button, dialog_id) = match &*action {
        BranchAction::Delete { .. } => (
            crate::i18n::tr_args("Delete branch '%{name}'?", &[("name", name)]),
            "If the branch remains on the remote, it may come back with the next fetch.",
            Icon::Warning,
            "Delete",
            "ref.remote_branch.delete",
        ),
        BranchAction::Push { .. } => (
            crate::i18n::tr_args(
                "Push '%{name}' to remote '%{owner}'",
                &[("name", name), ("owner", owner)],
            ),
            "Select the destination ref for the push.",
            Icon::Push,
            "Push",
            "ref.remote_branch.push",
        ),
        BranchAction::PushLocal { .. } => (
            crate::i18n::tr_args("Push branch '%{name}'", &[("name", name)]),
            "Review the remote and destination ref for this branch.",
            Icon::Push,
            "Push",
            "ref.local_branch.push",
        ),
        BranchAction::SetTracking { .. } => (
            crate::i18n::tr_args("Set tracked branch for '%{name}'", &[("name", name)]),
            "Choose the remote branch to track.",
            Icon::Branch,
            "Set Tracked Branch",
            "ref.local_branch.track",
        ),
        BranchAction::StopTracking => (
            crate::i18n::tr_args("Stop tracking for '%{name}'?", &[("name", name)]),
            "Remove this local branch’s upstream configuration.",
            Icon::Branch,
            "Stop Tracking",
            "ref.local_branch.untrack",
        ),
    };
    let mut close = false;
    let mut submit = false;
    let mut reload = false;
    dialog_style::DialogScaffold::new(dialog_id, 500.0).header(&title, description, icon).show(ctx, palette, |ui| {
        dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 8), |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
            let mut ready = prepared.is_some();
            let mut force_status: Option<(crate::remotes::ForcePushLease, String, String, bool)> =
                None;
            match action {
                BranchAction::Delete { also_remote } => {
                    let label = crate::i18n::tr_args(
                        "Delete from remote repository '%{owner}'",
                        &[("owner", owner)],
                    );
                    let supported = prepared.as_ref().is_some_and(|preview| preview.can_delete_remote);
                    let response = ui.add_enabled(!busy && supported, egui::Checkbox::new(also_remote, &label));
                    response.help_text(if ready && !supported {
                        crate::i18n::tr_msg("Deleting on the server requires a configured remote with the standard branch fetch mapping.")
                    } else {
                        label.clone()
                    });
                }
                BranchAction::Push {
                    custom,
                    destination,
                    force_with_lease,
                } => {
                    let prev_custom = *custom;
                    let prev_destination = destination.clone();
                    let matching = prepared.as_ref().map_or("", |preview| preview.branch.as_str());
                    push_target(ui, busy, custom, destination, matching);
                    if *custom != prev_custom || *destination != prev_destination {
                        *force_with_lease = false;
                    }
                    let custom_ref = (*custom).then_some(destination.as_str());
                    let lease = prepared
                        .as_ref()
                        .and_then(|preview| preview.force_push_lease(&preview.owner, custom_ref));
                    if lease.is_none() {
                        *force_with_lease = false;
                    }
                    let target_display = custom_ref
                        .map(|dest| dest.strip_prefix("refs/heads/").unwrap_or(dest))
                        .unwrap_or(matching);
                    force_push_checkbox(ui, busy, force_with_lease, lease.as_ref(), owner, target_display);
                    if let Some(lease) = lease {
                        force_status = Some((
                            lease,
                            owner.to_owned(),
                            target_display.to_owned(),
                            *force_with_lease,
                        ));
                    }
                    ready = prepared.as_ref().is_some_and(|preview| preview.has_owner)
                        && (!*custom || !destination.trim().is_empty());
                }
                BranchAction::PushLocal {
                    remote,
                    custom,
                    destination,
                    choose_destination,
                    force_with_lease,
                } => {
                    let prev_remote = remote.clone();
                    let prev_custom = *custom;
                    let prev_destination = destination.clone();
                    let options = prepared.as_ref().map_or(&[][..], |preview| preview.destinations.as_slice());
                    ui.horizontal(|ui| {
                        ui.label(crate::i18n::tr_msg("Remote"));
                        ui.add_enabled_ui(!busy && *choose_destination && !options.is_empty(), |ui| {
                            ComboBox::from_id_salt("local_branch.push_remote").width(240.0)
                                .selected_text(remote.as_str()).show_ui(ui, |ui| {
                                    for name in options {
                                        ui.selectable_value(remote, name.clone(), name.as_str());
                                    }
                                });
                        });
                    });
                    let target = prepared.as_ref().filter(|preview| preview.owner == *remote)
                        .map_or(name, |preview| preview.branch.as_str());
                    if *choose_destination {
                        push_target(ui, busy, custom, destination, target);
                    } else {
                        line(
                            ui,
                            crate::i18n::tr_args(
                                "Destination branch · %{target}",
                                &[("target", target)],
                            ),
                            palette.text,
                        );
                    }
                    if *remote != prev_remote || *custom != prev_custom || *destination != prev_destination {
                        *force_with_lease = false;
                    }
                    let custom_ref = (*custom).then_some(destination.as_str());
                    let lease = prepared
                        .as_ref()
                        .and_then(|preview| preview.force_push_lease(remote, custom_ref));
                    if lease.is_none() {
                        *force_with_lease = false;
                    }
                    let target_display = custom_ref
                        .map(|dest| dest.strip_prefix("refs/heads/").unwrap_or(dest))
                        .unwrap_or(target);
                    force_push_checkbox(ui, busy, force_with_lease, lease.as_ref(), remote, target_display);
                    if let Some(lease) = lease {
                        force_status = Some((
                            lease,
                            remote.clone(),
                            target_display.to_owned(),
                            *force_with_lease,
                        ));
                    }
                    ready = options.contains(remote) && (!*custom || !destination.trim().is_empty());
                }
                BranchAction::SetTracking { upstream } => {
                    let options = prepared.as_ref().map_or(&[][..], |preview| preview.tracking_refs.as_slice());
                    let display = |reference: &str| reference.strip_prefix("refs/remotes/").unwrap_or(reference).to_owned();
                    ui.add_enabled_ui(!busy && !options.is_empty(), |ui| {
                        ComboBox::from_id_salt("local_branch.upstream").width(320.0).truncate()
                            .selected_text(if upstream.is_empty() {
                                crate::i18n::tr_msg("Select a remote branch")
                            } else {
                                display(upstream)
                            })
                            .show_ui(ui, |ui| {
                                for reference in options {
                                    ui.selectable_value(upstream, reference.clone(), display(reference));
                                }
                            });
                    });
                    ready = options.contains(upstream);
                }
                BranchAction::StopTracking => {}
            }
            let (status, status_tip, status_color) = if busy {
                let text = crate::i18n::tr_msg("Checking branch…");
                (text.clone(), text, palette.muted)
            } else if matches!(action, BranchAction::Push { .. } | BranchAction::PushLocal { .. }) && prepared.as_ref().is_some_and(|preview| !preview.has_owner) {
                let text = crate::i18n::tr_msg("The source remote is no longer configured");
                (text.clone(), text, palette.muted)
            } else if let Some((lease, target_remote, target_name, force_checked)) = &force_status {
                let short_oid = &lease.expected_remote_oid[..lease.expected_remote_oid.len().min(7)];
                let local_oid = prepared.as_ref().map_or("", |preview| preview.oid.as_str());
                let text = if *force_checked {
                    crate::i18n::tr_args(
                        "Force push (--force-with-lease) will overwrite %{remote}/%{target} at %{oid}.",
                        &[
                            ("remote", target_remote.as_str()),
                            ("target", target_name.as_str()),
                            ("oid", short_oid),
                        ],
                    )
                } else {
                    crate::i18n::tr_args(
                        "Non-fast-forward: %{remote}/%{target} is at %{oid}.",
                        &[
                            ("remote", target_remote.as_str()),
                            ("target", target_name.as_str()),
                            ("oid", short_oid),
                        ],
                    )
                };
                let tip = crate::i18n::tr_args(
                    "Overwrite %{remote}/%{target} (expected %{remote_oid}) with %{local_oid} using --force-with-lease.",
                    &[
                        ("remote", target_remote.as_str()),
                        ("target", target_name.as_str()),
                        ("remote_oid", lease.expected_remote_oid.as_str()),
                        ("local_oid", local_oid),
                    ],
                );
                (text, tip, palette.warning)
            } else {
                (String::new(), String::new(), palette.muted)
            };
            dialog_style::text_line(ui, RichText::new(status).color(status_color), 18.0)
                .help_text(status_tip);
            let primary_label = if force_status.as_ref().is_some_and(|(_, _, _, checked)| *checked) {
                "Force Push"
            } else {
                button
            };
            dialog_style::button_row(ui, |ui| {
                submit = ui.add_enabled(
                    !busy && app.workspace.view_readiness.is_current() && ready,
                    dialog_style::primary(primary_label, palette),
                ).clicked();
                close = ui.add_enabled(!busy, dialog_style::button("Cancel")).dialog_close();
                if !busy && prepared.is_none() && dialog.error.is_some() {
                    reload = ui.add(dialog_style::button("Reload Details")).clicked();
                }
            });
        });
    });
    dialog.confirmed = submit && !close;
    if close {
        app.branches.ref_dialog = None;
    }
    if reload {
        app.reload_ref_dialog();
    }
    if submit && !close {
        app.run_ref_action();
    }
}

fn force_push_checkbox(
    ui: &mut egui::Ui,
    busy: bool,
    force_with_lease: &mut bool,
    lease: Option<&crate::remotes::ForcePushLease>,
    remote: &str,
    target: &str,
) {
    let label = if let Some(lease) = lease {
        let short_oid = &lease.expected_remote_oid[..lease.expected_remote_oid.len().min(7)];
        crate::i18n::tr_args(
            "Force push with lease (overwrite %{oid})",
            &[("oid", short_oid)],
        )
    } else {
        crate::i18n::tr_msg("Force push with lease")
    };
    let help = if let Some(lease) = lease {
        crate::i18n::tr_args(
            "Overwrite %{remote}/%{target} only if it is still at %{oid} (--force-with-lease).",
            &[
                ("remote", remote),
                ("target", target),
                ("oid", lease.expected_remote_oid.as_str()),
            ],
        )
    } else {
        crate::i18n::tr_msg(
            "Only available when the reviewed remote branch is not an ancestor of the local branch. Fetch first if the remote changed.",
        )
    };
    ui.add_enabled(
        !busy && lease.is_some(),
        egui::Checkbox::new(force_with_lease, &label),
    )
    .help_text(&help);
}

fn push_target(
    ui: &mut egui::Ui,
    busy: bool,
    custom: &mut bool,
    destination: &mut String,
    matching: &str,
) {
    egui::Grid::new("remote_branch.push_target")
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
            ui.label(crate::i18n::tr_msg("Push To"));
            ui.add_enabled_ui(!busy, |ui| {
                ui.radio_value(
                    custom,
                    false,
                    crate::i18n::tr_msg("Tracked or matching branch"),
                )
            })
            .inner
            .help_text(matching);
            ui.end_row();
            ui.label(crate::i18n::tr_msg(""));
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!busy, |ui| {
                    ui.radio_value(custom, true, crate::i18n::tr_msg("Custom Ref"));
                });
                ui.add_enabled(
                    !busy && *custom,
                    crate::ui::controls::singleline(destination)
                        .hint_text("refs/heads/branch")
                        .desired_width(240.0),
                );
            });
            ui.end_row();
        });
}

fn show_tag_delete(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let busy = app.busy();
    let Some(dialog) = app.branches.ref_dialog.as_mut() else {
        return;
    };
    let Kind::DeleteTag {
        source,
        prepared,
        also_remote,
    } = &mut dialog.kind
    else {
        return;
    };
    let remotes = prepared
        .as_ref()
        .map_or(&[][..], |preview| preview.remotes.as_slice());
    let label = match remotes {
        [remote] => crate::i18n::tr_args("Delete from remote '%{remote}'", &[("remote", remote)]),
        _ => crate::i18n::tr_msg("Delete from all remotes"),
    };
    let name = source.strip_prefix("refs/tags/").unwrap_or(source);
    let mut close = false;
    let mut reload = false;
    let mut submit = false;
    dialog_style::DialogScaffold::new("ref.tag.delete", 430.0)
        .header(
            "Delete Tag",
            "This will remove the selected tag from the local repository.",
            Icon::Warning,
        )
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.panel, egui::Margin::symmetric(18, 8), |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                line(
                    ui,
                    crate::i18n::tr_args("Tag: %{name}", &[("name", name)]),
                    palette.text,
                );
                ui.add_enabled_ui(!busy, |ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    ui.add_visible(
                        !remotes.is_empty(),
                        egui::Checkbox::new(also_remote, &label),
                    )
                    .help_text(label);
                });
                let status = if dialog.running {
                    crate::i18n::tr_msg("Deleting tag…")
                } else if busy {
                    crate::i18n::tr_msg("Checking tag…")
                } else {
                    String::new()
                };
                dialog_style::text_line(ui, RichText::new(status).color(palette.muted), 18.0);
            });
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 10), |ui| {
                dialog_style::button_row(ui, |ui| {
                    close = ui
                        .add_enabled(!busy, dialog_style::button("Cancel"))
                        .dialog_close();
                    if !busy && prepared.is_none() && dialog.error.is_some() {
                        reload = ui.add(dialog_style::button("Reload Details")).clicked();
                    } else {
                        submit = ui
                            .add_enabled(
                                !busy
                                    && app.workspace.view_readiness.is_current()
                                    && prepared.is_some(),
                                dialog_style::primary("Delete", palette),
                            )
                            .clicked();
                    }
                });
            });
        });
    dialog.confirmed = submit && !close;
    if close {
        app.branches.ref_dialog = None;
    }
    if reload {
        app.reload_ref_dialog();
    }
    if submit && !close {
        app.run_ref_action();
    }
}

fn show_tag_reset(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let busy = app.busy();
    let Some(dialog) = app.branches.ref_dialog.as_mut() else {
        return;
    };
    let Kind::Reset {
        source,
        prepared,
        choose_changes,
        ..
    } = &dialog.kind
    else {
        return;
    };
    let enabled = !busy && app.workspace.view_readiness.is_current() && prepared.is_some();
    let target = reset_target_text(source, prepared.as_ref());
    let mut close = false;
    let mut reload = false;
    let mut mode = None;
    dialog_style::DialogScaffold::new("ref.tag.reset", 490.0)
        .header(
            reset_heading(source),
            "Move HEAD, the index and the working tree to the selected commit.",
            Icon::Warning,
        )
        .show(ctx, palette, |ui| {
            dialog_style::section(ui, palette.panel, egui::Margin::symmetric(18, 10), |ui| {
                line(
                    ui,
                    crate::i18n::tr_args("Target: %{target}", &[("target", &target)]),
                    palette.text,
                );
                let details = if dialog.running {
                    crate::i18n::tr_msg("Resetting HEAD…")
                } else if *choose_changes {
                    crate::i18n::tr_msg(
                        "Save the staged and unstaged changes to a stash, or discard them.",
                    )
                } else if prepared.is_none() && busy {
                    crate::i18n::tr_msg("Checking the target and working tree…")
                } else {
                    crate::i18n::tr_msg(
                        "Reset will discard any staged and unstaged changes unless you save them.",
                    )
                };
                line(ui, details, palette.text);
                line(
                    ui,
                    crate::i18n::tr_msg(
                        "Untracked or ignored files in the way may be overwritten or removed.",
                    ),
                    palette.muted,
                );
            });
            dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 10), |ui| {
                dialog_style::button_row(ui, |ui| {
                    let step = egui::Id::unique("ref.tag.reset.choose_changes");
                    let entering_choices = ui.data_mut(|data| {
                        let was_choosing = data.get_temp::<bool>(step).unwrap_or_default();
                        data.insert_temp(step, *choose_changes);
                        *choose_changes && !was_choosing
                    });
                    close = ui
                        .add_enabled(!busy, dialog_style::button("Cancel"))
                        .dialog_cancel();
                    if *choose_changes {
                        if ui
                            .push_id("reset.discard", |ui| {
                                ui.add_enabled(enabled, dialog_style::button("Discard"))
                            })
                            .inner
                            .clicked()
                        {
                            mode = Some(ResetMode::Discard);
                        }
                        let save = ui
                            .push_id("reset.save_stash", |ui| {
                                ui.add_enabled(
                                    enabled,
                                    dialog_style::primary("Save Stash", palette),
                                )
                            })
                            .inner;
                        if entering_choices && enabled {
                            save.request_focus();
                        }
                        if save.dialog_accept() {
                            mode = Some(ResetMode::SaveStash);
                        }
                    } else if !busy && prepared.is_none() && dialog.error.is_some() {
                        reload = ui.add(dialog_style::button("Reload Details")).clicked();
                    } else if ui
                        .push_id("reset.confirm", |ui| {
                            ui.add_enabled(enabled, dialog_style::primary("Reset", palette))
                        })
                        .inner
                        .dialog_accept()
                    {
                        mode = Some(ResetMode::Clean);
                    }
                });
            });
        });
    if close {
        app.branches.ref_dialog = None;
    }
    if reload {
        app.reload_ref_dialog();
    }
    if let Some(mode) = mode {
        app.confirm_tag_reset(mode);
    }
}

fn show_advanced_reset(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let busy = app.busy();
    let Some(dialog) = app.branches.ref_dialog.as_mut() else {
        return;
    };
    let Kind::Reset {
        source,
        prepared,
        advanced: Some(options),
        ..
    } = &mut dialog.kind
    else {
        return;
    };
    ctx.data_mut(|data| {
        data.remove::<bool>(egui::Id::unique("ref.tag.reset.choose_changes"));
    });
    let enabled = !busy && app.workspace.view_readiness.is_current() && prepared.is_some();
    let target = reset_target_text(source, prepared.as_ref());
    let mut close = false;
    let mut reload = false;
    let mut submit = false;
    dialog_style::DialogScaffold::new("ref.tag.reset.advanced", 560.0).header("Reset Advanced", "Move HEAD to the selected commit. Choose what to update in the index and working tree.", Icon::Warning).show(ctx, palette, |ui| {
        dialog_style::section(ui, palette.panel, egui::Margin::symmetric(18, 8), |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.spacing_mut().interact_size.y = 18.0;
            ui.spacing_mut().button_padding.y = 1.0;
            let target = crate::i18n::tr_args("Target: %{target}", &[("target", &target)]);
            dialog_style::text_line(ui, RichText::new(&target).color(palette.text), 20.0)
                .help_text(&target);
            ui.add_space(3.0);
            ui.add_enabled_ui(!busy, |ui| {
                for (strategy, label, description) in [
                    (
                        ResetStrategy::Mixed,
                        "Mixed · Reset the index",
                        "Keep working files. Replace staged changes with the target commit.",
                    ),
                    (
                        ResetStrategy::Soft,
                        "Soft · Keep the index and working tree",
                        "Staged changes are shown relative to the new HEAD.",
                    ),
                    (
                        ResetStrategy::Hard,
                        "Hard · Reset the index and working tree",
                        "Save tracked changes to a stash or discard them before resetting.",
                    ),
                    (
                        ResetStrategy::Keep,
                        "Keep · Preserve local changes",
                        "Abort if updating a file would overwrite local changes.",
                    ),
                    (
                        ResetStrategy::Merge,
                        "Merge · Preserve unstaged changes",
                        "Abort if a file that needs updating has conflicting unstaged changes.",
                    ),
                ] {
                    ui.radio_value(
                        &mut options.strategy,
                        strategy,
                        crate::i18n::tr_msg(label),
                    );
                    ui.horizontal(|ui| {
                        ui.add_space(20.0);
                        dialog_style::text_line(
                            ui,
                            RichText::new(crate::i18n::tr_msg(description))
                                .color(palette.muted),
                            17.0,
                        )
                        .help_text(crate::i18n::tr_msg(description));
                    });
                    if strategy == ResetStrategy::Hard {
                        ui.horizontal(|ui| {
                            ui.add_space(20.0);
                            let hard = options.strategy == ResetStrategy::Hard;
                            ui.add_enabled(
                                hard,
                                egui::Checkbox::new(
                                    &mut options.fix_line_endings,
                                    crate::i18n::tr_msg("Refresh line endings using .gitattributes"),
                                ),
                            );
                        });
                    }
                    ui.add_space(5.0);
                }
            });
            let notice = if dialog.running {
                crate::i18n::tr_msg("Resetting HEAD…")
            } else if prepared.is_none() && busy {
                crate::i18n::tr_msg("Checking the target and working tree…")
            } else if options.strategy == ResetStrategy::Hard {
                crate::i18n::tr_msg("Untracked or ignored files in the way may be overwritten or removed.")
            } else {
                String::new()
            };
            dialog_style::text_line(ui, RichText::new(&notice).color(palette.muted), 18.0)
                .help_text(&notice);
        });
        dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 10), |ui| {
            dialog_style::button_row(ui, |ui| {
                close = ui
                    .add_enabled(!busy, dialog_style::button("Cancel"))
                    .dialog_cancel();
                if !busy && prepared.is_none() && dialog.error.is_some() {
                    reload = ui.add(dialog_style::button("Reload Details")).clicked();
                } else {
                    submit = ui
                        .add_enabled(enabled, dialog_style::primary("Reset", palette))
                        .dialog_accept();
                }
            });
        });
    });
    if close {
        app.branches.ref_dialog = None;
    }
    if reload {
        app.reload_ref_dialog();
    }
    if submit {
        app.confirm_tag_reset(ResetMode::Clean);
    }
}

fn reset_target_label(source: &str) -> String {
    if crate::branches::is_commit_id(source) {
        source.get(..12).unwrap_or(source).to_owned()
    } else {
        source
            .strip_prefix("refs/tags/")
            .or_else(|| source.strip_prefix("refs/remotes/"))
            .or_else(|| source.strip_prefix("refs/heads/"))
            .unwrap_or(source)
            .to_owned()
    }
}

fn reset_heading(source: &str) -> &'static str {
    if source.starts_with("refs/tags/") {
        "Reset to Tag"
    } else if crate::branches::is_commit_id(source) {
        "Reset to Commit"
    } else {
        "Reset to Branch"
    }
}

fn reset_target_text(source: &str, prepared: Option<&crate::branches::ResetPreview>) -> String {
    let name = reset_target_label(source);
    match prepared {
        Some(preview) if crate::branches::is_commit_id(source) => preview.target.clone(),
        Some(preview) => format!(
            "{name} · {}",
            preview.target.get(..8).unwrap_or(&preview.target)
        ),
        None => name,
    }
}

fn line(ui: &mut egui::Ui, text: String, color: egui::Color32) {
    dialog_style::text_line(ui, RichText::new(&text).color(color), 26.0).help_text(text);
}

fn remote_editor(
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::ref_management::Dialog;
    use crate::test_support::SYSTEM_GIT;
    use crate::{
        mock_data::{self, RefDialogFixture},
        theme::{install_fonts, InterfaceStyle, ThemeChoice},
    };

    #[test]
    fn tag_delete_keeps_its_layout_and_enter_defaults_to_cancel() {
        let repo = crate::test_support::TempRepo::new();
        repo.git(&["commit", "--allow-empty", "-m", "base"]);
        repo.git(&["tag", "release"]);
        repo.git(&["remote", "add", "origin", "https://example.test/repo"]);
        let source = "refs/tags/release";
        let prepared = crate::remotes::preview_tag_delete(&SYSTEM_GIT, &repo.0, source).unwrap();
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = egui::Context::default();
                install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                app.set_view_current(true);
                app.branches.ref_dialog = Some(Dialog {
                    root: repo.0.to_string_lossy().into_owned(),
                    kind: Kind::DeleteTag {
                        source: source.into(),
                        prepared: None,
                        also_remote: false,
                    },
                    confirmed: false,
                    running: false,
                    reload_pending: false,
                    error: None,
                    status: String::new(),
                });
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                let render = |app: &mut SannyGitApp, events| {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(screen),
                            events,
                            ..Default::default()
                        },
                        |ui| show(ui.ctx(), app),
                    );
                    output.textures_delta.clear();
                    output
                };
                for _ in 0..3 {
                    render(&mut app, Vec::new());
                }
                let id = egui::Id::unique("ref.tag.delete");
                let loading = ctx.memory(|memory| memory.area_rect(id)).unwrap();
                if let Kind::DeleteTag { prepared: slot, .. } =
                    &mut app.branches.ref_dialog.as_mut().unwrap().kind
                {
                    *slot = Some(prepared.clone());
                }
                let ready = render(&mut app, Vec::new());
                assert_eq!(ctx.memory(|memory| memory.area_rect(id)).unwrap(), loading);
                assert!(screen.contains_rect(loading));
                assert!(ready.shapes.iter().any(|shape| matches!(
                    &shape.shape, egui::Shape::Text(text) if text.galley.text() == "Delete from remote 'origin'"
                )));
                render(
                    &mut app,
                    vec![egui::Event::Key {
                        key: egui::Key::Enter,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                );
                assert!(app.branches.ref_dialog.is_none());
                assert!(!app.busy());
            }
        }
        assert_eq!(repo.git(&["tag", "--list"]).trim(), "release");
    }

    #[test]
    fn remote_branch_dialogs_use_the_same_geometry_after_loading() {
        let repo = crate::test_support::TempRepo::new();
        repo.git(&["commit", "--allow-empty", "-m", "base"]);
        repo.git(&["remote", "add", "origin", "https://example.test/repo"]);
        let source = "refs/remotes/origin/team/topic";
        repo.git(&["update-ref", source, "HEAD"]);
        let preview = crate::remotes::preview_branch(&SYSTEM_GIT, &repo.0, source).unwrap();
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = egui::Context::default();
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                for (id, action) in [
                    (
                        "ref.remote_branch.delete",
                        BranchAction::Delete { also_remote: false },
                    ),
                    (
                        "ref.remote_branch.push",
                        BranchAction::Push {
                            custom: false,
                            destination: String::new(),
                            force_with_lease: false,
                        },
                    ),
                ] {
                    let mut previous = None;
                    for prepared in [None, Some(preview.clone())] {
                        app.branches.ref_dialog = Some(Dialog {
                            root: repo.0.to_string_lossy().into_owned(),
                            kind: Kind::Branch {
                                source: source.into(),
                                prepared,
                                action: action.clone(),
                            },
                            confirmed: false,
                            running: false,
                            reload_pending: false,
                            error: None,
                            status: String::new(),
                        });
                        for _ in 0..3 {
                            let mut output = ctx.run_ui(
                                egui::RawInput {
                                    screen_rect: Some(screen),
                                    ..Default::default()
                                },
                                |ui| show(ui.ctx(), &mut app),
                            );
                            output.textures_delta.clear();
                        }
                        let rect = ctx
                            .memory(|memory| memory.area_rect(egui::Id::unique(id)))
                            .unwrap();
                        assert!(screen.contains_rect(rect));
                        if let Some(previous) = previous {
                            assert_eq!(rect, previous);
                        }
                        previous = Some(rect);
                    }
                }
            }
        }
    }

    #[test]
    fn failed_delete_preview_names_the_branch_and_drops_the_loading_placeholders() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            let ctx = egui::Context::default();
            install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.set_view_current(true);
            let refusal = "The branch is not fully merged into the current HEAD, or its ancestry could not be verified. Force deletion is not available.";
            app.branches.ref_dialog = Some(Dialog {
                root: "D:/repos/example".into(),
                kind: Kind::Delete {
                    source: "refs/heads/topic".into(),
                    prepared: None,
                },
                confirmed: false,
                running: false,
                reload_pending: false,
                error: None,
                status: refusal.into(),
            });
            let mut output = egui::FullOutput::default();
            for _ in 0..4 {
                output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1100.0, 700.0),
                        )),
                        ..Default::default()
                    },
                    |ui| show(ui.ctx(), &mut app),
                );
                output.textures_delta.clear();
            }
            let texts = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) => Some(text.galley.job.text.as_str()),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert!(texts.iter().any(|text| text.starts_with("Repository:")));
            assert!(texts.contains(&"Branch: refs/heads/topic"));
            assert!(texts.contains(&"Branch object: Not available"));
            assert!(texts.contains(&"Current HEAD: Not available"));
            assert!(texts.contains(&refusal));
            assert!(!texts.contains(&"Checking…"));
            assert!(!texts.contains(&"Loading details…"));
        }
    }

    #[test]
    fn advanced_reset_stays_compact_when_switching_modes() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = egui::Context::default();
                install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                let mut previous = None;
                for strategy in [ResetStrategy::Mixed, ResetStrategy::Hard] {
                    app.branches.ref_dialog = Some(Dialog {
                        root: "Fixture".into(),
                        kind: Kind::Reset {
                            source: "refs/tags/release".into(),
                            prepared: None,
                            choose_changes: false,
                            advanced: Some(crate::branches::AdvancedReset {
                                strategy,
                                fix_line_endings: false,
                            }),
                        },
                        confirmed: false,
                        running: false,
                        reload_pending: false,
                        error: None,
                        status: String::new(),
                    });
                    for _ in 0..3 {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(screen),
                                ..Default::default()
                            },
                            |ui| show(ui.ctx(), &mut app),
                        );
                        output.textures_delta.clear();
                    }
                    let rect = ctx
                        .memory(|memory| {
                            memory.area_rect(egui::Id::unique("ref.tag.reset.advanced"))
                        })
                        .unwrap();
                    assert!(screen.contains_rect(rect));
                    assert!(
                        rect.height() < 470.0,
                        "Reset Advanced is too tall: {rect:?}"
                    );
                    if let Some(previous) = previous {
                        assert_eq!(previous, rect);
                    }
                    previous = Some(rect);
                }
            }
        }
    }

    #[test]
    fn ref_dialogs_keep_geometry_across_states_and_never_render_credentials() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for style in [InterfaceStyle::Classic, InterfaceStyle::Modern] {
                for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                    for fixture in [
                        RefDialogFixture::Delete,
                        RefDialogFixture::Tag,
                        RefDialogFixture::Remotes,
                    ] {
                        let ctx = egui::Context::default();
                        install_fonts(&ctx);
                        egui_extras::install_image_loaders(&ctx);
                        theme.apply(&ctx);
                        let (_repo, dialog) = mock_data::ref_dialog(&SYSTEM_GIT, fixture);
                        let saved_delete = if let Kind::Delete { prepared, .. } = &dialog.kind {
                            prepared.clone()
                        } else {
                            None
                        };
                        let saved_tag = if let Kind::Tag { prepared, .. } = &dialog.kind {
                            prepared.clone()
                        } else {
                            None
                        };
                        let saved_config = if let Kind::Remotes(editor) = &dialog.kind {
                            editor.snapshot.clone()
                        } else {
                            None
                        };
                        let id = match fixture {
                            RefDialogFixture::Delete => "ref.delete",
                            RefDialogFixture::Tag => "ref.tag.push",
                            RefDialogFixture::Remotes => "remote.manager",
                        };
                        let mut app = SannyGitApp::with_theme(theme);
                        app.settings.interface_style = style;
                        app.set_view_current(true);
                        app.branches.ref_dialog = Some(dialog);
                        let mut baseline = None;
                        let mut buttons = None;
                        for stage in 0..6 {
                            let dialog = app.branches.ref_dialog.as_mut().unwrap();
                            dialog.running = stage == 3;
                            dialog.confirmed = stage >= 2;
                            dialog.error = if stage == 4 {
                                Some("Operation could not complete. Reload details before retrying. ".repeat(100))
                            } else {
                                None
                            };
                            app.workspace.status = "Operation in progress…".into();
                            match &mut dialog.kind {
                                Kind::Delete { source, prepared } => {
                                    *prepared = if stage == 0 {
                                        None
                                    } else {
                                        saved_delete.clone()
                                    };
                                    if stage == 5 {
                                        *source =
                                            format!("refs/heads/{}", "long-name/".repeat(100));
                                    }
                                }
                                Kind::Tag { prepared, .. } => {
                                    *prepared = if stage == 0 { None } else { saved_tag.clone() };
                                    if stage == 5 {
                                        prepared.as_mut().unwrap().endpoint_display =
                                            "ssh://host/long-path/".repeat(100);
                                    }
                                }
                                Kind::Remotes(editor) => {
                                    editor.snapshot = if stage == 0 {
                                        None
                                    } else {
                                        saved_config.clone()
                                    };
                                    editor.current = stage > 0;
                                    editor.confirm_remove = stage == 2;
                                    if stage == 5 {
                                        editor.url = "https://dummy-user:dummy-password@example.test/repo?private-query".into();
                                    }
                                }
                                Kind::AddTagRemote
                                | Kind::Reset { .. }
                                | Kind::DeleteTag { .. }
                                | Kind::Branch { .. } => {}
                            }
                            for frame in 0..4 {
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
                                output.textures_delta.clear();
                                if frame < 3 {
                                    continue;
                                }
                                let rect = ctx
                                    .memory(|memory| memory.area_rect(egui::Id::unique(id)))
                                    .unwrap();
                                assert!(egui::Rect::from_min_size(egui::Pos2::ZERO, size)
                                    .contains_rect(rect));
                                assert!(rect.height() < 610.0);
                                if matches!(fixture, RefDialogFixture::Remotes) {
                                    assert!(
                                        rect.width() <= 624.0 && rect.height() < 470.0,
                                        "Remote manager is oversized: {rect:?}"
                                    );
                                }
                                if let Some(before) = baseline {
                                    assert_eq!(rect, before, "Dialog changed at stage {stage}: {fixture:?} {theme:?} {style:?}");
                                } else {
                                    baseline = Some(rect);
                                }
                                let texts = output
                                    .shapes
                                    .iter()
                                    .filter_map(|shape| {
                                        if let egui::Shape::Text(text) = &shape.shape {
                                            Some(text)
                                        } else {
                                            None
                                        }
                                    })
                                    .collect::<Vec<_>>();
                                if matches!(fixture, RefDialogFixture::Remotes) && stage == 1 {
                                    for label in ["Name:", "Fetch URL:", "Push URL:"] {
                                        let text = texts
                                            .iter()
                                            .find(|text| text.galley.job.text == label)
                                            .unwrap();
                                        let center_y = text.pos.y + text.galley.size().y / 2.0;
                                        assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
                                            egui::Shape::Rect(frame) if frame.rect.width() >= 400.0
                                                && frame.rect.height() <= 32.0
                                                && (frame.rect.center().y - center_y).abs() < 8.0
                                                && frame.rect.left() > text.pos.x
                                        )), "Narrow remote field: {label}");
                                    }
                                }
                                for secret in [
                                    "dummy-user",
                                    "dummy-password",
                                    "private-query",
                                    "private-fragment",
                                ] {
                                    assert!(
                                        !texts.iter().any(|text| text
                                            .galley
                                            .job
                                            .text
                                            .contains(secret)),
                                        "Credential rendered in {fixture:?}"
                                    );
                                }
                                let positions = texts
                                    .iter()
                                    .filter(|text| {
                                        [
                                            "Delete Branch",
                                            "Push Tag",
                                            "Close",
                                            "Cancel",
                                            "Reload details",
                                            "New Remote",
                                            "Name:",
                                            "Fetch URL:",
                                            "Push URL:",
                                            "Add Remote",
                                            "Save URLs",
                                            "Remove Remote",
                                        ]
                                        .contains(&text.galley.job.text.as_str())
                                    })
                                    .map(|text| (text.galley.job.text.clone(), text.pos))
                                    .collect::<Vec<_>>();
                                if let Some(before) = &buttons {
                                    assert_eq!(
                                        &positions, before,
                                        "Controls moved at stage {stage}: {fixture:?}"
                                    );
                                } else {
                                    buttons = Some(positions);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn cancelling_confirmed_branch_or_tag_dialog_does_not_run_a_write() {
        for fixture in [RefDialogFixture::Delete, RefDialogFixture::Tag] {
            let ctx = egui::Context::default();
            install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            let (repo, mut dialog) = mock_data::ref_dialog(&SYSTEM_GIT, fixture);
            dialog.confirmed = true;
            let refs = repo.git(&["show-ref"]);
            let config = repo.git(&["config", "--local", "--list"]);
            let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
            app.set_view_current(true);
            app.repository_list
                .repositories
                .push(crate::models::Repository {
                    name: "Fixture".into(),
                    path: dialog.root.clone(),
                });
            app.repository_list.selected_repository = 0;
            app.branches.ref_dialog = Some(dialog);
            let render = |app: &mut SannyGitApp, events| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1100.0, 700.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| show(ui.ctx(), app),
                );
                output.textures_delta.clear();
                output
            };
            for _ in 0..3 {
                render(&mut app, vec![]);
            }
            let output = render(&mut app, vec![]);
            let position = output
                .shapes
                .iter()
                .find_map(|shape| {
                    if let egui::Shape::Text(text) = &shape.shape {
                        (text.galley.job.text == "Cancel")
                            .then(|| text.pos + text.galley.size() / 2.0)
                    } else {
                        None
                    }
                })
                .unwrap();
            for pressed in [true, false] {
                render(
                    &mut app,
                    vec![
                        egui::Event::PointerMoved(position),
                        egui::Event::PointerButton {
                            pos: position,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                );
            }
            assert!(app.branches.ref_dialog.is_none());
            assert!(!app.busy());
            assert_eq!(repo.git(&["show-ref"]), refs);
            assert_eq!(repo.git(&["config", "--local", "--list"]), config);
        }
    }
}
