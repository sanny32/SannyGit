use super::*;
use eframe::egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};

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
fn context_menu_targets_the_clicked_repository_without_activating_it() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        for active in [false, true] {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx);
            theme.apply(&ctx);
            let repository = crate::models::Repository {
                name: "Repository".into(),
                path: "/clicked/repository".into(),
            };
            let mut highlighted = None;
            let mut requested = None;
            let mut move_to = None;
            let mut render = |events| {
                let mut action = None;
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            Pos2::ZERO,
                            Vec2::new(1100.0, 700.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        ui.set_width(260.0);
                        action = repository_row(
                            ui,
                            0,
                            &repository,
                            None,
                            Icon::Repository,
                            if active { 0 } else { usize::MAX },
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
                            &[MenuAction::NewWindow, MenuAction::Push],
                            false,
                        );
                    },
                );
                output.textures_delta.clear();
                let labels = output
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        eframe::egui::Shape::Text(text) => {
                            Some((text.galley.job.text.clone(), text.pos + Vec2::splat(3.0)))
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                (action, labels)
            };
            for _ in 0..3 {
                render(vec![]);
            }
            let pointer = Pos2::new(70.0, 12.0);
            for pressed in [true, false] {
                render(vec![
                    Event::PointerMoved(pointer),
                    Event::PointerButton {
                        pos: pointer,
                        button: PointerButton::Secondary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ]);
            }
            let (_, mut labels) = render(vec![]);
            for _ in 0..3 {
                labels = render(vec![]).1;
            }
            for expected in [
                "Open Repository",
                "Close Repository",
                "Commit…",
                "Pull…",
                "Push",
                "Synchronize…",
                "Refresh",
                "Copy Path",
                "Settings…",
            ] {
                assert!(
                    labels.iter().any(|(label, _)| label == expected),
                    "Missing {expected}"
                );
            }
            let label = "Push";
            let pointer = labels.iter().find(|(text, _)| text == label).unwrap().1;
            render(vec![Event::PointerMoved(pointer)]);
            render(vec![Event::PointerButton {
                pos: pointer,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            }]);
            let (action, _) = render(vec![Event::PointerButton {
                pos: pointer,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }]);
            assert!(if active {
                matches!(action, Some(RepositoryAction::Menu(MenuAction::Push)))
            } else {
                action.is_none()
            });
            assert_eq!(highlighted.as_deref(), Some(repository.path.as_str()));
            assert!(requested.is_none());
        }
    }
}

