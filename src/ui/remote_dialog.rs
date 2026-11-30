use super::controls::dialog_style::DialogResponse;
use super::controls::section_header;
use super::controls::tooltips::TooltipResponse;
use crate::{app::SannyGitApp, remotes::Operation};
use eframe::egui::{self, Align, ComboBox, Layout, RichText};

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
        let description = crate::i18n::tr_msg("Download remote branches and tags without changing your working tree.");
        super::controls::dialog_style::header(ui, palette, dialog.operation.label(), &description);
        super::controls::dialog_style::section(ui, palette.header, egui::Margin::same(18), |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let loaded = dialog.state.is_some();
            let state = dialog.state.clone().unwrap_or_default();
            // Render the same fields while loading, running or reporting errors.
            ui.add_enabled_ui(!busy && loaded, |ui| {
                egui::Grid::new("remote.fields").min_col_width(110.0).spacing([12.0,6.0]).show(ui, |ui| {
                    ui.label(crate::i18n::tr_msg("Remote:"));
                    ComboBox::from_id_salt("remote.name").width(310.0).truncate().selected_text(&dialog.remote).show_ui(ui, |ui| {
                        for remote in &state.remotes { ui.selectable_value(&mut dialog.remote, remote.clone(), remote); }
                    }); ui.end_row();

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
                    crate::i18n::tr_msg("No configured remotes. Add one through Remote → Manage Remotes, then reopen this dialog."),
                    palette.muted,
                )
            } else {
                (String::new(), palette.muted)
            };
            super::controls::dialog_style::text_line(ui, RichText::new(&message).color(color), 26.0).help_text(&message);
        });
        super::controls::dialog_style::section(ui, palette.header, egui::Margin::symmetric(18,12), |ui| {
            super::controls::dialog_style::button_row(ui, |ui| {
                let valid = dialog.state.as_ref().is_some_and(|state| state.remotes.contains(&dialog.remote)
                    && (dialog.operation == Operation::Fetch || (state.branch.is_some() && crate::branches::name_hint(&dialog.branch).is_none())));
                if ui.add_enabled(!busy && valid && view.current, super::controls::dialog_style::primary(dialog.operation.label(), palette)).dialog_accept() { submit = true; }
                if ui.add(super::controls::dialog_style::button("Cancel")).dialog_cancel() {
                    if busy && view.cancellable { view.cancel.set(true); } else { keep = false; }
                }
            });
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
    dialog_style::section(ui, palette.header, egui::Margin::symmetric(18, 10), |ui| {
        let valid_remote = dialog
            .state
            .as_ref()
            .is_some_and(|state| state.remotes.contains(&dialog.remote));
        let valid_branch = dialog
            .state
            .as_ref()
            .is_some_and(|state| state.branch.is_some())
            && crate::branches::name_hint(&dialog.branch).is_none();
        dialog_style::button_row(ui, |ui| {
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
    });
}

fn branch_confirmation(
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
    super::controls::dialog_style::header_with_icon(
        ui,
        palette,
        if sync { "Sync" } else { "Push" },
        if sync {
            "Push local changes, then pull remote changes."
        } else {
            "Push the selected branch to a remote repository."
        },
        if sync {
            super::controls::icons::Icon::Fetch
        } else {
            super::controls::icons::Icon::Push
        },
    );
    super::controls::dialog_style::section(
        ui,
        palette.header,
        egui::Margin::symmetric(20, 2),
        |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(20.0, 8.0);
            ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(464.0);
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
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
                    let short_oid = lease.expected_remote_oid.get(..7).unwrap_or(&lease.expected_remote_oid);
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
                            "%{branch} → %{remote}/%{target} · Fast-forward only; clean working tree required.",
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
                        ui.add(egui::Spinner::new().size(18.0));
                    }
                    ui.add(egui::Label::new(RichText::new(&message).color(color)).truncate().show_tooltip_when_elided(false))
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
                ui.add_space(8.0);
                let can_skip = dialog.can_skip_confirmation();
                if !can_skip {
                    dialog.dont_show_again = false;
                }
                ui.horizontal(|ui| {
                    let skip_help = if force_lease.is_some() {
                        crate::i18n::tr_msg("Non-fast-forward pushes always require review.")
                    } else {
                        crate::i18n::tr_msg(
                            "Available when using the branch's configured upstream.",
                        )
                    };
                    ui.add_enabled(
                        !busy && can_skip,
                        egui::Checkbox::new(
                            &mut dialog.dont_show_again,
                            crate::i18n::tr_msg("Don't show again"),
                        ),
                    )
                    .disabled_help_text(&skip_help);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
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
                                super::controls::dialog_style::primary(action_label, palette),
                            )
                            .dialog_accept()
                        {
                            *submit = true;
                        }
                        if ui
                            .add(super::controls::dialog_style::button("Cancel"))
                            .dialog_cancel()
                        {
                            if busy && view.cancellable {
                                view.cancel.set(true);
                            } else {
                                *keep = false;
                            }
                        }
                    });
                });
            });
        });
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::RemoteDialog,
        remotes::State,
        theme::{install_fonts, ThemeChoice},
    };

    #[test]
    fn pull_template_changes_size_only_when_options_are_expanded() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = egui::Context::default();
                install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                theme.apply(&ctx);
                let mut time = 0.0;
                let mut app = SannyGitApp::with_theme(theme);
                app.set_view_current(true);
                app.dialogs.network_dialog = Some(RemoteDialog {
                    operation: Operation::Pull,
                    state: None,
                    remote: "origin".into(),
                    branch: "main".into(),
                    set_upstream: false,
                    force_with_lease: false,
                    dont_show_again: false,
                    pull: Default::default(),
                });
                let mut collapsed_height = 0.0;
                for expanded in [false, true, false] {
                    let mut baseline = None;
                    for stage in 0..3 {
                        let dialog = app.dialogs.network_dialog.as_mut().unwrap();
                        dialog.pull.more_options = expanded;
                        dialog.state = (stage > 0).then(|| State {
                            remotes: vec!["origin".into()],
                            branch: Some("main".into()),
                            remote_urls: [(
                                "origin".into(),
                                "https://example.test/repo.git".into(),
                            )]
                            .into(),
                            ..Default::default()
                        });
                        app.workspace.error = (stage == 2).then(|| "Remote unavailable".repeat(50));
                        for frame in 0..10 {
                            time += 0.1;
                            let mut output = ctx.run_ui(
                                egui::RawInput {
                                    time: Some(time),
                                    screen_rect: Some(egui::Rect::from_min_size(
                                        egui::Pos2::ZERO,
                                        size,
                                    )),
                                    ..Default::default()
                                },
                                |ui| show(ui.ctx(), &mut app),
                            );
                            output.textures_delta.clear();
                            if frame < 9 {
                                continue;
                            }
                            let rect = ctx
                                .memory(|m| m.area_rect(egui::Id::unique("remote.operation")))
                                .unwrap();
                            assert!(egui::Rect::from_min_size(egui::Pos2::ZERO, size)
                                .contains_rect(rect));
                            assert!(
                                rect.height() < if expanded { 376.0 } else { 246.0 },
                                "Oversized Pull dialog: {rect:?}, expanded: {expanded}"
                            );
                            if let Some(before) = baseline {
                                assert_eq!(rect, before);
                            } else {
                                baseline = Some(rect);
                            }
                            if expanded {
                                assert!(rect.height() > collapsed_height + 80.0);
                            } else {
                                if collapsed_height > 0.0 {
                                    assert_eq!(
                                        rect.height(),
                                        collapsed_height,
                                        "Pull did not return to its collapsed height"
                                    );
                                }
                                collapsed_height = rect.height();
                            }
                            let labels = output
                                .shapes
                                .iter()
                                .filter_map(|shape| match &shape.shape {
                                    egui::Shape::Text(text) => Some(text.galley.job.text.as_str()),
                                    _ => None,
                                })
                                .collect::<Vec<_>>();
                            for label in ["Fetch From:", "Options", "Cancel", "Pull", "Fetch Only"]
                            {
                                assert!(labels.contains(&label), "Missing {label}");
                            }
                            for label in [
                                "Merge fetched remote changes",
                                "Rebase local branch onto fetched changes",
                                "Update existing and fetch new tags",
                                "Remember as default for repository",
                            ] {
                                assert_eq!(
                                    labels.contains(&label),
                                    expanded,
                                    "Option visibility: {label}"
                                );
                            }
                            if stage == 1 {
                                assert!(labels.contains(&"origin (https://example.test/repo.git)"));
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn skipped_push_and_sync_do_not_render_a_modal() {
        for operation in [Operation::Push, Operation::Sync] {
            for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
                for size in [egui::vec2(1100.0, 700.0), egui::vec2(1400.0, 900.0)] {
                    let ctx = egui::Context::default();
                    theme.apply(&ctx);
                    let mut app = SannyGitApp::with_theme(theme);
                    app.settings.skip_push_confirmation = operation == Operation::Push;
                    app.settings.preferences.skip_sync_confirmation = operation == Operation::Sync;
                    app.dialogs.network_dialog = Some(RemoteDialog {
                        operation,
                        state: None,
                        remote: "origin".into(),
                        branch: "main".into(),
                        set_upstream: false,
                        force_with_lease: false,
                        dont_show_again: false,
                        pull: Default::default(),
                    });
                    for loaded in [false, true] {
                        if loaded {
                            app.dialogs.network_dialog.as_mut().unwrap().state = Some(State {
                                remotes: vec!["origin".into()],
                                branch: Some("main".into()),
                                upstream_remote: Some("origin".into()),
                                upstream_ref: Some("main".into()),
                                ..Default::default()
                            });
                        }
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
                        assert!(output.shapes.is_empty());
                        assert!(app.dialogs.network_dialog.is_some());
                        output.textures_delta.clear();
                    }
                }
            }
        }
    }

    #[test]
    fn branch_confirmation_size_is_stable_from_loading_through_progress_and_errors() {
        for operation in [Operation::Push, Operation::Sync] {
            for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
                for size in [egui::vec2(1100.0, 700.0), egui::vec2(1400.0, 900.0)] {
                    let ctx = egui::Context::default();
                    install_fonts(&ctx);
                    egui_extras::install_image_loaders(&ctx);
                    theme.apply(&ctx);
                    let mut app = SannyGitApp::with_theme(theme);
                    app.branches.current_branch = "main".into();
                    let mut dialog = RemoteDialog {
                        operation,
                        state: None,
                        remote: String::new(),
                        branch: String::new(),
                        set_upstream: false,
                        force_with_lease: false,
                        dont_show_again: false,
                        pull: Default::default(),
                    };
                    let mut sizes = Vec::new();
                    for stage in 0..4 {
                        if stage == 1 {
                            dialog.state = Some(State {
                                remotes: vec!["origin".into()],
                                branch: Some("main".into()),
                                ..Default::default()
                            });
                            dialog.remote = "origin".into();
                            dialog.branch = "different-remote-branch".into();
                        }
                        if stage == 2 {
                            app.workspace.status = "Pushing branch to origin…".into();
                        }
                        if stage == 3 {
                            app.workspace.error = Some("Remote rejected the push. ".repeat(100));
                        }
                        for _ in 0..3 {
                            let mut output = ctx.run_ui(
                                egui::RawInput {
                                    screen_rect: Some(egui::Rect::from_min_size(
                                        egui::Pos2::ZERO,
                                        size,
                                    )),
                                    ..Default::default()
                                },
                                |ui| {
                                    let response = super::super::controls::dialog_style::modal(
                                        ui.ctx(),
                                        theme.palette(),
                                        "push.size.test",
                                    )
                                    .show(ui.ctx(), |ui| {
                                        ui.set_width(580.0);
                                        super::super::controls::dialog_style::setup(ui);
                                        ui.spacing_mut().item_spacing.y = 0.0;
                                        branch_confirmation(
                                            ui,
                                            &RemoteUi {
                                                palette: app.palette(),
                                                current: app.view_is_current(),
                                                has_error: app.workspace.error.is_some(),
                                                status: &app.workspace.status,
                                                branch: &app.branches.current_branch,
                                                cancellable: app.manager.cancel.is_some(),
                                                cancel: std::cell::Cell::new(false),
                                            },
                                            &mut dialog,
                                            stage == 2,
                                            &mut false,
                                            &mut true,
                                        );
                                    });
                                    let size = response.response.rect.size();
                                    assert!(
                                        size.y
                                            <= if operation == Operation::Sync {
                                                290.0
                                            } else {
                                                200.0
                                            },
                                        "Push dialog has excess blank space: {size:?}"
                                    );
                                    sizes.push(size);
                                },
                            );
                            output.textures_delta.clear();
                        }
                    }
                    assert!(
                        sizes
                            .windows(2)
                            .all(|pair| (pair[0] - pair[1]).length() < 1.0),
                        "Push dialog changed size: {sizes:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn push_uses_the_same_confirmation_while_loading_and_on_error() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            let ctx = egui::Context::default();
            install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.branches.current_branch = "main".into();
            app.dialogs.network_dialog = Some(RemoteDialog {
                operation: Operation::Push,
                state: None,
                remote: String::new(),
                branch: String::new(),
                set_upstream: false,
                force_with_lease: false,
                dont_show_again: false,
                pull: Default::default(),
            });
            let mut title_positions = Vec::new();
            for stage in 0..3 {
                if stage == 1 {
                    let dialog = app.dialogs.network_dialog.as_mut().unwrap();
                    dialog.remote = "origin".into();
                    dialog.branch = "main".into();
                    dialog.state = Some(State {
                        remotes: vec!["origin".into()],
                        branch: Some("main".into()),
                        upstream_remote: Some("origin".into()),
                        upstream_ref: Some("main".into()),
                        ..Default::default()
                    });
                } else if stage == 2 {
                    app.dialogs.network_dialog.as_mut().unwrap().state = None;
                    app.workspace.error = Some("Cannot read remotes".into());
                }
                for frame in 0..3 {
                    let mut output = ctx.run_ui(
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
                    if frame < 2 {
                        continue;
                    }
                    let texts = output
                        .shapes
                        .iter()
                        .filter_map(|shape| match &shape.shape {
                            egui::Shape::Text(text) => Some(text),
                            _ => None,
                        })
                        .collect::<Vec<_>>();
                    let title = texts
                        .iter()
                        .find(|text| text.galley.job.text == "Push")
                        .expect("Push confirmation missing");
                    title_positions.push(title.pos.x);
                    let expected = match stage {
                        0 => "Loading remotes…",
                        1 => "1 branch will be pushed to 'origin'.",
                        _ => "Review the options and retry.",
                    };
                    assert!(texts.iter().any(|text| text.galley.job.text == expected));
                    assert!(texts.iter().any(|text| text.galley.job.text == "Cancel"));
                    assert!(!texts.iter().any(|text| text
                        .galley
                        .job
                        .text
                        .contains("Force pushes")));
                }
            }
            assert!(title_positions
                .windows(2)
                .all(|x| (x[0] - x[1]).abs() < 1.0));
            assert!(!app.busy());
        }
    }

    #[test]
    fn push_confirmation_is_compact_in_both_themes_and_window_sizes() {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1400.0, 900.0)] {
                let ctx = egui::Context::default();
                install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                app.dialogs.network_dialog = Some(RemoteDialog {
                    operation: Operation::Push,
                    state: Some(State {
                        remotes: vec!["origin".into()],
                        branch: Some("main".into()),
                        upstream_remote: Some("origin".into()),
                        upstream_ref: Some("main".into()),
                        ..Default::default()
                    }),
                    remote: "origin".into(),
                    branch: "main".into(),
                    set_upstream: false,
                    force_with_lease: false,
                    dont_show_again: false,
                    pull: Default::default(),
                });
                let mut options_pos = egui::Pos2::ZERO;
                for frame in 0..8 {
                    let events = match frame {
                        3 | 4 => vec![
                            egui::Event::PointerMoved(options_pos),
                            egui::Event::PointerButton {
                                pos: options_pos,
                                button: egui::PointerButton::Primary,
                                pressed: frame == 3,
                                modifiers: egui::Modifiers::NONE,
                            },
                        ],
                        _ => vec![],
                    };
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            time: Some(frame as f64 * 0.3),
                            events,
                            ..Default::default()
                        },
                        |ui| show(ui.ctx(), &mut app),
                    );
                    output.textures_delta.clear();
                    if frame != 2 && frame != 7 {
                        continue;
                    }
                    let labels = output
                        .shapes
                        .iter()
                        .filter_map(|shape| {
                            if let egui::Shape::Text(text) = &shape.shape {
                                Some((text.galley.job.text.as_str(), text.pos))
                            } else {
                                None
                            }
                        })
                        .collect::<Vec<_>>();
                    let title = labels.iter().find(|(text, _)| *text == "Push").unwrap().1;
                    let push = labels
                        .iter()
                        .rev()
                        .find(|(text, _)| *text == "Push")
                        .unwrap()
                        .1;
                    assert!(labels
                        .iter()
                        .any(|(text, _)| *text == "1 branch will be pushed to 'origin'."));
                    assert!(labels.iter().any(|(text, _)| *text == "Don't show again"));
                    options_pos = labels
                        .iter()
                        .find(|(text, _)| *text == "Options")
                        .unwrap()
                        .1
                        + egui::vec2(4.0, 4.0);
                    let max_height = if frame == 7 { 275.0 } else { 150.0 };
                    assert!(
                        push.y > title.y && push.y - title.y < max_height,
                        "frame {frame}: title {title:?}, push {push:?}"
                    );
                    if frame == 7 {
                        for label in ["Remote:", "Remote branch:"] {
                            let text = output
                                .shapes
                                .iter()
                                .find_map(|shape| match &shape.shape {
                                    egui::Shape::Text(text) if text.galley.job.text == label => {
                                        Some(text)
                                    }
                                    _ => None,
                                })
                                .expect("Expanded options label missing");
                            assert_eq!(text.galley.rows.len(), 1, "Wrapped label: {label}");
                        }
                        let remote = labels.iter().find(|(text, _)| *text == "origin").unwrap().1;
                        let branch = labels.iter().find(|(text, _)| *text == "main").unwrap().1;
                        assert!((remote.x - branch.x).abs() < 6.0, "Fields must align");
                        assert!(branch.y - remote.y < 40.0, "Excess row spacing");
                    }
                    assert!(push.x < size.x && push.y < size.y);
                    output.textures_delta.clear();
                }
                assert!(!app.settings.skip_push_confirmation);
                assert!(!app.busy());
            }
        }
    }

    #[test]
    fn non_fast_forward_push_shows_warning_and_force_push_option_in_both_themes() {
        let remote_oid = "abcdef1234567890abcdef1234567890abcdef12";
        let local_oid = "1234567890abcdef1234567890abcdef12345678";
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            let ctx = egui::Context::default();
            install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            theme.apply(&ctx);
            let mut remote_tips = std::collections::BTreeMap::new();
            remote_tips.insert(
                "refs/remotes/origin/main".into(),
                crate::remotes::RemoteTip {
                    oid: remote_oid.into(),
                    merged_into_source: false,
                },
            );
            let mut app = SannyGitApp::with_theme(theme);
            app.dialogs.network_dialog = Some(RemoteDialog {
                operation: Operation::Push,
                state: Some(State {
                    remotes: vec!["origin".into()],
                    branch: Some("main".into()),
                    branch_oid: Some(local_oid.into()),
                    upstream_remote: Some("origin".into()),
                    upstream_ref: Some("main".into()),
                    upstream_tracking_ref: Some("refs/remotes/origin/main".into()),
                    remote_tips,
                    standard_fetch_remotes: std::collections::BTreeSet::from(["origin".into()]),
                    ..Default::default()
                }),
                remote: "origin".into(),
                branch: "main".into(),
                set_upstream: false,
                force_with_lease: false,
                dont_show_again: true,
                pull: Default::default(),
            });
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1100.0, 700.0));
            let mut options_pos = egui::Pos2::ZERO;
            let mut collapsed_rect = None;
            let mut expanded_rect = None;
            for frame in 0..10 {
                if frame == 8 {
                    app.dialogs
                        .network_dialog
                        .as_mut()
                        .unwrap()
                        .force_with_lease = true;
                }
                let events = match frame {
                    3 | 4 => vec![
                        egui::Event::PointerMoved(options_pos),
                        egui::Event::PointerButton {
                            pos: options_pos,
                            button: egui::PointerButton::Primary,
                            pressed: frame == 3,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    _ => vec![],
                };
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(screen),
                        time: Some(frame as f64 * 0.3),
                        events,
                        ..Default::default()
                    },
                    |ui| show(ui.ctx(), &mut app),
                );
                output.textures_delta.clear();
                let labels = output
                    .shapes
                    .iter()
                    .filter_map(|shape| {
                        if let egui::Shape::Text(text) = &shape.shape {
                            Some((text.galley.job.text.as_str(), text.pos))
                        } else {
                            None
                        }
                    })
                    .collect::<Vec<_>>();
                if frame == 2 {
                    assert!(!app.dialogs.network_dialog.as_ref().unwrap().dont_show_again);
                    assert!(labels.iter().any(|(text, _)| {
                        *text == "Non-fast-forward: origin/main is at abcdef1. Expand Options to force push."
                    }));
                    assert!(labels.iter().any(|(text, _)| *text == "Push"));
                    options_pos = labels
                        .iter()
                        .find(|(text, _)| *text == "Options")
                        .unwrap()
                        .1
                        + egui::vec2(4.0, 4.0);
                    collapsed_rect =
                        ctx.memory(|m| m.area_rect(egui::Id::unique("remote.operation")));
                } else if frame == 7 {
                    assert!(labels
                        .iter()
                        .any(|(text, _)| *text == "Force push with lease (overwrite abcdef1)"));
                    assert!(labels.iter().any(|(text, _)| *text == "Push"));
                    expanded_rect =
                        ctx.memory(|m| m.area_rect(egui::Id::unique("remote.operation")));
                } else if frame == 9 {
                    assert!(labels.iter().any(|(text, _)| {
                        *text == "Force push (--force-with-lease) will overwrite origin/main at abcdef1."
                    }));
                    assert!(labels.iter().any(|(text, _)| *text == "Force Push"));
                    let rect = ctx
                        .memory(|m| m.area_rect(egui::Id::unique("remote.operation")))
                        .unwrap();
                    assert_eq!(Some(rect), expanded_rect);
                }
            }
            assert!(collapsed_rect.is_some() && expanded_rect.is_some());
        }
    }
}
