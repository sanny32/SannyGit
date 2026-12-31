use super::*;
use crate::{
    app::RepositoryDialog,
    menu::MenuAction,
    theme::{install_fonts, ThemeChoice},
};

fn test_context() -> egui::Context {
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    ctx
}

fn requested_paste(output: &egui::FullOutput) -> bool {
    output
        .viewport_output
        .get(&egui::ViewportId::ROOT)
        .is_some_and(|viewport| {
            viewport
                .commands
                .iter()
                .any(|command| matches!(command, egui::ViewportCommand::RequestPaste))
        })
}

#[test]
fn invalid_clone_step_returns_to_repository_page() {
    let ctx = test_context();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.manager.clone_step = usize::MAX;
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| show(ui.ctx(), &mut app));
    output.textures_delta.clear();
    assert_eq!(app.manager.clone_step, 0);
    assert!(!app.busy());
}

#[test]
fn opening_clone_wizard_prefills_from_clipboard_once_and_picks_provider() {
    let ctx = test_context();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);

    app.handle_menu_action(MenuAction::Clone, &ctx);
    assert_eq!(app.manager.dialog, Some(RepositoryDialog::Clone));

    // Frame 0: opening on step 0 requests a one-shot paste.
    let mut frame0 = ctx.run_ui(egui::RawInput::default(), |ui| {
        crate::ui::repository_dialogs::show(ui, &mut app);
    });
    frame0.textures_delta.clear();
    assert!(requested_paste(&frame0));

    // Frame 1: real eframe has queued ActionRequested::Paste and will deliver Event::Paste on Frame 2.
    let mut frame1 = ctx.run_ui(egui::RawInput::default(), |ui| {
        crate::ui::repository_dialogs::show(ui, &mut app);
    });
    frame1.textures_delta.clear();
    assert!(!requested_paste(&frame1));
    assert!(app.manager.clone_form.active_input_empty());

    // Frame 2: Event::Paste arrives, prefills provider + input, and is consumed.
    let mut paste_leaked = false;
    let mut frame2 = ctx.run_ui(
        egui::RawInput {
            events: vec![egui::Event::Paste(
                "  https://github.com/owner/repo.git\n".into(),
            )],
            ..Default::default()
        },
        |ui| {
            crate::ui::repository_dialogs::show(ui, &mut app);
            paste_leaked =
                ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))));
        },
    );
    frame2.textures_delta.clear();
    assert!(!paste_leaked);
    assert!(!requested_paste(&frame2));
    assert_eq!(app.manager.clone_form.provider, Provider::GitHub);
    assert_eq!(
        app.manager.clone_form.input(),
        "https://github.com/owner/repo.git"
    );
    assert!(app.clone_wizard_can_continue());

    // Later frames: user edits or manual paste events are not intercepted or overwritten.
    *app.manager.clone_form.input() = "custom/other".into();
    let mut manual_paste_seen = false;
    let mut frame3 = ctx.run_ui(
        egui::RawInput {
            events: vec![egui::Event::Paste("git@gitlab.com:group/repo.git".into())],
            ..Default::default()
        },
        |ui| {
            crate::ui::repository_dialogs::show(ui, &mut app);
            manual_paste_seen =
                ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))));
        },
    );
    frame3.textures_delta.clear();
    assert!(manual_paste_seen);
    assert_eq!(app.manager.clone_form.provider, Provider::GitHub);
    assert_eq!(app.manager.clone_form.input(), "custom/other");
}

#[test]
fn clone_wizard_skips_prose_preserves_existing_input_and_fails_silently() {
    let ctx = test_context();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.manager.dialog = Some(RepositoryDialog::Clone);

    // Manager entry with empty clipboard (no Paste event ever arrives) stays silent.
    for _ in 0..4 {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            crate::ui::repository_dialogs::show(ui, &mut app);
        });
        out.textures_delta.clear();
    }
    assert!(app.manager.clone_form.active_input_empty());
    assert!(app.workspace.error.is_none());

    // Close and reopen with arbitrary prose in clipboard -> skipped.
    app.apply_clone_wizard_action(CloneWizardAction::Cancel);
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        crate::ui::repository_dialogs::show(ui, &mut app);
    });
    out.textures_delta.clear();

    app.handle_menu_action(MenuAction::Clone, &ctx);
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        crate::ui::repository_dialogs::show(ui, &mut app);
    });
    out.textures_delta.clear();
    assert!(requested_paste(&out));
    let mut out = ctx.run_ui(
        egui::RawInput {
            events: vec![egui::Event::Paste("Just some prose\nwith two lines".into())],
            ..Default::default()
        },
        |ui| crate::ui::repository_dialogs::show(ui, &mut app),
    );
    out.textures_delta.clear();
    assert_eq!(app.manager.clone_form.provider, Provider::Url);
    assert!(app.manager.clone_form.active_input_empty());
    assert!(app.workspace.error.is_none());

    // Existing non-empty input prevents requesting or overwriting on reopen.
    *app.manager.clone_form.input() = "/existing/local/repo".into();
    app.apply_clone_wizard_action(CloneWizardAction::Cancel);
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        crate::ui::repository_dialogs::show(ui, &mut app);
    });
    out.textures_delta.clear();
    app.handle_menu_action(MenuAction::Clone, &ctx);
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        crate::ui::repository_dialogs::show(ui, &mut app);
    });
    out.textures_delta.clear();
    assert!(!requested_paste(&out));
    assert_eq!(app.manager.clone_form.input(), "/existing/local/repo");
}

