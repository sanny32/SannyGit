use super::*;

#[test]
fn local_tree_groups_only_feature_folders_and_counts_each_branch() {
    let refs = [
        branch_ref("main", RefKind::Local),
        branch_ref("release/1.x", RefKind::Local),
        branch_ref("feature/a", RefKind::Local),
        branch_ref("feature/ui/b", RefKind::Local),
    ];
    let tree = LocalTree::build(refs.iter());
    assert_eq!(tree.count(), 4);
    // Branches outside feature folders stay flat, including slashed names.
    assert_eq!(tree.leaves.len(), 2);
    assert_eq!(tree.leaves[1].name, "release/1.x");
    assert_eq!(tree.children.len(), 1);
    let (segment, feature) = &tree.children[0];
    assert_eq!(segment, "feature");
    assert_eq!(feature.count(), 2);
    assert_eq!(feature.leaves.len(), 1);
    assert_eq!(feature.children.len(), 1);
    assert_eq!(feature.children[0].0, "ui");
    assert_eq!(feature.children[0].1.count(), 1);
    assert!(is_group_folder("feature") && is_group_folder("Features"));
    assert!(!is_group_folder("release"));
    assert_eq!(group_title("feature"), "Features");
    assert_eq!(group_title("fix"), "Fixes");
    assert_eq!(group_title("1.0"), "1.0");
}
fn assert_groups(output: &eframe::egui::FullOutput, local: bool, remote: bool, tags: bool) {
    assert_eq!(painted(output, "main"), local, "local group: {local}");
    assert_eq!(
        painted(output, "origin/main"),
        remote,
        "remote group: {remote}"
    );
    assert_eq!(painted(output, "v1"), tags, "tag group: {tags}");
}
fn text_rect(output: &eframe::egui::FullOutput, label: &str) -> Option<Rect> {
    output.shapes.iter().find_map(|shape| {
        let eframe::egui::Shape::Text(text) = &shape.shape else {
            return None;
        };
        (text.galley.job.text == label).then(|| text.galley.rect.translate(text.pos.to_vec2()))
    })
}
#[test]
fn local_branches_group_by_path_and_show_tracked_remote_with_missing_upstream() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        let mut refs = vec![
            branch_ref("main", RefKind::Local),
            branch_ref("release/1.x", RefKind::Local),
            branch_ref("feature/login", RefKind::Local),
            branch_ref("feature/signup", RefKind::Local),
            branch_ref("origin/main", RefKind::Remote),
            branch_ref("v1", RefKind::Tag),
        ];
        refs[0].upstream_delta = Some((0, 46));
        refs[0].upstream = Some("origin/main".into());
        refs[0].upstream_remote = Some("origin".into());
        refs[1].upstream = Some("origin/release/1.x".into());
        refs[1].upstream_remote = Some("origin".into());
        refs[2].upstream = Some("origin/login".into());
        refs[2].upstream_remote = Some("origin".into());
        refs[2].upstream_gone = true;
        refs[3].upstream = Some("origin/signup".into());
        refs[3].upstream_remote = Some("origin".into());
        let mut panel = BranchPanel::with_refs(theme, refs);
        let output = panel.settle();
        let painted_texts: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                eframe::egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect();
        for label in [
            "Features (2)",
            "Local Branches (2)",
            "Remote Branches (1)",
            "Tags (1)",
            "-46",
            "main < origin",
            "release/1.x origin",
            "login ? origin",
            "signup origin",
        ] {
            assert!(
                painted(&output, label),
                "missing {label}: {painted_texts:?}"
            );
        }
        assert!(
            !painted(&output, "Releases"),
            "Only feature folders become groups"
        );
        assert!(
            !output.shapes.iter().any(|shape| matches!(
                &shape.shape,
                eframe::egui::Shape::Text(text)
                    if text.galley.job.text == "main ? origin"
            )),
            "Only the missing upstream carries a question mark"
        );
        let login_x = text_rect(&output, "login ? origin").unwrap().left();
        let flat_x = text_rect(&output, "release/1.x origin").unwrap().left();
        let main_x = text_rect(&output, "main < origin").unwrap().left();
        let features_x = text_rect(&output, "Features (2)").unwrap().left();
        let locals_x = text_rect(&output, "Local Branches (2)").unwrap().left();
        assert_eq!(flat_x, main_x, "Slash-prefixed locals stay flat rows");
        assert!(
            (flat_x
                - 18.0
                - locals_x
                - panel
                    .ctx
                    .style_of(if theme == crate::theme::ThemeChoice::Dark {
                        egui::Theme::Dark
                    } else {
                        egui::Theme::Light
                    })
                    .spacing
                    .indent
                + 6.0)
                .abs()
                < 0.5,
            "Branch rows should use the shared tree step: header={locals_x}, row={flat_x}"
        );
        assert_eq!(
            features_x, locals_x,
            "Folder groups are siblings of Local Branches"
        );
        assert_eq!(
            login_x, flat_x,
            "Section children and folder children share one indent level"
        );
        assert!(
            login_x > features_x,
            "Branches inside a group indent past its header: header={features_x}, login={login_x}"
        );

        panel.click("Remote Branches (1)");
        panel.click("Tags (1)");
        let expanded = panel.settle();
        let remote_x = text_rect(&expanded, "origin/main").unwrap().left();
        let tag_x = text_rect(&expanded, "v1").unwrap().left();
        assert_eq!(remote_x, flat_x, "Remote rows share the section indent");
        assert_eq!(tag_x, flat_x, "Tag rows share the section indent");
        let remote_color = |label: &str| {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    eframe::egui::Shape::Text(text) if text.galley.job.text == label => text
                        .galley
                        .job
                        .sections
                        .last()
                        .map(|section| section.format.color),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {label}"))
        };
        assert_eq!(remote_color("login ? origin"), theme.palette().removed_text);
        assert_ne!(remote_color("signup origin"), theme.palette().removed_text);

        panel.click("Features (2)");
        let collapsed = panel.settle();
        assert!(!painted(&collapsed, "login ? origin"));
        assert!(painted(&collapsed, "Features (2)"));
        assert!(painted(&collapsed, "main < origin"));

        panel.click("Features (2)");
        let expanded = panel.settle();
        assert!(painted(&expanded, "login ? origin"));
        panel.click("login ? origin");
        panel.settle();
        assert_eq!(
            panel.app.branches.selected_branch,
            "refs/heads/feature/login"
        );
        assert_eq!(panel.app.branches.selected_ref_group, None);
    }
}
#[test]
fn nested_branch_groups_use_one_tree_step_per_level() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        let mut panel = BranchPanel::with_refs(
            theme,
            vec![
                branch_ref("main", RefKind::Local),
                branch_ref("feature/login", RefKind::Local),
                branch_ref("feature/mobile/payments", RefKind::Local),
            ],
        );
        let output = panel.settle();
        let x = |label| text_rect(&output, label).unwrap().left();
        let step = panel
            .ctx
            .style_of(if theme == crate::theme::ThemeChoice::Dark {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            })
            .spacing
            .indent
            - 6.0;
        assert!((x("Mobiles (1)") - x("Features (2)") - step).abs() < 0.5);
        assert!((x("payments") - 18.0 - x("Mobiles (1)") - step).abs() < 0.5);
        assert!((x("payments") - x("login") - step).abs() < 0.5);
    }
}
#[test]
fn branch_group_expansion_is_remembered_per_repository() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        let mut panel = BranchPanel::new(theme);
        assert_groups(&panel.settle(), true, false, false);

        panel.click("Local Branches");
        panel.click("Remote Branches");
        panel.click("Tags");
        assert_groups(&panel.settle(), false, true, true);

        panel.app.repository_list.selected_repository = 1;
        assert_groups(&panel.settle(), true, false, false);
        panel.click("Local Branches");
        assert_groups(&panel.settle(), false, false, false);

        panel.app.repository_list.selected_repository = 0;
        assert_groups(&panel.settle(), false, true, true);

        let memory = crate::test_support::restart_memory(&panel.ctx);
        let mut restored = BranchPanel::from_memory(theme, memory);
        assert_groups(&restored.settle(), false, true, true);
        restored.app.repository_list.selected_repository = 1;
        assert_groups(&restored.settle(), false, false, false);
    }
}
#[test]
fn worktree_branch_row_marks_worktree_in_tooltip_menu_and_layout() {
    let make_branch = || {
        let mut branch = branch_ref("feature/linked-worktree-branch", RefKind::Local);
        branch.worktree_path = Some("/work/repos/linked-topic".into());
        branch.upstream = Some("origin/feature/linked-worktree-branch".into());
        branch.upstream_remote = Some("origin".into());
        branch.upstream_delta = Some((2, 1));
        branch
    };
    let branch = make_branch();

    let tip = branch_tooltip(&branch, RefKind::Local);
    assert!(tip.contains("Worktree"), "{tip:?}");
    assert!(tip.contains("/work/repos/linked-topic"), "{tip:?}");
    assert!(tip.contains("Double-click to open worktree"), "{tip:?}");

    let shortcuts = crate::shortcuts::ShortcutBindings::default();
    let requested = BranchRequests {
        action: None,
        rename_allowed: true,
        tag_add_allowed: true,
        tag_actions_allowed: true,
        tag_merge_allowed: true,
        tag_log_allowed: true,
        tag_patch_allowed: true,
        ref_reset_allowed: true,
        has_remote_refs: true,
        add_branch_allowed: true,
        remote_actions_allowed: true,
        current_remote_ready: true,
        ..Default::default()
    };
    let entries = branch_menu(&branch, &requested, &shortcuts);
    let labels: Vec<&str> = entries
        .iter()
        .filter_map(|entry| match entry {
            popup_menu::Entry::Item { label, .. } => Some(label.as_str()),
            popup_menu::Entry::Separator | popup_menu::Entry::Submenu { .. } => None,
        })
        .collect();
    assert!(labels.contains(&"Open Worktree…"), "{labels:?}");
    assert!(!labels.contains(&"Check Out…"), "{labels:?}");
    let (delete_enabled, delete_help) = entries
        .iter()
        .find_map(|entry| match entry {
            popup_menu::Entry::Item {
                label,
                enabled,
                help,
                ..
            } if label == "Delete…" => Some((*enabled, help.as_str())),
            _ => None,
        })
        .expect("Delete menu item should exist");
    assert!(!delete_enabled);
    assert_eq!(
        delete_help,
        "This branch is checked out in another worktree and cannot be deleted."
    );

    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        let mut main = branch_ref("main", RefKind::Local);
        main.current = true;
        let mut panel = BranchPanel::with_refs(theme, vec![main, make_branch()]);
        let output = panel.settle();
        assert!(painted(&output, "+2 -1"));
        assert!(
            output.shapes.iter().any(|shape| matches!(
                &shape.shape,
                eframe::egui::Shape::Text(text)
                    if text.galley.job.text.starts_with("linked-worktree-branch")
            )),
            "linked worktree branch should be painted in {theme:?}"
        );
    }
}

