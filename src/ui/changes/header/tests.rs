use super::*;
use crate::{
    bisect::BisectState,
    git::Sequencing,
    models::ChangeFile,
    preferences::ChangesScope,
    theme::{InterfaceStyle, ThemeChoice},
};

#[test]
fn changes_header_filter_bar_merge_banners_view_menu_and_badges_render_all_states() {
    let ctx = eframe::egui::Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    ThemeChoice::Light.apply(&ctx);

    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.settings.preferences.show_submodule_files = true;
    app.workspace.changes = [
        ("mod.rs", ChangeKind::Modified),
        ("add.rs", ChangeKind::Added),
        ("del.rs", ChangeKind::Deleted),
        ("conf.rs", ChangeKind::Conflicted),
        ("ren.rs", ChangeKind::Renamed),
        ("new.rs", ChangeKind::Untracked),
        ("ign.rs", ChangeKind::Ignored),
    ]
    .into_iter()
    .map(|(path, kind)| ChangeFile {
        path: path.into(),
        original_path: None,
        kind,
        staged: false,
        unstaged: true,
        conflict_status: None,
        diff: String::new(),
    })
    .collect();

    let palette = app.palette();
    let render = |app: &mut SannyGitApp, width: f32| {
        let mut out = ctx.run_ui(
            eframe::egui::RawInput {
                screen_rect: Some(eframe::egui::Rect::from_min_size(
                    eframe::egui::Pos2::ZERO,
                    eframe::egui::vec2(width, 400.0),
                )),
                ..Default::default()
            },
            |ui| {
                changes_header(ui, app, palette);
                file_filter_bar(ui, app, palette);
                merge_banner(ui, app, palette);
                for kind in [
                    ChangeKind::Modified,
                    ChangeKind::Added,
                    ChangeKind::Deleted,
                    ChangeKind::Conflicted,
                    ChangeKind::Renamed,
                    ChangeKind::Untracked,
                    ChangeKind::Ignored,
                ] {
                    status_badge(ui, kind, palette);
                }
            },
        );
        out.textures_delta.clear();
    };

    // Wide Classic + open filter bar + normal state.
    app.settings.interface_style = InterfaceStyle::Classic;
    app.workspace.file_filter_open = true;
    app.workspace.file_filter = "mod".into();
    render(&mut app, 800.0);

    // Tight Modern + closed filter bar + merge/rebase/cherry-pick/revert/bisect banners.
    app.settings.interface_style = InterfaceStyle::Modern;
    app.workspace.file_filter_open = false;
    app.workspace.file_filter.clear();
    for seq in [
        Sequencing::Merge,
        Sequencing::CherryPick,
        Sequencing::Revert,
        Sequencing::Rebase,
    ] {
        app.workspace.merging = true;
        app.workspace.sequencing = seq;
        render(&mut app, 260.0);
    }
    app.workspace.merging = false;
    app.workspace.bisect = Some(BisectState {
        start: "main".into(),
        current_short: "abc1234".into(),
        has_bad: true,
        good_count: 1,
    });
    render(&mut app, 600.0);

    // View menu entries & apply_view_action for every variant.
    let entries = view_menu(&app);
    assert!(entries.len() >= 8);
    apply_view_action(&mut app, ViewAction::Group);
    assert!(app.settings.preferences.changes_group_directories);
    apply_view_action(&mut app, ViewAction::Scope(ChangesScope::Staged));
    assert_eq!(app.settings.preferences.changes_scope, ChangesScope::Staged);
    apply_view_action(&mut app, ViewAction::Ignored);
    apply_view_action(
        &mut app,
        ViewAction::IndexFiles(MenuAction::ShowUnchangedFiles),
    );
}
