use super::*;

#[test]
fn tag_dialog_keeps_geometry_during_validation_progress_and_errors() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        for size in [Vec2::new(1100.0, 700.0), Vec2::new(1400.0, 900.0)] {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.repository_list.repositories = crate::mock_data::repositories();
            app.repository_list.selected_repository = 0;
            app.branches.entries = crate::mock_data::refs();
            app.set_view_current(true);
            app.branches.current = true;
            app.branches.branch_head_exists = true;
            app.branches.tag_dialog_open = true;
            let mut geometry = Vec::new();
            for stage in 0..6 {
                app.branches.new_tag_name = if stage == 0 { "" } else { "feature/new" }.into();
                app.branches.new_tag_message = if stage == 5 {
                    (0..20)
                        .map(|i| format!("Release note line {i}"))
                        .collect::<Vec<_>>()
                        .join("\n")
                } else {
                    String::new()
                };
                app.branches.suggesting_tag = stage == 4;
                app.branches.current = stage != 2;
                app.workspace.error = (stage == 3).then(|| "Long error message. ".repeat(100));
                for frame in 0..3 {
                    let mut output = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| tag_dialog(ui, &mut app),
                    );
                    output.textures_delta.clear();
                    if frame == 2 {
                        let rect = ctx
                            .memory(|memory| {
                                memory.area_rect(eframe::egui::Id::unique("branches.add.tag"))
                            })
                            .unwrap();
                        assert!(
                            (rect.center() - (Pos2::ZERO + size * 0.5)).length() <= 3.0,
                            "Tag dialog is off center: {rect:?}"
                        );
                        assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(rect));
                        assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, eframe::egui::Shape::Text(text) if text.galley.text() == "Add tag to current branch (HEAD)")));
                        geometry.push(rect);
                    }
                }
            }
            for pair in geometry.windows(2) {
                assert_eq!(pair[0], pair[1]);
            }
        }
    }
}
#[test]
fn create_dialog_stays_centered_with_header_and_stable_status_line() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        for size in [Vec2::new(1100.0, 700.0), Vec2::new(1400.0, 900.0)] {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.repository_list.repositories = crate::mock_data::repositories();
            app.repository_list.selected_repository = 0;
            app.branches.entries = crate::mock_data::refs();
            app.set_view_current(true);
            app.branches.current = true;
            app.branches.branch_head_exists = true;
            app.branches.branch_dialog_open = true;
            let mut geometry = Vec::new();
            for stage in 0..4 {
                app.branches.new_branch_name = if stage == 0 { "" } else { "feature/new" }.into();
                app.branches.current = stage != 2;
                app.workspace.error = (stage == 3).then(|| "Long error message. ".repeat(100));
                for frame in 0..3 {
                    let mut output = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| create_dialog(ui, &mut app),
                    );
                    output.textures_delta.clear();
                    if frame == 2 {
                        let rect = ctx
                            .memory(|memory| {
                                memory.area_rect(eframe::egui::Id::unique("branches.create"))
                            })
                            .unwrap();
                        assert!(
                            (rect.center() - (Pos2::ZERO + size * 0.5)).length() < 1.0,
                            "Create dialog is off center: {rect:?}"
                        );
                        assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(rect));
                        assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, eframe::egui::Shape::Text(text) if text.galley.text() == "Create branch")));
                        geometry.push(rect);
                    }
                }
            }
            for pair in geometry.windows(2) {
                assert_eq!(pair[0], pair[1]);
            }
        }
    }
}
#[test]
fn rename_dialog_keeps_geometry_with_validation_progress_and_long_errors() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        for size in [Vec2::new(1100.0, 700.0), Vec2::new(1400.0, 900.0)] {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.repository_list.repositories = crate::mock_data::repositories();
            app.repository_list.selected_repository = 0;
            app.set_view_current(true);
            app.branches.current = true;
            app.branches.entries = crate::mock_data::refs();
            app.branches.selected_branch = "refs/heads/develop".into();
            app.open_rename_branch();
            let mut geometry = Vec::new();
            for stage in 0..4 {
                app.branches.rename_branch_dialog.as_mut().unwrap().name =
                    if stage == 0 { "develop" } else { "new-name" }.into();
                app.branches.current = stage != 2;
                app.workspace.error = (stage == 3).then(|| "A very long Git error. ".repeat(80));
                for frame in 0..3 {
                    let mut output = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| rename_dialog(ui, &mut app),
                    );
                    output.textures_delta.clear();
                    if frame == 2 {
                        let rect = ctx
                            .memory(|memory| {
                                memory.area_rect(eframe::egui::Id::unique("branches.rename"))
                            })
                            .unwrap();
                        assert!(
                            (rect.center() - (Pos2::ZERO + size * 0.5)).length() < 1.0,
                            "Rename dialog is off center: {rect:?}"
                        );
                        let buttons: Vec<_> = output
                            .shapes
                            .iter()
                            .filter_map(|shape| {
                                if let eframe::egui::Shape::Text(text) = &shape.shape {
                                    if matches!(text.galley.text(), "Rename" | "Cancel") {
                                        return Some((text.pos, text.galley.size()));
                                    }
                                }
                                None
                            })
                            .collect();
                        assert_eq!(buttons.len(), 2);
                        for (pos, extent) in &buttons {
                            assert!(Rect::from_min_size(Pos2::ZERO, size)
                                .contains_rect(Rect::from_min_size(*pos, *extent)));
                        }
                        geometry.push(buttons);
                    }
                }
            }
            for pair in geometry.windows(2) {
                assert_eq!(pair[0], pair[1]);
            }
        }
    }
}
#[test]
fn tag_dialog_content_stays_within_header_width() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        for size in [Vec2::new(1100.0, 700.0), Vec2::new(1536.0, 1024.0)] {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.branches.tag_dialog_open = true;
            app.branches.new_tag_name = "v1.0.0-b1".into();
            for frame in 0..3 {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        ..Default::default()
                    },
                    |ui| tag_dialog(ui, &mut app),
                );
                output.textures_delta.clear();
                if frame == 2 {
                    let header = output
                        .shapes
                        .iter()
                        .find_map(|shape| match &shape.shape {
                            eframe::egui::Shape::Rect(rect)
                                if (rect.rect.width() - 500.0).abs() < 1.0
                                    && (60.0..150.0).contains(&rect.rect.height()) =>
                            {
                                Some(rect.rect)
                            }
                            _ => None,
                        })
                        .expect("Dialog header missing");
                    for shape in &output.shapes {
                        if let eframe::egui::Shape::Rect(rect) = &shape.shape {
                            if rect.rect.width() > 300.0 && rect.rect.width() < size.x {
                                assert!(rect.rect.right() <= header.right() + 2.0,
                                    "Dialog content expanded beyond header: header={header:?}, rect={:?}", rect.rect);
                            }
                        }
                    }
                }
            }
        }
    }
}
#[test]
fn worktree_checkout_dialog_keeps_stable_geometry_across_themes_sizes_and_long_paths() {
    let modal_rect = |ctx: &Context| {
        ctx.memory(|memory| {
            memory
                .area_rect(egui::Id::unique("branches.worktree.open"))
                .expect("worktree checkout modal should be painted")
        })
    };
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        for size in [Vec2::new(1100.0, 700.0), Vec2::new(1400.0, 900.0)] {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            theme.apply(&ctx);
            let mut app = SannyGitApp::with_theme(theme);
            app.branches.worktree_checkout = Some(crate::app::WorktreeCheckoutDialog {
                branch: "topic".into(),
                path: "/work/topic".into(),
            });
            let render = |app: &mut SannyGitApp| {
                let mut out = None;
                for _ in 0..3 {
                    let mut output = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| worktree_checkout_dialog(ui, app),
                    );
                    output.textures_delta.clear();
                    out = Some(output);
                }
                out.unwrap()
            };

            let short_out = render(&mut app);
            let short_rect = modal_rect(&ctx);
            assert!(painted(&short_out, "Open Worktree"));
            assert!(painted(&short_out, "Open in New Window"));
            assert!(painted(&short_out, "Cancel"));
            assert!(painted(
                &short_out,
                "Opening will add and open this worktree in the repository list."
            ));
            assert!(short_rect.left() >= 0.0 && short_rect.right() <= size.x);
            assert!(short_rect.top() >= 0.0 && short_rect.bottom() <= size.y);

            let long_path = format!(
                "/very/long/nested/workspace/{}/worktree",
                "segment/".repeat(18)
            );
            app.repository_list
                .repositories
                .push(crate::models::Repository {
                    name: "worktree".into(),
                    path: long_path.clone(),
                });
            app.branches.worktree_checkout = Some(crate::app::WorktreeCheckoutDialog {
                branch: format!("feature/{}", "very-long-branch-name-".repeat(8)),
                path: long_path,
            });
            let long_out = render(&mut app);
            let long_rect = modal_rect(&ctx);
            assert!(painted(
                &long_out,
                "Opening will switch the active repository to this worktree."
            ));
            assert!(
                (long_rect.width() - short_rect.width()).abs() < 1.0,
                "modal width changed in {theme:?} at {size:?}: short={short_rect:?}, long={long_rect:?}"
            );
            assert!(
                (long_rect.height() - short_rect.height()).abs() < 1.0,
                "modal height changed in {theme:?} at {size:?}: short={short_rect:?}, long={long_rect:?}"
            );
        }
    }
}

