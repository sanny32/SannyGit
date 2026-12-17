use super::*;
use crate::{
    git::investigate::{InvestigateEntry, InvestigateQuery, InvestigateResult},
    theme::{InterfaceStyle, ThemeChoice},
};
use eframe::egui::{self, Context, Pos2, RawInput, Rect};

fn run_frame(ctx: &Context, app: &mut SannyGitApp) {
    let mut output = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1200.0, 760.0))),
            ..Default::default()
        },
        |ui| {
            show(ui.ctx(), app);
        },
    );
    output.textures_delta.clear();
}

fn sample_entry(oid: &str, subject: &str, body: &str, patch: &str) -> InvestigateEntry {
    InvestigateEntry {
        oid: oid.into(),
        short_oid: oid.get(..7).unwrap_or(oid).into(),
        author: "Alice".into(),
        author_mail: "alice@example.com".into(),
        author_time: 1_700_000_000,
        parents: vec!["parent0000000".into()],
        subject: subject.into(),
        body: body.into(),
        patch: patch.into(),
    }
}

#[test]
fn investigate_helpers_cover_modes_dates_and_patch_colors() {
    for kind in [
        InvestigateModeKind::LineRange,
        InvestigateModeKind::Text,
        InvestigateModeKind::Regex,
        InvestigateModeKind::Symbol,
    ] {
        assert!(!mode_label(kind).is_empty());
    }
    assert_eq!(format_date(0, "%Y-%m-%d"), "");
    assert_eq!(format_date(-5, "%Y-%m-%d"), "");
    assert!(!format_date(1_700_000_000, "%Y-%m-%d").is_empty());

    let palette = ThemeChoice::Dark.palette();
    assert_eq!(
        patch_line_colors("@@ -1,2 +1,2 @@", palette),
        (palette.hunk_background, palette.accent)
    );
    assert_eq!(
        patch_line_colors("+added line", palette),
        (palette.added_background, palette.added_text)
    );
    assert_eq!(
        patch_line_colors("-removed line", palette),
        (palette.removed_background, palette.removed_text)
    );
    assert_eq!(
        patch_line_colors("diff --git a/f b/f", palette),
        (palette.panel_alt, palette.muted)
    );
    assert_eq!(
        patch_line_colors("+++ b/f", palette),
        (palette.panel_alt, palette.muted)
    );
    assert_eq!(
        patch_line_colors("--- a/f", palette),
        (palette.panel_alt, palette.muted)
    );
    assert_eq!(
        patch_line_colors(" context line", palette),
        (palette.panel, palette.text)
    );

    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);

    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        theme.apply_style(&ctx, InterfaceStyle::Modern);

        let mut app = SannyGitApp::with_theme(theme);

        // Closed state.
        run_frame(&ctx, &mut app);

        // 1. Loading state (LineRange mode).
        app.open_investigate_for(&ctx, ".".into(), "src/main.rs".into(), None, None);
        run_frame(&ctx, &mut app);

        // 2. Empty result state (Text, Regex, Symbol modes).
        for kind in [
            InvestigateModeKind::Text,
            InvestigateModeKind::Regex,
            InvestigateModeKind::Symbol,
        ] {
            if let Some(win) = app.dialogs.investigate.as_mut() {
                win.pending = false;
                win.mode_kind = kind;
                win.result = Some(InvestigateResult {
                    query: InvestigateQuery::default_for_path("src/main.rs".into()),
                    entries: vec![],
                });
                win.selected_entry = None;
            }
            run_frame(&ctx, &mut app);
        }

        // 3. Populated entries with no selection, then entry without patch, then entry with full patch.
        let patch = "\
diff --git a/src/main.rs b/src/main.rs
index 1111111..2222222 100644
--- a/src/main.rs
+++ b/src/main.rs
@@ -1,3 +1,3 @@
 fn main() {
-    println!(\"old\");
+    println!(\"new\");
 }";
        if let Some(win) = app.dialogs.investigate.as_mut() {
            win.mode_kind = InvestigateModeKind::LineRange;
            win.result = Some(InvestigateResult {
                query: InvestigateQuery::default_for_path("src/main.rs".into()),
                entries: vec![
                    sample_entry("abcdef1234567", "First change", "Detailed body", patch),
                    sample_entry("fedcba7654321", "Second change", "", ""),
                ],
            });
            win.selected_entry = None;
        }
        run_frame(&ctx, &mut app);

        app.dialogs.investigate.as_mut().unwrap().selected_entry = Some(0);
        run_frame(&ctx, &mut app);

        app.dialogs.investigate.as_mut().unwrap().selected_entry = Some(1);
        run_frame(&ctx, &mut app);

        close(&ctx, &mut app);
        assert!(app.dialogs.investigate.is_none());
    }

    // Exercise native viewport path (non-embedded).
    let native_ctx = Context::default();
    crate::theme::install_fonts(&native_ctx);
    egui_extras::install_image_loaders(&native_ctx);
    native_ctx.set_embed_viewports(false);
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    app.open_investigate_for(&native_ctx, ".".into(), "src/main.rs".into(), None, None);
    run_frame(&native_ctx, &mut app);
    close(&native_ctx, &mut app);
}
