use super::*;
use crate::test_support::SYSTEM_GIT;

fn wait(app: &mut SannyGitApp) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while app.busy() {
        app.poll_worker();
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn rebase_dialog_loads_without_writes_keeps_failed_selection_and_closes_after_success() {
    let repo = crate::test_support::TempRepo::new();
    repo.write("base", "base\n");
    crate::git::commit(
        &SYSTEM_GIT,
        &repo.0,
        "base",
        crate::git::CommitContents::All,
    )
    .unwrap();
    repo.git(&["checkout", "-b", "target"]);
    repo.write("target", "target\n");
    crate::git::commit(
        &SYSTEM_GIT,
        &repo.0,
        "target",
        crate::git::CommitContents::All,
    )
    .unwrap();
    let target = merge::head(&SYSTEM_GIT, &repo.0).unwrap();
    repo.git(&["checkout", "main"]);
    repo.write("local", "local\n");
    crate::git::commit(
        &SYSTEM_GIT,
        &repo.0,
        "local",
        crate::git::CommitContents::All,
    )
    .unwrap();
    let before = merge::head(&SYSTEM_GIT, &repo.0).unwrap();
    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    app.apply_snapshot(crate::git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.branches.current = true;
    app.branches.branch_head_exists = true;
    assert!(app.menu_action_enabled(crate::menu::MenuAction::Rebase));
    app.open_rebase();
    wait(&mut app);
    let dialog = app.dialogs.merge_dialog.as_mut().unwrap();
    assert_eq!(dialog.operation, Operation::Rebase);
    assert!(dialog.include_head && dialog.shown.contains("refs/heads/main"));
    assert_eq!(dialog.snapshot.as_ref().unwrap().head, before);
    assert_eq!(merge::head(&SYSTEM_GIT, &repo.0).unwrap(), before);
    dialog.selected = Some(target.clone());
    repo.write("untracked", "keep\n");
    app.submit_rebase();
    wait(&mut app);
    assert!(app
        .workspace
        .error
        .as_ref()
        .unwrap()
        .contains("local changes"));
    assert_eq!(
        app.dialogs.merge_dialog.as_ref().unwrap().selected.as_ref(),
        Some(&target)
    );
    assert_eq!(merge::head(&SYSTEM_GIT, &repo.0).unwrap(), before);
    // The failed operation preserved the new file; remove our fixture file
    // to retry the same reviewed selection with a clean working tree.
    std::fs::remove_file(repo.0.join("untracked")).unwrap();
    app.workspace.error = None;
    app.submit_rebase();
    wait(&mut app);
    assert!(app.workspace.error.is_none());
    assert!(app.dialogs.merge_dialog.is_none());
    assert_eq!(app.workspace.status, "Rebase complete");
    assert_eq!(
        repo.git(&["show", "-s", "--format=%P", "HEAD"]).trim(),
        target
    );
}

#[test]
fn tag_merge_reviews_the_tag_commit_and_keeps_it_pinned() {
    let repo = crate::test_support::TempRepo::new();
    repo.write("base", "base\n");
    crate::git::commit(
        &SYSTEM_GIT,
        &repo.0,
        "base",
        crate::git::CommitContents::All,
    )
    .unwrap();
    let before = merge::head(&SYSTEM_GIT, &repo.0).unwrap();
    repo.git(&["checkout", "-b", "feature"]);
    repo.write("feature", "feature\n");
    crate::git::commit(
        &SYSTEM_GIT,
        &repo.0,
        "feature",
        crate::git::CommitContents::All,
    )
    .unwrap();
    let target = merge::head(&SYSTEM_GIT, &repo.0).unwrap();
    repo.git(&["tag", "lightweight"]);
    repo.git(&["tag", "-a", "-m", "Release", "annotated"]);
    repo.git(&["checkout", "main"]);
    repo.git(&["branch", "-D", "feature"]);

    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    app.apply_snapshot(crate::git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.branches.current = true;
    app.branches.branch_head_exists = true;
    for name in ["lightweight", "annotated"] {
        app.open_merge_tag(format!("refs/tags/{name}"));
        wait(&mut app);
        assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
        let dialog = app.dialogs.merge_dialog.as_ref().unwrap();
        let tag = dialog.snapshot.as_ref().unwrap().tag.as_ref().unwrap();
        assert_eq!(tag.commit, target);
        assert!(tag.fast_forward);
        assert!(!tag.already_merged);
        assert_eq!(merge::head(&SYSTEM_GIT, &repo.0).unwrap(), before);
    }

    repo.git(&["tag", "-f", "annotated", &before]);
    app.submit_merge(merge::Mode::Commit);
    wait(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert_eq!(
        repo.git(&["show", "-s", "--format=%P", "HEAD"]).trim(),
        format!("{before} {target}")
    );
}

#[test]
fn tag_fast_forward_only_moves_head_to_the_reviewed_commit() {
    let repo = crate::test_support::TempRepo::new();
    repo.git(&["commit", "--allow-empty", "-m", "base"]);
    let before = merge::head(&SYSTEM_GIT, &repo.0).unwrap();
    repo.git(&["checkout", "-b", "feature"]);
    repo.write("feature", "feature\n");
    repo.git(&["add", "feature"]);
    repo.git(&["commit", "-m", "feature"]);
    repo.git(&["tag", "-a", "-m", "Release", "release"]);
    let target = merge::head(&SYSTEM_GIT, &repo.0).unwrap();
    repo.git(&["checkout", "main"]);
    repo.write("untracked", "keep\n");

    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    app.apply_snapshot(crate::git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.branches.current = true;
    app.branches.branch_head_exists = true;
    app.open_fast_forward("refs/tags/release".into());
    wait(&mut app);
    let dialog = app.dialogs.merge_dialog.as_ref().unwrap();
    assert!(dialog.fast_forward_only);
    assert!(
        dialog
            .snapshot
            .as_ref()
            .unwrap()
            .tag
            .as_ref()
            .unwrap()
            .fast_forward
    );
    for mode in [merge::Mode::Commit, merge::Mode::WorkingTree] {
        app.submit_merge(mode);
        assert!(!app.busy());
        assert_eq!(merge::head(&SYSTEM_GIT, &repo.0).unwrap(), before);
    }
    app.submit_merge(merge::Mode::FastForward);
    assert!(app.dialogs.merge_dialog.is_none());
    wait(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert_eq!(merge::head(&SYSTEM_GIT, &repo.0).unwrap(), target);
    assert_eq!(repo.git(&["branch", "--show-current"]).trim(), "main");
    assert_eq!(std::fs::read(repo.0.join("untracked")).unwrap(), b"keep\n");
}

#[test]
fn merge_opens_with_other_branches_visible_and_executes_both_modes() {
    for mode in [merge::Mode::Commit, merge::Mode::WorkingTree] {
        let repo = crate::test_support::TempRepo::new();
        repo.write("base", "base\n");
        crate::git::commit(
            &SYSTEM_GIT,
            &repo.0,
            "base",
            crate::git::CommitContents::All,
        )
        .unwrap();
        let before = merge::head(&SYSTEM_GIT, &repo.0).unwrap();
        repo.git(&["checkout", "-b", "feature"]);
        repo.write("feature", "feature\n");
        crate::git::commit(
            &SYSTEM_GIT,
            &repo.0,
            "feature",
            crate::git::CommitContents::All,
        )
        .unwrap();
        let target = merge::head(&SYSTEM_GIT, &repo.0).unwrap();
        repo.git(&["checkout", "main"]);
        repo.git(&["update-ref", "refs/remotes/origin/dev", &target]);

        let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
        app.apply_snapshot(crate::git::load(&SYSTEM_GIT, &repo.0).unwrap());
        app.branches.current = true;
        app.branches.branch_head_exists = true;
        app.branches.selected_branch = "refs/remotes/origin/dev".into();
        app.open_merge();
        wait(&mut app);
        let dialog = app.dialogs.merge_dialog.as_ref().unwrap();
        assert!(dialog.visible().contains(&target));
        assert_eq!(dialog.selected.as_ref(), Some(&target));
        assert_eq!(merge::head(&SYSTEM_GIT, &repo.0).unwrap(), before);
        app.submit_merge(mode);
        wait(&mut app);

        assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
        assert!(app.dialogs.merge_dialog.is_none());
        match mode {
            merge::Mode::Commit => {
                assert_eq!(
                    repo.git(&["show", "-s", "--format=%P", "HEAD"]).trim(),
                    format!("{before} {target}")
                );
                assert_eq!(
                    repo.git(&["show", "-s", "--format=%B", "HEAD"]).trim(),
                    "Merge remote-tracking branch 'origin/dev'"
                );
            }
            merge::Mode::WorkingTree => {
                assert_eq!(
                    app.workspace.commit.message,
                    "Merge remote-tracking branch 'origin/dev'"
                );
                assert_eq!(merge::head(&SYSTEM_GIT, &repo.0).unwrap(), before);
                assert!(app
                    .workspace
                    .changes
                    .iter()
                    .any(|file| file.path == "feature" && file.staged));
            }
            merge::Mode::FastForward => unreachable!(),
            merge::Mode::Squash => {
                assert_eq!(merge::head(&SYSTEM_GIT, &repo.0).unwrap(), before);
                assert!(app
                    .workspace
                    .changes
                    .iter()
                    .any(|file| file.path == "feature" && file.staged));
            }
        }
    }
}

#[test]
fn conflicted_merge_can_discard_remove_and_commit_from_the_working_tree() {
    let repo = crate::test_support::TempRepo::new();
    for path in ["discard", "remove", "edit"] {
        repo.write(path, "base\n");
    }
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "base"]);
    repo.git(&["checkout", "-b", "feature"]);
    for path in ["discard", "remove", "edit", "clean"] {
        repo.write(path, "theirs\n");
    }
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "theirs"]);
    let target = merge::head(&SYSTEM_GIT, &repo.0).unwrap();
    repo.git(&["checkout", "main"]);
    for path in ["discard", "remove", "edit"] {
        repo.write(path, "ours\n");
    }
    repo.git(&["commit", "-am", "ours"]);
    let before = merge::head(&SYSTEM_GIT, &repo.0).unwrap();

    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    app.apply_snapshot(crate::git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.branches.current = true;
    app.branches.branch_head_exists = true;
    app.open_merge();
    wait(&mut app);
    app.dialogs.merge_dialog.as_mut().unwrap().selected = Some(target.clone());
    app.submit_merge(merge::Mode::WorkingTree);
    wait(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert!(app.dialogs.merge_dialog.is_none() && app.workspace.merging);
    let message = "Merge branch 'feature'";
    let draft = format!("{message}\n\n# Conflicts:\n#\tdiscard\n#\tedit\n#\tremove");
    assert_eq!(app.workspace.commit.message, draft);
    assert!(app
        .workspace
        .changes
        .iter()
        .any(|file| file.path == "clean" && file.staged));
    assert_eq!(merge::head(&SYSTEM_GIT, &repo.0).unwrap(), before);

    for (path, remove) in [("discard", false), ("remove", true)] {
        app.workspace.selection.paths.clear();
        app.workspace.selection.active = app
            .workspace
            .changes
            .iter()
            .position(|file| file.path == path)
            .unwrap();
        if remove {
            app.open_remove();
        } else {
            app.open_discard();
        }
        wait(&mut app);
        let dialog = app.dialogs.discard_dialog.as_mut().unwrap();
        assert!(dialog.prepared.is_some(), "{:?}", dialog.error);
        dialog.confirmed = true;
        app.confirm_discard();
        wait(&mut app);
        assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
        assert!(app.dialogs.discard_dialog.is_none());
    }
    assert_eq!(
        std::fs::read_to_string(repo.0.join("discard")).unwrap(),
        "ours\n"
    );
    assert!(!repo.0.join("remove").exists());
    repo.write("edit", "resolved\n");
    app.workspace.commit.message.push_str("\n\nResolved merge");
    app.workspace.selection.paths.clear();
    app.workspace.selection.active = app
        .workspace
        .changes
        .iter()
        .position(|file| file.path == "edit")
        .unwrap();
    app.set_selected_staged(true);
    wait(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert_eq!(
        app.workspace.commit.message,
        format!("{draft}\n\nResolved merge")
    );
    app.create_commit();
    wait(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert!(!app.workspace.merging);
    assert_eq!(
        repo.git(&["show", "-s", "--format=%B", "HEAD"]).trim(),
        format!("{message}\n\nResolved merge")
    );
    assert_eq!(
        repo.git(&["show", "-s", "--format=%P", "HEAD"]).trim(),
        format!("{before} {target}")
    );
}

#[test]
fn abort_merge_restores_the_working_tree_after_confirmation() {
    let repo = crate::test_support::TempRepo::new();
    repo.write("base", "base\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "base"]);
    let before = merge::head(&SYSTEM_GIT, &repo.0).unwrap();
    repo.git(&["checkout", "-b", "feature"]);
    repo.write("feature", "feature\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "feature"]);
    repo.git(&["checkout", "main"]);
    repo.git(&["merge", "--no-ff", "--no-commit", "feature"]);

    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    app.apply_snapshot(crate::git::load(&SYSTEM_GIT, &repo.0).unwrap());
    assert_eq!(app.workspace.commit.message, "Merge branch 'feature'");
    app.remember_commit_draft();
    assert!(app.workspace.commit.commit_drafts.is_empty());
    app.open_abort_merge();
    assert!(app.modal_dialog_open());
    assert!(crate::git::load(&SYSTEM_GIT, &repo.0).unwrap().merging);
    app.confirm_abort_merge();
    wait(&mut app);

    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert!(app.dialogs.abort_merge_dialog.is_none() && !app.workspace.merging);
    assert!(app.workspace.commit.message.is_empty());
    assert!(app.workspace.changes.is_empty());
    assert_eq!(app.workspace.status, "Merge aborted");
    assert_eq!(merge::head(&SYSTEM_GIT, &repo.0).unwrap(), before);
    assert!(!repo.0.join("feature").exists());
}

#[test]
fn branch_scope_includes_ancestors_and_optional_tracked_remote() {
    let mut dialog = crate::mock_data::merge_dialog();
    assert_eq!(dialog.visible().len(), 6);
    dialog.include_tracked = false;
    assert_eq!(dialog.visible().len(), 4);
    dialog.shown.clear();
    assert_eq!(dialog.visible().len(), 4);
    dialog.include_head = false;
    assert!(dialog.visible().is_empty());
    dialog.shown.insert("refs/heads/feature".into());
    assert_eq!(dialog.visible().len(), 2);
}

#[test]
fn merging_a_commit_uses_the_reviewed_id_and_refuses_a_missing_one() {
    let repo = crate::test_support::TempRepo::new();
    repo.write("base", "base\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "base"]);
    repo.git(&["checkout", "-b", "feature"]);
    repo.write("feature", "feature\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "feature"]);
    let feature = merge::head(&SYSTEM_GIT, &repo.0).unwrap();
    repo.git(&["checkout", "main"]);
    repo.write("local", "local\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "local"]);
    let before = merge::head(&SYSTEM_GIT, &repo.0).unwrap();

    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    app.apply_snapshot(crate::git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.branches.current = true;
    app.branches.branch_head_exists = true;
    app.open_merge_commit("abc".into());
    assert!(app.dialogs.merge_dialog.is_none() && !app.busy());
    app.open_merge_commit("a".repeat(40));
    wait(&mut app);
    assert!(app
        .workspace
        .error
        .as_deref()
        .unwrap()
        .contains("Could not resolve"));
    app.workspace.error = None;
    app.dialogs.merge_dialog = None;

    app.open_merge_commit(before.clone());
    wait(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert!(
        app.dialogs
            .merge_dialog
            .as_ref()
            .unwrap()
            .snapshot
            .as_ref()
            .unwrap()
            .tag
            .as_ref()
            .unwrap()
            .already_merged
    );
    app.submit_merge(merge::Mode::Commit);
    assert!(!app.busy());
    assert_eq!(merge::head(&SYSTEM_GIT, &repo.0).unwrap(), before);
    app.dialogs.merge_dialog = None;

    app.open_merge_commit(feature.clone());
    wait(&mut app);
    let tag = app
        .dialogs
        .merge_dialog
        .as_ref()
        .unwrap()
        .snapshot
        .as_ref()
        .unwrap()
        .tag
        .as_ref()
        .unwrap();
    assert_eq!(tag.commit, feature);
    assert!(!tag.fast_forward && !tag.already_merged);
    app.submit_merge(merge::Mode::Commit);
    wait(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert!(app.dialogs.merge_dialog.is_none());
    assert_eq!(
        repo.git(&["show", "-s", "--format=%P", "HEAD"]).trim(),
        format!("{before} {feature}")
    );
    assert!(repo
        .git(&["show", "-s", "--format=%B", "HEAD"])
        .contains("Merge branch 'feature'"));
}

#[test]
fn rebasing_onto_a_commit_closes_the_confirmation_and_replays() {
    let repo = crate::test_support::TempRepo::new();
    repo.write("base", "base\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "base"]);
    repo.git(&["checkout", "-b", "upstream"]);
    repo.write("upstream", "upstream\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "upstream"]);
    let target = merge::head(&SYSTEM_GIT, &repo.0).unwrap();
    repo.git(&["checkout", "main"]);
    repo.write("local", "local\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "local"]);
    let before = merge::head(&SYSTEM_GIT, &repo.0).unwrap();
    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    app.apply_snapshot(crate::git::load(&SYSTEM_GIT, &repo.0).unwrap());
    app.branches.current = true;
    app.branches.branch_head_exists = true;

    app.open_rebase_commit(before.clone());
    wait(&mut app);
    app.submit_rebase();
    assert!(!app.busy());
    assert!(app.dialogs.merge_dialog.is_some());
    assert_eq!(merge::head(&SYSTEM_GIT, &repo.0).unwrap(), before);
    app.dialogs.merge_dialog = None;

    app.open_rebase_commit(target.clone());
    wait(&mut app);
    assert_eq!(
        app.dialogs
            .merge_dialog
            .as_ref()
            .unwrap()
            .snapshot
            .as_ref()
            .unwrap()
            .tag
            .as_ref()
            .unwrap()
            .commit,
        target
    );
    repo.write("dirty", "keep\n");
    app.submit_rebase();
    assert!(app.dialogs.merge_dialog.is_none() && app.busy());
    wait(&mut app);
    assert!(app
        .workspace
        .error
        .as_deref()
        .unwrap()
        .contains("local changes"));
    assert_eq!(merge::head(&SYSTEM_GIT, &repo.0).unwrap(), before);
    std::fs::remove_file(repo.0.join("dirty")).unwrap();
    app.workspace.error = None;
    // The refused rebase refreshed the working tree and marked refs stale.
    app.branches.current = true;

    app.open_rebase_commit(target.clone());
    wait(&mut app);
    app.submit_rebase();
    wait(&mut app);
    assert!(app.workspace.error.is_none(), "{:?}", app.workspace.error);
    assert!(app.dialogs.merge_dialog.is_none());
    assert_eq!(
        repo.git(&["show", "-s", "--format=%P", "HEAD"]).trim(),
        target
    );
    assert_eq!(
        std::fs::read_to_string(repo.0.join("local")).unwrap(),
        "local\n"
    );
}
