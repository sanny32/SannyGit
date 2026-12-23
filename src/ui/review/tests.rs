use super::*;
use crate::{
    test_support::{TempRepo, SYSTEM_GIT},
    theme::{install_fonts, ThemeChoice},
};

#[test]
fn configuration_fits_both_themes_and_masks_the_token() {
    let repo = TempRepo::new();
    repo.git(&[
        "remote",
        "add",
        "origin",
        "git@github.com:Owner/project.git",
    ]);
    let target = crate::review::Target::discover(&SYSTEM_GIT, &repo.0).unwrap();
    let token = "test-token-to-mask";
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
            let ctx = egui::Context::default();
            install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            for (offset, (token_source, value)) in [
                (TokenSource::None, ""),
                (TokenSource::HostingProvider, ""),
                (TokenSource::Repository, ""),
                (TokenSource::Repository, token),
            ]
            .into_iter()
            .enumerate()
            {
                app.dialogs.review = Some(crate::app::review::Configuration {
                    target: Some(target.clone()),
                    token_source,
                    token: value.into(),
                    host: crate::app::review::ReviewDialogHost::Main,
                });
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                let mut output = egui::FullOutput::default();
                for frame in 0..5 {
                    output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(screen),
                            time: Some(f64::from(frame + offset as u32 * 5) * 0.1),
                            ..Default::default()
                        },
                        |ui| show(ui.ctx(), &mut app),
                    );
                    output.textures_delta.clear();
                }
                let dialog = ctx
                    .memory(|memory| memory.area_rect(egui::Id::unique("review.configure")))
                    .unwrap();
                assert!(screen.contains_rect(dialog), "{theme:?} {dialog:?}");
                let texts: Vec<_> = output
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) => Some(text),
                        _ => None,
                    })
                    .collect();
                let text_rect = |label: &str| {
                    texts
                        .iter()
                        .find(|text| text.galley.job.text == label)
                        .unwrap_or_else(|| panic!("Missing label {label}"))
                        .visual_bounding_rect()
                };
                let url = text_rect("https://github.com/Owner/project");
                let remotes = text_rect(&tr_key("review.manage_remotes"));
                let save = text_rect(&tr_key("review.save_token"));
                assert!(url.right() < remotes.left(), "{url:?} {remotes:?}");
                assert!(remotes.bottom() < save.top(), "{remotes:?} {save:?}");
                if token_source == TokenSource::Repository {
                    let remove = text_rect(&tr_key("review.remove_token"));
                    assert!(remove.right() < save.left(), "{remove:?} {save:?}");
                } else {
                    assert!(
                        !texts
                            .iter()
                            .any(|t| t.galley.job.text == tr_key("review.remove_token")),
                        "Remove Token must not be shown for {token_source:?}"
                    );
                }
                // Include space for the button padding as well as the footer inset.
                assert!(dialog.right() - save.right() >= 26.0, "{dialog:?} {save:?}");
                assert!(
                    dialog.bottom() - save.bottom() >= 15.0,
                    "{dialog:?} {save:?}"
                );
                let field = ctx
                    .read_response(egui::Id::unique("review.token"))
                    .unwrap()
                    .rect;
                let input_text = if !value.is_empty() {
                    egui::epaint::text::PASSWORD_REPLACEMENT_CHAR
                        .to_string()
                        .repeat(value.len())
                } else if token_source == TokenSource::Repository {
                    saved_token_mask()
                } else {
                    tr_key("review.token")
                };
                let input = texts
                    .iter()
                    .find(|text| text.galley.job.text == input_text)
                    .unwrap();
                let text_center = input.pos.y + input.galley.size().y / 2.0;
                assert!(
                    (field.center().y - text_center).abs() <= 1.0,
                    "{field:?} {text_center}"
                );
                assert!(!texts
                    .iter()
                    .any(|text| text.galley.job.text.contains(token)));
            }
        }
    }
}

#[test]
fn unsupported_state_aligns_message_with_manage_remotes_button() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        app.dialogs.review = Some(crate::app::review::Configuration {
            target: None,
            token_source: TokenSource::None,
            token: String::new(),
            host: crate::app::review::ReviewDialogHost::Main,
        });
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1100.0, 700.0));
        let mut output = egui::FullOutput::default();
        for frame in 0..5 {
            output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    time: Some(f64::from(frame) * 0.1),
                    ..Default::default()
                },
                |ui| show(ui.ctx(), &mut app),
            );
            output.textures_delta.clear();
        }
        let dialog = ctx
            .memory(|memory| memory.area_rect(egui::Id::unique("review.configure")))
            .unwrap();
        assert!(screen.contains_rect(dialog), "{theme:?} {dialog:?}");
        let texts: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text) => Some(text),
                _ => None,
            })
            .collect();
        let text_rect = |label: &str| {
            texts
                .iter()
                .find(|text| text.galley.job.text == label)
                .unwrap_or_else(|| panic!("Missing label {label}"))
                .visual_bounding_rect()
        };
        let message = text_rect(&tr_key("review.unsupported"));
        let remotes = text_rect(&tr_key("review.manage_remotes"));
        let close = text_rect(&tr_key("Close"));
        assert!(message.right() < remotes.left(), "{message:?} {remotes:?}");
        assert!(
            (message.center().y - remotes.center().y).abs() <= 2.0,
            "{message:?} {remotes:?}"
        );
        assert!(remotes.bottom() < close.top(), "{remotes:?} {close:?}");
        assert!(message.bottom() < close.top(), "{message:?} {close:?}");
    }
}

#[test]
fn pull_request_configure_is_not_painted_on_the_main_window() {
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.dialogs.review = Some(crate::app::review::Configuration {
        target: None,
        token_source: TokenSource::None,
        token: String::new(),
        host: crate::app::review::ReviewDialogHost::ReviewBoard,
    });
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1100.0, 700.0));
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        },
        |ui| show(ui.ctx(), &mut app),
    );
    output.textures_delta.clear();
    assert!(ctx
        .memory(|memory| memory.area_rect(egui::Id::unique("review.configure")))
        .is_none());
}

#[test]
fn error_modal_from_pull_requests_dims_pull_requests_not_main_window() {
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list
        .repositories
        .push(crate::models::Repository {
            name: "SannyGit".into(),
            path: ".".into(),
        });
    app.repository_list.selected_repository = 0;
    app.open_review_board(&ctx);
    app.dialogs.review_board.as_mut().unwrap().focused = true;
    app.workspace.error = Some("Pull request action failed".into());

    assert!(
        !app.modal_dialog_open(),
        "Main window must not be dimmed when Pull Requests hosts the error modal"
    );
    assert!(
        !app.main_hosts_errors(false),
        "Main window must not host errors when Pull Requests is focused"
    );

    let mut board_enabled = true;
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1100.0, 700.0));
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        },
        |ui| {
            show_over_board(ui, &mut app, |ui, _| {
                board_enabled = ui.is_enabled();
            });
        },
    );
    output.textures_delta.clear();
    assert!(
        !board_enabled,
        "Pull Requests window must be dimmed while hosting an error modal"
    );
}