#[test]
fn closing_clone_wizard_mid_flight_discards_pending_paste_event() {
    let ctx = test_context();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.handle_menu_action(MenuAction::Clone, &ctx);

    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        crate::ui::repository_dialogs::show(ui, &mut app);
    });
    out.textures_delta.clear();
    assert!(requested_paste(&out));

    // User cancels immediately before the synthetic paste arrives.
    app.apply_clone_wizard_action(CloneWizardAction::Cancel);
    let mut leaked = false;
    let mut out = ctx.run_ui(
        egui::RawInput {
            events: vec![egui::Event::Paste(
                "https://github.com/owner/repo.git".into(),
            )],
            ..Default::default()
        },
        |ui| {
            crate::ui::repository_dialogs::show(ui, &mut app);
            leaked = ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))));
        },
    );
    out.textures_delta.clear();
    assert!(!leaked);
    assert!(app.manager.clone_form.active_input_empty());
}

#[test]
fn providers_align_left_and_errors_preserve_footer_in_both_themes() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
            let ctx = test_context();
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            let mut footer = None;
            let mut url_field = None;
            for provider in Provider::ALL {
                app.manager.clone_form.provider = provider;
                for error in [None, Some("Connection failed. ".repeat(100))] {
                    let quiet = error.is_none();
                    app.workspace.error = error;
                    let mut output = egui::FullOutput::default();
                    for _ in 0..3 {
                        output = ctx.run_ui(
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
                    }
                    let text = |label: &str| {
                        output
                            .shapes
                            .iter()
                            .find_map(|shape| match &shape.shape {
                                egui::Shape::Text(text) if text.galley.job.text == label => {
                                    let rect = text.galley.rect.translate(text.pos.to_vec2());
                                    assert!(
                                        shape.clip_rect.contains_rect(rect),
                                        "Clipped {label}: {rect:?}"
                                    );
                                    assert_eq!(text.galley.rows.len(), 1, "Wrapped {label}");
                                    Some(text.pos)
                                }
                                _ => None,
                            })
                            .unwrap_or_else(|| panic!("Missing {label}"))
                    };
                    let left = text(Provider::Url.label()).x;
                    for source in Provider::ALL {
                        assert!((text(source.label()).x - left).abs() < 0.5);
                    }
                    let cancel = text("Cancel");
                    if let Some(previous) = footer {
                        assert!(
                            cancel.distance(previous) < 0.5,
                            "Footer moved for {provider:?}: {previous:?} -> {cancel:?}"
                        );
                    }
                    footer = Some(cancel);
                    assert!(text("Continue").y < size.y);
                    assert!(
                        !output
                            .shapes
                            .iter()
                            .any(|shape| shape_contains_text(&shape.shape, "Local repository:")),
                        "Local repository label should be folded into the folder button"
                    );
                    if quiet && provider == Provider::Url {
                        url_field = Some(path_field_rect(&output.shapes));
                        assert_steps_panel_reaches_page_bottom(&output.shapes);
                        let mut previous = text("› Repository");
                        for label in ["Selection", "Local Directory"] {
                            let pos = text(label);
                            assert!(
                                (pos.x - previous.x).abs() < 1.0 && pos.y > previous.y + 8.0,
                                "step labels should stack: {label} at {pos:?}, previous {previous:?}"
                            );
                            previous = pos;
                        }
                    }
                    if quiet && provider == Provider::GitHub {
                        let hosted = path_field_rect(&output.shapes);
                        let local = url_field.expect("URL path field");
                        let reserved = icons::BUTTON_SIZE + 10.0;
                        assert!(
                            (local.left() - hosted.left()).abs() < 0.5,
                            "path fields drifted: local {local:?} hosted {hosted:?}"
                        );
                        assert!(
                            (hosted.right() - local.right() - reserved).abs() < 1.5,
                            "URL path field should leave room for the folder button: local {local:?} hosted {hosted:?}"
                        );
                        assert!((local.height() - crate::theme::CONTROL_HEIGHT).abs() < 0.6);
                    }
                    assert!(!app.busy(), "Rendering must not start Git operations");
                }
            }
        }
    }
}

