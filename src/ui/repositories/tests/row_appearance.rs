use super::*;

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
        for width in [190.0, 260.0, 350.0] {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx);
            theme.apply_style(&ctx, interface);
            let palette = interface.palette(theme);
            let modern = interface == InterfaceStyle::Modern;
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
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 200.0))),
                        ..Default::default()
                    },
                    |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        left = ui.next_widget_position().x;
                        row_top = ui.next_widget_position().y;
                        row_height = repository_row_height(ui, modern);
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
                                "Upstream: origin/main",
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
                let text_center = if modern {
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
                if modern {
                    assert!(row_height < 44.0, "Modern row stayed tall: {row_height}");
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
                        branch_label.pos.x + branch_label.galley.size().x <= tracking.pos.x + 1.0
                    );
                    let branch_color = branch_label.galley.job.sections[0].format.color;
                    assert_eq!(branch_color, palette.muted);
                } else if let Some(branch_label) = branch_label {
                    assert!((branch_label.pos.y - name.pos.y).abs() < 2.0);
                    assert!(branch_label.pos.x > name.pos.x);
                    assert!(
                        branch_label.pos.x + branch_label.galley.size().x <= tracking.pos.x + 1.0
                    );
                }
                output.textures_delta.clear();
            }
        }
    }
}
#[test]
fn modern_rows_draw_inset_separators_between_repositories() {
    use crate::theme::{InterfaceStyle, ThemeChoice};

    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    let theme = ThemeChoice::Light;
    let interface = InterfaceStyle::Modern;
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
            let height = repository_row_height(ui, true);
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
    assert_eq!(
        separators.len(),
        1,
        "Expected one separator between two modern rows"
    );
    let (start, end) = separators[0];
    assert!((start.y - end.y).abs() < 0.01);
    assert!(start.x >= MODERN_REPOSITORY_ROW_SEPARATOR_INSET - 0.5);
    assert!((end.x - start.x) > 200.0);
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
