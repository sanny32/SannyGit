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
                    .memory(|memory| memory.area_rect(egui::Id::unique("ref.tag.reset.advanced")))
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
                            Some(
                                "Operation could not complete. Reload details before retrying. "
                                    .repeat(100),
                            )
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
                                    *source = format!("refs/heads/{}", "long-name/".repeat(100));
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
                                    assert!(
                                        output.shapes.iter().any(|shape| matches!(&shape.shape,
                                            egui::Shape::Rect(frame) if frame.rect.width() >= 400.0
                                                && frame.rect.height() <= 32.0
                                                && (frame.rect.center().y - center_y).abs() < 8.0
                                                && frame.rect.left() > text.pos.x
                                        )),
                                        "Narrow remote field: {label}"
                                    );
                                }
                            }
                            for secret in [
                                "dummy-user",
                                "dummy-password",
                                "private-query",
                                "private-fragment",
                            ] {
                                assert!(
                                    !texts
                                        .iter()
                                        .any(|text| text.galley.job.text.contains(secret)),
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
                    (text.galley.job.text == "Cancel").then(|| text.pos + text.galley.size() / 2.0)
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