fn shape_contains_text(shape: &egui::Shape, label: &str) -> bool {
    match shape {
        egui::Shape::Text(text) => text.galley.job.text == label,
        egui::Shape::Vec(shapes) => shapes.iter().any(|shape| shape_contains_text(shape, label)),
        _ => false,
    }
}

fn shape_rects(shape: &egui::Shape, rects: &mut Vec<egui::Rect>) {
    match shape {
        egui::Shape::Rect(rect) => rects.push(rect.rect),
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                shape_rects(shape, rects);
            }
        }
        _ => {}
    }
}

fn assert_steps_panel_reaches_page_bottom(shapes: &[egui::epaint::ClippedShape]) {
    let mut rects = Vec::new();
    for shape in shapes {
        shape_rects(&shape.shape, &mut rects);
    }
    let steps = ["› Repository", "› Selection", "› Local Directory"]
        .into_iter()
        .find_map(|label| {
            shapes.iter().find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == label => Some(text.pos),
                _ => None,
            })
        })
        .expect("current step label");
    let panel = rects
        .iter()
        .copied()
        .filter(|rect| rect.contains(steps) && rect.width() < 220.0 && rect.height() > 250.0)
        .min_by(|left, right| {
            left.width()
                .partial_cmp(&right.width())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .expect("steps panel");
    let header = rects
        .iter()
        .copied()
        .filter(|rect| rect.width() > 700.0 && rect.bottom() <= panel.top() + 1.0)
        .max_by(|left, right| left.bottom().total_cmp(&right.bottom()))
        .expect("full-width header above steps panel");
    assert!(
        (panel.top() - header.bottom()).abs() < 1.0,
        "steps panel should start directly below header: header {header:?}, panel {panel:?}"
    );
    let page_bottom = rects
        .iter()
        .filter(|rect| {
            rect.left() >= panel.right() - 1.0
                && rect.top() >= panel.top() - 1.0
                && rect.width() > 400.0
        })
        .map(|rect| rect.bottom())
        .fold(panel.top(), f32::max);
    assert!(
        (panel.bottom() - page_bottom).abs() < 1.0,
        "steps panel should reach the dialog bottom: panel {panel:?} page bottom {page_bottom}"
    );
}

fn assert_progress_follows_repository_field(shapes: &[egui::epaint::ClippedShape]) {
    let field = path_field_rect(shapes);
    let status = shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text)
                if text.galley.job.text.starts_with("Inspecting repository") =>
            {
                Some(text.pos)
            }
            _ => None,
        })
        .expect("progress status");
    assert!(
        status.y > field.bottom() && status.y < field.bottom() + 40.0,
        "progress should sit under the repository field: field {field:?} status {status:?}"
    );
    assert!(
        status.x > field.left() + 12.0 && status.x < field.left() + 40.0,
        "progress text should follow the spinner: field {field:?} status {status:?}"
    );
}

fn path_field_rect(shapes: &[egui::epaint::ClippedShape]) -> egui::Rect {
    let mut rects = Vec::new();
    for shape in shapes {
        shape_rects(&shape.shape, &mut rects);
    }
    let label = shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text)
                if text.galley.job.text == "Repository URL or local path:"
                    || text.galley.job.text == "Repository path or clone URL:" =>
            {
                Some(text.pos)
            }
            _ => None,
        })
        .expect("repository path label");
    rects
        .into_iter()
        .filter(|rect| {
            rect.top() >= label.y
                && rect.top() < label.y + 40.0
                && (rect.height() - crate::theme::CONTROL_HEIGHT).abs() < 0.6
                && rect.width() > 80.0
        })
        .max_by(|left, right| {
            left.width()
                .partial_cmp(&right.width())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .expect("repository path field")
}

#[test]
fn url_repository_path_and_folder_share_a_row() {
    let ctx = test_context();
    let mut value = String::new();
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(360.0, 40.0),
            )),
            ..Default::default()
        },
        |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (field, folder) = url_repository_row(ui, &mut value, "https://example/repo.git");
            assert!((field.rect.height() - crate::theme::CONTROL_HEIGHT).abs() < 0.6);
            assert!((folder.rect.width() - icons::BUTTON_SIZE).abs() < 0.6);
            assert!((folder.rect.height() - icons::BUTTON_SIZE).abs() < 0.6);
            assert!((field.rect.center().y - folder.rect.center().y).abs() < 0.6);
            assert!((folder.rect.left() - field.rect.right() - 10.0).abs() < 0.6);
            assert!(folder.rect.right() <= 360.5);
        },
    );
    output.textures_delta.clear();
}