#[test]
fn tag_dialog_can_be_resized_by_dragging_corner_and_clamps_to_minimum() {
    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    crate::theme::ThemeChoice::Light.apply(&ctx);
    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    app.branches.tag_dialog_open = true;
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0));
    let modal_id = egui::Id::unique("branches.add.tag");

    let run = |ctx: &Context, app: &mut SannyGitApp, events: Vec<egui::Event>| {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ui| tag_dialog(ui, app),
        );
        output.textures_delta.clear();
        ctx.memory(|memory| memory.area_rect(modal_id))
            .expect("tag dialog modal rect")
    };

    let mut initial = Rect::NOTHING;
    for _ in 0..3 {
        initial = run(&ctx, &mut app, Vec::new());
    }

    // Drag bottom-right corner outward to grow the dialog.
    let corner = initial.right_bottom() - Vec2::splat(3.0);
    run(
        &ctx,
        &mut app,
        vec![
            egui::Event::PointerMoved(corner),
            egui::Event::PointerButton {
                pos: corner,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let expanded_pos = corner + Vec2::new(140.0, 110.0);
    run(
        &ctx,
        &mut app,
        vec![egui::Event::PointerMoved(expanded_pos)],
    );
    run(
        &ctx,
        &mut app,
        vec![egui::Event::PointerButton {
            pos: expanded_pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    let grown = run(&ctx, &mut app, Vec::new());
    assert!(
        grown.width() > initial.width() + 100.0,
        "expected width to grow: initial={initial:?}, grown={grown:?}"
    );
    assert!(
        grown.height() > initial.height() + 80.0,
        "expected height to grow: initial={initial:?}, grown={grown:?}"
    );

    // Drag bottom-right corner far inward to verify clamping at minimum size.
    let corner = grown.right_bottom() - Vec2::splat(3.0);
    run(
        &ctx,
        &mut app,
        vec![
            egui::Event::PointerMoved(corner),
            egui::Event::PointerButton {
                pos: corner,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let shrunk_pos = corner - Vec2::new(500.0, 500.0);
    run(&ctx, &mut app, vec![egui::Event::PointerMoved(shrunk_pos)]);
    run(
        &ctx,
        &mut app,
        vec![egui::Event::PointerButton {
            pos: shrunk_pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    let shrunk = run(&ctx, &mut app, Vec::new());
    assert!(
        shrunk.width() >= 460.0 && shrunk.width() < initial.width(),
        "expected clamped min width: initial={initial:?}, shrunk={shrunk:?}"
    );
    assert!(
        shrunk.height() >= 390.0 && shrunk.height() < initial.height(),
        "expected clamped min height: initial={initial:?}, shrunk={shrunk:?}"
    );
}
