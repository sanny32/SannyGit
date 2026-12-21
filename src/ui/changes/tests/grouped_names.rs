use super::super::label::grouped_file_label;
use super::*;
use crate::{
    models::{ChangeFile, ChangeKind, Repository},
    submodules::changes::{Entry, Key},
};
use eframe::egui::{Event, Shape};

#[test]
fn grouped_rows_show_the_name_under_the_directory_header() {
    assert_eq!(
        grouped_file_label("src/main.rs", None, false, false),
        "src/main.rs"
    );
    assert_eq!(
        grouped_file_label(
            "crates/nafta-app/src/strings/algorithms.rs",
            None,
            true,
            true
        ),
        "algorithms.rs"
    );
    assert_eq!(
        grouped_file_label("README.md", None, false, true),
        "README.md",
        "Repository root rows keep the full path"
    );
    assert_eq!(
        grouped_file_label("src/new.rs", Some("src/old.rs"), true, true),
        "old.rs → new.rs"
    );
    assert_eq!(
        grouped_file_label(
            "src/strings/algorithms.rs",
            Some("src/strings/old.rs"),
            true,
            true
        ),
        "old.rs → algorithms.rs"
    );
    assert_eq!(
        grouped_file_label("src/b/new.rs", Some("src/a/old.rs"), true, true),
        "../a/old.rs → new.rs"
    );
    assert_eq!(
        grouped_file_label("src/new.rs", Some("src/old/name.rs"), true, true),
        "old/name.rs → new.rs"
    );
    assert_eq!(
        grouped_file_label("src/new.rs", Some("src2/old.rs"), true, true),
        "../src2/old.rs → new.rs"
    );
    assert_eq!(
        grouped_file_label("new.rs", Some("dir/old.rs"), true, true),
        "dir/old.rs → new.rs",
        "A root group still shows the full rename"
    );
    assert_eq!(
        grouped_file_label("src/new.rs", Some("src/old.rs"), false, true),
        "new.rs"
    );
    assert_eq!(
        grouped_file_label("src/new.rs", Some("other/old.rs"), true, false),
        "other/old.rs → src/new.rs"
    );
}

fn hover_changes_row(
    app: &mut SannyGitApp,
    width: f32,
    displayed_text: &str,
) -> (bool, Vec<(String, bool)>) {
    let ctx = Context::default();
    install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    ThemeChoice::Light.apply(&ctx);
    // The wide width below is sized for the 14px Linux body text. Pin that size
    // so Windows (12px) and macOS (13px) exercise the same elision.
    ctx.all_styles_mut(|style| {
        style
            .text_styles
            .get_mut(&eframe::egui::TextStyle::Body)
            .unwrap()
            .size = 14.0;
    });
    let mut time = 0.0;
    let mut render = |app: &mut SannyGitApp, events, dt| {
        time += dt;
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 480.0))),
                time: Some(time),
                events,
                ..Default::default()
            },
            |ui| super::super::show(ui, app),
        );
        output.textures_delta.clear();
        output
    };
    let collect_texts = |output: &eframe::egui::FullOutput| {
        output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Text(text) => Some((text.galley.job.text.clone(), text.galley.elided)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    render(app, vec![], 0.1);
    let initial = render(app, vec![], 0.1);
    let (hover_pos, elided) = initial
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            Shape::Text(text) if text.galley.job.text == displayed_text => Some((
                Pos2::new(text.pos.x + 8.0, text.pos.y + text.galley.size().y * 0.5),
                text.galley.elided,
            )),
            _ => None,
        })
        .unwrap_or_else(|| panic!("Missing label {displayed_text:?} at width {width}"));

    render(app, vec![Event::PointerMoved(hover_pos)], 0.1);
    render(app, vec![], 1.0);
    let hovered = render(app, vec![], 0.1);
    (elided, collect_texts(&hovered))
}

