use super::*;

#[test]
fn tab_and_enter_open_a_repository_row() {
    let ctx = Context::default();
    let theme = crate::theme::ThemeChoice::Light;
    theme.apply(&ctx);
    egui_extras::install_image_loaders(&ctx);
    let repositories = crate::mock_data::repositories();
    let repository = &repositories[0];
    let mut highlighted = None;
    let mut requested = None;
    for key in [
        None,
        Some(eframe::egui::Key::Tab),
        Some(eframe::egui::Key::Enter),
    ] {
        let events = key
            .into_iter()
            .map(|key| Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            })
            .collect();
        ctx.run_ui(
            RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                repository_row(
                    ui,
                    0,
                    repository,
                    None,
                    Icon::Repository,
                    usize::MAX,
                    false,
                    false,
                    None,
                    &mut highlighted,
                    theme.palette(),
                    &[],
                    &Default::default(),
                    &mut requested,
                    &mut None,
                    24.0,
                    &[],
                    false,
                    false,
                    None,
                );
            },
        )
        .textures_delta
        .clear();
    }
    assert_eq!(requested.as_deref(), Some(repository.path.as_str()));
}

#[test]
fn repository_icons_remain_centered_in_a_shared_gutter() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        let context = Context::default();
        crate::theme::install_fonts(&context);
        egui_extras::install_image_loaders(&context);
        theme.apply(&context);
        let palette = theme.palette();
        for color in [palette.text, inactive_repository_icon_color(palette)] {
            let mut label_left = None;
            for icon in [
                Icon::Repository,
                Icon::GitHub,
                Icon::GitLab,
                Icon::Bitbucket,
                Icon::AzureDevOps,
            ] {
                let mut gutter = Rect::NOTHING;
                let mut output = context.run_ui(RawInput::default(), |ui| {
                    ui.horizontal(|ui| {
                        gutter = repository_icon(ui, icon, color).rect;
                        ui.label("Repository name");
                    });
                });
                output.textures_delta.clear();
                let name = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        eframe::egui::Shape::Text(text)
                            if text.galley.job.text == "Repository name" =>
                        {
                            Some(text.pos.x)
                        }
                        _ => None,
                    })
                    .expect("repository label");
                if let Some(expected) = label_left {
                    assert_eq!(name, expected, "{icon:?} shifted the label");
                } else {
                    label_left = Some(name);
                }
                assert_eq!(gutter.size(), Vec2::splat(16.0));
                assert!(
                    output.shapes.iter().any(|shape| match &shape.shape {
                        eframe::egui::Shape::Rect(rect)
                            if rect.brush.is_some() && rect.fill == color =>
                        {
                            let center = rect.rect.center();
                            gutter.contains_rect(rect.rect)
                                && (center - gutter.center()).length() < 0.8
                                && rect.rect.width() >= 13.0
                                && rect.rect.width() <= 16.0
                        }
                        _ => false,
                    }),
                    "{icon:?} should be centered and visible in {theme:?}"
                );
            }
        }
    }
}
#[test]
fn degraded_repository_icon_is_red_and_names_the_error() {
    use crate::theme::ThemeChoice;

    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    let theme = ThemeChoice::Light;
    theme.apply(&ctx);
    let palette = theme.palette();
    let repository = crate::models::Repository {
        name: "Broken".into(),
        path: "/repos/broken".into(),
    };
    let summary = "Automatic refresh failed; previous view retained: missing git";
    let mut highlighted = None;
    let mut requested = None;
    let mut move_to = None;
    let mut output = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(320.0, 80.0))),
            ..Default::default()
        },
        |ui| {
            repository_row(
                ui,
                0,
                &repository,
                Some("main"),
                Icon::Repository,
                usize::MAX,
                false,
                false,
                None,
                &mut highlighted,
                palette,
                &[],
                &crate::repository::BookmarkPreferences::default(),
                &mut requested,
                &mut move_to,
                24.0,
                &[],
                false,
                false,
                Some(summary),
            );
        },
    );
    output.textures_delta.clear();
    assert!(
        output.shapes.iter().any(|shape| match &shape.shape {
            eframe::egui::Shape::Rect(rect) if rect.fill == palette.removed_text => {
                rect.rect.width() >= 13.0 && rect.rect.width() <= 16.0
            }
            _ => false,
        }),
        "degraded repository icon should use the removed-text color"
    );
    let pointer = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            eframe::egui::Shape::Rect(rect) if rect.fill == palette.removed_text => {
                Some(rect.rect.center())
            }
            _ => None,
        })
        .expect("icon rect");
    let mut time = 0.0_f64;
    let mut render = |events: Vec<Event>, dt: f64| {
        time += dt;
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(320.0, 80.0))),
                time: Some(time),
                events,
                ..Default::default()
            },
            |ui| {
                repository_row(
                    ui,
                    0,
                    &repository,
                    Some("main"),
                    Icon::Repository,
                    usize::MAX,
                    false,
                    false,
                    None,
                    &mut highlighted,
                    palette,
                    &[],
                    &crate::repository::BookmarkPreferences::default(),
                    &mut requested,
                    &mut move_to,
                    24.0,
                    &[],
                    false,
                    false,
                    Some(summary),
                );
            },
        );
        output.textures_delta.clear();
        output
    };
    render(vec![Event::PointerMoved(pointer)], 0.1);
    render(vec![], 1.0);
    output = render(vec![], 0.1);
    let shows_summary = output.shapes.iter().any(|shape| match &shape.shape {
        eframe::egui::Shape::Text(text) => text.galley.job.text.contains("missing git"),
        _ => false,
    });
    assert!(shows_summary, "tooltip should include the status error");
}

