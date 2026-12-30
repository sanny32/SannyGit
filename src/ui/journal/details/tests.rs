use super::*;
use crate::{
    models::{Commit, HistoryEdge, Repository},
    theme::ThemeChoice,
};

fn sample_commit(hash: &str, lane: usize, parents: Vec<&str>) -> Commit {
    Commit::new(
        format!("Commit {hash}"),
        "Alice",
        "alice@example.com",
        "2026-01-01",
        hash,
        parents.into_iter().map(str::to_owned).collect(),
        lane,
    )
}

#[test]
fn journal_graph_and_details_render_embedded_and_native_viewports() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories.push(Repository {
        name: "demo".into(),
        path: "/repo".into(),
    });
    app.repository_list.selected_repository = 0;
    app.workspace.history.commits = vec![
        sample_commit("aaaaaaa1", 0, vec!["bbbbbbb2", "ccccccc3"]),
        sample_commit("bbbbbbb2", 1, vec!["ccccccc3"]),
        sample_commit("ccccccc3", 0, vec![]),
    ];
    app.workspace.history.history_edges = vec![
        HistoryEdge {
            child: 0,
            parent: 1,
            child_lane: 0,
            parent_lane: 1,
        },
        HistoryEdge {
            child: 0,
            parent: 2,
            child_lane: 0,
            parent_lane: 0,
        },
        HistoryEdge {
            child: 1,
            parent: 2,
            child_lane: 1,
            parent_lane: 0,
        },
    ]
    .into();
    app.workspace.history.history_max_lane = 8;

    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    ThemeChoice::Light.apply(&ctx);
    let palette = app.palette();

    // 1. Render graph rows (connected + disconnected + wide lanes + root commit) and closed details.
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1200.0, 800.0),
            )),
            ..Default::default()
        },
        |ui| {
            ui.set_max_width(80.0);
            for idx in 0..3 {
                graph(ui, &app, idx, true, palette);
            }
            graph(ui, &app, 0, false, palette);
            details(ui, &mut app);
        },
    );
    out.textures_delta.clear();

    // 2. Open history details and render in embedded mode.
    app.workspace.history.commit_details_open = true;
    app.workspace.history.selected_commit = Some("aaaaaaa1".into());
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1200.0, 800.0),
            )),
            ..Default::default()
        },
        |ui| details(ui, &mut app),
    );
    out.textures_delta.clear();

    // 3. Render in non-embedded native viewport mode (first + second frame).
    let native_ctx = egui::Context::default();
    crate::theme::install_fonts(&native_ctx);
    egui_extras::install_image_loaders(&native_ctx);
    ThemeChoice::Dark.apply(&native_ctx);
    native_ctx.set_embed_viewports(false);
    for _ in 0..2 {
        let mut out = native_ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 840.0),
                )),
                ..Default::default()
            },
            |ui| details(ui, &mut app),
        );
        out.textures_delta.clear();
    }
}

#[test]
fn history_native_viewport_restores_saved_size_after_close_and_reopen() {
    use std::{cell::RefCell, rc::Rc};

    struct RestoreRenderer;
    impl Drop for RestoreRenderer {
        fn drop(&mut self) {
            egui::Context::set_immediate_viewport_renderer(|ctx, mut viewport| {
                let input = egui::RawInput {
                    viewport_id: viewport.ids.this,
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1200.0, 800.0),
                    )),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| (viewport.viewport_ui_cb)(ui));
                output.textures_delta.clear();
            });
        }
    }
    let _restore = RestoreRenderer;

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories.push(Repository {
        name: "demo".into(),
        path: "/repo".into(),
    });
    app.repository_list.selected_repository = 0;
    app.workspace.history.commits = vec![sample_commit("aaaaaaa1", 0, vec![])];
    app.workspace.history.commit_details_open = true;
    app.workspace.history.selected_commit = Some("aaaaaaa1".into());

    let child_size = Rc::new(RefCell::new(Vec2::new(1200.0, 800.0)));
    let close_next = Rc::new(RefCell::new(false));
    let seen_builders = Rc::new(RefCell::new(Vec::<egui::ViewportBuilder>::new()));

    {
        let child_size = Rc::clone(&child_size);
        let close_next = Rc::clone(&close_next);
        let seen_builders = Rc::clone(&seen_builders);
        egui::Context::set_immediate_viewport_renderer(move |ctx, mut viewport| {
            seen_builders.borrow_mut().push(viewport.builder.clone());
            let size = *child_size.borrow();
            let mut events = Vec::new();
            if *close_next.borrow() {
                events.push(egui::ViewportEvent::Close);
            }
            let mut input = egui::RawInput {
                viewport_id: viewport.ids.this,
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                focused: true,
                ..Default::default()
            };
            // Leave inner_rect as None to also cover Wayland fallback.
            input.viewports.insert(
                viewport.ids.this,
                egui::ViewportInfo {
                    parent: Some(egui::ViewportId::ROOT),
                    events,
                    inner_rect: None,
                    maximized: Some(false),
                    minimized: Some(false),
                    fullscreen: Some(false),
                    focused: Some(true),
                    ..Default::default()
                },
            );
            let mut output = ctx.run_ui(input, |ui| (viewport.viewport_ui_cb)(ui));
            output.textures_delta.clear();
        });
    }

    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    ThemeChoice::Light.apply(&ctx);
    ctx.set_embed_viewports(false);

    let run_frame = |app: &mut SannyGitApp| {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1600.0, 1000.0),
                )),
                ..Default::default()
            },
            |ui| details(ui, app),
        );
        out.textures_delta.clear();
    };

    // Frame 1: opens at default size and reveals.
    run_frame(&mut app);
    assert_eq!(
        seen_builders.borrow()[0].title,
        Some(crate::branding::main_window_title(
            app.repository_list.repositories.first()
        ))
    );
    assert_eq!(
        seen_builders.borrow()[0].inner_size,
        Some(Vec2::new(1200.0, 800.0))
    );

    // Frame 2: user resizes the window while open.
    *child_size.borrow_mut() = Vec2::new(1460.0, 910.0);
    run_frame(&mut app);

    // Frame 3: user closes the window.
    *close_next.borrow_mut() = true;
    run_frame(&mut app);
    assert!(!app.workspace.history.commit_details_open);

    // Frame 4: closed frame clears shown state.
    *close_next.borrow_mut() = false;
    run_frame(&mut app);

    // Frame 5: reopen History and verify it restores 1460x910.
    app.workspace.history.commit_details_open = true;
    seen_builders.borrow_mut().clear();
    run_frame(&mut app);
    assert_eq!(
        seen_builders.borrow()[0].inner_size,
        Some(Vec2::new(1460.0, 910.0))
    );
    assert_eq!(seen_builders.borrow()[0].maximized, Some(false));
}
