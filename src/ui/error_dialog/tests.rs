use super::*;
use crate::{git::diagnostics::CommandError, theme::ThemeChoice};
use eframe::egui::{self, pos2, vec2, Event, FullOutput, Modifiers, PointerButton, RawInput, Rect};

fn button_center(output: &FullOutput, label: &str) -> Option<egui::Pos2> {
    let update = output.platform_output.accesskit_update.as_ref()?;
    update.nodes.iter().find_map(|(_, node)| {
        (node.label() == Some(label))
            .then(|| node.bounds())
            .flatten()
            .map(|rect| {
                pos2(
                    ((rect.x0 + rect.x1) * 0.5) as f32,
                    ((rect.y0 + rect.y1) * 0.5) as f32,
                )
            })
    })
}

#[test]
fn provider_error_payload_is_shown_in_the_details_block() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let summary =
        "LLM API returned HTTP 400. Check the endpoint, model, API key and provider limits.";
    let payload = "Engine protocol predict request returned 400:\n{\n  \"error\": {\n    \"message\": \"request exceeds the available context size\"\n  }\n}";
    app.workspace.error = Some(format!(
        "{summary}{}{payload}",
        crate::llm::PROVIDER_DETAILS_SEPARATOR
    ));
    let render = |app: &mut SannyGitApp| {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1100.0, 700.0))),
                ..Default::default()
            },
            |ui| super::show(ui, app),
        );
        output.textures_delta.clear();
        output
    };
    for _ in 0..3 {
        render(&mut app);
    }
    let output = render(&mut app);
    let shown = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Text(text) => Some(text.galley.job.text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(shown.contains(&summary), "missing summary in {shown:?}");
    assert!(!shown.contains(&"Provider details"));
    assert!(shown.contains(&payload));
    assert!(button_center(&output, "Copy details").is_some());
    assert!(!shown.contains(&"Git details"));
    assert!(!shown
        .iter()
        .any(|text| { text.contains("HTTP 400") && text.contains("context size") }));
}

#[test]
fn parsed_provider_message_hides_the_logged_payload() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let summary = "LLM API returned HTTP 400. request exceeds the available context size";
    let payload = "{\n  \"n_ctx\": 8192\n}";
    app.workspace.error = Some(format!(
        "{summary}{}{payload}",
        crate::llm::PROVIDER_LOG_SEPARATOR
    ));
    let render = |app: &mut SannyGitApp| {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1100.0, 700.0))),
                ..Default::default()
            },
            |ui| super::show(ui, app),
        );
        output.textures_delta.clear();
        output
    };
    for _ in 0..3 {
        render(&mut app);
    }
    let output = render(&mut app);
    let shown = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Text(text) => Some(text.galley.job.text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(shown.contains(&summary), "missing summary in {shown:?}");
    assert!(!shown.iter().any(|text| text.contains("n_ctx")));
    assert!(button_center(&output, "Copy details").is_none());
}

#[test]
fn clone_error_stays_above_the_wizard_and_can_be_dismissed() {
    let ctx = egui::Context::default();
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.manager.dialog = Some(crate::app::RepositoryDialog::Clone);
    app.manager.clone_step = 2;
    let render = |app: &mut SannyGitApp, events| {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1100.0, 700.0))),
                events,
                ..Default::default()
            },
            |ui| super::super::show(ui, app),
        );
        output.textures_delta.clear();
        output
    };
    for _ in 0..3 {
        render(&mut app, vec![]);
    }
    app.workspace.error = Some("Clone failed.".into());
    for _ in 0..3 {
        render(&mut app, vec![]);
    }
    // An area can request to be raised independently of dialog render order.
    ctx.move_to_top(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("clone.wizard"),
    ));
    render(&mut app, vec![]);
    let output = render(&mut app, vec![]);
    let text_index = |label| {
        output
            .shapes
            .iter()
            .position(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == label))
            .unwrap()
    };
    let ok_index = text_index("OK");
    assert!(text_index("Finish") < ok_index);
    assert_eq!(
        ctx.memory(|memory| memory.top_modal_layer()).unwrap().id,
        egui::Id::unique("application.error")
    );
    let egui::Shape::Text(ok) = &output.shapes[ok_index].shape else {
        unreachable!();
    };
    let pos = ok.pos + ok.galley.size() * 0.5;
    render(&mut app, vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        render(
            &mut app,
            vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
        );
    }
    assert!(app.workspace.error_dialogs.pending.is_empty());
    assert_eq!(
        app.manager.dialog,
        Some(crate::app::RepositoryDialog::Clone)
    );
}

