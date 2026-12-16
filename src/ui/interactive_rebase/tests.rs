use super::*;
use crate::{
    app::interactive_rebase::{
        InteractiveRebaseDialog, ModifyKind, ModifySplitDialog, RebaseToHeadDialog, SquashDialog,
    },
    rebase::interactive::{InteractivePlan, TodoAction, TodoEntry},
    theme::{InterfaceStyle, ThemeChoice},
};
use eframe::egui::{self, Context, Pos2, RawInput, Rect};

fn run_frame(ctx: &Context, app: &mut SannyGitApp) {
    let mut output = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1100.0, 720.0))),
            ..Default::default()
        },
        |ui| {
            show(ui.ctx(), app);
        },
    );
    output.textures_delta.clear();
}

fn sample_plan() -> InteractivePlan {
    InteractivePlan {
        base: Some("000000011111111".into()),
        entries: vec![
            TodoEntry {
                hash: "aaaaaaa11111111".into(),
                short_hash: "aaaaaaa".into(),
                subject: "First commit".into(),
                full_message: "First commit\n\nBody 1".into(),
                action: TodoAction::Pick,
                edited_message: "First commit\n\nBody 1".into(),
            },
            TodoEntry {
                hash: "bbbbbbb22222222".into(),
                short_hash: "bbbbbbb".into(),
                subject: "Second commit".into(),
                full_message: "Second commit".into(),
                action: TodoAction::Reword,
                edited_message: "Reworded second commit".into(),
            },
            TodoEntry {
                hash: "ccccccc33333333".into(),
                short_hash: "ccccccc".into(),
                subject: "Third commit".into(),
                full_message: "Third commit".into(),
                action: TodoAction::Squash,
                edited_message: "Squashed third commit".into(),
            },
        ],
    }
}

#[test]
fn interactive_rebase_dialogs_render_all_variants_in_both_themes() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        egui_extras::install_image_loaders(&ctx);
        theme.apply_style(&ctx, InterfaceStyle::Modern);

        let mut app = SannyGitApp::with_theme(theme);
        let viewport = ctx.viewport_id();

        // 0. All dialogs closed.
        run_frame(&ctx, &mut app);

        // 1. Rebase to HEAD dialog.
        app.dialogs.rebase_to_head = Some(RebaseToHeadDialog {
            root: ".".into(),
            head: "abcdef1234567".into(),
            branch: "main".into(),
            candidates: vec!["feature/a".into(), "feature/b".into()],
            selected: "feature/a".into(),
        });
        run_frame(&ctx, &mut app);
        app.dialogs.rebase_to_head = None;

        // 2. Interactive rebase dialog — preview mode (Pick selected), then editable mode (Reword selected).
        app.dialogs.interactive_rebase = Some(InteractiveRebaseDialog {
            root: ".".into(),
            branch: "main".into(),
            head: "ccccccc33333333".into(),
            plan: sample_plan(),
            selected_index: 0,
            viewport,
        });
        run_frame(&ctx, &mut app);

        app.dialogs
            .interactive_rebase
            .as_mut()
            .unwrap()
            .selected_index = 1;
        run_frame(&ctx, &mut app);

        // Invalid plan (first commit is Squash) exercises error help text.
        app.dialogs
            .interactive_rebase
            .as_mut()
            .unwrap()
            .plan
            .entries[0]
            .action = TodoAction::Squash;
        run_frame(&ctx, &mut app);
        app.dialogs.interactive_rebase = None;

        // 3. Squash dialog (valid message and empty/invalid message).
        app.dialogs.squash = Some(SquashDialog {
            root: ".".into(),
            branch: "main".into(),
            head: "ccccccc33333333".into(),
            first_commit: "aaaaaaa11111111".into(),
            commits: vec![
                ("aaaaaaa".into(), "First commit".into()),
                ("bbbbbbb".into(), "Second commit".into()),
            ],
            message: "Combined message".into(),
            viewport,
            focus: true,
        });
        run_frame(&ctx, &mut app);
        app.dialogs.squash.as_mut().unwrap().message.clear();
        run_frame(&ctx, &mut app);
        app.dialogs.squash = None;

        // 4. Modify and Split confirmation dialogs.
        for kind in [ModifyKind::Modify, ModifyKind::Split] {
            app.dialogs.modify_split = Some(ModifySplitDialog {
                kind,
                root: ".".into(),
                branch: "main".into(),
                head: "ccccccc33333333".into(),
                commit: "bbbbbbb22222222".into(),
                subject: "Second commit".into(),
                viewport,
            });
            run_frame(&ctx, &mut app);
        }
        app.dialogs.modify_split = None;
    }
}
