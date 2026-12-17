use super::controls::{
    dialog_style::{self, DialogResponse},
    icons::Icon,
    tooltips::TooltipResponse,
};
use crate::{app::SannyGitApp, theme::Palette};
use eframe::egui::{self, RichText};

pub fn show(ctx: &egui::Context, app: &mut SannyGitApp) {
    let palette = app.palette();
    let busy = app.busy();
    let Some(dialog) = app.dialogs.push_up_to.as_mut() else {
        return;
    };
    let ready = !busy && app.workspace.view_readiness.is_current() && dialog.error.is_none();
    let force_lease = dialog
        .preview
        .as_ref()
        .and_then(|preview| preview.force_push_lease());
    if force_lease.is_none() {
        dialog.force_with_lease = false;
    }
    let (status, status_color, push_ready) = match (&dialog.error, &dialog.preview) {
        (Some(error), _) => (error.clone(), palette.muted, false),
        (None, Some(preview)) if preview.fast_forward => (
            crate::i18n::tr_msg("Do you want to push changes up to this commit?"),
            palette.muted,
            true,
        ),
        (None, Some(preview)) if preview.can_force_push() && dialog.force_with_lease => {
            let short_oid = &preview.upstream_oid[..preview.upstream_oid.len().min(7)];
            (
                crate::i18n::tr_args(
                    "Force push (--force-with-lease) will overwrite %{upstream} at %{oid}.",
                    &[("upstream", &dialog.upstream), ("oid", short_oid)],
                ),
                palette.warning,
                true,
            )
        }
        (None, Some(preview)) if preview.already_pushed => (
            crate::i18n::tr_msg("The remote branch already contains this commit."),
            palette.muted,
            false,
        ),
        (None, Some(preview)) if !preview.on_branch => (
            crate::i18n::tr_msg("This commit is not on the current branch."),
            palette.muted,
            false,
        ),
        (None, Some(_)) => (
            crate::i18n::tr_msg(
                "This commit cannot be pushed without rewriting the remote branch.",
            ),
            palette.warning,
            false,
        ),
        (None, None) if busy => (
            crate::i18n::tr_msg("Checking whether this commit can be pushed…"),
            palette.muted,
            false,
        ),
        (None, None) => (
            crate::i18n::tr_msg("Close and reopen Push to retry."),
            palette.muted,
            false,
        ),
    };
    let (close, push) = confirmation(
        ctx,
        Prompt {
            commit: &dialog.commit,
            subject: &dialog.subject,
            branch: &dialog.branch_name,
            upstream: &dialog.upstream,
            status: &status,
            status_color,
            force_oid: force_lease
                .as_ref()
                .map(|lease| lease.expected_remote_oid.as_str()),
            force_with_lease: &mut dialog.force_with_lease,
            ready: ready && push_ready,
            busy,
        },
        palette,
    );
    if close {
        app.dialogs.push_up_to = None;
    } else if push {
        app.submit_push_up_to();
    }
}

struct Prompt<'a> {
    commit: &'a str,
    subject: &'a str,
    branch: &'a str,
    upstream: &'a str,
    status: &'a str,
    status_color: egui::Color32,
    force_oid: Option<&'a str>,
    force_with_lease: &'a mut bool,
    ready: bool,
    busy: bool,
}

fn confirmation(ctx: &egui::Context, prompt: Prompt<'_>, palette: Palette) -> (bool, bool) {
    let mut close = false;
    let mut push = false;
    dialog_style::DialogScaffold::new("push.up_to", 560.0).header("Push", "All commits up to the selected commit will be pushed to the remote repository.", Icon::Push).show(ctx, palette, |ui| {
        dialog_style::section(ui, palette.header, egui::Margin::symmetric(14, 12), |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let commit_line =
                crate::i18n::tr_args("Commit: %{subject}", &[("subject", prompt.subject)]);
            dialog_style::text_line(ui, &commit_line, 20.0).help_text(prompt.commit);
            let branch_line =
                crate::i18n::tr_args("Branch: %{branch}", &[("branch", prompt.branch)]);
            dialog_style::text_line(ui, &branch_line, 20.0).help_text(&branch_line);
            let remote_line =
                crate::i18n::tr_args("Remote: %{remote}", &[("remote", prompt.upstream)]);
            dialog_style::text_line(ui, &remote_line, 20.0).help_text(&remote_line);
            let force_label = if let Some(oid) = prompt.force_oid {
                let short_oid = &oid[..oid.len().min(7)];
                crate::i18n::tr_args(
                    "Force push with lease (overwrite %{oid})",
                    &[("oid", short_oid)],
                )
            } else {
                crate::i18n::tr_msg("Force push with lease")
            };
            let force_help = if let Some(oid) = prompt.force_oid {
                crate::i18n::tr_args(
                    "Overwrite %{upstream} only if it is still at %{oid} (--force-with-lease).",
                    &[("upstream", prompt.upstream), ("oid", oid)],
                )
            } else {
                crate::i18n::tr_msg(
                    "Only available when pushing this commit requires rewriting the reviewed remote branch.",
                )
            };
            ui.scope(|ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                ui.add_enabled(
                    !prompt.busy && prompt.force_oid.is_some(),
                    egui::Checkbox::new(prompt.force_with_lease, &force_label),
                )
                .help_text(&force_help);
            });
            dialog_style::text_line(
                ui,
                RichText::new(prompt.status).color(prompt.status_color),
                20.0,
            )
            .help_text(prompt.status);
        });
        let action_label = if *prompt.force_with_lease && prompt.force_oid.is_some() {
            "Force Push"
        } else {
            "Push"
        };
        dialog_style::footer(ui, palette, |ui| {
            close = ui
                .add_enabled(!prompt.busy, dialog_style::button("Cancel"))
                .dialog_cancel();
            push = ui
                .add_enabled(prompt.ready, dialog_style::primary(action_label, palette))
                .help_text(prompt.status)
                .dialog_accept();
        });
    });
    (close, push)
}