#[test]
fn switch_details_start_collapsed_and_copy_only_sanitized_stderr() {
    fn text_position(output: &FullOutput, label: &str) -> Option<egui::Pos2> {
        output.shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.job.text == label => {
                Some(text.pos + vec2(3.0, text.galley.size().y * 0.5))
            }
            _ => None,
        })
    }

    let stderr = b"fatal: helper failed at https://example.invalid/repo";
    let details = "fatal: helper failed at https://example.invalid/repo";
    let error = CommandError::exited("switch", Some(1), stderr).to_string();
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        theme.apply(&ctx);
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let mut app = SannyGitApp::with_theme(theme);
        app.workspace.error = Some(error.clone());
        let render = |app: &mut SannyGitApp, events| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1100.0, 700.0))),
                    events,
                    ..Default::default()
                },
                |ui| show(ui, app),
            );
            output.textures_delta.clear();
            output
        };
        let click = |app: &mut SannyGitApp, pos| {
            render(app, vec![Event::PointerMoved(pos)]);
            let button = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            render(app, vec![button(true)]);
            render(app, vec![button(false)])
        };
        for _ in 0..3 {
            render(&mut app, vec![]);
        }
        let collapsed = render(&mut app, vec![]);
        assert!(text_position(&collapsed, details).is_none());
        assert!(button_center(&collapsed, "Copy details").is_none());
        let header = text_position(&collapsed, "Git details").unwrap();
        click(&mut app, header);
        for _ in 0..3 {
            render(&mut app, vec![]);
        }
        let expanded = render(&mut app, vec![]);
        let details_pos = text_position(&expanded, details).unwrap();
        let copy = button_center(&expanded, "Copy details").unwrap();
        let ok = text_position(&expanded, "OK").unwrap();
        assert!(
            copy.y < ok.y - 20.0,
            "Copy details belongs inside the details box above the footer"
        );
        assert!(
            (copy.y - details_pos.y).abs() < 24.0,
            "Copy details sits at the top of the details box"
        );
        assert!(copy.x > details_pos.x);
        let copied = click(&mut app, copy);
        assert!(copied.platform_output.commands.iter().any(|command| {
            matches!(command, egui::OutputCommand::CopyText(text) if text == details)
        }));
        let ok = text_position(&expanded, "OK").unwrap();
        click(&mut app, ok);
        assert!(app.workspace.error.is_none());
        app.workspace.error = Some(error.clone());
        let reopened = render(&mut app, vec![]);
        assert!(button_center(&reopened, "Copy details").is_none());
    }
}

#[test]
fn empty_git_details_omit_the_copy_button() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    crate::theme::install_fonts(&ctx);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.workspace.error =
        Some("Git rev-parse failed.\n\nGit diagnostic:\nGit produced no output.".into());
    let mut output = FullOutput::default();
    for _ in 0..3 {
        output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1100.0, 700.0))),
                ..Default::default()
            },
            |ui| show(ui, &mut app),
        );
        output.textures_delta.clear();
    }
    let text = |label: &str| {
        output.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Text(painted) if painted.galley.job.text == label)
        })
    };
    assert!(text("Git produced no output."));
    assert!(text("OK"));
    assert!(button_center(&output, "Copy details").is_none());
}

