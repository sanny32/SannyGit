use super::*;
use eframe::egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect};

mod branch_dialogs;
mod branch_interaction;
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
}
