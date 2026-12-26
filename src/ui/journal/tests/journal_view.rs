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

#[test]
fn renders_commit_relation_markers_comparison_chip_and_reveal_and_drop_dialogs() {
    use crate::app::history::GraphDropTarget;
    use crate::models::{Commit, CommitRelation};

    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    crate::theme::ThemeChoice::Light.apply(&ctx);
    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    app.dialogs.welcome_open = false;
    app.repository_list.selected_repository = 0;
    let painted = |output: &egui::FullOutput, label: &str| {
        output.shapes.iter().any(|shape| match &shape.shape {
            egui::Shape::Text(text) => text.galley.job.text == label,
            _ => false,
        })
    };
    let render = |app: &mut SannyGitApp| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(960.0, 420.0),
                )),
                ..Default::default()
            },
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| crate::ui::journal::show(ui, app));
            },
        );
        output.textures_delta.clear();
        output
    };
    app.repository_list.repositories = vec![crate::models::Repository {
        name: "Demo".into(),
        path: "D:/demo".into(),
    }];
    let mut out_commit = Commit::new(
        "Outgoing change",
        "Alice",
        "alice@example.com",
        "2026-12-22T10:00:00Z",
        "1111111111111111111111111111111111111111",
        vec![],
        0,
    );
    out_commit.relation = CommitRelation::Outgoing;
    let mut in_commit = Commit::new(
        "Incoming change",
        "Bob",
        "bob@example.com",
        "2026-12-22T10:01:00Z",
        "2222222222222222222222222222222222222222",
        vec![],
        1,
    );
    in_commit.relation = CommitRelation::Incoming;
    let mut rec_commit = Commit::new(
        "Lost commit",
        "Carol",
        "carol@example.com",
        "2026-12-22T10:02:00Z",
        "3333333333333333333333333333333333333333",
        vec![],
        1,
    );
    rec_commit.relation = CommitRelation::Recyclable;
    app.workspace.history.commits = vec![out_commit, in_commit, rec_commit];
    app.workspace.history.auxiliary_branch = Some("refs/heads/topic".into());

    let output = render(&mut app);
    assert!(painted(&output, "vs topic ×"));
    assert!(painted(&output, "↑"));
    assert!(painted(&output, "↓"));
    assert!(painted(&output, "♻"));

    // Open Reveal Commit dialog and verify it renders.
    app.open_reveal_commit();
    assert!(app.dialogs.reveal_commit.is_some());
    let _ = render(&mut app);
    let output = render(&mut app);
    assert!(painted(&output, "Reveal Commit"));
    app.dialogs.reveal_commit = None;

    // Open Graph Drop (Merge or Rebase) dialog and verify it renders.
    app.dialogs.graph_drop = Some(crate::app::history::GraphDropDialog {
        source_label: "topic".into(),
        target_label: "main".into(),
        action_target: GraphDropTarget::Branch {
            full_name: "refs/heads/topic".into(),
            label: "topic".into(),
        },
    });
    let _ = render(&mut app);
    let output = render(&mut app);
    assert!(painted(&output, "Merge or Rebase"));
}

#[test]
fn message_tooltip_hides_when_the_subject_fits_and_keeps_a_body_or_elision() {
    use eframe::egui::{Event, Pos2, RawInput, Rect, Shape, TextStyle, Vec2};

    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    crate::theme::ThemeChoice::Light.apply(&ctx);
    ctx.all_styles_mut(|style| {
        style.text_styles.get_mut(&TextStyle::Body).unwrap().size = 14.0;
    });

    let mut time = 0.0_f64;
    let mut render = |app: &mut SannyGitApp, width: f32, events: Vec<Event>, dt: f64| {
        time += dt;
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 420.0))),
                time: Some(time),
                events,
                ..Default::default()
            },
            |ui| rows(ui, app, false),
        );
        output.textures_delta.clear();
        output
    };
    let texts = |output: &egui::FullOutput| {
        output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Text(text) => Some((text.galley.job.text.clone(), text.galley.elided)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let subject_hit = |output: &egui::FullOutput, subject: &str| {
        output.shapes.iter().find_map(|shape| match &shape.shape {
            Shape::Text(text) if text.galley.job.text == subject => Some((
                Pos2::new(text.pos.x + 8.0, text.pos.y + text.galley.size().y * 0.5),
                text.galley.elided,
            )),
            _ => None,
        })
    };
    let mut hover = |app: &mut SannyGitApp, width: f32, subject: &str| {
        render(app, width, vec![], 0.1);
        let painted = render(app, width, vec![], 0.1);
        let (pos, elided) =
            subject_hit(&painted, subject).unwrap_or_else(|| panic!("missing subject {subject}"));
        render(app, width, vec![Event::PointerMoved(pos)], 0.1);
        render(app, width, vec![], 1.0);
        let hovered = render(app, width, vec![], 0.1);
        (elided, texts(&hovered))
    };
    let copies = |texts: &[(String, bool)], message: &str| {
        texts.iter().filter(|(text, _)| text == message).count()
    };

    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    app.dialogs.welcome_open = false;
    app.settings.preferences.journal_show_branch_labels = false;
    app.settings.preferences.journal_column_author = false;
    app.settings.preferences.journal_column_date = false;
    app.settings.preferences.journal_column_hash = false;

    app.workspace.history.commits = vec![sample("a".repeat(40).as_str(), "Fits", "Quill")];
    let (elided, hovered) = hover(&mut app, 900.0, "Fits");
    assert!(!elided, "short subject should fit");
    assert_eq!(
        copies(&hovered, "Fits"),
        1,
        "fitted subject repeats no tooltip"
    );

    app.workspace.history.commits = vec![sample("b".repeat(40).as_str(), "Fits\n", "Quill")];
    let (elided, hovered) = hover(&mut app, 900.0, "Fits");
    assert!(!elided);
    assert_eq!(
        copies(&hovered, "Fits\n"),
        0,
        "a trailing newline is not a commit body"
    );

    let body = "Fits\n\nExplains the change in a second paragraph.";
    app.workspace.history.commits = vec![sample("c".repeat(40).as_str(), body, "Quill")];
    let (elided, hovered) = hover(&mut app, 900.0, "Fits");
    assert!(!elided, "subject still fits when a body is hidden");
    assert_eq!(
        copies(&hovered, "Explains the change in a second paragraph."),
        1,
        "a commit body stays available in the tooltip"
    );

    let long = "Remove obsolete note about Touch ID and provisioning profile in README";
    app.workspace.history.commits = vec![sample("d".repeat(40).as_str(), long, "Quill")];
    let (elided, hovered) = hover(&mut app, 280.0, long);
    assert!(elided, "long subject should be cut off in a narrow journal");
    assert_eq!(
        hovered
            .iter()
            .filter(|(text, is_elided)| text == long && !is_elided)
            .count(),
        1,
        "elided subject keeps a tooltip with the full line"
    );
}
