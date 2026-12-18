use super::*;
use eframe::egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect};

mod branch_dialogs;
mod branch_interaction;
mod branch_menus;
mod branch_stashes;
mod branch_tree;

fn branch_ref(name: &str, kind: RefKind) -> BranchRef {
    let full_name = match kind {
        RefKind::Local => format!("refs/heads/{name}"),
        RefKind::Remote => format!("refs/remotes/{name}"),
        RefKind::Tag => format!("refs/tags/{name}"),
    };
    BranchRef {
        created_unix: 0,
        name: name.into(),
        full_name,
        hash: "a".repeat(40),
        tag_subject: None,
        upstream: None,
        upstream_remote: None,
        upstream_delta: None,
        upstream_gone: false,
        worktree_path: None,
        current: false,
        kind,
    }
}

fn painted(output: &eframe::egui::FullOutput, label: &str) -> bool {
    output.shapes.iter().any(|shape| {
        let eframe::egui::Shape::Text(text) = &shape.shape else {
            return false;
        };
        let painted = text.galley.text();
        painted == label
            || painted
                .strip_prefix(label)
                .is_some_and(|rest| rest.starts_with(" ("))
    })
}

fn label_center(output: &eframe::egui::FullOutput, label: &str) -> Pos2 {
    output
        .shapes
        .iter()
        .find_map(|shape| {
            let eframe::egui::Shape::Text(text) = &shape.shape else {
                return None;
            };
            let painted = text.galley.text();
            let matches = painted == label
                || painted
                    .strip_prefix(label)
                    .is_some_and(|rest| rest.starts_with(" ("));
            matches.then(|| text.galley.rect.translate(text.pos.to_vec2()).center())
        })
        .unwrap_or_else(|| panic!("missing {label}"))
}

struct BranchPanel {
    ctx: Context,
    app: SannyGitApp,
    time: f64,
}

impl BranchPanel {
    fn new(theme: crate::theme::ThemeChoice) -> Self {
        Self::with_refs(
            theme,
            vec![
                branch_ref("main", RefKind::Local),
                branch_ref("origin/main", RefKind::Remote),
                branch_ref("v1", RefKind::Tag),
            ],
        )
    }

    fn with_refs(theme: crate::theme::ThemeChoice, entries: Vec<BranchRef>) -> Self {
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        theme.apply(&ctx);
        let mut app = SannyGitApp::with_theme(theme);
        app.repository_list.repositories = vec![
            crate::models::Repository {
                name: "alpha".into(),
                path: "/repos/alpha".into(),
            },
            crate::models::Repository {
                name: "beta".into(),
                path: "/repos/beta".into(),
            },
        ];
        app.repository_list.selected_repository = 0;
        app.branches.entries = entries;
        Self {
            ctx,
            app,
            time: 0.0,
        }
    }

    fn from_memory(theme: crate::theme::ThemeChoice, memory: eframe::egui::Memory) -> Self {
        let panel = Self::new(theme);
        panel.ctx.memory_mut(|stored| *stored = memory);
        crate::theme::install_fonts(&panel.ctx);
        egui_extras::install_image_loaders(&panel.ctx);
        theme.apply(&panel.ctx);
        panel
    }

    fn render(&mut self, events: Vec<Event>) -> eframe::egui::FullOutput {
        self.time += 0.05;
        let time = self.time;
        let mut output = self.ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 600.0))),
                time: Some(time),
                events,
                ..Default::default()
            },
            |ui| {
                ui.set_width(260.0);
                show(ui, &mut self.app);
            },
        );
        output.textures_delta.clear();
        output
    }

    fn settle(&mut self) -> eframe::egui::FullOutput {
        self.time += 1.0;
        self.render(Vec::new());
        self.time += 1.0;
        self.render(Vec::new())
    }

    fn click(&mut self, label: &str) {
        let output = self.render(Vec::new());
        let pos = label_center(&output, label);
        self.render(vec![Event::PointerMoved(pos)]);
        self.render(vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }]);
        self.render(vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }]);
        self.settle();
    }

    fn right_click(&mut self, label: &str) {
        let output = self.render(Vec::new());
        let pos = label_center(&output, label);
        self.render(vec![Event::PointerMoved(pos)]);
        self.render(vec![Event::PointerButton {
            pos,
            button: PointerButton::Secondary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }]);
        self.render(vec![Event::PointerButton {
            pos,
            button: PointerButton::Secondary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }]);
        self.settle();
    }
}