#[test]
fn context_menu_open_in_terminal_targets_clicked_repository_in_both_themes() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        for (active, idle) in [(false, true), (true, true), (true, false)] {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx);
            theme.apply(&ctx);
            let repository = crate::models::Repository {
                name: "Repository".into(),
                path: "/clicked/repository".into(),
            };
            let enabled = if idle {
                vec![MenuAction::NewWindow]
            } else {
                Vec::new()
            };
            let mut highlighted = None;
            let mut requested = None;
            let mut move_to = None;
            let mut render = |events| {
                let mut action = None;
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            Pos2::ZERO,
                            Vec2::new(1100.0, 700.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        ui.set_width(260.0);
                        action = repository_row(
                            ui,
                            0,
                            &repository,
                            None,
                            Icon::Repository,
                            if active { 0 } else { usize::MAX },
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
                            &enabled,
                            false,
                        );
                    },
                );
                output.textures_delta.clear();
                let labels = output
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        eframe::egui::Shape::Text(text) => {
                            Some((text.galley.job.text.clone(), text.pos + Vec2::splat(3.0)))
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                (action, labels)
            };
            for _ in 0..3 {
                render(vec![]);
            }
            let pointer = Pos2::new(70.0, 12.0);
            for pressed in [true, false] {
                render(vec![
                    Event::PointerMoved(pointer),
                    Event::PointerButton {
                        pos: pointer,
                        button: PointerButton::Secondary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ]);
            }
            let mut labels = render(vec![]).1;
            for _ in 0..3 {
                labels = render(vec![]).1;
            }
            let open_pos = labels
                .iter()
                .find(|(text, _)| text == "Open")
                .expect("Open submenu should be visible")
                .1;
            for _ in 0..3 {
                labels = render(vec![Event::PointerMoved(open_pos)]).1;
            }
            let terminal_pos = labels
                .iter()
                .find(|(text, _)| text == "Open in Terminal")
                .expect("Open in Terminal item should be visible in Open submenu")
                .1;
            render(vec![Event::PointerMoved(terminal_pos)]);
            render(vec![Event::PointerButton {
                pos: terminal_pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            }]);
            let (action, _) = render(vec![Event::PointerButton {
                pos: terminal_pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }]);
            assert!(
                if idle {
                    matches!(action, Some(RepositoryAction::OpenInTerminal))
                } else {
                    action.is_none()
                },
                "theme={theme:?} active={active} idle={idle}"
            );
            assert!(requested.is_none());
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

fn bookmark(path: &str) -> crate::models::Repository {
    crate::models::Repository {
        name: path.to_owned(),
        path: path.to_owned(),
    }
}

#[test]
fn reorder_stays_inside_the_section_and_keeps_the_open_repository() {
    let mut preferences = crate::repository::BookmarkPreferences::default();
    preferences.groups.push(crate::repository::RepositoryGroup {
        name: "Work".into(),
        paths: vec!["/a1".into(), "/a2".into()],
    });
    preferences.groups.push(crate::repository::RepositoryGroup {
        name: "Other".into(),
        paths: vec!["/b".into()],
    });
    let mut repositories = vec![
        bookmark("/a1"),
        bookmark("/b"),
        bookmark("/a2"),
        bookmark("/u"),
    ];
    let mut selected = 2;
    assert!(reorder_listed_repositories(
        &mut repositories,
        &preferences,
        &mut selected,
        "/a2",
        "/a1",
        true,
    ));
    assert_eq!(
        repositories
            .iter()
            .map(|repository| repository.path.as_str())
            .collect::<Vec<_>>(),
        vec!["/a2", "/b", "/a1", "/u"]
    );
    assert_eq!(selected, 0);

    selected = 1;
    assert!(!reorder_listed_repositories(
        &mut repositories,
        &preferences,
        &mut selected,
        "/u",
        "/a2",
        false,
    ));
    assert!(!reorder_listed_repositories(
        &mut repositories,
        &preferences,
        &mut selected,
        "/a1",
        "/a2",
        false,
    ));
    assert_eq!(selected, 1);
    assert_eq!(repositories[1].path, "/b");
    assert_eq!(repositories[2].path, "/a1");
}

#[test]
fn drag_reorders_a_repository_before_the_row_under_the_pointer() {
    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    let theme = crate::theme::ThemeChoice::Light;
    theme.apply(&ctx);
    let palette = theme.palette();
    let first = bookmark("/first");
    let second = bookmark("/second");
    let mut highlighted = None;
    let mut requested = None;
    let mut move_to = None;
    let height = 24.0;
    let mut render = |events: Vec<Event>| {
        let mut tops = [0.0_f32, 0.0];
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(320.0, 200.0))),
                events,
                ..Default::default()
            },
            |ui| {
                ui.set_width(260.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                tops[0] = ui.next_widget_position().y;
                repository_row(
                    ui,
                    0,
                    &first,
                    None,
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
                    height,
                    &[],
                    false,
                );
                tops[1] = ui.next_widget_position().y;
                repository_row(
                    ui,
                    1,
                    &second,
                    None,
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
                    height,
                    &[],
                    false,
                );
            },
        );
        output.textures_delta.clear();
        (output, tops)
    };
    let mut tops = [0.0_f32, 0.0];
    for _ in 0..3 {
        tops = render(vec![]).1;
    }
    let start = Pos2::new(80.0, tops[1] + height * 0.5);
    let end = Pos2::new(80.0, tops[0] + height * 0.25);
    render(vec![
        Event::PointerMoved(start),
        Event::PointerButton {
            pos: start,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        },
    ]);
    render(vec![Event::PointerMoved(end)]);
    let (output, tops) = render(vec![Event::PointerMoved(end)]);
    let line_y = tops[0] + 1.0;
    let drop_line = output.shapes.iter().any(|shape| match &shape.shape {
        eframe::egui::Shape::LineSegment { points, stroke } => {
            stroke.color == palette.accent
                && stroke.width == 2.0
                && (points[0].y - line_y).abs() < 0.5
                && (points[1].y - line_y).abs() < 0.5
        }
        _ => false,
    });
    assert!(drop_line, "Expected an insertion line on the upper row");
    assert_eq!(
        output.platform_output.cursor_icon,
        eframe::egui::CursorIcon::Default,
        "The pointer stays the arrow during a drag"
    );
    let preview_labels = output
        .shapes
        .iter()
        .filter(|shape| match &shape.shape {
            eframe::egui::Shape::Text(text) => text.galley.job.text == "/second",
            _ => false,
        })
        .count();
    assert!(
        preview_labels >= 2,
        "The dragged name should follow the pointer"
    );
    render(vec![Event::PointerButton {
        pos: end,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    }]);
    let reorder = ctx
        .data(|data| data.get_temp::<RepositoryReorder>(repository_reorder_id()))
        .expect("drop");
    assert_eq!(reorder.path, "/second");
    assert_eq!(reorder.target, "/first");
    assert!(reorder.before);
    assert!(requested.is_none());
}

