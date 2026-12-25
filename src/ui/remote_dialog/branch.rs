use super::RemoteUi;
use crate::{
    remotes::Operation,
    ui::controls::{self, dialog_style::DialogResponse, section_header, tooltips::TooltipResponse},
};
use eframe::egui::{self, ComboBox, RichText};
pub(super) fn branch_confirmation(
    ui: &mut egui::Ui,
    view: &RemoteUi<'_>,
    dialog: &mut crate::app::RemoteDialog,
    busy: bool,
    submit: &mut bool,
    keep: &mut bool,
) {
    let palette = view.palette;
    let sync = dialog.operation == Operation::Sync;
    let loaded = dialog.state.is_some();
    let state = dialog.state.clone().unwrap_or_default();
    let mut force_lease = (!sync)
        .then(|| state.force_push_lease(&dialog.remote, &dialog.branch))
        .flatten();
    if force_lease.is_none() {
        dialog.force_with_lease = false;
    }
    controls::dialog_style::header_with_icon_and_gap(
        ui,
        palette,
        if sync { "Sync" } else { "Push" },
        if sync {
            "Sync local and remote commits, merging if needed."
        } else {
            "Push the selected branch to a remote repository."
        },
        if sync {
            controls::icons::Icon::Fetch
        } else {
            controls::icons::Icon::Push
        },
        8.0,
    );
    controls::dialog_style::section(
        ui,
        palette.header,
        egui::Margin {
            left: 18,
            right: 18,
            top: 0,
            bottom: 8,
        },
        |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let fallback = if !loaded && !view.branch.is_empty() {
                view.branch
            } else {
                "—"
            };
            let branch = state.branch.as_deref().unwrap_or(fallback);
            // Reuse one compact line for all operation states. Neither a spinner
            // nor a long error may add rows or move the options and buttons.
            let (message, tooltip, color, spinning) = if view.has_error {
                let text = crate::i18n::tr_msg("Review the options and retry.");
                (text.clone(), text, palette.text, false)
            } else if !loaded {
                let text = crate::i18n::tr_msg("Loading remotes…");
                (text.clone(), text, palette.text, true)
            } else if busy {
                let text = crate::i18n::tr_msg(view.status);
                (text.clone(), text, palette.text, true)
            } else if dialog.remote.is_empty() {
                let text = crate::i18n::tr_msg("No configured remotes.");
                (text.clone(), text, palette.text, false)
            } else if let Some(lease) = &force_lease {
                let short_oid = lease
                    .expected_remote_oid
                    .get(..7)
                    .unwrap_or(&lease.expected_remote_oid);
                let local_oid = state.branch_oid.as_deref().unwrap_or("");
                if dialog.force_with_lease {
                    let text = crate::i18n::tr_args(
                        "Force push (--force-with-lease) will overwrite %{remote}/%{target} at %{oid}.",
                        &[
                            ("remote", &dialog.remote),
                            ("target", &dialog.branch),
                            ("oid", short_oid),
                        ],
                    );
                    let tip = crate::i18n::tr_args(
                        "Overwrite %{remote}/%{target} (expected %{remote_oid}) with %{local_oid} using --force-with-lease.",
                        &[
                            ("remote", &dialog.remote),
                            ("target", &dialog.branch),
                            ("remote_oid", &lease.expected_remote_oid),
                            ("local_oid", local_oid),
                        ],
                    );
                    (text, tip, palette.warning, false)
                } else {
                    let text = crate::i18n::tr_args(
                        "Non-fast-forward: %{remote}/%{target} is at %{oid}. Expand Options to force push.",
                        &[
                            ("remote", &dialog.remote),
                            ("target", &dialog.branch),
                            ("oid", short_oid),
                        ],
                    );
                    let tip = crate::i18n::tr_args(
                        "Overwrite %{remote}/%{target} (expected %{remote_oid}) with %{local_oid} using --force-with-lease.",
                        &[
                            ("remote", &dialog.remote),
                            ("target", &dialog.branch),
                            ("remote_oid", &lease.expected_remote_oid),
                            ("local_oid", local_oid),
                        ],
                    );
                    (text, tip, palette.warning, false)
                }
            } else {
                let mut message = if sync {
                    crate::i18n::tr_args(
                        "%{branch} → %{remote}/%{target} · Clean working tree required.",
                        &[
                            ("branch", branch),
                            ("remote", &dialog.remote),
                            ("target", &dialog.branch),
                        ],
                    )
                } else {
                    crate::i18n::tr_args(
                        "1 branch will be pushed to '%{remote}'.",
                        &[("remote", &dialog.remote)],
                    )
                };
                if !sync && dialog.branch != branch {
                    message.push_str(&crate::i18n::tr_args(
                        " Remote branch: %{branch}",
                        &[("branch", &dialog.branch)],
                    ));
                }
                (message.clone(), message, palette.text, false)
            };
            ui.horizontal(|ui| {
                ui.set_height(crate::theme::CONTROL_HEIGHT);
                if spinning {
                    ui.add(crate::ui::controls::spinner::Spinner::new().size(18.0));
                }
                ui.add(
                    egui::Label::new(RichText::new(&message).color(color))
                        .truncate()
                        .show_tooltip_when_elided(false),
                )
                .help_text(&tooltip);
            });
            ui.add_enabled_ui(!busy && loaded, |ui| {
                section_header(crate::i18n::tr_msg("Options"))
                    .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    let previous_remote = dialog.remote.clone();
                    let previous_branch = dialog.branch.clone();
                    egui::Grid::new("push.options")
                        .num_columns(2)
                        .min_col_width(100.0)
                        .spacing([12.0, 6.0])
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(crate::i18n::tr_msg("Remote:"))
                                    .wrap_mode(egui::TextWrapMode::Extend),
                            );
                            ui.scope(|ui| {
                            ui.spacing_mut().button_padding.x = 5.0;
                            ComboBox::from_id_salt("push.remote")
                                .width(220.0)
                                .selected_text(&dialog.remote)
                                .show_ui(ui, |ui| {
                                    for remote in &state.remotes {
                                        ui.selectable_value(
                                            &mut dialog.remote,
                                            remote.clone(),
                                            remote,
                                        );
                                    }
                                });
                            });
                            ui.end_row();
                            ui.add(
                                egui::Label::new(crate::i18n::tr_msg("Remote branch:"))
                                    .wrap_mode(egui::TextWrapMode::Extend),
                            );
                            ui.add(
                                crate::ui::controls::singleline(&mut dialog.branch).desired_width(220.0),
                            );
                            ui.end_row();
                            if sync {
                                ui.add(
                                    egui::Label::new(crate::i18n::tr_msg("Order:"))
                                        .wrap_mode(egui::TextWrapMode::Extend),
                                );
                                ui.scope(|ui| {
                                    ui.spacing_mut().button_padding.x = 5.0;
                                    ComboBox::from_id_salt("sync.order")
                                        .width(220.0)
                                        .selected_text(crate::i18n::tr_msg(
                                            dialog.sync_order.label(),
                                        ))
                                        .show_ui(ui, |ui| {
                                            for order in [
                                                crate::remotes::SyncOrder::PushThenPull,
                                                crate::remotes::SyncOrder::PullThenPush,
                                            ] {
                                                ui.selectable_value(
                                                    &mut dialog.sync_order,
                                                    order,
                                                    crate::i18n::tr_msg(order.label()),
                                                );
                                            }
                                        });
                                });
                                ui.end_row();
                            }
                        });
                    if dialog.remote != previous_remote || dialog.branch != previous_branch {
                        dialog.force_with_lease = false;
                        force_lease = (!sync)
                            .then(|| state.force_push_lease(&dialog.remote, &dialog.branch))
                            .flatten();
                    }
                    if !sync {
                        ui.checkbox(
                            &mut dialog.set_upstream,
                            crate::i18n::tr_msg("Set as upstream (track this remote branch)"),
                        );
                        let force_label = if let Some(lease) = &force_lease {
                            let short_oid = &lease.expected_remote_oid
                                [..lease.expected_remote_oid.len().min(7)];
                            crate::i18n::tr_args(
                                "Force push with lease (overwrite %{oid})",
                                &[("oid", short_oid)],
                            )
                        } else {
                            crate::i18n::tr_msg("Force push with lease")
                        };
                        let force_help = if let Some(lease) = &force_lease {
                            crate::i18n::tr_args(
                                "Overwrite %{remote}/%{target} only if it is still at %{oid} (--force-with-lease).",
                                &[
                                    ("remote", &dialog.remote),
                                    ("target", &dialog.branch),
                                    ("oid", &lease.expected_remote_oid),
                                ],
                            )
                        } else {
                            crate::i18n::tr_msg(
                                "Only available when the reviewed remote branch is not an ancestor of the local branch. Fetch first if the remote changed.",
                            )
                        };
                        ui.scope(|ui| {
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                            ui.add_enabled(
                                force_lease.is_some(),
                                egui::Checkbox::new(&mut dialog.force_with_lease, &force_label),
                            )
                            .help_text(&force_help);
                        });
                    }
                });
            });
            let can_skip = dialog.can_skip_confirmation();
            if !can_skip {
                dialog.dont_show_again = false;
            }
        },
    );
    let can_skip = dialog.can_skip_confirmation();
    let skip_help = if force_lease.is_some() {
        crate::i18n::tr_msg("Non-fast-forward pushes always require review.")
    } else {
        crate::i18n::tr_msg("Available when using the branch's configured upstream.")
    };
    controls::dialog_style::footer(ui, palette, |ui| {
        let valid = state.branch.is_some()
            && state.remotes.contains(&dialog.remote)
            && crate::branches::name_hint(&dialog.branch).is_none();
        let action_label = if sync {
            "Synchronize"
        } else if dialog.force_with_lease && force_lease.is_some() {
            "Force Push"
        } else {
            "Push"
        };
        if ui
            .add_enabled(
                !busy && valid && view.current,
                controls::dialog_style::primary(action_label, palette),
            )
            .dialog_accept()
        {
            *submit = true;
        }
        if ui
            .add(controls::dialog_style::button("Cancel"))
            .dialog_cancel()
        {
            if busy && view.cancellable {
                view.cancel.set(true);
            } else {
                *keep = false;
            }
        }
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.add_enabled(
                !busy && can_skip,
                egui::Checkbox::new(
                    &mut dialog.dont_show_again,
                    crate::i18n::tr_msg("Don't show again"),
                ),
            )
            .disabled_help_text(&skip_help);
        });
    });
}
