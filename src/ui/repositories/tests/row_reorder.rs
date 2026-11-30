use super::*;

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
