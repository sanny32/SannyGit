use super::*;

fn double_click_working_tree_file(
    app: &mut SannyGitApp,
    context: &egui::Context,
    path: &str,
    start: f64,
) {
    use egui::{Event, Modifiers, PointerButton};

    let render = |app: &mut SannyGitApp, time, events| {
        let mut output = context.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(1100.0, 700.0),
                )),
                time: Some(time),
                events,
                ..Default::default()
            },
            |ui| ui::show(ui, app),
        );
        output.textures_delta.clear();
        output
    };
    render(app, start - 0.5, vec![]);
    render(app, start - 0.4, vec![]);
    let output = render(app, start - 0.3, vec![]);
    let target = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.job.text == path => {
                Some(text.pos + text.galley.size() / 2.0)
            }
            _ => None,
        })
        .unwrap();
    for (step, pressed) in [true, false, true, false].into_iter().enumerate() {
        render(
            app,
            start + step as f64 * 0.05,
            vec![
                Event::PointerMoved(target),
                Event::PointerButton {
                    pos: target,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
}
#[test]
fn double_click_staging_setting_changes_only_the_index() {
    use crate::preferences::FileDoubleClick;
    for mode in [FileDoubleClick::ShowDiff, FileDoubleClick::ToggleStage] {
        let repo = crate::test_support::TempRepo::new();
        std::fs::write(repo.0.join("example.txt"), "Keep working-tree content\n").unwrap();
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
        app.settings.preferences.file_double_click = mode;
        let context = egui::Context::default();
        crate::theme::install_fonts(&context);
        egui_extras::install_image_loaders(&context);
        ThemeChoice::Light.apply(&context);
        for round in 0..2 {
            double_click_working_tree_file(&mut app, &context, "example.txt", 1.0 + round as f64);
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while app.busy() && std::time::Instant::now() < deadline {
                std::thread::sleep(std::time::Duration::from_millis(5));
                app.poll_worker();
            }
            assert!(!app.busy());
            assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
            let snapshot = git::load(&SYSTEM_GIT, &repo.0).unwrap();
            assert_eq!(
                snapshot.changes[0].staged,
                mode == FileDoubleClick::ToggleStage && round == 0
            );
            assert_eq!(
                std::fs::read_to_string(repo.0.join("example.txt")).unwrap(),
                "Keep working-tree content\n"
            );
        }
    }
}
#[test]
fn double_clicking_a_conflicted_file_opens_the_solver_in_both_modes() {
    use crate::preferences::FileDoubleClick;

    let repo = crate::test_support::TempRepo::new();
    repo.write("conflict.txt", "ours\n");
    let ours = repo.git(&["hash-object", "-w", "conflict.txt"]);
    repo.write("conflict.txt", "theirs\n");
    let theirs = repo.git(&["hash-object", "-w", "conflict.txt"]);
    let stages = format!(
        "100644 {} 2\tconflict.txt\n100644 {} 3\tconflict.txt\n",
        ours.trim(),
        theirs.trim()
    );
    git::run_with_input(
        &SYSTEM_GIT,
        &repo.0,
        &["update-index", "--index-info"],
        Some(stages.as_bytes()),
    )
    .unwrap();
    let working = "<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> incoming\n";
    repo.write("conflict.txt", working);
    repo.write("another.txt", "Keep this file unchanged\n");
    let index = git::run(&SYSTEM_GIT, &repo.0, &["ls-files", "--stage", "-z"]).unwrap();

    for mode in [FileDoubleClick::ShowDiff, FileDoubleClick::ToggleStage] {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
        let other = app
            .workspace
            .changes
            .iter()
            .position(|change| change.path == "another.txt")
            .unwrap();
        app.select_change(other, false, false, &[other]);
        app.settings.preferences.file_double_click = mode;
        let context = egui::Context::default();
        crate::theme::install_fonts(&context);
        egui_extras::install_image_loaders(&context);
        ThemeChoice::Light.apply(&context);
        double_click_working_tree_file(&mut app, &context, "conflict.txt", 1.0);
        let dialog = app
            .dialogs
            .conflict_dialog
            .as_ref()
            .expect("double-click must open Conflict Solver");
        assert!(dialog.action == crate::conflict::Action::Edit);
        assert_eq!(dialog.path, "conflict.txt");
        let result = app
            .tasks
            .worker
            .as_ref()
            .unwrap()
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap();
        app.tasks.worker = None;
        app.apply_worker_result(result);
        let dialog = app.dialogs.conflict_dialog.as_ref().unwrap();
        assert_eq!(dialog.review.as_ref().unwrap().conflicts.len(), 1);
        assert_eq!(
            git::run(&SYSTEM_GIT, &repo.0, &["ls-files", "--stage", "-z"]).unwrap(),
            index
        );
        assert_eq!(
            std::fs::read_to_string(repo.0.join("conflict.txt")).unwrap(),
            working
        );
    }
}
#[test]
fn modern_layout_fits_both_sizes_and_color_themes_without_loading_jumps() {
    for (size, scale, font_size) in [
        (Vec2::new(1100.0, 700.0), 1.0, None),
        (Vec2::new(1100.0, 700.0), 1.25, Some(20)),
        (Vec2::new(1536.0, 1024.0), 1.0, None),
    ] {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            let context = egui::Context::default();
            crate::theme::install_fonts(&context);
            egui_extras::install_image_loaders(&context);
            theme.apply_style(&context, InterfaceStyle::Modern);
            crate::theme::typography::apply(&context, font_size);
            let mut app = SannyGitApp::with_theme(theme);
            app.settings.interface_style = InterfaceStyle::Modern;
            app.repository_list.repositories = crate::mock_data::repositories();
            app.workspace.changes = crate::mock_data::changes();
            app.workspace.history.commits = crate::mock_data::commits();
            app.branches.entries = crate::mock_data::refs();
            app.branches.current_branch = "main".into();
            app.workspace.selection.active = 2;
            app.workspace.loaded_diff = Some(2);
            app.workspace.diff_preview = Some(crate::models::DiffPreview::new(
                &app.workspace.changes[2].diff,
            ));
            let mut input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(scale);
            let render = |app: &mut SannyGitApp| {
                let mut output = context.run_ui(input.clone(), |ui| ui::show(ui, app));
                output.textures_delta.clear();
                output
            };
            for _ in 0..3 {
                render(&mut app);
            }
            let output = render(&mut app);
            for label in [
                "Repositories",
                "Branches",
                "Settings",
                "Commit",
                "Journal",
                "diff_view.rs",
                "Initial commit",
            ] {
                assert!(
                    visible_text(&output.shapes, label),
                    "Missing {label} at {size:?}, scale {scale} in {theme:?}"
                );
            }
            let label_rect = |label: &str| {
                output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.job.text == label => {
                            Some(text.galley.rect.translate(text.pos.to_vec2()))
                        }
                        _ => None,
                    })
                    .unwrap()
            };
            assert!(label_rect("diff_view.rs").left() > label_rect("File").right());
            assert!(label_rect("Journal").left() > label_rect("Commit").right());
            assert!(label_rect("Commit").top() > label_rect("File").bottom());
            let panels = || {
                context.data(|data| {
                    let mut rects: Vec<_> = data
                        .iter_temp_by_type::<egui::PanelState>()
                        .map(|panel| panel.outer_rect)
                        .collect();
                    rects.sort_by(|a, b| {
                        a.left()
                            .total_cmp(&b.left())
                            .then(a.top().total_cmp(&b.top()))
                    });
                    rects
                })
            };
            let before = panels();
            app.workspace.changes.clear();
            app.workspace.history.commits.clear();
            app.branches.loading = true;
            app.workspace.history.history_loading = true;
            for _ in 0..3 {
                render(&mut app);
            }
            let after = panels();
            assert_eq!(before.len(), after.len());
            for (expected, actual) in before.iter().zip(&after) {
                assert!(
                    (expected.min - actual.min).length() < 0.5
                        && (expected.max - actual.max).length() < 0.5,
                    "Loading moved panel from {expected:?} to {actual:?} at {size:?} in {theme:?}"
                );
            }
        }
    }
}
#[test]
fn empty_state_and_open_dialog_fit_in_both_themes() {
    for size in [Vec2::new(1100.0, 700.0), Vec2::new(1536.0, 1024.0)] {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            let context = egui::Context::default();
            context.enable_accesskit();
            crate::theme::install_fonts(&context);
            egui_extras::install_image_loaders(&context);
            theme.apply(&context);
            let mut app = SannyGitApp::with_theme(theme);
            app.repository_list.open_dialog = true;
            app.repository_list.repository_path = "example".into();
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let mut output = context.run_ui(input.clone(), |ui| ui::show(ui, &mut app));
            output.textures_delta.clear();
            for _ in 0..2 {
                output = context.run_ui(input.clone(), |ui| ui::show(ui, &mut app));
                output.textures_delta.clear();
            }
            for text in ["OK", "Settings", "Add existing or create new repository"] {
                assert!(
                    visible_text(&output.shapes, text),
                    "{text} clipped at {size:?} in {theme:?}"
                );
            }
            assert!(app.repository_list.repositories.is_empty());
            assert!(app.tasks.worker.is_none());
            let dialog = context
                .memory(|memory| memory.area_rect(egui::Id::unique("repository.add")))
                .unwrap();
            assert!(
                dialog.height() < 250.0,
                "Add dialog is too tall: {dialog:?}"
            );
            let accessibility = output.platform_output.accesskit_update.as_ref().unwrap();
            let control_bounds = |value| {
                accessibility
                    .nodes
                    .iter()
                    .find_map(|(_, node)| {
                        (node.value() == Some(value))
                            .then(|| node.bounds())
                            .flatten()
                    })
                    .unwrap_or_else(|| {
                        panic!("Missing bounds for {value} at {size:?} in {theme:?}")
                    })
            };
            let path_field = control_bounds("example");
            assert!(!visible_text(&output.shapes, "Group:"));
            assert!(!visible_text(&output.shapes, "Ungrouped"));
            let repository_label = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == "Repository:" => Some(text),
                    _ => None,
                })
                .unwrap();
            assert_eq!(repository_label.galley.rows.len(), 1);
            assert!(
                repository_label.pos.x + repository_label.galley.size().x < path_field.x0 as f32
            );
            let buttons = |shapes: &[ClippedShape]| {
                shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        egui::Shape::Text(text)
                            if ["OK", "Cancel"].contains(&text.galley.job.text.as_str()) =>
                        {
                            Some((text.galley.job.text.clone(), text.pos))
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            };
            let before = buttons(&output.shapes);
            let (_sender, receiver) = mpsc::channel();
            app.tasks.worker = Some(receiver.into());
            app.workspace.status = "Loading repository ".repeat(40);
            for _ in 0..3 {
                output = context.run_ui(input.clone(), |ui| ui::show(ui, &mut app));
                output.textures_delta.clear();
            }
            assert_eq!(
                context
                    .memory(|memory| memory.area_rect(egui::Id::unique("repository.add")))
                    .unwrap(),
                dialog
            );
            assert_eq!(buttons(&output.shapes), before);
        }
    }
}
#[test]
fn all_changed_files_fit_at_reference_and_small_window_sizes() {
    for size in [
        Vec2::new(1536.0, 1024.0),
        Vec2::new(1244.0, 720.0),
        Vec2::new(1100.0, 700.0),
    ] {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            let context = egui::Context::default();
            crate::theme::install_fonts(&context);
            egui_extras::install_image_loaders(&context);
            theme.apply_style(&context, crate::theme::InterfaceStyle::Classic);
            let mut app = SannyGitApp::with_theme(theme);
            app.settings.interface_style = crate::theme::InterfaceStyle::Classic;
            app.repository_list.repositories = crate::mock_data::repositories();
            app.workspace.changes = crate::mock_data::changes();
            let history = crate::history::prepare(crate::mock_data::commits(), false);
            app.workspace.history.commits = history.commits;
            app.workspace.history.history_edges = history.edges.into();
            app.workspace.history.history_max_lane = history.max_lane;
            app.branches.entries = crate::mock_data::refs();
            app.branches.current = true;
            app.branches.branch_head_exists = true;
            app.repository_list.selected_repository = 0;
            app.set_view_current(true);
            app.workspace.commit.message = "Layout check".into();
            app.workspace.selection.active = 2;
            app.workspace.loaded_diff = Some(2);
            app.workspace.diff_preview = Some(crate::models::DiffPreview::new(
                &app.workspace.changes[2].diff,
            ));
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let mut output = context.run_ui(input.clone(), |ui| ui::show(ui, &mut app));
            // Headless layout checks do not upload textures to a renderer.
            output.textures_delta.clear();
            for _ in 0..2 {
                output = context.run_ui(input.clone(), |ui| ui::show(ui, &mut app));
                output.textures_delta.clear();
            }
            for file in &app.workspace.changes {
                assert!(
                    visible_text(&output.shapes, &file.path),
                    "File {} is clipped at {size:?} in {theme:?}",
                    file.path
                );
            }
            assert!(
                visible_text_count(&output.shapes, "Commit") >= 2,
                "Commit control is clipped at {size:?}"
            );
            assert!(
                visible_text(&output.shapes, "Initial commit"),
                "History is clipped at {size:?}"
            );
            app.select_commit(app.workspace.history.commits.last().unwrap().hash.clone());
            app.workspace.history.commit_preview = Some(crate::models::DiffPreview::new(
                "@@ -0,0 +1 @@\n+Read-only commit preview",
            ));
            for _ in 0..3 {
                output = context.run_ui(input.clone(), |ui| ui::show(ui, &mut app));
                output.textures_delta.clear();
            }
            for text in ["Repository history", "Changes", "Read-only commit preview"] {
                assert!(
                    visible_text(&output.shapes, text),
                    "Commit details {text} clipped at {size:?} in {theme:?}"
                );
            }
            assert!(
                app.tasks.worker.is_none(),
                "Rendering history must not run Git commands"
            );
            app.workspace.history.commit_details_open = false;
            app.branches.current_branch = "main".into();
            app.branches.branch_dialog_open = true;
            app.branches.new_branch_name = "feature/new-ui".into();
            for _ in 0..3 {
                output = context.run_ui(input.clone(), |ui| ui::show(ui, &mut app));
                output.textures_delta.clear();
            }
            for text in ["Create branch", "Switch to the new branch", "Create"] {
                assert!(
                    visible_text(&output.shapes, text),
                    "Branch control {text} clipped at {size:?} in {theme:?}"
                );
            }
            assert!(
                app.tasks.worker.is_none(),
                "Rendering branch controls must not run Git commands"
            );
            app.branches.branch_dialog_open = false;
            app.branches.remote_checkout = Some(RemoteCheckoutDialog {
                remote: "refs/remotes/origin/topic".into(),
                mode: 1,
                local: "refs/heads/main".into(),
                new_name: "topic".into(),
            });
            for _ in 0..3 {
                output = context.run_ui(input.clone(), |ui| ui::show(ui, &mut app));
                output.textures_delta.clear();
            }
            for label in [
                "Check out commit",
                "Checkout local branch:",
                "Create local branch:",
                "Checkout",
                "Cancel",
            ] {
                assert!(
                    visible_text(&output.shapes, label),
                    "Remote checkout {label} clipped at {size:?} in {theme:?}"
                );
            }
            app.branches.remote_checkout = None;
            for operation in [
                crate::remotes::Operation::Sync,
                crate::remotes::Operation::Fetch,
                crate::remotes::Operation::Pull,
                crate::remotes::Operation::Push,
            ] {
                app.dialogs.network_dialog = Some(remotes::RemoteDialog {
                    operation,
                    state: Some(crate::remotes::State {
                        remotes: if operation == crate::remotes::Operation::Fetch {
                            vec!["origin".into(), "upstream".into()]
                        } else {
                            vec!["origin".into()]
                        },
                        branch: Some("main".into()),
                        ..Default::default()
                    }),
                    remote: "origin".into(),
                    branch: "main".into(),
                    set_upstream: false,
                    force_with_lease: false,
                    dont_show_again: false,
                    sync_order: Default::default(),
                    pull: Default::default(),
                    depth: Default::default(),
                });
                for _ in 0..3 {
                    output = context.run_ui(input.clone(), |ui| ui::show(ui, &mut app));
                    output.textures_delta.clear();
                }
                let destination_label = if matches!(
                    operation,
                    crate::remotes::Operation::Push | crate::remotes::Operation::Sync
                ) {
                    "Options"
                } else if operation == crate::remotes::Operation::Pull {
                    "Fetch From:"
                } else {
                    "Remote:"
                };
                for label in [destination_label, "Cancel"] {
                    assert!(
                        visible_text(&output.shapes, label),
                        "Remote operation {label} clipped at {size:?} in {theme:?}"
                    );
                }
                if operation == crate::remotes::Operation::Pull {
                    assert!(visible_text(&output.shapes, "Fetch Only"));
                    assert!(visible_text(&output.shapes, "Options"));
                }
                assert!(app.tasks.worker.is_none());
            }
            app.dialogs.network_dialog = None;
            app.manager.settings = Some(crate::repository::Settings::default());
            app.manager.prune_preview = Some("Preview of obsolete metadata".into());
            app.manager.found = vec![("Found repo".into(), "/tmp/found-repo".into(), true)];
            app.manager.worktrees = vec![crate::repository::Worktree {
                path: "/tmp/linked-tree".into(),
                branch: Some("feature".into()),
                main: false,
                locked: false,
                prunable: false,
                bare: false,
            }];
            app.manager.selected_worktree = Some("/tmp/linked-tree".into());
            app.manager.confirm_remove = true;
            for (dialog, button) in [
                (RepositoryDialog::Group, "Add Group"),
                (RepositoryDialog::Clone, "Continue"),
                (RepositoryDialog::Search, "OK"),
                (RepositoryDialog::Worktrees, "Remove Worktree"),
                (RepositoryDialog::Prune, "Prune Obsolete Metadata"),
                (RepositoryDialog::Settings, "OK"),
                (RepositoryDialog::CloseRepository, "Close Repository"),
            ] {
                app.manager.dialog = Some(dialog);
                for _ in 0..3 {
                    output = context.run_ui(input.clone(), |ui| ui::show(ui, &mut app));
                    output.textures_delta.clear();
                }
                assert!(
                    visible_text(&output.shapes, button),
                    "Repository control {button} clipped at {size:?} in {theme:?}"
                );
                assert!(
                    app.tasks.worker.is_none(),
                    "Rendering repository dialogs must not execute Git operations"
                );
            }
            app.manager.dialog = Some(RepositoryDialog::Clone);
            app.manager.clone_branches = vec!["main".into(), "feature".into()];
            app.manager.clone_options.branch = "main".into();
            for (step, label) in [(1, "Check Out Branch:"), (2, "Finish")] {
                app.manager.clone_step = step;
                for _ in 0..3 {
                    output = context.run_ui(input.clone(), |ui| ui::show(ui, &mut app));
                    output.textures_delta.clear();
                }
                assert!(
                    visible_text(&output.shapes, label),
                    "Clone step {step} clipped at {size:?} in {theme:?}"
                );
                assert!(app.tasks.worker.is_none());
            }
        }
    }
}