#[test]
fn clone_wizard_outer_size_stays_fixed_across_steps() {
    use crate::theme::InterfaceStyle;
    check_wizard_layout(InterfaceStyle::Classic, 0);
    check_wizard_layout(InterfaceStyle::Modern, 7);
}

fn check_wizard_layout(style: crate::theme::InterfaceStyle, inner_radius: u8) {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
            let ctx = test_context();
            theme.apply_style(&ctx, style);
            let mut app = SannyGitApp::with_theme(theme);
            app.settings.interface_style = style;
            app.manager.clone_branches = vec!["main".into(), "feature/very-long-name".into()];
            app.manager.clone_options.branch = "main".into();
            app.manager.clone_parent = "D:/repos".into();
            app.manager.clone_name = "repository".into();
            let mut expected: Option<egui::Rect> = None;
            for (step, provider, busy) in [
                (0, Provider::Url, false),
                (0, Provider::GitHubEnterprise, false),
                (1, Provider::Url, false),
                (2, Provider::Url, false),
                (0, Provider::AzureServer, true),
                (2, Provider::Url, true),
            ] {
                app.manager.clone_step = step;
                app.manager.clone_form.provider = provider;
                app.workspace.commit.generating_message = busy;
                app.workspace.status = if busy {
                    "Inspecting repository ".repeat(40)
                } else {
                    String::new()
                };
                let mut rect = egui::Rect::NOTHING;
                let mut shapes = Vec::new();
                for _ in 0..3 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| show(ui.ctx(), &mut app),
                    );
                    rect = ctx
                        .memory(|memory| memory.area_rect(egui::Id::unique("clone.wizard")))
                        .unwrap_or(egui::Rect::NOTHING);
                    shapes = std::mem::take(&mut output.shapes);
                    output.textures_delta.clear();
                }
                assert!(
                    rect.width() > 740.0 && rect.width() < 790.0 && rect.height() < size.y - 40.0,
                    "clone wizard should stay a fixed dialog, got {rect:?} at {size:?}"
                );
                if let Some(previous) = expected {
                    assert!(
                        (rect.width() - previous.width()).abs() < 0.5
                            && (rect.height() - previous.height()).abs() < 0.5,
                        "clone wizard resized for step {step} provider {provider:?} busy {busy} theme {theme:?} screen {size:?}: {previous:?} -> {rect:?}"
                    );
                }
                expected = Some(rect);
                assert_steps_panel_reaches_page_bottom(&shapes);
                assert!(
                    shapes.iter().any(|shape| matches!(
                        &shape.shape,
                        egui::Shape::Rect(bar) if bar.rect.width() > 600.0
                            && (bar.rect.bottom() - rect.bottom()).abs() < 4.0
                            && bar.corner_radius.sw == inner_radius && bar.corner_radius.se == 7
                    )),
                    "unexpected wizard footer corners in {style:?}"
                );
                if busy && step == 0 {
                    assert_progress_follows_repository_field(&shapes);
                }
                if !busy {
                    assert!(!app.busy(), "rendering must not start Git operations");
                }
                assert_eq!(app.manager.clone_step, step);
            }
        }
    }
}