#[test]
fn dispatch_branch_and_stash_requests_cover_all_variants() {
    let ctx = egui::Context::default();
    let mut app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    app.repository_list.repositories = vec![crate::models::Repository {
        name: "demo".into(),
        path: ".".into(),
    }];
    app.repository_list.selected_repository = 0;
    app.set_view_current(true);
    app.branches.current = true;
    app.branches.branch_head_exists = true;
    let oid = "a".repeat(40);
    app.branches.head_commit = oid.clone();
    app.branches.current_branch = "main".into();
    app.branches.entries = vec![
        BranchRef {
            name: "main".into(),
            full_name: "refs/heads/main".into(),
            hash: oid.clone(),
            upstream: Some("origin/main".into()),
            upstream_remote: Some("origin".into()),
            upstream_delta: None,
            upstream_gone: false,
            worktree_path: None,
            tag_subject: None,
            created_unix: 0,
            current: true,
            kind: RefKind::Local,
        },
        BranchRef {
            name: "origin/main".into(),
            full_name: "refs/remotes/origin/main".into(),
            hash: oid.clone(),
            upstream: None,
            upstream_remote: None,
            upstream_delta: None,
            upstream_gone: false,
            worktree_path: None,
            tag_subject: None,
            created_unix: 0,
            current: false,
            kind: RefKind::Remote,
        },
        BranchRef {
            name: "v1.0".into(),
            full_name: "refs/tags/v1.0".into(),
            hash: oid.clone(),
            upstream: None,
            upstream_remote: None,
            upstream_delta: None,
            upstream_gone: false,
            worktree_path: None,
            tag_subject: Some("Release 1.0".into()),
            created_unix: 0,
            current: false,
            kind: RefKind::Tag,
        },
    ];

    let requests = [
        BranchRequest::Switch("refs/heads/main".into()),
        BranchRequest::Delete("refs/heads/main".into()),
        BranchRequest::DeleteTag("refs/tags/v1.0".into()),
        BranchRequest::PushTag("refs/tags/v1.0".into()),
        BranchRequest::PushTagTo("refs/tags/v1.0".into()),
        BranchRequest::MergeTag("refs/tags/v1.0".into()),
        BranchRequest::LogRef("refs/tags/v1.0".into()),
        BranchRequest::ResetRef("refs/heads/main".into()),
        BranchRequest::ResetRefAdvanced("refs/heads/main".into()),
        BranchRequest::MergeBranch("refs/heads/main".into()),
        BranchRequest::RebaseBranch("refs/heads/main".into()),
        BranchRequest::FastForward("refs/remotes/origin/main".into()),
        BranchRequest::PushLocal("refs/heads/main".into(), false),
        BranchRequest::PushLocal("refs/heads/main".into(), true),
        BranchRequest::SetTracking("refs/heads/main".into()),
        BranchRequest::StopTracking("refs/heads/main".into()),
        BranchRequest::PushRemoteBranch("refs/remotes/origin/main".into()),
        BranchRequest::DeleteRemoteBranch("refs/remotes/origin/main".into()),
        BranchRequest::Rename("refs/heads/main".into()),
        BranchRequest::CopyRefName("main".into()),
        BranchRequest::CopyCommitMessage(oid.clone()),
        BranchRequest::CopyCommitId(oid.clone()),
        BranchRequest::CopyTagMessage(oid.clone()),
        BranchRequest::FormatTagPatch(oid.clone()),
        BranchRequest::Unavailable,
    ];
    for req in requests {
        dispatch_branch_request(&ctx, &mut app, req);
    }
    // Remote actions must not run Git against this checkout.
    app.repository_list.repositories[0].path = std::env::temp_dir()
        .join(format!(
            "sannygit-branch-menu-missing-{}",
            std::process::id()
        ))
        .display()
        .to_string();
    for req in [
        BranchRequest::AddBranch,
        BranchRequest::PullCurrent,
        BranchRequest::RemoteFetch("origin".into()),
        BranchRequest::RemoteFetchMore("origin".into()),
        BranchRequest::RemotePull("origin".into()),
        BranchRequest::RemotePushTo("origin".into()),
        BranchRequest::RemoteRename("origin".into()),
        BranchRequest::RemoteDelete("origin".into()),
        BranchRequest::RemoteCopyUrl("origin".into()),
        BranchRequest::RemoteSetDepth("origin".into()),
        BranchRequest::RemoteProperties("origin".into()),
    ] {
        dispatch_branch_request(&ctx, &mut app, req);
    }

    // First frame of pick_pending_tag_patch marks menu_painted_closed = true without opening rfd.
    assert!(app.branches.pending_tag_patch.is_some());
    pick_pending_tag_patch(&ctx, &mut app);
    assert!(app
        .branches
        .pending_tag_patch
        .as_ref()
        .is_some_and(|p| p.menu_painted_closed));
    app.branches.pending_tag_patch = None;

    for stash_req in [
        StashRequest::OpenEntry {
            index: 0,
            focus_rename: true,
        },
        StashRequest::OpenSave,
        StashRequest::OpenManage,
        StashRequest::CopyMessage("WIP".into()),
        StashRequest::CopyId(oid),
    ] {
        dispatch_stash_request(&ctx, &mut app, stash_req);
    }
}