#[test]
fn path_tooltips_appear_only_when_file_submodule_or_tracked_labels_are_elided() {
    crate::i18n::activate_english();
    let long_file = "src/components/very_long_directory_name/deeply_nested_module_file_name.rs";
    let long_rename_src = "src/components/previous_very_long_directory_name/old_file_name.rs";
    let long_rename_dst = "src/components/very_long_directory_name/new_renamed_file_name.rs";
    let long_rename_tooltip = format!("{long_rename_src} → {long_rename_dst}");
    let sub_module = "vendor/very_long_submodule_name";
    let sub_path = "crates/sub/src/extremely_long_submodule_file_name.rs";
    let sub_display = format!("{sub_module}/{sub_path}");
    let tracked_path = "docs/guides/very_long_unchanged_tracked_file_name_for_tooltip_test.md";

    let make_app = |grouped: bool| {
        let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
        app.repository_list.repositories.push(Repository {
            name: "test".into(),
            path: "unused-test-root".into(),
        });
        app.repository_list.selected_repository = 0;
        app.set_view_current(true);
        app.settings.preferences.changes_group_directories = grouped;
        app.settings.preferences.show_rename_source = true;
        app.settings.preferences.show_submodule_files = true;
        app.settings.preferences.show_unchanged_files = true;
        app.workspace.changes = vec![
            ChangeFile {
                path: long_file.into(),
                original_path: None,
                kind: ChangeKind::Modified,
                staged: false,
                unstaged: true,
                diff: String::new(),
                conflict_status: None,
            },
            ChangeFile {
                path: long_rename_dst.into(),
                original_path: Some(long_rename_src.into()),
                kind: ChangeKind::Renamed,
                staged: true,
                unstaged: false,
                diff: String::new(),
                conflict_status: None,
            },
        ];
        app.workspace.submodule_changes.entries.push(Entry {
            key: Key {
                module: sub_module.into(),
                path: sub_path.into(),
            },
            change: ChangeFile {
                path: sub_path.into(),
                original_path: None,
                kind: ChangeKind::Modified,
                staged: false,
                unstaged: true,
                diff: String::new(),
                conflict_status: None,
            },
            display_path: sub_display.clone(),
        });
        app.workspace
            .index_files
            .insert(tracked_path.into(), Default::default());
        app
    };

    // Wide column: ungrouped labels fit -> no tooltips on hover.
    for (displayed, tooltip) in [
        (long_file, long_file),
        (long_rename_tooltip.as_str(), long_rename_tooltip.as_str()),
        (sub_display.as_str(), sub_display.as_str()),
        (tracked_path, tracked_path),
    ] {
        let mut app = make_app(false);
        let (elided, texts) = hover_changes_row(&mut app, 1600.0, displayed);
        assert!(!elided, "{displayed} should fit at wide width");
        let count = texts.iter().filter(|(text, _)| text == tooltip).count();
        assert_eq!(
            count, 1,
            "Non-elided row {displayed:?} should not paint a tooltip"
        );
    }

    // Wide column with directory grouping: basename fits -> no full-path tooltip on hover.
    {
        let mut app = make_app(true);
        let basename = "deeply_nested_module_file_name.rs";
        let (elided, texts) = hover_changes_row(&mut app, 800.0, basename);
        assert!(!elided, "{basename} should fit at wide grouped width");
        assert!(
            !texts.iter().any(|(text, _)| text == long_file),
            "Non-elided grouped row should not paint a full-path tooltip"
        );
    }

    // Narrow column: labels elide -> full-path / rename tooltips appear on hover.
    for (grouped, displayed, tooltip) in [
        (false, long_file, long_file),
        (
            false,
            long_rename_tooltip.as_str(),
            long_rename_tooltip.as_str(),
        ),
        (false, sub_display.as_str(), sub_display.as_str()),
        (false, tracked_path, tracked_path),
        (true, "deeply_nested_module_file_name.rs", long_file),
    ] {
        let mut app = make_app(grouped);
        let (elided, texts) = hover_changes_row(&mut app, 260.0, displayed);
        assert!(elided, "{displayed} should elide at narrow width");
        let non_elided_tooltips = texts
            .iter()
            .filter(|(text, is_elided)| text == tooltip && !is_elided)
            .count();
        assert_eq!(
            non_elided_tooltips, 1,
            "Elided row {displayed:?} should show tooltip {tooltip:?}"
        );
    }
}
