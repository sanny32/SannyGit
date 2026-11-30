use super::*;
use crate::test_support::SYSTEM_GIT;
use crate::{app::SannyGitApp, conflict::Action};

#[test]
fn stale_draft_row_uses_the_final_result_boundary() {
    let mut comparison = Comparison::new("one\ntwo\n", &[], &[], [None; 2], &[]);
    let expected = comparison.result_row_boundaries.last().copied().unwrap();
    assert_eq!(result_row(&comparison, usize::MAX), expected);
    let pane = PaneViewport {
        rect: egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(100.0, 100.0)),
        offset: 0.0,
        draft: true,
    };
    assert_eq!(
        pane.row_y(usize::MAX, &comparison, 20.0),
        expected as f32 * 20.0
    );
    comparison.result_row_boundaries.clear();
    assert_eq!(result_row(&comparison, 0), 0);
    assert_eq!(draft_scroll_offset(&comparison, 100.0, 20.0), 0.0);
}

#[test]
fn conflict_scroll_centers_the_block_and_clamps_to_document_bounds() {
    assert_eq!(centered_conflict_offset(40..50, 100, 20.0, 430.0), 700.0);
    assert_eq!(centered_conflict_offset(40..50, 100, 20.0, 230.0), 800.0);
    assert_eq!(centered_conflict_offset(0..4, 100, 20.0, 430.0), 0.0);
    assert_eq!(centered_conflict_offset(96..100, 100, 20.0, 430.0), 1600.0);
    assert_eq!(centered_conflict_offset(3..7, 10, 20.0, 430.0), 0.0);
}

#[test]
fn cursor_position_counts_characters_and_handles_crlf() {
    let text = "é🦀\r\nβ";
    assert_eq!(text_position(text, 0), (1, 1));
    assert_eq!(text_position(text, 2), (1, 3));
    assert_eq!(text_position(text, 3), (1, 3));
    assert_eq!(text_position(text, 4), (2, 1));
    assert_eq!(text_position(text, 5), (2, 2));
}

#[test]
fn clicking_the_ribbon_applies_and_undoes_only_its_block() {
    use crate::{git, test_support::TempRepo};
    use egui::{Event, Modifiers, PointerButton};

    let repo = TempRepo::new();
    repo.write("file", "start\nend\n");
    let oid = repo.git(&["hash-object", "-w", "file"]);
    let entries = format!("100644 {0} 2\tfile\n100644 {0} 3\tfile\n", oid.trim());
    git::run_with_input(
        &SYSTEM_GIT,
        &repo.0,
        &["update-index", "--index-info"],
        Some(entries.as_bytes()),
    )
    .unwrap();
    repo.write("file", "start\nlocal change\nend\n");
    let review = crate::conflict::prepare(&SYSTEM_GIT, &repo.0, "file", Action::Edit).unwrap();
    let mut dialog = Dialog::new(repo.0.clone(), "file".into(), Action::Edit);
    dialog.set_review(std::sync::Arc::new(review));
    let palette = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light).palette();
    let context = egui::Context::default();
    let viewport = |x| PaneViewport {
        rect: egui::Rect::from_min_size(egui::pos2(x, 30.0), egui::vec2(100.0, 180.0)),
        offset: 0.0,
        draft: false,
    };
    let render = |dialog: &Dialog, events| {
        let mut action = None;
        let mut output = context.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                action = draw_connectors(
                    ui,
                    palette,
                    dialog
                        .draft_comparison
                        .as_ref()
                        .or(dialog.comparison.as_ref())
                        .unwrap(),
                    (0, 2),
                    [
                        viewport(10.0),
                        PaneViewport {
                            draft: dialog.draft.is_some(),
                            ..viewport(140.0)
                        },
                    ],
                    18.0,
                    Some(dialog),
                );
            },
        );
        output.textures_delta.clear();
        action
    };
    let click = |dialog: &Dialog, y| {
        let pos = egui::pos2(125.0, y);
        let event = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        render(dialog, vec![Event::PointerMoved(pos), event(true)]);
        render(dialog, vec![event(false)])
    };

    render(&dialog, vec![]);
    let Some(RibbonAction::EditBlock(edit)) = click(&dialog, 53.0) else {
        panic!("the insertion ribbon did not apply its edit");
    };
    dialog.apply_block(edit);
    assert_eq!(dialog.comparison.as_ref().unwrap().result, "start\nend\n");
    render(&dialog, vec![]);
    let Some(RibbonAction::UndoBlock(index)) = click(&dialog, 57.0) else {
        panic!("the undo button did not address the applied block");
    };
    dialog.undo_block(index);
    assert!(!dialog.dirty());
    assert_eq!(
        dialog.comparison.as_ref().unwrap().result,
        "start\nlocal change\nend\n"
    );

    dialog.begin_draft(0);
    dialog
        .draft
        .as_mut()
        .unwrap()
        .insert_str(0, "ручная правка\n");
    dialog.draft_text_changed();
    render(&dialog, vec![]);
    let Some(RibbonAction::EditBlock(edit)) = click(&dialog, 71.0) else {
        panic!("the insertion ribbon did not apply its edit in the draft");
    };
    dialog.apply_draft_block(edit);
    assert_eq!(dialog.draft.as_deref(), Some("ручная правка\nstart\nend\n"));
    dialog
        .draft
        .as_mut()
        .unwrap()
        .insert_str(0, "second edit\n");
    dialog.draft_text_changed();
    render(&dialog, vec![]);
    let Some(RibbonAction::UndoBlock(index)) = click(&dialog, 93.0) else {
        panic!("the undo button did not follow the edited block in the draft");
    };
    dialog.undo_draft_block(index);
    assert_eq!(
        dialog.draft.as_deref(),
        Some("second edit\nручная правка\nstart\nlocal change\nend\n")
    );
    assert_eq!(
        std::fs::read_to_string(repo.0.join("file")).unwrap(),
        "start\nlocal change\nend\n"
    );
}

#[test]
fn links_insertions_and_removals_to_a_point_and_replacements_to_full_rows() {
    let source = "start\nremove\ncontext one\nold\ncontext two\nend\n";
    let result = "start\ncontext one\nnew\ncontext two\ninsert one\ninsert two\nend\n";
    let comparison = Comparison::new(result, &[], &[], [Some(source), Some(result)], &[]);
    let app = SannyGitApp::with_theme(crate::theme::ThemeChoice::Light);
    let palette = app.palette();
    let viewport = |x| PaneViewport {
        rect: egui::Rect::from_min_size(egui::pos2(x, 30.0), egui::vec2(100.0, 180.0)),
        offset: 0.0,
        draft: false,
    };
    let context = egui::Context::default();
    let mut output = context.run_ui(egui::RawInput::default(), |ui| {
        draw_connectors(
            ui,
            palette,
            &comparison,
            (0, 2),
            [viewport(10.0), viewport(140.0)],
            18.0,
            None,
        );
    });
    output.textures_delta.clear();
    let bands: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Band(band) => Some(band),
            _ => None,
        })
        .collect();
    let extents: Vec<_> = bands
        .iter()
        .map(|band| {
            (
                band.fill,
                band.points.first().unwrap().y.span(),
                band.points.last().unwrap().y.span(),
            )
        })
        .collect();
    assert_eq!(
        extents,
        [
            (palette.removed_background, 18.0, 1.0),
            (palette.modified_background, 18.0, 18.0),
            (palette.added_background, 1.0, 36.0),
        ]
    );
}