#[test]
fn favorites_section_renders_above_groups_with_renamed_bookmarks_and_hides_when_empty() {
    use crate::theme::{InterfaceStyle, ThemeChoice};
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for style in [InterfaceStyle::Classic, InterfaceStyle::Modern] {
            let ctx = Context::default();
            crate::theme::install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            theme.apply_style(&ctx, style);
            let mut app = SannyGitApp::with_theme(theme);
            app.settings.interface_style = style;
            app.repository_list.repositories = vec![
                crate::models::Repository {
                    name: "alpha".into(),
                    path: "/repos/alpha".into(),
                },
                crate::models::Repository {
                    name: "beta".into(),
                    path: "/repos/beta".into(),
                },
                crate::models::Repository {
                    name: "gamma".into(),
                    path: "/repos/gamma".into(),
                },
            ];
            app.repository_list.selected_repository = 0;
            app.manager
                .preferences
                .groups
                .push(crate::repository::RepositoryGroup {
                    name: "Work".into(),
                    paths: vec!["/repos/alpha".into()],
                });
            app.manager
                .preferences
                .names
                .insert("/repos/alpha".into(), "Alpha Core".into());

            let mut time = 0.0_f64;
            let mut render = |app: &mut SannyGitApp, events: Vec<Event>, dt: f64| {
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
                        ui.set_width(260.0);
                        show(ui, app);
                    },
                );
                output.textures_delta.clear();
                output
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        eframe::egui::Shape::Text(text) => {
                            Some((text.galley.job.text.clone(), text.pos))
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            };

            // Empty favorites: no Favorites header is rendered.
            let mut labels = Vec::new();
            for _ in 0..3 {
                labels = render(&mut app, vec![], 0.1);
            }
            assert!(
                !labels.iter().any(|(text, _)| text == "Favorites"),
                "empty Favorites section should be hidden ({theme:?}, {style:?})"
            );
            assert_eq!(
                labels
                    .iter()
                    .filter(|(text, _)| text == "Alpha Core")
                    .count(),
                1
            );

            // Mark alpha and beta as favorites: they appear once inside Favorites above Work without duplication.
            app.toggle_favorite("/repos/beta");
            app.toggle_favorite("/repos/alpha");
            for _ in 0..3 {
                labels = render(&mut app, vec![], 0.1);
            }
            let fav_pos = labels
                .iter()
                .find(|(text, _)| text == "Favorites")
                .expect("Favorites section header should appear")
                .1;
            let work_pos = labels
                .iter()
                .find(|(text, _)| text == "Work")
                .expect("Work group header should remain visible")
                .1;
            let gamma_pos = labels
                .iter()
                .find(|(text, _)| text == "gamma")
                .expect("non-favorite repo should remain visible")
                .1;
            assert!(
                fav_pos.y < work_pos.y && work_pos.y < gamma_pos.y,
                "Favorites ({fav_pos:?}) < Work ({work_pos:?}) < gamma ({gamma_pos:?})"
            );
            let alpha_ys: Vec<f32> = labels
                .iter()
                .filter(|(text, _)| text == "Alpha Core")
                .map(|(_, pos)| pos.y)
                .collect();
            let beta_ys: Vec<f32> = labels
                .iter()
                .filter(|(text, _)| text == "beta")
                .map(|(_, pos)| pos.y)
                .collect();
            assert_eq!(
                alpha_ys.len(),
                1,
                "favorites must not be duplicated: {alpha_ys:?}"
            );
            assert_eq!(
                beta_ys.len(),
                1,
                "favorites must not be duplicated: {beta_ys:?}"
            );
            // Inside Favorites, beta was starred first so it sits above Alpha Core.
            assert!(beta_ys[0] < alpha_ys[0] && alpha_ys[0] < work_pos.y);

            // Collapsing Favorites hides the favorite rows while keeping non-favorites visible.
            let click_pos = fav_pos + Vec2::new(10.0, 6.0);
            render(&mut app, vec![Event::PointerMoved(click_pos)], 0.05);
            render(
                &mut app,
                vec![Event::PointerButton {
                    pos: click_pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                }],
                0.05,
            );
            render(
                &mut app,
                vec![Event::PointerButton {
                    pos: click_pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                }],
                0.05,
            );
            for _ in 0..3 {
                labels = render(&mut app, vec![], 1.0);
            }
            assert_eq!(
                labels
                    .iter()
                    .filter(|(text, _)| text == "Alpha Core")
                    .count(),
                0
            );
            assert_eq!(labels.iter().filter(|(text, _)| text == "beta").count(), 0);
            assert_eq!(labels.iter().filter(|(text, _)| text == "gamma").count(), 1);

            // Unmarking Alpha Core returns it immediately to its Work group below Work header.
            app.toggle_favorite("/repos/alpha");
            for _ in 0..3 {
                labels = render(&mut app, vec![], 0.1);
            }
            let work_y = labels.iter().find(|(text, _)| text == "Work").unwrap().1.y;
            let alpha_y = labels
                .iter()
                .find(|(text, _)| text == "Alpha Core")
                .expect("unfavorited repo should reappear in its Work group")
                .1
                .y;
            let gamma_y = labels.iter().find(|(text, _)| text == "gamma").unwrap().1.y;
            assert!(
                work_y < alpha_y && alpha_y < gamma_y,
                "Alpha Core ({alpha_y}) should sit inside Work ({work_y}) above gamma ({gamma_y})"
            );
        }
    }
}

