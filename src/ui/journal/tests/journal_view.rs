use super::*;
use eframe::egui::{Event, PointerButton, Pos2, Rect, Vec2};

fn sample(hash: &str, message: &str, author: &str) -> crate::models::Commit {
    crate::models::Commit::new(
        message,
        author,
        "quill@example.invalid",
        "2026-01-01T00:00:00Z",
        hash,
        Vec::new(),
        0,
    )
}

#[test]
fn view_menu_toggles_labels_columns_and_avatar() {
    let ctx = eframe::egui::Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    ThemeChoice::Light.apply(&ctx);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    let hash = "ab".repeat(20);
    app.workspace.history.commits = vec![sample(&hash, "Hello", "Дмитрий")];
    app.branches.entries = vec![crate::models::BranchRef {
        created_unix: 0,
        name: "topic".into(),
        full_name: "refs/heads/topic".into(),
        hash: hash.clone(),
        upstream: None,
        upstream_remote: None,
        upstream_delta: None,
        upstream_gone: false,
        worktree_path: None,
        tag_subject: None,
        current: true,
        kind: RefKind::Local,
    }];
    let mut time = 0.0;
    let mut render = |app: &mut SannyGitApp, events| {
        time += 0.1;
        let mut output = ctx.run_ui(
            eframe::egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 420.0))),
                time: Some(time),
                events,
                ..Default::default()
            },
            |ui| rows(ui, app, false),
        );
        output.textures_delta.clear();
        output
    };
    let text = |output: &egui::FullOutput, label: &str| {
        output.shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.job.text == label => Some(text.pos),
            _ => None,
        })
    };
    let painted = |output: &egui::FullOutput, label: &str| text(output, label).is_some();
    let click = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: eframe::egui::Modifiers::NONE,
    };
    for _ in 0..2 {
        render(&mut app, vec![]);
    }
    let output = render(&mut app, vec![]);
    let topic = text(&output, "topic").expect("branch label");
    let hello = text(&output, "Hello").expect("commit subject");
    assert!(topic.x < hello.x, "branch badge sits before the message");
    assert!(painted(&output, "Author"));
    assert!(!painted(&output, "Д"), "avatar is off");

    let button = Pos2::new(900.0 - 8.0 - 13.0, 14.0);
    render(
        &mut app,
        vec![Event::PointerMoved(button), click(button, true)],
    );
    render(&mut app, vec![click(button, false)]);
    let menu = render(&mut app, vec![]);
    let labels = [
        "Show Auxiliary Branch",
        "Show More Commits (Temporarily)",
        "Show Incoming Commits",
        "Show Rewritten Behind Commits",
        "Show Common Commits",
        "Show Branch Labels",
        "Columns",
        "Author Avatar",
    ];
    let mut previous = 0.0;
    let mut origin: Option<f32> = None;
    for label in labels {
        let pos = text(&menu, label).unwrap_or_else(|| panic!("missing {label}"));
        assert!(pos.y >= previous, "{label} is out of order");
        previous = pos.y;
        match origin {
            Some(x) => assert!((pos.x - x).abs() <= 1.0, "{label} text is not aligned"),
            None => origin = Some(pos.x),
        }
    }
    let branch_labels = text(&menu, "Show Branch Labels").unwrap();
    render(
        &mut app,
        vec![
            Event::PointerMoved(branch_labels),
            click(branch_labels, true),
        ],
    );
    render(&mut app, vec![click(branch_labels, false)]);
    assert!(!app.settings.preferences.journal_show_branch_labels);
    let output = render(&mut app, vec![]);
    assert!(!painted(&output, "topic"));

    app.settings.preferences.journal_column_author = false;
    app.settings.preferences.journal_show_author_avatar = true;
    let output = render(&mut app, vec![]);
    assert!(!painted(&output, "Author"));
    assert!(painted(&output, "Date"));
    assert!(painted(&output, "Hash"));
    app.settings.preferences.journal_column_author = true;
    let output = render(&mut app, vec![]);
    let glyph_center = output.shapes.iter().find_map(|shape| match &shape.shape {
        egui::Shape::Text(text) if text.galley.job.text == "Д" => {
            Some(text.pos + text.galley.mesh_bounds.center().to_vec2())
        }
        _ => None,
    });
    let circle_center = output.shapes.iter().find_map(|shape| match &shape.shape {
        egui::Shape::Circle(circle) if circle.radius == 7.0 => Some(circle.center),
        _ => None,
    });
    assert!(
        glyph_center
            .expect("author initial")
            .distance(circle_center.expect("author avatar circle"))
            < 0.01
    );
    assert!(painted(&output, "Дмитрий"));
}