#[test]
fn ssl_certificate_error_offers_trust_action_for_added_repository() {
    let repo = crate::test_support::TempRepo::new();
    let repo_path = repo.0.to_string_lossy().into_owned();
    let error = CommandError::exited(
        "fetch",
        Some(128),
        b"fatal: unable to access 'https://git.local/app/repo.git/': SSL certificate problem: self-signed certificate\n",
    )
    .to_string();

    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    crate::theme::install_fonts(&ctx);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.workspace.error = Some(error.clone());

    let render = |app: &mut SannyGitApp| {
        let mut output = FullOutput::default();
        for _ in 0..3 {
            output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1100.0, 700.0))),
                    ..Default::default()
                },
                |ui| show(ui, app),
            );
            output.textures_delta.clear();
        }
        output
    };
    let has_text = |output: &FullOutput, label: &str| {
        output.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Text(painted) if painted.galley.job.text == label)
        })
    };

    // Without an open repository, fall back to standard OK.
    let without_repo = render(&mut app);
    assert!(!has_text(&without_repo, "Disable SSL Verification"));
    assert!(has_text(&without_repo, "OK"));

    // With an added/selected repository, offer Trust Certificate… and Cancel (not Disable SSL Verification).
    app.repository_list.repositories = vec![crate::models::Repository {
        name: "repo".into(),
        path: repo_path.clone(),
    }];
    app.repository_list.selected_repository = 0;
    let with_repo = render(&mut app);
    assert!(has_text(&with_repo, "Trust Certificate…"));
    assert!(!has_text(&with_repo, "Disable SSL Verification"));
    assert!(has_text(&with_repo, "Cancel"));
    assert!(button_center(&with_repo, "Copy details").is_some());
}

#[test]
fn trust_cert_dialog_renders_loaded_state_in_both_themes() {
    use crate::app::ssl_cert::{TrustCertDialog, TrustCertState, TrustCertTarget};
    use crate::ssl_cert::{CertificateInfo, HttpsOrigin};
    use crate::theme::ThemeChoice;

    let origin = HttpsOrigin::parse("https://br-gitlab.nft.local/apps/repo.git").unwrap();
    let info = CertificateInfo {
        subject: "CN=br-gitlab.nft.local".into(),
        issuer: "CN=br-gitlab.nft.local".into(),
        not_before: "2025-01-01".into(),
        not_after: "2027-12-31".into(),
        sha256_fingerprint: "AA:BB:CC:DD".into(),
        self_signed: true,
        chain_len: 1,
        pem_chain: String::new(),
    };
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        app.trust_cert = Some(TrustCertDialog::for_test(
            origin.clone(),
            TrustCertTarget::Repository {
                root: std::path::PathBuf::from("."),
                retry: None,
            },
            TrustCertState::Loaded {
                info: info.clone(),
                imported_path: None,
            },
        ));
        let mut output = FullOutput::default();
        for _ in 0..2 {
            output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1100.0, 700.0))),
                    ..Default::default()
                },
                |ui| crate::ui::trust_cert_dialog::show(ui.ctx(), &mut app),
            );
            output.textures_delta.clear();
        }
        let find_text = |needle: &str| {
            output.shapes.iter().find_map(|shape| match &shape.shape {
                egui::Shape::Text(painted) if painted.galley.job.text == needle => {
                    Some((painted.pos, painted.galley.rows.len()))
                }
                _ => None,
            })
        };
        assert!(find_text("Trust SSL Certificate").is_some());
        let (trust_pos, _) = find_text("Trust Certificate").unwrap();
        let (cancel_pos, _) = find_text("Cancel").unwrap();
        let (import_pos, _) = find_text("Import PEM/CRT…").unwrap();
        assert!(
            import_pos.x + 120.0 < cancel_pos.x && cancel_pos.x < trust_pos.x,
            "Import PEM/CRT… belongs on the left of the footer, Cancel and Trust Certificate on the right"
        );

        // Verify labels stay single-line and every value column starts at the exact same X,
        // aligned vertically with its label.
        let rows = [
            ("Subject:", "CN=br-gitlab.nft.local"),
            ("Issuer:", "CN=br-gitlab.nft.local (self-signed)"),
            ("Valid:", "2025-01-01 — 2027-12-31"),
            ("Chain:", "1"),
            ("SHA-256:", "AA:BB:CC:DD"),
        ];
        let mut expected_value_x: Option<f32> = None;
        for (label, value) in rows {
            let (label_pos, label_lines) = find_text(label).expect(label);
            let (value_pos, _) = find_text(value).expect(value);
            assert_eq!(label_lines, 1, "{label} should not wrap");
            assert!(
                (label_pos.y - value_pos.y).abs() <= 1.5,
                "{label} y={} vs {value} y={}",
                label_pos.y,
                value_pos.y
            );
            if let Some(x) = expected_value_x {
                assert!(
                    (value_pos.x - x).abs() <= 0.5,
                    "{value} x={} expected {}",
                    value_pos.x,
                    x
                );
            } else {
                expected_value_x = Some(value_pos.x);
            }
        }
    }
}