#[test]
fn branch_panel_keeps_only_the_header_without_a_selected_repository() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        let mut panel = BranchPanel::new(theme);
        panel
            .app
            .branches
            .entries
            .push(branch_ref("feature/login", RefKind::Local));
        assert!(painted(&panel.settle(), "Features"));

        panel.app.repository_list.selected_repository = usize::MAX;
        let output = panel.settle();
        assert!(painted(&output, "Branches"));
        for group in ["Local Branches", "Remote Branches", "Tags", "Features"] {
            assert!(!painted(&output, group), "painted {group} with stale refs");
        }

        panel.app.repository_list.repositories.clear();
        panel.app.branches.entries.clear();
        panel.app.branches.current = false;
        let output = panel.settle();
        assert!(painted(&output, "Branches"));
        assert!(!painted(&output, "Tags"));
    }
}

#[test]
fn branch_tip_abbreviates_objects_and_distinguishes_tracking_states() {
    let mut branch = branch_ref("main", RefKind::Local);
    branch.hash = "8cc234257fcf4aab26e74a17d74e36c6ed600f6e".into();
    branch.upstream = Some("origin/main".into());
    branch.upstream_delta = Some((0, 0));
    let tip = branch_tooltip(&branch, RefKind::Local);
    assert!(tip.contains("8cc234257fcf"));
    assert!(!tip.contains("8cc234257fcf4"));
    assert!(tip.contains("✓ Up to date"));
    branch.upstream_delta = Some((2, 1));
    let tip = branch_tooltip(&branch, RefKind::Local);
    assert!(tip.contains("↑2") && tip.contains("↓1"));
    branch.upstream_delta = None;
    assert!(!branch_tooltip(&branch, RefKind::Local).contains("Status"));
    branch.upstream_gone = true;
    let tip = branch_tooltip(&branch, RefKind::Local);
    assert!(tip.contains("gone") && !tip.contains("Up to date"));
}
