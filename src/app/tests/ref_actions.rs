use super::*;

#[test]
fn history_errors_retain_rows_and_late_commit_previews_are_discarded() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.workspace.history.commits = crate::mock_data::commits();
    app.set_view_current(true);
    let selected = app.workspace.history.commits[0].hash.clone();
    app.select_commit(selected.clone());
    let path = app.repository_list.repositories[0].path.clone();
    let count = app.workspace.history.commits.len();
    let preview_path = app.repository_list.repositories[0].path.clone();
    let preview_generation = app.workspace.history.commit_preview_generation;
    app.workspace.history.selected_commit_file = Some("root".into());
    deliver(
        &mut app,
        WorkerResult::History {
            path: "other-repository".into(),
            all: false,
            generation: 0,
            append: false,
            result: Err("Late history result".into()),
        },
    );
    assert_eq!(app.workspace.history.commits.len(), count);
    deliver(
        &mut app,
        WorkerResult::History {
            path,
            all: false,
            generation: 0,
            append: false,
            result: Err("Cannot read history".into()),
        },
    );
    assert_eq!(app.workspace.history.commits.len(), count);
    assert!(app.workspace.history.history_error.is_some());
    assert!(app.view_is_current());
    deliver(
        &mut app,
        WorkerResult::CommitPatch {
            path: preview_path.clone(),
            file: "root".into(),
            generation: preview_generation,
            hash: "old selection".into(),
            result: Err("Stale preview".into()),
        },
    );
    assert!(app.workspace.history.commit_preview_error.is_none());
    assert!(app.workspace.history.commit_preview.is_none());
    deliver(
        &mut app,
        WorkerResult::CommitPatch {
            path: preview_path.clone(),
            file: "root".into(),
            generation: preview_generation,
            hash: selected,
            result: Ok(crate::models::DiffPreview::new(
                "@@ -0,0 +1 @@\n+commit preview",
            )),
        },
    );
    assert_eq!(
        app.workspace.history.commit_preview.as_ref().unwrap().added,
        1
    );
}
#[test]
fn rename_requires_fresh_local_target_and_retains_draft_on_failure() {
    use crate::menu::MenuAction;
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.branches.entries = crate::mock_data::refs();
    app.branches.selected_branch = "refs/heads/develop".into();
    app.set_view_current(true);
    assert!(!app.menu_action_enabled(MenuAction::RenameBranch));
    app.branches.current = true;
    assert!(app.menu_action_enabled(MenuAction::RenameBranch));
    app.open_rename_branch();
    assert!(app.rename_branch_blocker().is_some()); // unchanged name
    app.branches.rename_branch_dialog.as_mut().unwrap().name = "renamed".into();
    app.workspace.changes = crate::mock_data::changes();
    assert!(app.rename_branch_blocker().is_none()); // dirty files are allowed
    app.branches.selected_branch = "refs/tags/v1.0.0".into();
    assert!(!app.menu_action_enabled(MenuAction::RenameBranch));
    assert!(app.rename_branch_blocker().is_none()); // dialog keeps its source
    deliver(
        &mut app,
        WorkerResult::Operation {
            committed: false,
            kind: OperationKind::BranchRenamed,
            outcome: Err("Cannot rename".into()),
            snapshot: Err("Refresh failed".into()),
        },
    );
    assert_eq!(
        app.branches.rename_branch_dialog.as_ref().unwrap().name,
        "renamed"
    );
    assert!(app.rename_branch_blocker().is_some());
    deliver(
        &mut app,
        WorkerResult::Operation {
            committed: false,
            kind: OperationKind::BranchRenamed,
            outcome: Ok(()),
            snapshot: Err("Refresh failed".into()),
        },
    );
    assert!(app.branches.rename_branch_dialog.is_none());
    assert_eq!(app.branches.selected_branch, "refs/heads/renamed");
}
#[test]
fn tag_creation_requires_fresh_state_and_keeps_draft_on_failure() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.branches.new_tag_name = "release/new".into();
    app.branches.new_tag_message = "Release details".into();
    app.branches.tag_dialog_open = true;
    app.set_view_current(true);
    assert!(app.create_tag_blocker().is_some());
    app.branches.current = true;
    assert!(app.create_tag_blocker().is_some());
    app.branches.branch_head_exists = true;
    app.workspace.changes = crate::mock_data::changes();
    assert!(app.create_tag_blocker().is_none());
    deliver(
        &mut app,
        WorkerResult::Operation {
            committed: false,
            kind: OperationKind::TagCreated,
            outcome: Err("Tag exists".into()),
            snapshot: Err("Refresh failed".into()),
        },
    );
    assert!(app.branches.tag_dialog_open);
    assert_eq!(app.branches.new_tag_name, "release/new");
    assert_eq!(app.branches.new_tag_message, "Release details");
    assert!(app.create_tag_blocker().is_some());
    deliver(
        &mut app,
        WorkerResult::Operation {
            committed: false,
            kind: OperationKind::TagCreated,
            outcome: Ok(()),
            snapshot: Err("Refresh failed".into()),
        },
    );
    assert!(!app.branches.tag_dialog_open);
    assert!(app.branches.new_tag_name.is_empty());
    assert!(app.branches.new_tag_message.is_empty());
    assert_eq!(app.branches.selected_branch, "refs/tags/release/new");
}
#[test]
fn branch_actions_require_fresh_refs_and_allow_local_changes() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.branches.entries = crate::mock_data::refs();
    app.branches.selected_branch = "refs/heads/develop".into();
    app.set_view_current(true);
    app.branches.branch_head_exists = true;
    app.branches.new_branch_name = "feature/new".into();
    assert!(app.switch_branch_blocker().is_some());
    app.branches.current = true;
    assert!(app.switch_branch_blocker().is_none());
    assert!(app.create_branch_blocker().is_none());
    app.workspace.changes = crate::mock_data::changes();
    assert!(app.switch_branch_blocker().is_none());
    assert!(app.create_branch_blocker().is_none());
    assert!(app.branches.switch_to_new_branch);
    app.branches.branch_head_exists = false;
    assert!(app
        .create_branch_blocker()
        .unwrap()
        .contains("first commit"));
    app.workspace.changes.clear();
    app.branches.selected_branch = "refs/tags/v1.0.0".into();
    assert!(app.switch_branch_blocker().is_none());
}
#[test]
fn remote_checkout_uses_current_tracking_branch_or_shows_choices() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.branches.entries = crate::mock_data::refs();
    app.set_view_current(true);
    app.branches.current = true;
    let remote = app
        .branches
        .entries
        .iter()
        .find(|r| r.kind == crate::models::RefKind::Remote)
        .unwrap();
    let remote_name = remote.name.clone();
    app.branches.selected_branch = remote.full_name.clone();
    let local = app
        .branches
        .entries
        .iter_mut()
        .find(|r| r.kind == crate::models::RefKind::Local)
        .unwrap();
    local.upstream = Some(remote_name);
    local.current = true;
    let local_ref = local.full_name.clone();
    app.switch_branch();
    assert_eq!(app.branches.selected_branch, local_ref);
    assert!(app.branches.remote_checkout.is_none() && !app.busy());
    app.branches.selected_branch = "refs/remotes/origin/new-topic".into();
    app.branches.entries.push(crate::models::BranchRef {
        created_unix: 0,
        full_name: app.branches.selected_branch.clone(),
        tag_subject: None,
        name: "origin/new-topic".into(),
        hash: "a".repeat(40),
        upstream: None,
        upstream_remote: None,
        upstream_delta: None,
        upstream_gone: false,
        worktree_path: None,
        kind: crate::models::RefKind::Remote,
        current: false,
    });
    app.switch_branch();
    let dialog = app.branches.remote_checkout.as_ref().unwrap();
    assert_eq!(dialog.new_name, "new-topic");
    assert_eq!(dialog.mode, 1);
    assert!(!app.busy());
}
#[test]
fn branch_reload_keeps_controls_and_loaded_content_stable() {
    use crate::test_support::TempRepo;
    use std::time::{Duration, Instant};

    let repo = TempRepo::new();
    repo.write("file", "base\n");
    repo.git(&["add", "file"]);
    repo.git(&["commit", "-m", "base"]);
    repo.write("file", "changed\n");
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for style in [InterfaceStyle::Classic, InterfaceStyle::Modern] {
            for size in [Vec2::new(1100.0, 700.0), Vec2::new(1536.0, 1024.0)] {
                let mut app = SannyGitApp::with_theme(theme);
                app.settings.interface_style = style;
                app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
                app.workspace.history.history_pending = false;
                app.workspace.history.history_loading = false;
                app.branches.pending = false;
                app.branches.loading = false;
                app.branches.current = true;
                let refs = crate::branches::load(&SYSTEM_GIT, &repo.0).unwrap();
                app.branches.branch_head_exists = refs.has_head;
                app.branches.entries = refs.refs;
                app.workspace.loaded_diff = Some(app.workspace.selection.active);
                app.workspace.diff_preview = Some(crate::models::DiffPreview::new("+changed"));
                app.workspace.commit.message = "Keep this draft".into();
                let preview = app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr();
                let history_generation = app.workspace.history.history_session.generation;
                let ctx = egui::Context::default();
                crate::theme::install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                theme.apply_style(&ctx, style);
                let mut render = || {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| crate::ui::show(ui, &mut app),
                    );
                    output.textures_delta.clear();
                    output.shapes
                };
                render();
                let before = render();
                // Capture the same labels, positions and colors through the real read.
                let labels = |shapes: &[ClippedShape]| {
                    shapes
                        .iter()
                        .filter_map(|shape| match &shape.shape {
                            egui::Shape::Text(text) => {
                                Some((text.galley.job.text.clone(), text.pos, text.fallback_color))
                            }
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                };
                let before = labels(&before);
                app.reload_refs();
                app.load_refs();
                assert!(app.branches.worker.is_some());
                let deadline = Instant::now() + Duration::from_secs(10);
                loop {
                    assert!(!app.busy());
                    assert!(app.view_is_current() && app.branches.current);
                    assert!(
                        !app.workspace.history.history_pending
                            && !app.workspace.history.history_loading
                    );
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| crate::ui::show(ui, &mut app),
                    );
                    assert_eq!(labels(&output.shapes), before);
                    output.textures_delta.clear();
                    if app.branches.worker.is_none() {
                        break;
                    }
                    assert!(Instant::now() < deadline, "Ref reload timed out");
                    app.poll_refs();
                    std::thread::sleep(Duration::from_millis(10));
                }
                assert!(!app.branches.loading && !app.branches.pending);
                assert_eq!(app.workspace.commit.message, "Keep this draft");
                assert_eq!(
                    app.workspace.diff_preview.as_ref().unwrap().lines.as_ptr(),
                    preview
                );
                assert_eq!(
                    app.workspace.history.history_session.generation,
                    history_generation
                );
            }
        }
    }
}
#[test]
fn branch_load_errors_keep_rows_but_disable_branch_actions() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.repository_list.repositories = crate::mock_data::repositories();
    app.repository_list.selected_repository = 0;
    app.branches.entries = crate::mock_data::refs();
    app.set_view_current(true);
    app.branches.current = true;
    let count = app.branches.entries.len();
    deliver(
        &mut app,
        WorkerResult::Refs {
            path: "other repo".into(),
            result: Ok(crate::models::RefSnapshot {
                refs: Vec::new(),
                stashes: Vec::new(),
                has_head: false,
            }),
        },
    );
    assert_eq!(app.branches.entries.len(), count);
    assert!(app.branches.current);
    let path = app.repository_list.repositories[0].path.clone();
    deliver(
        &mut app,
        WorkerResult::Refs {
            path,
            result: Err("Cannot read refs".into()),
        },
    );
    assert_eq!(app.branches.entries.len(), count);
    assert!(app.view_is_current());
    assert!(!app.branches.current);
    assert!(app.branches.error.is_some());
    assert!(app.switch_branch_blocker().is_some());
    assert!(app.create_branch_blocker().is_some());
}
#[test]
fn adding_tags_closes_the_form_and_shows_progress_in_the_status_bar() {
    let repo = crate::test_support::TempRepo::new();
    let remote = crate::test_support::TempRepo::new();
    repo.git(&["commit", "--allow-empty", "-m", "Initial commit"]);
    repo.git(&["remote", "add", "origin", remote.0.to_str().unwrap()]);

    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [Vec2::new(1100.0, 700.0), Vec2::new(1536.0, 1024.0)] {
            for push in [false, true] {
                let mut app = SannyGitApp::with_theme(theme);
                app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
                app.branches.current = true;
                app.branches.branch_head_exists = true;
                app.branches.tag_dialog_open = true;
                let name = format!("release-{theme:?}-{}-{push}", size.x);
                app.branches.new_tag_name = name.clone();

                app.create_tag(push);
                assert!(app.busy());
                assert!(!app.modal_dialog_open());
                assert_eq!(app.manager.cancel.is_some(), push);
                let progress = if push {
                    "Creating and pushing tag…"
                } else {
                    "Creating tag…"
                };

                let ctx = egui::Context::default();
                theme.apply(&ctx);
                for frame in 0..4 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| ui::show(ui, &mut app),
                    );
                    output.textures_delta.clear();
                    if frame == 3 {
                        assert!(!visible_text(&output.shapes, "Repository operation"));
                        assert!(!visible_text(&output.shapes, "Cancel operation"));
                        assert_eq!(
                            visible_text_count(&output.shapes, &crate::i18n::tr_msg(progress),),
                            1,
                            "Tag progress should appear exactly once"
                        );
                        assert!(
                            output.shapes.iter().any(|shape| {
                                matches!(&shape.shape, egui::Shape::Text(text)
                                    if text.galley.job.text == progress
                                        && text.pos.y >= size.y - 26.0)
                            }),
                            "Tag progress should appear in the status bar"
                        );
                    }
                }

                let result = app
                    .tasks
                    .worker
                    .as_ref()
                    .unwrap()
                    .recv_timeout(std::time::Duration::from_secs(30))
                    .unwrap();
                deliver(&mut app, result);
                assert!(!app.workspace.background_progress_only);
                assert!(!app.modal_dialog_open());
                assert_eq!(repo.git(&["tag", "--list", &name]).trim(), name);
                assert_eq!(!remote.git(&["tag", "--list", &name]).is_empty(), push);
            }
        }
    }
}
