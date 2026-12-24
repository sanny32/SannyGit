use super::*;

#[test]
fn pending_clone_is_listed_and_selected_with_cloning_marker() {
    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    let theme = crate::theme::ThemeChoice::Light;
    theme.apply(&ctx);
    let palette = theme.palette();
    let mut app = SannyGitApp::with_theme(theme);
    app.repository_list.repositories = vec![
        crate::models::Repository {
            name: "open-repository".into(),
            path: "/repos/open-repository".into(),
        },
        crate::models::Repository {
            name: "target-repository".into(),
            path: "/clones/target-repository".into(),
        },
    ];
    app.repository_list.selected_repository = 1;
    app.settings.preferences.show_repository_path = true;
    app.manager.pending_clone_path = Some("/clones/target-repository".into());

    let mut texts = Vec::new();
    for _ in 0..3 {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 700.0))),
                ..Default::default()
            },
            |ui| {
                ui.set_width(260.0);
                show(ui, &mut app);
            },
        );
        output.textures_delta.clear();
        texts = output
            .shapes
            .into_iter()
            .filter_map(|shape| match shape.shape {
                eframe::egui::Shape::Text(text) => Some(text),
                _ => None,
            })
            .collect::<Vec<_>>();
    }

    assert!(texts
        .iter()
        .all(|t| t.galley.job.text != crate::i18n::tr_msg("Cloning repository…")));
    let name = texts
        .iter()
        .find(|t| t.galley.job.text == "target-repository")
        .expect("target repository label");
    let marker = texts
        .iter()
        .find(|t| t.galley.job.text == "<cloning>")
        .expect("<cloning> marker");
    assert!(marker.pos.x > name.pos.x);
    assert!((marker.pos.y - name.pos.y).abs() < 2.0);
    assert_eq!(marker.galley.job.sections[0].format.color, palette.outgoing);
    assert!(texts
        .iter()
        .any(|t| t.galley.job.text == "/clones/target-repository"));
    assert_eq!(app.repository_list.selected_repository, 1);
    assert_eq!(app.repository_list.repositories.len(), 2);
    assert_eq!(
        app.repository_list.repositories[0].path,
        "/repos/open-repository"
    );
    assert_eq!(
        app.repository_list.repositories[1].path,
        "/clones/target-repository"
    );
}

#[test]
fn external_pending_clone_shows_cloning_marker_when_inactive() {
    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    let theme = crate::theme::ThemeChoice::Dark;
    theme.apply(&ctx);
    let palette = theme.palette();
    let mut app = SannyGitApp::with_theme(theme);
    app.repository_list.repositories = vec![
        crate::models::Repository {
            name: "open-repository".into(),
            path: "/repos/open-repository".into(),
        },
        crate::models::Repository {
            name: "target-repository".into(),
            path: "/clones/target-repository".into(),
        },
    ];
    app.repository_list.selected_repository = 0;
    app.manager.external_pending_clones = vec!["/clones/target-repository".into()];

    let mut texts = Vec::new();
    for _ in 0..3 {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 700.0))),
                ..Default::default()
            },
            |ui| {
                ui.set_width(260.0);
                show(ui, &mut app);
            },
        );
        output.textures_delta.clear();
        texts = output
            .shapes
            .into_iter()
            .filter_map(|shape| match shape.shape {
                eframe::egui::Shape::Text(text) => Some(text),
                _ => None,
            })
            .collect::<Vec<_>>();
    }

    let name = texts
        .iter()
        .find(|t| t.galley.job.text == "target-repository")
        .expect("target repository label");
    let marker = texts
        .iter()
        .find(|t| t.galley.job.text == "<cloning>")
        .expect("<cloning> marker");
    assert!(marker.pos.x > name.pos.x);
    assert!((marker.pos.y - name.pos.y).abs() < 2.0);
    assert_eq!(marker.galley.job.sections[0].format.color, palette.outgoing);
}
