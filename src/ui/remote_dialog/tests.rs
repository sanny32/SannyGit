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
                sync_order: Default::default(),
                pull: Default::default(),
                depth: Default::default(),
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
                        remote_urls: [("origin".into(), "https://example.test/repo.git".into())]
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
                        assert!(
                            egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect)
                        );
                        assert!(
                            rect.height() < if expanded { 440.0 } else { 246.0 },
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
                        for label in ["Fetch From:", "Options", "Cancel", "Pull", "Fetch Only"] {
                            assert!(labels.contains(&label), "Missing {label}");
                        }
                        for label in [
                            "Merge fetched remote changes",
                            "Rebase local branch onto fetched changes",
                            "Update existing and fetch new tags",
                            "Prune obsolete tags",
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
fn single_remote_fetch_does_not_render_a_modal() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        app.set_view_current(true);
        app.dialogs.network_dialog = Some(RemoteDialog {
            operation: Operation::Fetch,
            state: Some(State {
                remotes: vec!["origin".into()],
                ..Default::default()
            }),
            remote: "origin".into(),
            branch: String::new(),
            set_upstream: false,
            force_with_lease: false,
            dont_show_again: false,
            sync_order: Default::default(),
            pull: Default::default(),
            depth: Default::default(),
        });
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1100.0, 700.0));
        for _ in 0..3 {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ui| show(ui.ctx(), &mut app),
            );
            assert!(output.shapes.is_empty());
            output.textures_delta.clear();
        }
        assert!(app.dialogs.network_dialog.is_some());

        let dialog = app.dialogs.network_dialog.as_mut().unwrap();
        dialog.state.as_mut().unwrap().remotes.push("team".into());
        let mut labels = Vec::new();
        for _ in 0..4 {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ui| show(ui.ctx(), &mut app),
            );
            labels = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
                    _ => None,
                })
                .collect();
            output.textures_delta.clear();
        }
        for label in ["Remote:", "Fetch", "Cancel"] {
            assert!(
                labels.iter().any(|text| text == label),
                "Missing {label} in {labels:?}"
            );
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
                    sync_order: Default::default(),
                    pull: Default::default(),
                    depth: Default::default(),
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
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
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
                    sync_order: Default::default(),
                    pull: Default::default(),
                    depth: Default::default(),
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
                                // Body text is 12px on Windows, 13px on macOS, and 14px on Linux.
                                // A blank row is much taller than this slack.
                                let max_height = if operation == Operation::Sync {
                                    290.0
                                } else {
                                    200.0
                                } + 12.0;
                                assert!(
                                    size.y <= max_height,
                                    "Push dialog has excess blank space: {size:?}, limit {max_height}"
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
            sync_order: Default::default(),
            pull: Default::default(),
            depth: Default::default(),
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
                assert!(!texts
                    .iter()
                    .any(|text| text.galley.job.text.contains("Force pushes")));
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
        for size in [crate::MIN_WINDOW_SIZE, crate::DEFAULT_WINDOW_SIZE] {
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
                sync_order: Default::default(),
                pull: Default::default(),
                depth: Default::default(),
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
                let status = labels
                    .iter()
                    .find(|(text, _)| *text == "1 branch will be pushed to 'origin'.")
                    .unwrap()
                    .1;
                assert!((status.x - title.x).abs() < 1.0, "Match the header inset");
                assert!(labels.iter().any(|(text, _)| *text == "Don't show again"));
                let options = labels
                    .iter()
                    .find(|(text, _)| *text == "Options")
                    .unwrap()
                    .1;
                options_pos = options + egui::vec2(4.0, 4.0);
                assert!(
                    (0.0..36.0).contains(&(options.y - status.y)),
                    "Status and Options are too far apart: {status:?}, {options:?}"
                );
                let max_height = if frame == 7 { 290.0 } else { 150.0 };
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
            sync_order: Default::default(),
            pull: Default::default(),
            depth: Default::default(),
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
                collapsed_rect = ctx.memory(|m| m.area_rect(egui::Id::unique("remote.operation")));
            } else if frame == 7 {
                assert!(labels
                    .iter()
                    .any(|(text, _)| *text == "Force push with lease (overwrite abcdef1)"));
                assert!(labels.iter().any(|(text, _)| *text == "Push"));
                expanded_rect = ctx.memory(|m| m.area_rect(egui::Id::unique("remote.operation")));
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