#[cfg(test)]
#[test]
fn push_confirmation_keeps_its_size_while_the_check_loads() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        for size in [egui::vec2(1100.0, 700.0), egui::vec2(1400.0, 900.0)] {
            let ctx = egui::Context::default();
            crate::theme::install_fonts(&ctx);
            theme.apply(&ctx);
            let hash = "ab".repeat(20);
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            let mut previous = None;
            let mut force_with_lease = false;
            for stage in 0..3 {
                let checking = stage == 0;
                let force_oid = (stage == 2).then_some(hash.as_str());
                let status = if checking {
                    "Checking whether this commit can be pushed…"
                } else if stage == 1 {
                    "Do you want to push changes up to this commit?"
                } else {
                    "This commit cannot be pushed without rewriting the remote branch."
                };
                for _ in 0..3 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(screen),
                            ..Default::default()
                        },
                        |ui| {
                            let (close, push) = confirmation(
                                ui.ctx(),
                                Prompt {
                                    commit: &hash,
                                    subject: "Middle commit",
                                    branch: "main",
                                    upstream: "origin/main",
                                    status,
                                    status_color: if stage == 2 {
                                        theme.palette().warning
                                    } else {
                                        theme.palette().muted
                                    },
                                    force_oid,
                                    force_with_lease: &mut force_with_lease,
                                    ready: stage == 1,
                                    busy: checking,
                                },
                                theme.palette(),
                            );
                            assert!(!close && !push);
                        },
                    );
                    output.textures_delta.clear();
                }
                let rect = ctx
                    .memory(|memory| memory.area_rect(egui::Id::unique("push.up_to")))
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

#[cfg(test)]
#[test]
fn push_up_to_show_renders_all_status_branches() {
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    crate::theme::ThemeChoice::Light.apply(&ctx);
    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    app.set_view_current(true);

    let render = |app: &mut SannyGitApp| {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1000.0, 680.0),
                )),
                ..Default::default()
            },
            |ui| show(ui.ctx(), app),
        );
        out.textures_delta.clear();
    };

    // Closed dialog: early return.
    render(&mut app);

    // 1. None preview (idle retry message)
    app.set_test_push_up_to(None, None, false);
    render(&mut app);

    // 2. Error state
    app.set_test_push_up_to(None, Some("Preview failed"), false);
    render(&mut app);

    // 3. Fast-forward preview
    app.set_test_push_up_to(
        Some(crate::remotes::PushUpToPreview::for_test(true, false, true)),
        None,
        false,
    );
    render(&mut app);

    // 4. Force push with lease enabled
    app.set_test_push_up_to(
        Some(crate::remotes::PushUpToPreview::for_test(
            true, false, false,
        )),
        None,
        true,
    );
    render(&mut app);

    // 5. Non-FF with force_with_lease disabled
    app.set_test_push_up_to(
        Some(crate::remotes::PushUpToPreview::for_test(
            true, false, false,
        )),
        None,
        false,
    );
    render(&mut app);

    // 6. Already pushed
    app.set_test_push_up_to(
        Some(crate::remotes::PushUpToPreview::for_test(true, true, false)),
        None,
        false,
    );
    render(&mut app);

    // 7. Not on branch
    app.set_test_push_up_to(
        Some(crate::remotes::PushUpToPreview::for_test(
            false, false, false,
        )),
        None,
        false,
    );
    render(&mut app);
}