#[test]
fn status_bar_renders_live_clone_progress_with_stable_cancel_geometry() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = test_context();
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        app.workspace.background_progress_only = true;
        app.workspace.status = "Cloning repository…".into();
        app.manager.cancel = Some(std::sync::Arc::new(std::sync::atomic::AtomicBool::new(
            false,
        )));
        let slot = std::sync::Arc::new(std::sync::Mutex::new(None));
        app.manager.clone_progress = Some(std::sync::Arc::clone(&slot));

        let phases = [
            None,
            Some(repository::CloneProgress::EnumeratingObjects { count: 140 }),
            Some(repository::CloneProgress::ReceivingObjects {
                percent: 64,
                done: 90,
                total: 140,
                transfer: Some("3.40 MiB | 5.20 MiB/s".into()),
            }),
            Some(repository::CloneProgress::ResolvingDeltas {
                percent: 100,
                done: 45,
                total: 45,
            }),
            Some(repository::CloneProgress::OpeningRepository),
        ];

        let mut prev_cancel_rect: Option<egui::Rect> = None;
        for phase in phases {
            *slot.lock().unwrap() = phase.clone();
            let expected_text = app.status_bar_message();
            if phase.is_none() {
                assert_eq!(expected_text, "Receiving objects…");
            }
            let mut output = egui::FullOutput::default();
            for _ in 0..2 {
                output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1100.0, 700.0),
                        )),
                        ..Default::default()
                    },
                    |ui| crate::ui::status_bar::show(ui, &mut app),
                );
                output.textures_delta.clear();
            }
            let cancel_rect = ctx
                .data(|data| {
                    data.get_temp::<egui::Rect>(crate::ui::status_bar::operation_cancel_id())
                })
                .expect("cancel button rect must exist during clone");
            if let Some(prev) = prev_cancel_rect {
                assert!(
                    (cancel_rect.top() - prev.top()).abs() < 0.5
                        && (cancel_rect.height() - prev.height()).abs() < 0.5,
                    "status bar cancel button shifted vertically in {theme:?}: {prev:?} -> {cancel_rect:?}"
                );
            }
            prev_cancel_rect = Some(cancel_rect);
            let saw_cloning_left = output.shapes.iter().any(|shape| match &shape.shape {
                egui::Shape::Text(text) => text.galley.job.text == "Cloning…",
                _ => false,
            });
            assert!(
                saw_cloning_left,
                "expected left status bar label `Cloning…` in {theme:?}"
            );
            let saw_no_repo = output.shapes.iter().any(|shape| match &shape.shape {
                egui::Shape::Text(text) => text.galley.job.text == "No repository",
                _ => false,
            });
            assert!(
                !saw_no_repo,
                "status bar must not show `No repository` during clone in {theme:?}"
            );
            assert!(
                !expected_text.contains("Cloning repository"),
                "clone progress should omit prefix: `{expected_text}`"
            );
            let progress_rect = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == expected_text => {
                        Some(egui::Rect::from_min_size(text.pos, text.galley.size()))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| {
                    panic!("expected status bar text `{expected_text}` in {theme:?}")
                });
            assert!(
                cancel_rect.left() > progress_rect.right(),
                "cancel button {cancel_rect:?} should stay to the right of progress text {progress_rect:?} in {theme:?}"
            );
        }
    }
}

#[test]
fn clone_ssl_prompt_dialog_renders_and_dismisses_in_both_themes() {
    let diagnostic = "fatal: unable to access 'https://git.internal.corp/team/repo.git/': SSL certificate problem: self-signed certificate";
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = test_context();
        ctx.enable_accesskit();
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        app.manager.dialog = Some(RepositoryDialog::Clone);
        app.manager.clone_ssl_prompt = Some(crate::app::CloneSslPrompt {
            step: 0,
            source: "https://git.internal.corp/team/repo.git".into(),
            error: format!("Git ls-remote failed.\n\nGit diagnostic:\n{diagnostic}"),
        });
        let mut output = egui::FullOutput::default();
        for _ in 0..2 {
            output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1100.0, 700.0),
                    )),
                    ..Default::default()
                },
                |ui| crate::ui::repository_dialogs::show(ui, &mut app),
            );
            output.textures_delta.clear();
        }
        assert!(output
            .shapes
            .iter()
            .any(|s| shape_contains_text(&s.shape, "Untrusted SSL Certificate")));
        assert!(output
            .shapes
            .iter()
            .any(|s| shape_contains_text(&s.shape, "Git details")));
        assert!(output
            .shapes
            .iter()
            .any(|s| shape_contains_text(&s.shape, diagnostic)));
        let has_copy_details = output
            .platform_output
            .accesskit_update
            .as_ref()
            .is_some_and(|update| {
                update.nodes.iter().any(|(_, node)| {
                    node.role() == egui::accesskit::Role::Button
                        && node.label() == Some("Copy details")
                })
            });
        assert!(
            has_copy_details,
            "expected Copy details button in {theme:?}"
        );
        assert!(output
            .shapes
            .iter()
            .any(|s| shape_contains_text(&s.shape, "Trust Certificate…")));
        assert!(!output
            .shapes
            .iter()
            .any(|s| shape_contains_text(&s.shape, "Disable SSL Verification & Retry")));
        assert!(output
            .shapes
            .iter()
            .any(|s| shape_contains_text(&s.shape, "Cancel")));
        assert!(!app.busy());
    }
}