#[test]
fn trust_cert_for_repository_attaches_matching_pending_remote_retry() {
    use crate::app::ssl_cert::{PendingRemoteRetry, RemoteRetryAction, TrustCertTarget};

    let repo = crate::test_support::TempRepo::new();
    let repo_path = repo.0.to_string_lossy().into_owned();
    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    app.repository_list.repositories = vec![crate::models::Repository {
        name: "repo".into(),
        path: repo_path,
    }];
    app.repository_list.selected_repository = 0;
    app.last_remote_retry = Some(PendingRemoteRetry {
        root: repo.0.clone(),
        action: RemoteRetryAction::FetchAll,
    });

    app.open_trust_cert_for_repository(
        "https://br-gitlab.nft.local/apps/repo.git/",
        &egui::Context::default(),
    );
    let dialog = app.trust_cert.as_ref().expect("trust cert dialog opened");
    assert_eq!(
        dialog.target,
        TrustCertTarget::Repository {
            root: repo.0.clone(),
            retry: Some(RemoteRetryAction::FetchAll),
        }
    );
    assert!(app.last_remote_retry.is_none());
}

#[test]
fn error_dialog_fits_width_to_details_content_within_bounds() {
    let measure_width = |error: String| -> f32 {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::theme::install_fonts(&ctx);
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.workspace.error = Some(error);
        for _ in 0..3 {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1100.0, 700.0))),
                    ..Default::default()
                },
                |ui| show(ui, &mut app),
            );
            output.textures_delta.clear();
        }
        ctx.memory(|memory| memory.area_rect(egui::Id::unique("application.error")))
            .expect("error dialog rect")
            .width()
    };

    let short_width = measure_width("Git merge failed.\n\nGit diagnostic:\nshort error".into());
    let medium_line = "error: The following untracked working tree files would be overwritten:";
    let medium_width = measure_width(format!(
        "Git merge failed.\n\nGit diagnostic:\n{medium_line}"
    ));
    let long_line = "x".repeat(240);
    let long_width = measure_width(format!("Git merge failed.\n\nGit diagnostic:\n{long_line}"));

    assert!(
        (short_width - DIALOG_MIN_WIDTH).abs() <= 4.0,
        "short details should stay near min width: {short_width}"
    );
    assert!(
        medium_width > short_width + 40.0 && medium_width < DIALOG_MAX_WIDTH,
        "medium details should expand between min and max: {medium_width} (short={short_width})"
    );
    assert!(
        long_width > medium_width && (long_width - DIALOG_MAX_WIDTH).abs() <= 4.0,
        "long details should cap at max width: {long_width}"
    );
}
