use super::*;

#[test]
fn pending_clone_is_listed_and_selected_without_a_status_label() {
    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    crate::theme::ThemeChoice::Light.apply(&ctx);
    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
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

    let mut labels = Vec::new();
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
        labels = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                eframe::egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
                _ => None,
            })
            .collect::<Vec<_>>();
    }

    assert!(labels
        .iter()
        .all(|label| label != &crate::i18n::tr_msg("Cloning repository…")));
    assert!(labels.iter().any(|label| label == "target-repository"));
    assert!(labels
        .iter()
        .any(|label| label == "/clones/target-repository"));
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
