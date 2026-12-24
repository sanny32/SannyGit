use super::line;
use crate::{
    app::{
        ref_management::{BranchAction, Kind},
        SannyGitApp,
    },
    ui::controls::{
        dialog_style::{self, DialogResponse},
        icons::Icon,
        tooltips::TooltipResponse,
    },
};
use eframe::egui::{self, ComboBox, RichText};
pub(super) fn show_branch_action(ctx: &egui::Context, app: &mut SannyGitApp) {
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
        let mut ready = prepared.is_some();
        let mut force_status: Option<(crate::remotes::ForcePushLease, String, String, bool)> = None;
        dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 8), |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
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
        });
        let primary_label = if force_status.as_ref().is_some_and(|(_, _, _, checked)| *checked) {
            "Force Push"
        } else {
            button
        };
        dialog_style::footer_with_left(
            ui,
            palette,
            |ui| {
                if !busy && prepared.is_none() && dialog.error.is_some() {
                    reload = ui.add(dialog_style::button("Reload Details")).clicked();
                }
            },
            |ui| {
                submit = ui
                    .add_enabled(
                        !busy && app.workspace.view_readiness.is_current() && ready,
                        dialog_style::primary(primary_label, palette),
                    )
                    .clicked();
                close = ui
                    .add_enabled(!busy, dialog_style::button("Cancel"))
                    .dialog_close();
            },
        );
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