#[test]
fn inactive_repository_icons_are_paler_than_muted_text() {
    use crate::theme::{InterfaceStyle, ThemeChoice};

    for (theme, lighter) in [(ThemeChoice::Light, true), (ThemeChoice::Dark, false)] {
        let palette = InterfaceStyle::Classic.palette(theme);
        let icon = inactive_repository_icon_color(palette);
        let icon_luma = u16::from(icon.r()) + u16::from(icon.g()) + u16::from(icon.b());
        let muted_luma = u16::from(palette.muted.r())
            + u16::from(palette.muted.g())
            + u16::from(palette.muted.b());
        let panel_luma = u16::from(palette.panel.r())
            + u16::from(palette.panel.g())
            + u16::from(palette.panel.b());
        if lighter {
            assert!(icon_luma > muted_luma);
        } else {
            assert!(icon_luma < muted_luma);
        }
        let icon_gap = (i32::from(icon_luma) - i32::from(panel_luma)).abs();
        let muted_gap = (i32::from(muted_luma) - i32::from(panel_luma)).abs();
        assert!(icon_gap < muted_gap);
    }
}
#[test]
fn classic_unopened_repository_uses_regular_text_color() {
    use crate::theme::{InterfaceStyle, ThemeChoice};

    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    let theme = ThemeChoice::Light;
    let interface = InterfaceStyle::Classic;
    theme.apply_style(&ctx, interface);
    let palette = interface.palette(theme);
    let open = crate::models::Repository {
        name: "OpenRepo".into(),
        path: "/open".into(),
    };
    let closed = crate::models::Repository {
        name: "ClosedRepo".into(),
        path: "/closed".into(),
    };
    let mut highlighted = None;
    let mut requested = None;
    let mut move_to = None;
    let mut output = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(320.0, 120.0))),
            ..Default::default()
        },
        |ui| {
            let height = repository_row_height(ui, false);
            let preferences = crate::repository::BookmarkPreferences::default();
            repository_row(
                ui,
                0,
                &open,
                Some("main"),
                Icon::Repository,
                0,
                false,
                false,
                None,
                &mut highlighted,
                palette,
                &[],
                &preferences,
                &mut requested,
                &mut move_to,
                height,
                &[],
                false,
                false,
                None,
            );
            repository_row(
                ui,
                1,
                &closed,
                Some("dev"),
                Icon::Repository,
                0,
                false,
                false,
                None,
                &mut highlighted,
                palette,
                &[],
                &preferences,
                &mut requested,
                &mut move_to,
                height,
                &[],
                false,
                false,
                None,
            );
        },
    );
    output.textures_delta.clear();
    let text = |label: &str| {
        output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                eframe::egui::Shape::Text(text) if text.galley.job.text == label => {
                    Some(text.galley.job.sections[0].format.clone())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("Missing {label}"))
    };
    let open_name = text("OpenRepo");
    let closed_name = text("ClosedRepo");
    assert_eq!(open_name.color, palette.text);
    assert_eq!(closed_name.color, palette.text);
    assert_eq!(open_name.font_id.family, semibold_family());
    assert_eq!(
        closed_name.font_id.family,
        eframe::egui::FontFamily::Proportional
    );
}
#[test]
fn name_stays_next_to_icon_with_tracking_counts() {
    use crate::theme::{InterfaceStyle, ThemeChoice};

    for (theme, interface) in [
        (ThemeChoice::Light, InterfaceStyle::Classic),
        (ThemeChoice::Dark, InterfaceStyle::Classic),
        (ThemeChoice::Light, InterfaceStyle::Modern),
        (ThemeChoice::Dark, InterfaceStyle::Modern),
    ] {
        for show_path in [false, true] {
            for width in [190.0, 260.0, 350.0] {
                let ctx = Context::default();
                crate::theme::install_fonts(&ctx);
                theme.apply_style(&ctx, interface);
                let palette = interface.palette(theme);
                let repository = crate::models::Repository {
                    name: "SannyGit".into(),
                    path: "/test/repository".into(),
                };
                let mut highlighted = None;
                let mut requested = None;
                let mut move_to = None;
                for _ in 0..3 {
                    let mut left = 0.0;
                    let mut row_top = 0.0;
                    let mut row_height = 0.0;
                    let mut output = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(
                                Pos2::ZERO,
                                Vec2::new(width, 200.0),
                            )),
                            ..Default::default()
                        },
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            left = ui.next_widget_position().x;
                            row_top = ui.next_widget_position().y;
                            row_height = repository_row_height(ui, show_path);
                            repository_row(
                                ui,
                                0,
                                &repository,
                                Some("main"),
                                Icon::Repository,
                                0,
                                true,
                                true,
                                Some((
                                    "↑1 ↓1",
                                    &crate::ui::controls::tooltips::HelpCard::default(),
                                    &[
                                        crate::tracking::SyncMark::Outgoing(1),
                                        crate::tracking::SyncMark::Incoming(1),
                                    ][..],
                                )),
                                &mut highlighted,
                                palette,
                                &[],
                                &crate::repository::BookmarkPreferences::default(),
                                &mut requested,
                                &mut move_to,
                                row_height,
                                &[],
                                false,
                                show_path,
                                None,
                            );
                        },
                    );
                    let text = output
                        .shapes
                        .iter()
                        .filter_map(|s| {
                            if let eframe::egui::Shape::Text(t) = &s.shape {
                                Some(t)
                            } else {
                                None
                            }
                        })
                        .collect::<Vec<_>>();
                    let name = text
                        .iter()
                        .find(|t| t.galley.job.text == "SannyGit")
                        .unwrap();
                    assert!(
                        name.pos.x < left + 35.0,
                        "Name detached from icon: {:?} at width {width}",
                        name.pos
                    );
                    let marker = text
                        .iter()
                        .find(|t| t.galley.job.text == "<merging>")
                        .unwrap();
                    assert!(marker.pos.x > name.pos.x);
                    assert!((marker.pos.y - name.pos.y).abs() < 2.0);
                    assert_eq!(name.galley.job.text, "SannyGit");
                    let tracking = text.iter().find(|t| t.galley.job.text == "↑1 ↓1").unwrap();
                    let text_center = if show_path {
                        let path = text
                            .iter()
                            .find(|t| t.galley.job.text == repository.path)
                            .unwrap();
                        assert_eq!(name.pos.x, path.pos.x);
                        let name_format = &name.galley.job.sections[0].format;
                        let path_format = &path.galley.job.sections[0].format;
                        assert!(path_format.font_id.size < name_format.font_id.size);
                        assert_eq!(name_format.color, palette.text);
                        assert_eq!(path_format.color, palette.muted);
                        (name.pos.y + path.pos.y + path.galley.size().y) / 2.0
                    } else {
                        assert!(
                            !text.iter().any(|t| t.galley.job.text == repository.path),
                            "Path should be hidden when show_path=false ({theme:?}, {interface:?})"
                        );
                        assert_eq!(row_height, 24.0);
                        name.pos.y + name.galley.size().y / 2.0
                    };
                    let tracking_center = tracking.pos.y + tracking.galley.size().y / 2.0;
                    assert!((text_center - tracking_center).abs() < 2.0);
                    let row_bottom = row_top + row_height;
                    let name_bottom = name.pos.y + name.galley.size().y;
                    let path_bottom = text
                        .iter()
                        .find(|t| t.galley.job.text == repository.path)
                        .map(|path| path.pos.y + path.galley.size().y)
                        .unwrap_or(name_bottom);
                    assert!(
                        name.pos.y >= row_top - 0.5 && path_bottom <= row_bottom + 0.5,
                        "Text leaves the row at width {width}: {row_top}..{row_bottom}, text {}..{path_bottom}",
                        name.pos.y
                    );
                    assert!(
                        tracking.pos.y >= row_top - 0.5
                            && tracking.pos.y + tracking.galley.size().y <= row_bottom + 0.5,
                        "Sync badge leaves the row at width {width}"
                    );
                    if show_path {
                        assert!(row_height < 44.0, "Two-line row stayed tall: {row_height}");
                        let path = text
                            .iter()
                            .find(|t| t.galley.job.text == repository.path)
                            .unwrap();
                        let gap = path.pos.y - name_bottom;
                        assert!(
                            (0.0..3.0).contains(&gap),
                            "Path gap is {gap} at width {width}"
                        );
                    }
                    let conflict = text.iter().find(|t| t.galley.job.text == "!").unwrap();
                    assert!(conflict.pos.x < name.pos.x);
                    assert!(output.shapes.iter().any(|shape| {
                        matches!(&shape.shape, eframe::egui::Shape::Rect(rect)
                            if rect.fill == palette.removed_text
                                && rect.rect.size() == Vec2::splat(10.0)
                                && rect.rect.top() >= row_top - 0.5
                                && rect.rect.bottom() <= row_bottom + 0.5)
                    }));
                    let branch_label = text.iter().find(|t| t.galley.job.text == "(main)");
                    if width >= 260.0 {
                        let branch_label = branch_label.expect("branch label");
                        assert!((branch_label.pos.y - name.pos.y).abs() < 2.0);
                        assert!(branch_label.pos.x > name.pos.x);
                        assert!(marker.pos.x > branch_label.pos.x);
                        assert!(
                            branch_label.pos.x + branch_label.galley.size().x
                                <= tracking.pos.x + 1.0
                        );
                        let branch_color = branch_label.galley.job.sections[0].format.color;
                        assert_eq!(branch_color, palette.muted);
                    } else if let Some(branch_label) = branch_label {
                        assert!((branch_label.pos.y - name.pos.y).abs() < 2.0);
                        assert!(branch_label.pos.x > name.pos.x);
                        assert!(
                            branch_label.pos.x + branch_label.galley.size().x
                                <= tracking.pos.x + 1.0
                        );
                    }
                    output.textures_delta.clear();
                }
            }
        }
    }
}
#[test]
fn rows_draw_inset_separators_only_when_paths_are_shown() {
    use crate::theme::{InterfaceStyle, ThemeChoice};

    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for interface in [InterfaceStyle::Classic, InterfaceStyle::Modern] {
            for show_path in [true, false] {
                let ctx = Context::default();
                crate::theme::install_fonts(&ctx);
                theme.apply_style(&ctx, interface);
                let palette = interface.palette(theme);
                let first = crate::models::Repository {
                    name: "First".into(),
                    path: "/first".into(),
                };
                let second = crate::models::Repository {
                    name: "Second".into(),
                    path: "/second".into(),
                };
                let mut highlighted = None;
                let mut requested = None;
                let mut move_to = None;
                let preferences = crate::repository::BookmarkPreferences::default();
                let border = palette.border.gamma_multiply(0.6);
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(320.0, 160.0))),
                        ..Default::default()
                    },
                    |ui| {
                        let height = repository_row_height(ui, show_path);
                        repository_row(
                            ui,
                            0,
                            &first,
                            Some("main"),
                            Icon::Repository,
                            0,
                            false,
                            false,
                            None,
                            &mut highlighted,
                            palette,
                            &[],
                            &preferences,
                            &mut requested,
                            &mut move_to,
                            height,
                            &[],
                            true,
                            show_path,
                            None,
                        );
                        repository_row(
                            ui,
                            1,
                            &second,
                            Some("dev"),
                            Icon::Repository,
                            usize::MAX,
                            false,
                            false,
                            None,
                            &mut highlighted,
                            palette,
                            &[],
                            &preferences,
                            &mut requested,
                            &mut move_to,
                            height,
                            &[],
                            false,
                            show_path,
                            None,
                        );
                    },
                );
                output.textures_delta.clear();
                let separators: Vec<_> = output
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        eframe::egui::Shape::LineSegment { points, stroke }
                            if stroke.color == border && stroke.width == 1.0 =>
                        {
                            Some((points[0], points[1]))
                        }
                        _ => None,
                    })
                    .collect();
                if show_path {
                    assert_eq!(
                        separators.len(),
                        1,
                        "Expected one separator when paths are shown ({theme:?}, {interface:?})"
                    );
                    let (start, end) = separators[0];
                    assert!((start.y - end.y).abs() < 0.01);
                    assert!(start.x >= REPOSITORY_ROW_SEPARATOR_INSET - 0.5);
                    assert!((end.x - start.x) > 200.0);
                } else {
                    assert!(
                        separators.is_empty(),
                        "Separators must be hidden when paths are off ({theme:?}, {interface:?})"
                    );
                }
            }
        }
    }
}
#[test]
fn single_click_selects_and_double_click_requests_activation() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        theme.apply(&ctx);
        let repository = crate::models::Repository {
            name: "Repository".into(),
            path: "/test/repository".into(),
        };
        let mut highlighted = None;
        let mut requested = None;
        let mut move_to = None;
        let mut pointer = Pos2::ZERO;
        for (frame, pressed) in [None, None, Some(true), Some(false), Some(true), Some(false)]
            .into_iter()
            .enumerate()
        {
            let mut events = vec![Event::PointerMoved(pointer)];
            if let Some(pressed) = pressed {
                events.push(Event::PointerButton {
                    pos: pointer,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
            }
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
                    time: Some(frame as f64 * 0.05),
                    events,
                    ..Default::default()
                },
                |ui| {
                    pointer = ui.next_widget_position() + Vec2::new(70.0, 12.0);
                    repository_row(
                        ui,
                        0,
                        &repository,
                        None,
                        Icon::Repository,
                        usize::MAX,
                        false,
                        false,
                        None,
                        &mut highlighted,
                        theme.palette(),
                        &[],
                        &crate::repository::BookmarkPreferences::default(),
                        &mut requested,
                        &mut move_to,
                        24.0,
                        &[],
                        false,
                        false,
                        None,
                    );
                },
            );
            output.textures_delta.clear();
            if frame == 3 {
                assert_eq!(highlighted.as_deref(), Some(repository.path.as_str()));
                assert!(requested.is_none());
            }
        }
        assert_eq!(requested.as_deref(), Some(repository.path.as_str()));
    }
}
#[test]
fn repository_path_preference_controls_rows_and_shows_tooltip_on_elision() {
    use crate::theme::{InterfaceStyle, ThemeChoice};

    let short_path = "/repos/short";
    let long_path =
        "/Users/developer/workspaces/organization/very-long-nested-repository-directory";
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for style in [InterfaceStyle::Classic, InterfaceStyle::Modern] {
            for show_path in [true, false] {
                let ctx = Context::default();
                crate::theme::install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                theme.apply_style(&ctx, style);
                let mut app = SannyGitApp::with_theme(theme);
                app.settings.interface_style = style;
                app.settings.preferences.show_repository_path = show_path;
                app.repository_list.repositories = vec![
                    crate::models::Repository {
                        name: "Short".into(),
                        path: short_path.into(),
                    },
                    crate::models::Repository {
                        name: "Long".into(),
                        path: long_path.into(),
                    },
                ];
                app.repository_list.selected_repository = usize::MAX;

                let mut time = 0.0_f64;
                let mut render = |events: Vec<Event>, dt: f64| {
                    time += dt;
                    let mut output = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(
                                Pos2::ZERO,
                                Vec2::new(1100.0, 700.0),
                            )),
                            time: Some(time),
                            events,
                            ..Default::default()
                        },
                        |ui| {
                            ui.set_width(210.0);
                            show(ui, &mut app);
                        },
                    );
                    output.textures_delta.clear();
                    output
                };

                let mut output = render(vec![], 0.1);
                for _ in 0..2 {
                    output = render(vec![], 0.1);
                }
                fn texts(out: &eframe::egui::FullOutput) -> Vec<&eframe::egui::epaint::TextShape> {
                    out.shapes
                        .iter()
                        .filter_map(|shape| match &shape.shape {
                            eframe::egui::Shape::Text(text) => Some(text),
                            _ => None,
                        })
                        .collect()
                }
                let initial = texts(&output);
                let short_name = initial
                    .iter()
                    .find(|t| t.galley.job.text == "Short")
                    .expect("Short repository name");
                let long_name = initial
                    .iter()
                    .find(|t| t.galley.job.text == "Long")
                    .expect("Long repository name");
                let short_hover = Pos2::new(short_name.pos.x + 4.0, short_name.pos.y + 4.0);
                let long_hover = Pos2::new(long_name.pos.x + 4.0, long_name.pos.y + 4.0);

                if show_path {
                    let short_rendered = initial
                        .iter()
                        .find(|t| t.galley.job.text == short_path)
                        .unwrap_or_else(|| {
                            panic!("Expected visible short path ({theme:?}, {style:?})")
                        });
                    assert!(!short_rendered.galley.elided);
                    let long_rendered = initial
                        .iter()
                        .find(|t| t.galley.job.text == long_path)
                        .unwrap_or_else(|| {
                            panic!("Expected visible long path ({theme:?}, {style:?})")
                        });
                    assert!(
                        long_rendered.galley.elided,
                        "Long path should elide at 210px width ({theme:?}, {style:?})"
                    );
                } else {
                    assert!(
                        !initial.iter().any(|t| t.galley.job.text == short_path),
                        "Short path should be hidden when disabled ({theme:?}, {style:?})"
                    );
                    assert!(
                        !initial.iter().any(|t| t.galley.job.text == long_path),
                        "Long path should be hidden when disabled ({theme:?}, {style:?})"
                    );
                }

                // Hovering the short row shows a tooltip only when paths are hidden.
                render(vec![Event::PointerMoved(short_hover)], 0.1);
                render(vec![], 1.0);
                let hovered_short = render(vec![], 0.1);
                let short_path_count = texts(&hovered_short)
                    .iter()
                    .filter(|t| t.galley.job.text == short_path)
                    .count();
                if show_path {
                    assert_eq!(
                        short_path_count, 1,
                        "Non-elided path should not spawn a duplicate tooltip ({theme:?}, {style:?})"
                    );
                } else {
                    assert_eq!(
                        short_path_count, 1,
                        "Hidden path should appear in row tooltip ({theme:?}, {style:?})"
                    );
                }

                // Hovering the long row (and its truncated path line when shown) reveals the full path.
                let hover_target = if show_path {
                    let long_rendered = initial
                        .iter()
                        .find(|t| t.galley.job.text == long_path)
                        .expect("long path");
                    Pos2::new(long_rendered.pos.x + 8.0, long_rendered.pos.y + 4.0)
                } else {
                    long_hover
                };
                render(vec![Event::PointerMoved(hover_target)], 0.1);
                render(vec![], 1.0);
                let hovered_long = render(vec![], 0.1);
                let long_path_matches: Vec<_> = texts(&hovered_long)
                    .into_iter()
                    .filter(|t| t.galley.job.text == long_path)
                    .collect();
                if show_path {
                    assert_eq!(
                        long_path_matches.len(),
                        2,
                        "Elided path should show full path tooltip on hover ({theme:?}, {style:?})"
                    );
                    assert!(
                        long_path_matches.iter().any(|t| !t.galley.elided),
                        "Tooltip for elided path must not be elided ({theme:?}, {style:?})"
                    );
                } else {
                    assert_eq!(
                        long_path_matches.len(),
                        1,
                        "Hidden long path should appear in row tooltip ({theme:?}, {style:?})"
                    );
                }
            }
        }
    }
}