#[test]
fn favorites_reorder_updates_only_favorites_list_and_ignores_cross_section_drops() {
    let mut favorites = vec!["/a".to_owned(), "/b".to_owned(), "/c".to_owned()];
    assert!(reorder_favorite_repositories(
        &mut favorites,
        "/c",
        "/a",
        true
    ));
    assert_eq!(favorites, ["/c", "/a", "/b"]);
    assert!(reorder_favorite_repositories(
        &mut favorites,
        "/c",
        "/b",
        false
    ));
    assert_eq!(favorites, ["/a", "/b", "/c"]);
    assert!(!reorder_favorite_repositories(
        &mut favorites,
        "/a",
        "/b",
        true
    ));
    assert!(!reorder_favorite_repositories(
        &mut favorites,
        "/missing",
        "/b",
        true
    ));
    assert_eq!(favorites, ["/a", "/b", "/c"]);

    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    crate::theme::ThemeChoice::Light.apply(&ctx);
    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    app.repository_list.repositories = vec![
        crate::models::Repository {
            name: "first".into(),
            path: "/first".into(),
        },
        crate::models::Repository {
            name: "second".into(),
            path: "/second".into(),
        },
    ];
    app.repository_list.selected_repository = 0;
    app.toggle_favorite("/first");
    app.toggle_favorite("/second");

    // Dragging /second onto /first inside Favorites reorders favorites without changing app.repository_list.repositories.
    let render = |app: &mut SannyGitApp, events: Vec<Event>| {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 700.0))),
                events,
                ..Default::default()
            },
            |ui| {
                ui.set_width(260.0);
                show(ui, app);
            },
        );
        output.textures_delta.clear();
        output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                eframe::egui::Shape::Text(text) => Some((text.galley.job.text.clone(), text.pos)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    let mut labels = Vec::new();
    for _ in 0..3 {
        labels = render(&mut app, vec![]);
    }
    let fav_first = labels.iter().find(|(text, _)| text == "first").unwrap().1;
    let fav_second = labels.iter().find(|(text, _)| text == "second").unwrap().1;
    let start = Pos2::new(80.0, fav_second.y + 6.0);
    let end = Pos2::new(80.0, fav_first.y + 2.0);
    render(
        &mut app,
        vec![
            Event::PointerMoved(start),
            Event::PointerButton {
                pos: start,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    render(&mut app, vec![Event::PointerMoved(end)]);
    render(&mut app, vec![Event::PointerMoved(end)]);
    render(
        &mut app,
        vec![Event::PointerButton {
            pos: end,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }],
    );
    render(&mut app, vec![]);

    assert_eq!(app.manager.preferences.favorites, ["/second", "/first"]);
    assert_eq!(
        app.repository_list
            .repositories
            .iter()
            .map(|r| r.path.as_str())
            .collect::<Vec<_>>(),
        ["/first", "/second"]
    );
    assert_eq!(app.repository_list.selected_repository, 0);
}

#[test]
fn group_drag_reorders_groups_without_collapsing_and_escape_cancels() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        theme.apply(&ctx);
        let palette = theme.palette();
        let mut app = SannyGitApp::with_theme(theme);
        app.repository_list.repositories = vec![
            crate::models::Repository {
                name: "alpha".into(),
                path: "/alpha".into(),
            },
            crate::models::Repository {
                name: "beta".into(),
                path: "/beta".into(),
            },
        ];
        app.repository_list.selected_repository = 0;
        for name in ["Work", "Personal"] {
            app.manager.group_name = name.into();
            app.add_group();
        }
        app.assign_group("/alpha", Some("Work".into()));
        app.assign_group("/beta", Some("Personal".into()));

        let mut time = 0.0_f64;
        let mut render = |app: &mut SannyGitApp, events: Vec<Event>, dt: f64| {
            time += dt;
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 700.0))),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.set_width(260.0);
                    show(ui, app);
                },
            );
            output.textures_delta.clear();
            output
        };

        let text_pos = |output: &eframe::egui::FullOutput, needle: &str| {
            output.shapes.iter().find_map(|shape| match &shape.shape {
                eframe::egui::Shape::Text(text) if text.galley.job.text == needle => Some(text.pos),
                _ => None,
            })
        };

        let mut output = render(&mut app, vec![], 0.016);
        for _ in 0..2 {
            output = render(&mut app, vec![], 0.016);
        }
        let work_pos = text_pos(&output, "Work").expect("Work header rendered");
        let personal_pos = text_pos(&output, "Personal").expect("Personal header rendered");
        assert!(work_pos.y < personal_pos.y);

        // Dragging Personal above Work shows the accent drop line and reorders on release.
        let start = Pos2::new(personal_pos.x + 12.0, personal_pos.y + 6.0);
        let end = Pos2::new(work_pos.x + 12.0, work_pos.y + 1.0);
        render(
            &mut app,
            vec![
                Event::PointerMoved(start),
                Event::PointerButton {
                    pos: start,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
            0.016,
        );
        render(&mut app, vec![Event::PointerMoved(end)], 0.016);
        let drag_output = render(&mut app, vec![Event::PointerMoved(end)], 0.016);
        let has_drop_line = drag_output.shapes.iter().any(|shape| match &shape.shape {
            eframe::egui::Shape::LineSegment { stroke, .. } => {
                stroke.color == palette.accent && stroke.width == 2.0
            }
            _ => false,
        });
        assert!(
            has_drop_line,
            "expected accent drop line while dragging group in {theme:?}"
        );

        render(
            &mut app,
            vec![Event::PointerButton {
                pos: end,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }],
            0.016,
        );
        let after_drop = render(&mut app, vec![], 1.0);
        let group_names: Vec<_> = app
            .manager
            .preferences
            .groups
            .iter()
            .map(|g| g.name.as_str())
            .collect();
        assert_eq!(group_names, ["Personal", "Work"]);
        // Both groups stay open after drag-reordering.
        assert!(text_pos(&after_drop, "alpha").is_some());
        assert!(text_pos(&after_drop, "beta").is_some());
        let new_personal = text_pos(&after_drop, "Personal").unwrap();
        let new_work = text_pos(&after_drop, "Work").unwrap();
        assert!(new_personal.y < new_work.y);

        // Pressing Escape cancels a drag before release.
        let cancel_start = Pos2::new(new_work.x + 12.0, new_work.y + 6.0);
        let cancel_end = Pos2::new(new_personal.x + 12.0, new_personal.y + 1.0);
        render(
            &mut app,
            vec![
                Event::PointerMoved(cancel_start),
                Event::PointerButton {
                    pos: cancel_start,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
            0.016,
        );
        render(&mut app, vec![Event::PointerMoved(cancel_end)], 0.016);
        render(
            &mut app,
            vec![Event::Key {
                key: eframe::egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            0.016,
        );
        render(
            &mut app,
            vec![Event::PointerButton {
                pos: cancel_end,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }],
            0.016,
        );
        render(&mut app, vec![], 0.016);
        let after_cancel: Vec<_> = app
            .manager
            .preferences
            .groups
            .iter()
            .map(|g| g.name.as_str())
            .collect();
        assert_eq!(after_cancel, ["Personal", "Work"]);

        // A regular click on the group header still collapses it.
        let click_pos = Pos2::new(new_personal.x + 12.0, new_personal.y + 6.0);
        render(
            &mut app,
            vec![
                Event::PointerMoved(click_pos),
                Event::PointerButton {
                    pos: click_pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
            0.016,
        );
        render(
            &mut app,
            vec![Event::PointerButton {
                pos: click_pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }],
            0.016,
        );
        let collapsed = render(&mut app, vec![], 1.0);
        assert!(text_pos(&collapsed, "beta").is_none());
        assert!(text_pos(&collapsed, "alpha").is_some());
    }
}

#[test]
fn group_context_menu_moves_renames_and_deletes_groups_in_both_themes() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        for name in ["Work", "Personal"] {
            app.manager.group_name = name.into();
            app.add_group();
        }

        let render = |app: &mut SannyGitApp, events: Vec<Event>| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 700.0))),
                    focused: true,
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.set_width(260.0);
                    show(ui, app);
                },
            );
            output.textures_delta.clear();
            output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    eframe::egui::Shape::Text(text) => {
                        Some((text.galley.job.text.clone(), text.pos))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };

        let mut labels = Vec::new();
        for _ in 0..3 {
            labels = render(&mut app, vec![]);
        }
        let personal_pos = labels
            .iter()
            .find(|(text, _)| text == "Personal")
            .expect("Personal header rendered")
            .1;
        let header_click = Pos2::new(personal_pos.x + 12.0, personal_pos.y + 6.0);
        let right_click = |app: &mut SannyGitApp, pos: Pos2| {
            render(
                app,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Secondary,
                        pressed: true,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
            render(
                app,
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Secondary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                }],
            );
            render(app, vec![])
        };
        let click_menu_item =
            |app: &mut SannyGitApp, menu_labels: &[(String, Pos2)], name: &str| {
                let pos = menu_labels
                    .iter()
                    .find(|(text, _)| text == name)
                    .unwrap_or_else(|| panic!("menu item `{name}` not found in {menu_labels:?}"))
                    .1;
                let target = Pos2::new(pos.x + 8.0, pos.y + 6.0);
                render(
                    app,
                    vec![
                        Event::PointerMoved(target),
                        Event::PointerButton {
                            pos: target,
                            button: PointerButton::Primary,
                            pressed: true,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
                render(
                    app,
                    vec![Event::PointerButton {
                        pos: target,
                        button: PointerButton::Primary,
                        pressed: false,
                        modifiers: Modifiers::NONE,
                    }],
                );
                render(app, vec![])
            };

        // Move Personal up via its context menu.
        let menu = right_click(&mut app, header_click);
        let labels = click_menu_item(&mut app, &menu, "Move Up");
        let order: Vec<_> = app
            .manager
            .preferences
            .groups
            .iter()
            .map(|g| g.name.as_str())
            .collect();
        assert_eq!(order, ["Personal", "Work"]);
        let personal_y = labels
            .iter()
            .find(|(text, _)| text == "Personal")
            .unwrap()
            .1
            .y;
        let work_y = labels.iter().find(|(text, _)| text == "Work").unwrap().1.y;
        assert!(personal_y < work_y);

        // Move Personal back down via its context menu.
        let personal_pos = labels
            .iter()
            .find(|(text, _)| text == "Personal")
            .unwrap()
            .1;
        let menu = right_click(
            &mut app,
            Pos2::new(personal_pos.x + 12.0, personal_pos.y + 6.0),
        );
        let labels = click_menu_item(&mut app, &menu, "Move Down");
        let order: Vec<_> = app
            .manager
            .preferences
            .groups
            .iter()
            .map(|g| g.name.as_str())
            .collect();
        assert_eq!(order, ["Work", "Personal"]);

        // Open Rename dialog from group context menu.
        let work_pos = labels.iter().find(|(text, _)| text == "Work").unwrap().1;
        let menu = right_click(&mut app, Pos2::new(work_pos.x + 12.0, work_pos.y + 6.0));
        click_menu_item(&mut app, &menu, "Rename…");
        assert_eq!(
            app.manager.dialog,
            Some(crate::app::RepositoryDialog::RenameGroup)
        );
        assert_eq!(app.manager.group_rename_from.as_deref(), Some("Work"));
        app.manager.dialog = None;

        // Open Delete dialog from group context menu.
        let menu = right_click(&mut app, Pos2::new(work_pos.x + 12.0, work_pos.y + 6.0));
        click_menu_item(&mut app, &menu, "Delete…");
        assert_eq!(
            app.manager.dialog,
            Some(crate::app::RepositoryDialog::DeleteGroup)
        );
        assert_eq!(app.manager.group_rename_from.as_deref(), Some("Work"));
    }
}
