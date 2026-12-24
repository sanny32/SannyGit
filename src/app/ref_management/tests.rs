use super::*;
use crate::test_support::SYSTEM_GIT;
use crate::{test_support::TempRepo, theme::ThemeChoice};
use std::time::{Duration, Instant};

fn wait(app: &mut SannyGitApp) {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        app.poll_worker();
        app.load_ref_pending();
        if !app.busy() {
            break;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn opened() -> (TempRepo, SannyGitApp) {
    let repo = TempRepo::new();
    repo.write("file", "base\n");
    git::commit(&SYSTEM_GIT, &repo.0, "Base", git::CommitContents::All).unwrap();
    repo.git(&["branch", "merged"]);
    repo.git(&["tag", "chosen"]);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    let refs = branches::load(&SYSTEM_GIT, &repo.0).unwrap();
    app.branches.branch_head_exists = refs.has_head;
    app.branches.entries = refs.refs;
    app.branches.current = true;
    app.workspace.commit.message = "Keep commit draft".into();
    (repo, app)
}

#[test]
fn unmerged_delete_preview_stays_in_the_dialog_after_the_modal_closes() {
    let (repo, mut app) = opened();
    repo.git(&["switch", "-c", "topic"]);
    repo.write("file", "topic\n");
    repo.git(&["add", "file"]);
    repo.git(&["commit", "-m", "Topic"]);
    repo.git(&["switch", "main"]);
    let head = repo.git(&["rev-parse", "--verify", "HEAD"]);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.branches.entries = branches::load(&SYSTEM_GIT, &repo.0).unwrap().refs;
    app.branches.current = true;
    app.branches.selected_branch = "refs/heads/topic".into();
    app.open_delete_branch();
    wait(&mut app);
    let dialog = app.branches.ref_dialog.as_ref().unwrap();
    assert!(
        dialog.status.contains("not fully merged"),
        "{}",
        dialog.status
    );
    assert_ne!(dialog.status, LOADING_STATUS);
    assert!(dialog.error.is_none());
    let Kind::Delete {
        prepared: Some(preview),
        ..
    } = &dialog.kind
    else {
        panic!("unmerged branch should stay deletable");
    };
    assert!(!preview.merged);
    app.collect_errors();
    assert!(app.workspace.error_dialogs.pending.is_empty());
    app.branches.ref_dialog.as_mut().unwrap().confirmed = true;
    app.run_ref_action();
    wait(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert!(app.branches.ref_dialog.is_none());
    assert!(repo.git(&["branch", "--list", "topic"]).is_empty());
    assert_eq!(repo.git(&["rev-parse", "--verify", "HEAD"]), head);
}

#[test]
fn remote_branch_operations_close_confirmation_when_the_worker_starts() {
    let (repo, mut app) = opened();
    let remote = repo.0.join("origin.git");
    repo.git(&["init", "--bare", remote.to_str().unwrap()]);
    repo.git(&["remote", "add", "origin", remote.to_str().unwrap()]);
    let source = "refs/remotes/origin/topic";
    repo.git(&["update-ref", source, "HEAD"]);
    app.branches.entries = branches::load(&SYSTEM_GIT, &repo.0).unwrap().refs;

    for (action, progress, success) in [
        (
            BranchAction::Push {
                custom: false,
                destination: String::new(),
                force_with_lease: false,
            },
            "Pushing branch…",
            "Remote branch pushed",
        ),
        (
            BranchAction::Delete { also_remote: false },
            "Deleting branch…",
            "Remote branch deleted",
        ),
    ] {
        app.branches.current = true;
        app.open_branch_action(source.into(), action);
        wait(&mut app);
        app.run_ref_action();
        assert!(!app.busy());
        app.branches.ref_dialog.as_mut().unwrap().confirmed = true;
        app.run_ref_action();
        assert!(app.busy());
        assert!(app.branches.ref_dialog.is_none());
        assert_eq!(app.workspace.status, progress);
        wait(&mut app);
        assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
        assert!(app.branches.ref_dialog.is_none());
        assert_eq!(app.workspace.status, success);
    }
}

#[test]
fn delete_tag_waits_for_confirmation_and_keeps_the_commit_draft() {
    let (repo, mut app) = opened();
    app.branches.selected_branch = "refs/tags/chosen".into();
    app.open_delete_tag();
    wait(&mut app);
    app.run_ref_action();
    assert!(!app.busy());
    assert_eq!(repo.git(&["tag", "--list", "chosen"]).trim(), "chosen");
    assert!(matches!(
        app.branches.ref_dialog.as_ref().unwrap().kind,
        Kind::DeleteTag {
            also_remote: false,
            ..
        }
    ));
    app.branches.ref_dialog.as_mut().unwrap().confirmed = true;
    app.run_ref_action();
    wait(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert_eq!(app.workspace.status, "Tag deleted");
    assert!(app.branches.ref_dialog.is_none());
    assert!(repo.git(&["tag", "--list", "chosen"]).is_empty());
    assert_eq!(app.workspace.commit.message, "Keep commit draft");
}

#[test]
fn reset_rejects_a_remote_tracking_ref_that_moved_after_preview() {
    let (repo, _) = opened();
    let reference = "refs/remotes/origin/topic";
    repo.git(&["update-ref", reference, "HEAD"]);
    repo.git(&["commit", "--allow-empty", "-m", "before reset"]);
    let head = repo.git(&["rev-parse", "HEAD"]);
    let prepared = branches::preview_reset(&SYSTEM_GIT, &repo.0, reference).unwrap();
    assert_eq!(prepared.target, repo.git(&["rev-parse", "HEAD^"]).trim());

    repo.git(&["update-ref", reference, "HEAD"]);
    let error = branches::reset_tag(
        &SYSTEM_GIT,
        &repo.0,
        &prepared,
        branches::ResetMode::Clean,
        None,
    )
    .unwrap_err();
    assert!(error.contains("changed"), "{error}");
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), head);
}

#[test]
fn advanced_tag_reset_remembers_the_confirmed_strategy() {
    let (repo, mut app) = opened();
    repo.git(&["commit", "--allow-empty", "-m", "before reset"]);
    repo.write("file", "dirty\n");
    app.open_advanced_ref_reset("refs/tags/chosen".into());
    wait(&mut app);
    let Kind::Reset {
        advanced: Some(options),
        ..
    } = &mut app.branches.ref_dialog.as_mut().unwrap().kind
    else {
        panic!("Expected Reset Advanced");
    };
    assert_eq!(options.strategy, branches::ResetStrategy::Mixed);
    options.strategy = branches::ResetStrategy::Soft;
    app.confirm_tag_reset(branches::ResetMode::Clean);
    assert!(app.busy());
    wait(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert!(app.branches.ref_dialog.is_none());
    assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"dirty\n");

    app.branches.current = true;
    app.open_advanced_ref_reset("refs/tags/chosen".into());
    wait(&mut app);
    let Kind::Reset {
        advanced: Some(options),
        ..
    } = &app.branches.ref_dialog.as_ref().unwrap().kind
    else {
        panic!("Expected Reset Advanced");
    };
    assert_eq!(options.strategy, branches::ResetStrategy::Soft);
}

#[test]
fn tag_reset_waits_for_the_dirty_worktree_decision() {
    let (repo, mut app) = opened();
    repo.git(&["commit", "--allow-empty", "-m", "before reset"]);
    let before = repo.git(&["rev-parse", "HEAD"]);
    repo.write("file", "dirty\n");
    app.open_ref_reset("refs/tags/chosen".into());
    wait(&mut app);
    app.confirm_tag_reset(branches::ResetMode::Discard);
    assert!(!app.busy());
    app.confirm_tag_reset(branches::ResetMode::Clean);
    assert!(!app.busy());
    assert!(matches!(
        app.branches.ref_dialog.as_ref().unwrap().kind,
        Kind::Reset {
            choose_changes: true,
            ..
        }
    ));
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), before);
    assert_eq!(std::fs::read(repo.0.join("file")).unwrap(), b"dirty\n");

    app.confirm_tag_reset(branches::ResetMode::Discard);
    wait(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert!(app.branches.ref_dialog.is_none());
    assert_eq!(app.workspace.status, "Reset complete");
    assert_eq!(
        repo.git(&["rev-parse", "HEAD"]),
        repo.git(&["rev-parse", "refs/tags/chosen"])
    );
    assert_eq!(app.workspace.commit.message, "Keep commit draft");
}

#[test]
fn branch_deletion_needs_confirmation_and_errors_reset_it_without_losing_drafts() {
    let (repo, mut app) = opened();
    app.branches.selected_branch = "refs/heads/merged".into();
    app.open_delete_branch();
    wait(&mut app);
    app.run_ref_action();
    assert!(!app.busy());
    assert!(repo.git(&["branch", "--list", "merged"]).contains("merged"));
    repo.git(&["commit", "--allow-empty", "-m", "External HEAD"]);
    app.branches.ref_dialog.as_mut().unwrap().confirmed = true;
    app.run_ref_action();
    wait(&mut app);
    assert!(app.workspace.error.as_deref().unwrap().contains("changed"));
    assert!(!app.branches.ref_dialog.as_ref().unwrap().confirmed);
    assert_eq!(app.workspace.commit.message, "Keep commit draft");
    app.reload_ref_dialog();
    wait(&mut app);
    app.branches.ref_dialog.as_mut().unwrap().confirmed = true;
    app.run_ref_action();
    wait(&mut app);
    assert!(app.workspace.error.is_none());
    assert!(app.branches.ref_dialog.is_none());
    assert!(repo.git(&["branch", "--list", "merged"]).is_empty());
    assert_eq!(app.workspace.status, "Branch deleted");
    assert_eq!(app.workspace.commit.message, "Keep commit draft");
}

#[test]
fn remote_editor_adds_updates_and_requires_removal_confirmation_while_preserving_failed_input() {
    let (repo, mut app) = opened();
    repo.git(&["remote", "add", "upstream", "https://example.test/upstream"]);
    app.open_remote_manager();
    wait(&mut app);
    if let Kind::Remotes(editor) = &mut app.branches.ref_dialog.as_mut().unwrap().kind {
        editor.select(Some("upstream".into()));
        editor.form = Some(super::RemoteForm::Add);
        editor.name = "origin".into();
        editor.url = "https://example.test/repo.git".into();
    }
    app.change_remote(false);
    assert!(app.busy() && !app.modal_dialog_open());
    wait(&mut app);
    assert!(app.workspace.error.is_none());
    assert!(app.branches.ref_dialog.is_none());
    app.open_remote_manager();
    wait(&mut app);
    if let Kind::Remotes(editor) = &mut app.branches.ref_dialog.as_mut().unwrap().kind {
        editor.select(Some("origin".into()));
        editor.form = Some(super::RemoteForm::Edit);
        editor.url = "https://dummy-token@example.test/repo".into();
    }
    app.change_remote(false);
    wait(&mut app);
    assert!(app.workspace.error.is_some());
    if let Kind::Remotes(editor) = &mut app.branches.ref_dialog.as_mut().unwrap().kind {
        assert!(editor.url.contains("dummy-token"));
        editor.url = "ssh://git@example.test/new.git".into();
    }
    app.change_remote(false);
    wait(&mut app);
    assert!(app.workspace.error.is_none());
    assert!(app.branches.ref_dialog.is_none());
    app.open_remote_manager();
    wait(&mut app);
    if let Kind::Remotes(editor) = &mut app.branches.ref_dialog.as_mut().unwrap().kind {
        editor.select(Some("origin".into()));
    }
    app.change_remote(true);
    assert!(!app.busy());
    assert!(repo.git(&["remote"]).contains("origin"));
    if let Kind::Remotes(editor) = &mut app.branches.ref_dialog.as_mut().unwrap().kind {
        editor.confirm_remove = true;
    }
    app.change_remote(true);
    assert!(app.busy() && !app.modal_dialog_open());
    wait(&mut app);
    assert!(app.workspace.error.is_none());
    assert!(app.branches.ref_dialog.is_none());
    assert_eq!(repo.git(&["remote"]).trim(), "upstream");
    assert_eq!(
        repo.git(&["remote", "get-url", "upstream"]).trim(),
        "https://example.test/upstream"
    );
    assert_eq!(app.workspace.commit.message, "Keep commit draft");
}

#[test]
fn rename_remote_flow_opens_rename_form_updates_config_and_pull_defaults() {
    let (repo, mut app) = opened();
    let bare = repo.0.join("remote.git");
    repo.git(&["init", "--bare", bare.to_str().unwrap()]);
    repo.git(&["remote", "add", "origin", bare.to_str().unwrap()]);
    repo.git(&["push", "-u", "origin", "HEAD"]);
    let repo_path = app.repository_list.repositories[0].path.clone();
    app.manager.preferences.pull_defaults.insert(
        repo_path.clone(),
        crate::repository::PullDefaults {
            remote: "origin".into(),
            update_tags: true,
            prune_tags: false,
            rebase: false,
        },
    );

    app.open_remote_manager_rename();
    wait(&mut app);
    if let Kind::Remotes(editor) = &mut app.branches.ref_dialog.as_mut().unwrap().kind {
        assert_eq!(editor.selected.as_deref(), Some("origin"));
        assert_eq!(
            editor.form,
            Some(crate::app::ref_management::RemoteForm::Rename)
        );
        editor.name = "upstream".into();
    } else {
        panic!("expected Remotes dialog");
    }

    app.change_remote(false);
    assert!(app.busy());
    wait(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert!(app.branches.ref_dialog.is_none());
    assert_eq!(repo.git(&["remote"]).trim(), "upstream");
    assert_eq!(
        app.manager
            .preferences
            .pull_defaults
            .get(&repo_path)
            .map(|d| d.remote.as_str()),
        Some("upstream")
    );
}

#[test]
fn tag_details_keep_other_remote_choices_when_the_default_url_is_unsupported() {
    let (repo, mut app) = opened();
    repo.git(&[
        "remote",
        "add",
        "a-bad",
        "https://dummy-token@example.test/repo",
    ]);
    let remote = repo.0.join("remote.git");
    repo.git(&["init", "--bare", remote.to_str().unwrap()]);
    repo.git(&["remote", "add", "z-good", remote.to_str().unwrap()]);
    app.branches.selected_branch = "refs/tags/chosen".into();
    app.open_push_tag();
    wait(&mut app);
    assert!(app.branches.ref_dialog.as_ref().unwrap().error.is_some());
    if let Kind::Tag { names, remote, .. } = &mut app.branches.ref_dialog.as_mut().unwrap().kind {
        assert_eq!(names.len(), 2);
        *remote = "z-good".into();
    }
    app.reload_ref_dialog();
    wait(&mut app);
    assert!(app.branches.ref_dialog.as_ref().unwrap().error.is_none());
    app.run_ref_action();
    assert!(!app.busy());
    app.branches.ref_dialog.as_mut().unwrap().confirmed = true;
    app.run_ref_action();
    wait(&mut app);
    assert!(app.branches.ref_dialog.is_none());
    assert!(app.workspace.error.is_none());
    assert_eq!(app.workspace.status, "Tag pushed");
    assert!(
        git::text(git::run(&SYSTEM_GIT, &remote, &["tag", "--list"]).unwrap())
            .unwrap()
            .contains("chosen")
    );
    assert_eq!(app.workspace.commit.message, "Keep commit draft");
}

#[test]
fn direct_tag_push_prefers_origin_and_can_use_a_sole_remote() {
    let (repo, mut app) = opened();
    let origin = repo.0.join("origin.git");
    let team = repo.0.join("team.git");
    for (name, path) in [("origin", &origin), ("team", &team)] {
        repo.git(&["init", "--bare", path.to_str().unwrap()]);
        repo.git(&["remote", "add", name, path.to_str().unwrap()]);
    }
    repo.git(&["push", "-u", "team", "HEAD"]);
    repo.git(&["config", "remote.pushDefault", "team"]);
    repo.git(&["tag", "other"]);
    app.branches.selected_branch = "refs/tags/chosen".into();

    app.push_selected_tag();
    assert!(app.busy());
    assert!(app.branches.ref_dialog.is_none());
    wait(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert!(app.branches.ref_dialog.is_none());
    assert_eq!(app.workspace.status, "Tag pushed");
    assert_eq!(
        git::text(
            git::run(
                &SYSTEM_GIT,
                &origin,
                &["for-each-ref", "--format=%(refname)"]
            )
            .unwrap()
        )
        .unwrap()
        .trim(),
        "refs/tags/chosen"
    );
    assert!(git::run(&SYSTEM_GIT, &team, &["tag", "--list"])
        .unwrap()
        .is_empty());

    repo.git(&["remote", "remove", "origin"]);
    app.branches.current = true;
    app.push_selected_tag();
    wait(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert!(app.branches.ref_dialog.is_none());
    assert_eq!(
        git::text(git::run(&SYSTEM_GIT, &team, &["tag", "--list"]).unwrap())
            .unwrap()
            .trim(),
        "chosen"
    );
    assert_eq!(app.workspace.commit.message, "Keep commit draft");
}

#[test]
fn direct_tag_push_requests_configuration_or_remote_choice_when_needed() {
    let (repo, mut app) = opened();
    app.branches.selected_branch = "refs/tags/chosen".into();
    app.push_selected_tag();
    wait(&mut app);
    assert!(matches!(
        app.branches.ref_dialog.as_ref().unwrap().kind,
        Kind::AddTagRemote
    ));
    app.branches.ref_dialog = None;

    let remote = repo.0.join("team.git");
    repo.git(&["init", "--bare", remote.to_str().unwrap()]);
    repo.git(&["remote", "add", "team", remote.to_str().unwrap()]);
    repo.git(&["remote", "add", "archive", remote.to_str().unwrap()]);
    repo.git(&["push", "-u", "team", "HEAD"]);
    app.branches.current = true;
    app.push_selected_tag();
    wait(&mut app);
    let dialog = app.branches.ref_dialog.as_ref().unwrap();
    let Kind::Tag {
        remote: selected,
        prepared,
        ..
    } = &dialog.kind
    else {
        panic!("Expected the tag destination dialog");
    };
    assert_eq!(selected, "team");
    assert_eq!(prepared.as_ref().unwrap().full_name, "refs/tags/chosen");
    assert!(!dialog.confirmed);
    assert!(git::run(&SYSTEM_GIT, &remote, &["tag", "--list"])
        .unwrap()
        .is_empty());
}

#[test]
fn add_tag_and_push_sends_only_the_new_tag_to_the_upstream_remote() {
    let (repo, mut app) = opened();
    let remote = repo.0.join("remote.git");
    repo.git(&["init", "--bare", remote.to_str().unwrap()]);
    repo.git(&["remote", "add", "origin", "https://example.test/repo"]);
    repo.git(&["remote", "add", "team", remote.to_str().unwrap()]);
    repo.git(&["push", "-u", "team", "HEAD"]);
    app.branches.tag_dialog_open = true;
    app.branches.new_tag_name = "release".into();
    app.branches.new_tag_message = "Release notes".into();
    app.create_tag(true);
    assert!(!app.branches.tag_dialog_open);
    assert!(app.busy());
    wait(&mut app);
    assert!(app.workspace.error.is_none());
    assert_eq!(
        repo.git(&["cat-file", "-t", "refs/tags/release"]).trim(),
        "tag"
    );
    let remote_tags =
        || git::text(git::run(&SYSTEM_GIT, &remote, &["tag", "--list"]).unwrap()).unwrap();
    assert!(app.branches.ref_dialog.is_none());
    assert_eq!(remote_tags().trim(), "release");
}

#[test]
fn add_tag_and_push_requires_an_upstream_or_origin() {
    let (repo, mut app) = opened();
    let remote = repo.0.join("remote.git");
    repo.git(&["init", "--bare", remote.to_str().unwrap()]);
    repo.git(&["remote", "add", "team", remote.to_str().unwrap()]);
    app.branches.tag_dialog_open = true;
    app.branches.new_tag_name = "release".into();
    app.create_tag(true);
    wait(&mut app);
    assert!(app
        .workspace
        .error
        .as_deref()
        .unwrap()
        .contains("Configure an upstream"));
    assert!(!app.branches.tag_dialog_open);
    assert_eq!(app.branches.new_tag_name, "release");
    assert!(repo.git(&["tag", "--list", "release"]).is_empty());
    assert!(
        git::text(git::run(&SYSTEM_GIT, &remote, &["tag", "--list"]).unwrap())
            .unwrap()
            .is_empty()
    );
}

#[test]
fn closed_dialogs_and_other_repositories_ignore_late_details_and_actions() {
    let (repo, mut app) = opened();
    app.open_remote_manager();
    wait(&mut app);
    app.repository_list.selected_repository = usize::MAX;
    if let Kind::Remotes(editor) = &mut app.branches.ref_dialog.as_mut().unwrap().kind {
        editor.name = "unsafe".into();
        editor.url = "https://example.test/repo".into();
    }
    app.change_remote(false);
    assert!(!app.busy());
    assert!(repo.git(&["remote"]).is_empty());
    app.apply_ref_details(
        "/another-repository".into(),
        ResultMessage::Remotes(Err("Late error".into())),
    );
    assert!(app.branches.ref_dialog.as_ref().unwrap().error.is_none());
    let root = app.branches.ref_dialog.as_ref().unwrap().root.clone();
    app.branches.ref_dialog = None;
    app.apply_ref_details(root, ResultMessage::Remotes(Err("Late error".into())));
    assert!(app.branches.ref_dialog.is_none());
}

#[test]
fn reset_opens_for_a_commit_id_and_ignores_other_text() {
    let (repo, mut app) = opened();
    let first = repo
        .git(&["rev-parse", "--verify", "HEAD"])
        .trim()
        .to_owned();
    repo.write("file", "next\n");
    git::commit(&SYSTEM_GIT, &repo.0, "Next", git::CommitContents::All).unwrap();
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.branches.current = true;
    app.branches.branch_head_exists = true;
    app.open_commit_reset("HEAD".into());
    assert!(app.branches.ref_dialog.is_none() && !app.busy());
    app.open_commit_reset(first.clone());
    wait(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    let Kind::Reset {
        source,
        prepared,
        advanced,
        ..
    } = &app.branches.ref_dialog.as_ref().unwrap().kind
    else {
        panic!("Expected Reset");
    };
    assert_eq!(source, &first);
    assert!(advanced.is_none());
    assert_eq!(prepared.as_ref().unwrap().target, first);
    assert_eq!(
        repo.git(&["rev-parse", "--verify", "HEAD"]).trim(),
        app.branches.head_commit
    );
}

#[test]
fn open_remote_manager_selected_auto_selects_origin() {
    let (repo, mut app) = opened();
    let alpha = repo.0.join("alpha.git");
    let origin = repo.0.join("origin.git");
    repo.git(&["init", "--bare", alpha.to_str().unwrap()]);
    repo.git(&["init", "--bare", origin.to_str().unwrap()]);
    repo.git(&["remote", "add", "alpha", alpha.to_str().unwrap()]);
    repo.git(&["remote", "add", "origin", origin.to_str().unwrap()]);

    app.open_remote_manager_selected();
    wait(&mut app);
    let Kind::Remotes(editor) = &app.branches.ref_dialog.as_ref().unwrap().kind else {
        panic!("Expected Remotes dialog");
    };
    assert_eq!(editor.selected.as_deref(), Some("origin"));
    assert_eq!(editor.name, "origin");
    assert!(!editor.select_first);
}

#[test]
fn open_push_to_routes_selected_tag_to_tag_push() {
    let (repo, mut app) = opened();
    let origin = repo.0.join("origin.git");
    repo.git(&["init", "--bare", origin.to_str().unwrap()]);
    repo.git(&["remote", "add", "origin", origin.to_str().unwrap()]);
    app.branches.selected_branch = "refs/tags/chosen".into();

    assert!(app.can_push_to());
    app.open_push_to();
    wait(&mut app);
    assert!(matches!(
        app.branches.ref_dialog.as_ref().map(|d| &d.kind),
        Some(Kind::Tag { source, remote, .. })
            if source == "refs/tags/chosen" && remote == "origin"
    ));
}

#[test]
fn undo_last_commit_runs_from_local_menu_and_preserves_the_draft() {
    use crate::menu::MenuAction::UndoLastCommit;

    let (repo, mut app) = opened();
    let parent = repo.git(&["rev-parse", "HEAD"]);
    repo.write("file", "next\n");
    repo.git(&["commit", "-am", "Second"]);
    app.apply_snapshot(git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.branches.current = true;
    let context = eframe::egui::Context::default();
    assert!(app.menu_action_enabled(UndoLastCommit));
    app.handle_menu_action(UndoLastCommit, &context);
    wait(&mut app);
    let dialog = app.branches.ref_dialog.as_ref().unwrap();
    let Kind::UndoLastCommit {
        prepared: Some(preview),
    } = &dialog.kind
    else {
        panic!("Expected an Undo Last Commit preview");
    };
    assert_eq!(preview.target, parent.trim());
    assert_eq!(repo.git(&["rev-parse", "HEAD"]).trim(), preview.head);
    app.confirm_undo_last_commit(branches::UndoRetention::Staged);
    assert!(app.branches.ref_dialog.is_none());
    wait(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert_eq!(app.branches.head_commit, parent.trim());
    assert_eq!(app.workspace.status, "Last commit undone");
    assert_eq!(app.workspace.commit.message, "Keep commit draft");
    assert_eq!(repo.git(&["diff", "--cached", "--name-only"]), "file\n");
}
