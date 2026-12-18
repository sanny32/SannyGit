use super::*;
use crate::app::ref_management::{Kind, RemoteForm};
use crate::remotes::Operation;

fn menu_labels(entries: &[popup_menu::Entry<BranchRequest>]) -> Vec<&str> {
    entries
        .iter()
        .filter_map(|entry| match entry {
            popup_menu::Entry::Item { label, .. } => Some(label.as_str()),
            popup_menu::Entry::Separator | popup_menu::Entry::Submenu { .. } => None,
        })
        .collect()
}

fn enabled(entries: &[popup_menu::Entry<BranchRequest>], label: &str) -> bool {
    entries
        .iter()
        .find_map(|entry| match entry {
            popup_menu::Entry::Item {
                label: item,
                enabled,
                ..
            } if item == label => Some(*enabled),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing {label}"))
}

#[test]
fn remote_and_branch_menus_follow_repository_state() {
    let blocked = BranchRequests::default();
    let origin = remote_menu("origin", None, &blocked);
    assert_eq!(
        menu_labels(&origin),
        [
            "Fetch",
            "Fetch More…",
            "Pull…",
            "Push To…",
            "Rename…",
            "Delete…",
            "Copy URL",
            "Set Depth…",
            "Properties…",
        ]
    );
    for label in [
        "Fetch",
        "Fetch More…",
        "Pull…",
        "Push To…",
        "Rename…",
        "Delete…",
        "Copy URL",
        "Set Depth…",
        "Properties…",
    ] {
        assert!(
            !enabled(&origin, label),
            "{label} stays disabled without a ready repository"
        );
    }

    let mut ready = BranchRequests {
        remote_actions_allowed: true,
        current_remote_ready: true,
        add_branch_allowed: true,
        ..BranchRequests::default()
    };
    let origin = remote_menu("origin", Some("https://example.test/repo.git"), &ready);
    for label in [
        "Fetch",
        "Fetch More…",
        "Pull…",
        "Push To…",
        "Rename…",
        "Delete…",
        "Copy URL",
        "Set Depth…",
        "Properties…",
    ] {
        assert!(
            enabled(&origin, label),
            "{label} is available for a ready remote"
        );
    }
    ready.current_remote_ready = false;
    let origin = remote_menu("origin", None, &ready);
    assert!(enabled(&origin, "Fetch"));
    assert!(!enabled(&origin, "Pull…"));
    assert!(!enabled(&origin, "Push To…"));
    assert!(!enabled(&origin, "Copy URL"));

    assert!(enabled(&add_branch_menu(true), "Add Branch…"));
    assert!(!enabled(&add_branch_menu(false), "Add Branch…"));

    let single = remote_header_menu(&[("origin", Some("https://example.test/repo.git"))], &ready);
    assert!(menu_labels(&single).contains(&"Fetch More…"));
    let several = remote_header_menu(&[("origin", None), ("upstream", None)], &ready);
    let submenu_labels: Vec<_> = several
        .iter()
        .filter_map(|entry| match entry {
            popup_menu::Entry::Submenu { label, .. } => Some(label.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(submenu_labels, ["origin", "upstream"]);
    assert!(menu_labels(&several).is_empty());

    let shortcuts = crate::shortcuts::ShortcutBindings::default();
    let mut branch = branch_ref("main", RefKind::Local);
    let entries = branch_menu(&branch, &ready, &shortcuts);
    assert!(menu_labels(&entries).contains(&"Pull…"));
    assert!(!enabled(&entries, "Pull…"));
    branch.current = true;
    ready.current_remote_ready = true;
    let entries = branch_menu(&branch, &ready, &shortcuts);
    assert!(enabled(&entries, "Pull…"));
}

#[test]
fn group_menus_add_a_branch_and_target_the_clicked_remote() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        let mut refs = vec![
            branch_ref("main", RefKind::Local),
            branch_ref("feature/login", RefKind::Local),
            branch_ref("origin/main", RefKind::Remote),
            branch_ref("origin/feature/login", RefKind::Remote),
            branch_ref("upstream/main", RefKind::Remote),
            branch_ref("v1", RefKind::Tag),
        ];
        refs[0].current = true;
        let mut panel = BranchPanel::with_refs(theme, refs);
        panel.app.set_view_current(true);
        panel.app.branches.current = true;
        panel.app.branches.branch_head_exists = true;
        panel.app.branches.current_branch = "main".into();

        let output = panel.settle();
        assert!(painted(&output, "Features (1)"));
        assert!(!painted(&output, "origin (2)"));
        assert!(!painted(&output, "feature/login"));

        panel.right_click("Local Branches");
        assert!(painted(&panel.settle(), "Add Branch…"));
        panel.click("Add Branch…");
        assert!(panel.app.branches.branch_dialog_open);
        panel.app.branches.branch_dialog_open = false;

        panel.right_click("Features");
        assert!(painted(&panel.settle(), "Add Branch…"));

        panel.click("Remote Branches");
        let expanded = panel.settle();
        assert!(painted(&expanded, "origin/main"));
        assert!(painted(&expanded, "origin/feature/login"));
        assert!(painted(&expanded, "upstream/main"));
        assert!(!painted(&expanded, "origin (2)"));

        panel.right_click("Remote Branches");
        let menu = panel.settle();
        assert!(painted(&menu, "origin"));
        assert!(painted(&menu, "upstream"));

        let mut main = branch_ref("main", RefKind::Local);
        main.current = true;
        let mut single = BranchPanel::with_refs(
            theme,
            vec![main, branch_ref("origin/main", RefKind::Remote)],
        );
        single.app.set_view_current(true);
        single.app.branches.current = true;
        single.app.branches.branch_head_exists = true;
        single.app.branches.current_branch = "main".into();
        single.right_click("Remote Branches");
        assert!(painted(&single.settle(), "Fetch More…"));
        single.click("Fetch More…");
        assert_eq!(
            single
                .app
                .dialogs
                .network_dialog
                .as_ref()
                .map(|dialog| (dialog.operation, dialog.remote.as_str())),
            Some((Operation::FetchMore, "origin"))
        );
    }
}

#[test]
fn copy_url_uses_the_configured_fetch_address() {
    let root =
        std::env::temp_dir().join(format!("sannygit-branch-copy-url-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::write(
        root.join(".git/config"),
        "[remote \"origin\"]\n\turl = https://user:secret@example.test/repo.git\n",
    )
    .unwrap();

    let ctx = Context::default();
    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    app.repository_list.repositories = vec![crate::models::Repository {
        name: "demo".into(),
        path: root.display().to_string(),
    }];
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    let mut output = ctx.run_ui(RawInput::default(), |ui| {
        dispatch_branch_request(
            ui.ctx(),
            &mut app,
            BranchRequest::RemoteCopyUrl("origin".into()),
        );
    });
    output.textures_delta.clear();
    assert!(
        output
            .platform_output
            .commands
            .iter()
            .any(|command| matches!(
                command,
                egui::OutputCommand::CopyText(text)
                    if text.starts_with("https://example.test/repo.git") && !text.contains("secret")
            )),
        "credentials must be removed before copying"
    );

    // Each manager action starts a worker, so they need a fresh idle app.
    let missing = root.join("missing");
    let properties =
        open_remote_request(&missing, BranchRequest::RemoteProperties("upstream".into()));
    assert!(matches!(
        properties
            .branches
            .ref_dialog
            .as_ref()
            .map(|dialog| &dialog.kind),
        Some(Kind::Remotes(editor))
            if editor.selected.as_deref() == Some("upstream") && editor.open_form.is_none()
    ));
    let delete = open_remote_request(&missing, BranchRequest::RemoteDelete("upstream".into()));
    assert!(matches!(
        delete
            .branches
            .ref_dialog
            .as_ref()
            .map(|dialog| &dialog.kind),
        Some(Kind::Remotes(editor))
            if editor.selected.as_deref() == Some("upstream")
                && editor.open_form == Some(RemoteForm::Remove)
    ));
    let _ = std::fs::remove_dir_all(&root);
}

fn open_remote_request(root: &std::path::Path, request: BranchRequest) -> SannyGitApp {
    let ctx = Context::default();
    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    app.repository_list.repositories = vec![crate::models::Repository {
        name: "demo".into(),
        path: root.display().to_string(),
    }];
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    let mut output = ctx.run_ui(RawInput::default(), |ui| {
        dispatch_branch_request(ui.ctx(), &mut app, request.clone());
    });
    output.textures_delta.clear();
    app
}
